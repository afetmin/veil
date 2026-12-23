//! Windows global hotkeys (RegisterHotKey) and physical-only low-level keyboard hook
//! (WH_KEYBOARD_LL filtering LLKHF_INJECTED so AI Agent SendInput never wakes the screen).

use veil_core::{MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT};

pub const HOTKEY_ID_TOGGLE: i32 = 1;
pub const HOTKEY_ID_WAKE: i32 = 2;

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5 | 0x5B | 0x5C
    )
}

#[allow(dead_code)]
pub fn vk_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x0D => "Enter".into(),
        0x09 => "Tab".into(),
        0x08 => "Backspace".into(),
        _ => format!("VK_{vk:02X}"),
    }
}

#[allow(dead_code)]
pub fn format_hotkey_label(vk: u32, modifiers: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    if (modifiers & MOD_CTRL) != 0 {
        parts.push("Ctrl".into());
    }
    if (modifiers & MOD_ALT) != 0 {
        parts.push("Alt".into());
    }
    if (modifiers & MOD_SHIFT) != 0 {
        parts.push("Shift".into());
    }
    if (modifiers & MOD_META) != 0 {
        parts.push("Win".into());
    }
    parts.push(vk_name(vk));
    parts.join("+")
}

#[cfg(windows)]
pub mod native {
    use super::*;
    use crate::win32::*;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
    use veil_core::{HotkeySpec, WakeMode};

    static HOOK_HANDLE: AtomicIsize = AtomicIsize::new(0);
    static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
    static WAKE_ON_ANY_PHYSICAL: AtomicBool = AtomicBool::new(false);
    static IGNORE_INJECTED: AtomicBool = AtomicBool::new(true);
    static IGNORE_UNTIL_TICK: AtomicU64 = AtomicU64::new(0);
    static ESC_T1: AtomicU64 = AtomicU64::new(0);
    static ESC_T2: AtomicU64 = AtomicU64::new(0);

    pub fn win_modifiers(mask: u32) -> UINT {
        let mut out: UINT = MOD_NOREPEAT;
        if (mask & MOD_ALT) != 0 {
            out |= MOD_ALT_WIN;
        }
        if (mask & MOD_CTRL) != 0 {
            out |= MOD_CONTROL_WIN;
        }
        if (mask & MOD_SHIFT) != 0 {
            out |= MOD_SHIFT_WIN;
        }
        if (mask & MOD_META) != 0 {
            out |= MOD_WIN_KEY;
        }
        out
    }

    pub fn register_hotkeys(
        hwnd: HWND,
        toggle: &HotkeySpec,
        wake: Option<&HotkeySpec>,
        enable_separate_wake: bool,
    ) -> (bool, bool) {
        unsafe {
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_TOGGLE);
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_WAKE);

            let toggle_ok = RegisterHotKey(
                hwnd,
                HOTKEY_ID_TOGGLE,
                win_modifiers(toggle.modifiers),
                toggle.key_code,
            ) != 0;

            let mut wake_ok = true;
            if enable_separate_wake {
                if let Some(wake_spec) = wake {
                    if wake_spec != toggle {
                        wake_ok = RegisterHotKey(
                            hwnd,
                            HOTKEY_ID_WAKE,
                            win_modifiers(wake_spec.modifiers),
                            wake_spec.key_code,
                        ) != 0;
                    }
                }
            }
            (toggle_ok, wake_ok)
        }
    }

    pub fn unregister_hotkeys(hwnd: HWND) {
        unsafe {
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_TOGGLE);
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_WAKE);
        }
    }

    /// Installs the physical-only keyboard hook while Veil is active.
    pub fn start_physical_hook(
        hwnd: HWND,
        wake_mode: WakeMode,
        ignore_injected: bool,
        grace_ms: u64,
    ) {
        TARGET_HWND.store(hwnd as isize, Ordering::SeqCst);
        WAKE_ON_ANY_PHYSICAL.store(wake_mode == WakeMode::AnyPhysicalKey, Ordering::SeqCst);
        IGNORE_INJECTED.store(ignore_injected, Ordering::SeqCst);
        ESC_T1.store(0, Ordering::SeqCst);
        ESC_T2.store(0, Ordering::SeqCst);

        let now = unsafe { GetTickCount64() };
        IGNORE_UNTIL_TICK.store(now.saturating_add(grace_ms), Ordering::SeqCst);

        if HOOK_HANDLE.load(Ordering::SeqCst) != 0 {
            return;
        }
        unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0);
            if !hook.is_null() {
                HOOK_HANDLE.store(hook as isize, Ordering::SeqCst);
            }
        }
    }

    pub fn stop_physical_hook() {
        let raw = HOOK_HANDLE.swap(0, Ordering::SeqCst);
        if raw != 0 {
            unsafe {
                let _ = UnhookWindowsHookEx(raw as HHOOK);
            }
        }
    }

    unsafe extern "system" fn ll_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 && (wparam as UINT == WM_KEYDOWN || wparam as UINT == WM_SYSKEYDOWN) {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);

            // Critical for Agent Computer Use: ignore software-injected keystrokes (SendInput / keybd_event)
            let is_injected = (info.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED)) != 0;
            if !(IGNORE_INJECTED.load(Ordering::Relaxed) && is_injected) {
                let now = GetTickCount64();
                if now >= IGNORE_UNTIL_TICK.load(Ordering::Relaxed) {
                    let vk = info.vkCode;
                    let mut should_wake = false;

                    // Emergency triple-Esc within 1200ms always wakes
                    if vk == 0x1B {
                        let t1 = ESC_T1.load(Ordering::Relaxed);
                        let t2 = ESC_T2.load(Ordering::Relaxed);
                        if t1 > 0 && now.saturating_sub(t1) <= 1200 && t2 > 0 {
                            ESC_T1.store(0, Ordering::Relaxed);
                            ESC_T2.store(0, Ordering::Relaxed);
                            should_wake = true;
                        } else {
                            ESC_T1.store(t2, Ordering::Relaxed);
                            ESC_T2.store(now, Ordering::Relaxed);
                        }
                    }

                    if !should_wake
                        && WAKE_ON_ANY_PHYSICAL.load(Ordering::Relaxed)
                        && !is_modifier_vk(vk)
                    {
                        should_wake = true;
                    }

                    if should_wake {
                        let target = TARGET_HWND.load(Ordering::Relaxed) as HWND;
                        if !target.is_null() {
                            let _ = PostMessageW(target, WM_VEIL_WAKE_REQUEST, 0, 0);
                        }
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_label_formatting() {
        assert_eq!(
            format_hotkey_label(0x42, MOD_CTRL | MOD_ALT | MOD_SHIFT),
            "Ctrl+Alt+Shift+B"
        );
        assert_eq!(format_hotkey_label(0x7B, MOD_CTRL), "Ctrl+F12");
        assert!(is_modifier_vk(0xA2)); // VK_LCONTROL
        assert!(!is_modifier_vk(0x42)); // 'B'
    }
}
