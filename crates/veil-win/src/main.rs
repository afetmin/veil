#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod ddc;
mod displays;
mod input;
mod overlay;
#[cfg(windows)]
mod settings_ui;
#[cfg(windows)]
mod win32;

#[cfg(not(windows))]
fn main() {
    eprintln!("veil-win targets Windows (x86_64-pc-windows-msvc).");
    eprintln!("On macOS, build the native Swift/AppKit app in ./macos via ./scripts/build-macos.sh.");
}

#[cfg(windows)]
fn main() {
    windows_app::run();
}

#[cfg(windows)]
mod windows_app {
    use crate::ddc::DdcController;
    use crate::displays::{enumerate_displays, WinDisplay};
    use crate::input::{native as input_native, HOTKEY_ID_TOGGLE, HOTKEY_ID_WAKE};
    use crate::overlay::OverlayManager;
    use crate::settings_ui::open_settings_window;
    use crate::win32::*;
    use std::cell::RefCell;
    use std::mem::size_of;
    use std::rc::Rc;
    use veil_core::{AppConfig, DisplayScope, VeilEngine, VeilMode, WakeMode};

    const APP_CLASS: &str = "VeilTrayOwnerWindow";
    const TRAY_ICON_ID: UINT = 1;

    const MENU_TOGGLE: usize = 2001;
    const MENU_MODE_PURE: usize = 2002;
    const MENU_MODE_STEALTH: usize = 2003;
    const MENU_WAKE_SPECIFIC: usize = 2004;
    const MENU_WAKE_ANY: usize = 2005;
    const MENU_DISPLAY_ALL: usize = 2010;
    const MENU_DISPLAY_BASE: usize = 2020;
    const MENU_SETTINGS: usize = 2090;
    const MENU_EXIT: usize = 2099;

    struct AppState {
        hwnd: HWND,
        settings_hwnd: HWND,
        engine: VeilEngine,
        overlay: OverlayManager,
        ddc: DdcController,
        displays: Vec<WinDisplay>,
        nid: NOTIFYICONDATAW,
    }

    impl AppState {
        fn refresh_displays(&mut self) {
            self.displays = enumerate_displays();
        }

        fn target_displays(&self) -> Vec<WinDisplay> {
            let cfg = self.engine.config();
            self.displays
                .iter()
                .filter(|d| cfg.should_veil_display(&d.id))
                .cloned()
                .collect()
        }

        fn apply_hotkeys(&self) {
            let cfg = self.engine.config();
            let separate = cfg.wake_mode == WakeMode::SpecificKey && cfg.use_separate_wake_hotkey;
            input_native::register_hotkeys(
                self.hwnd,
                &cfg.toggle_hotkey,
                Some(&cfg.wake_hotkey),
                separate,
            );
        }

        fn toggle_veil(&mut self) {
            if self.engine.is_active() {
                self.deactivate_veil();
            } else {
                self.activate_veil();
            }
        }

        fn activate_veil(&mut self) {
            self.refresh_displays();
            let targets = self.target_displays();
            if targets.is_empty() {
                return;
            }

            let cfg = self.engine.config().clone();
            self.engine.set_active(true);

            let display_ids: Vec<u32> = targets.iter().map(|d| d.numeric_id).collect();
            let window_ids = self.overlay.show(&targets, &cfg);

            if cfg.mode == VeilMode::PureBlack && cfg.ddc_dim_backlight {
                let hmons: Vec<isize> = targets.iter().map(|d| d.hmonitor).collect();
                let _ = self.engine.mark_recovery_active(&display_ids);
                self.ddc.dim_monitors(&hmons);
            } else {
                self.ddc.restore_all();
                let _ = self.engine.clear_recovery();
            }

            let _ = self.engine.write_runtime_state(
                true,
                cfg.mode.as_str(),
                &display_ids,
                &window_ids,
            );

            input_native::start_physical_hook(
                self.hwnd,
                cfg.wake_mode,
                cfg.ignore_injected_input,
                350,
            );
            self.update_tray_tooltip();
        }

        fn deactivate_veil(&mut self) {
            if !self.engine.is_active() {
                return;
            }
            self.engine.set_active(false);
            input_native::stop_physical_hook();
            self.overlay.hide_all();
            self.ddc.restore_all();
            let _ = self.engine.clear_recovery();
            let mode = self.engine.config().mode.as_str();
            let _ = self.engine.write_runtime_state(false, mode, &[], &[]);
            self.update_tray_tooltip();
        }

        fn update_config(&mut self, cfg: AppConfig) {
            let _ = self.engine.set_config(cfg);
            self.apply_hotkeys();
            if self.engine.is_active() {
                self.activate_veil();
            }
        }

        fn update_tray_tooltip(&mut self) {
            let tip = if self.engine.is_active() {
                format!("Veil（遮屏中 · {}）", mode_label(self.engine.config().mode))
            } else {
                format!("Veil — 一键息屏与防窥 ({})", self.engine.config().toggle_hotkey.label)
            };
            copy_wide_fixed(&tip, &mut self.nid.szTip);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &self.nid);
            }
        }

        fn show_tray_menu(&mut self) -> bool {
            self.refresh_displays();
            let cfg = self.engine.config().clone();
            let active = self.engine.is_active();

            unsafe {
                let menu = CreatePopupMenu();
                let toggle_label = if active {
                    format!("立即恢复亮屏 ({})", cfg.toggle_hotkey.label)
                } else {
                    format!("一键开启{} ({})", mode_label(cfg.mode), cfg.toggle_hotkey.label)
                };
                append_item(menu, MENU_TOGGLE, &toggle_label, false);
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(menu, MENU_MODE_PURE, "全黑息屏", cfg.mode == VeilMode::PureBlack);
                append_item(menu, MENU_MODE_STEALTH, "伪装屏保（壁纸/时钟）", cfg.mode == VeilMode::Stealth);
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(menu, MENU_DISPLAY_ALL, "全部屏幕", cfg.display_scope == DisplayScope::All);
                for (idx, disp) in self.displays.iter().take(8).enumerate() {
                    let label = format!(
                        "{}{} ({})",
                        disp.name,
                        if disp.is_primary { " [主屏]" } else { "" },
                        disp.resolution_label()
                    );
                    append_item(
                        menu,
                        MENU_DISPLAY_BASE + idx,
                        &label,
                        cfg.should_veil_display(&disp.id),
                    );
                }
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(
                    menu,
                    MENU_WAKE_SPECIFIC,
                    "亮屏方式：仅按快捷键",
                    cfg.wake_mode == WakeMode::SpecificKey,
                );
                append_item(
                    menu,
                    MENU_WAKE_ANY,
                    "亮屏方式：敲任意键（忽略 AI 输入）",
                    cfg.wake_mode == WakeMode::AnyPhysicalKey,
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(menu, MENU_SETTINGS, "设置…", false);
                append_item(menu, MENU_EXIT, "退出 Veil", false);

                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                SetForegroundWindow(self.hwnd);
                let cmd = TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
                    pt.x,
                    pt.y,
                    0,
                    self.hwnd,
                    std::ptr::null(),
                ) as usize;
                DestroyMenu(menu);

                if cmd == MENU_SETTINGS {
                    return true;
                }
                self.handle_menu_command(cmd);
                false
            }
        }

        fn handle_menu_command(&mut self, cmd: usize) {
            match cmd {
                MENU_TOGGLE => self.toggle_veil(),
                MENU_MODE_PURE => {
                    let mut cfg = self.engine.config().clone();
                    cfg.mode = VeilMode::PureBlack;
                    self.update_config(cfg);
                }
                MENU_MODE_STEALTH => {
                    let mut cfg = self.engine.config().clone();
                    cfg.mode = VeilMode::Stealth;
                    self.update_config(cfg);
                }
                MENU_WAKE_SPECIFIC => {
                    let mut cfg = self.engine.config().clone();
                    cfg.wake_mode = WakeMode::SpecificKey;
                    self.update_config(cfg);
                }
                MENU_WAKE_ANY => {
                    let mut cfg = self.engine.config().clone();
                    cfg.wake_mode = WakeMode::AnyPhysicalKey;
                    self.update_config(cfg);
                }
                MENU_DISPLAY_ALL => {
                    let mut cfg = self.engine.config().clone();
                    cfg.display_scope = DisplayScope::All;
                    cfg.selected_display_ids = self.displays.iter().map(|d| d.id.clone()).collect();
                    self.update_config(cfg);
                }
                MENU_EXIT => {
                    self.deactivate_veil();
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                id if id >= MENU_DISPLAY_BASE && id < MENU_DISPLAY_BASE + 8 => {
                    let idx = id - MENU_DISPLAY_BASE;
                    if let Some(disp) = self.displays.get(idx).cloned() {
                        let mut cfg = self.engine.config().clone();
                        if cfg.display_scope == DisplayScope::All {
                            let mut next: Vec<String> = self
                                .displays
                                .iter()
                                .filter(|d| d.id != disp.id)
                                .map(|d| d.id.clone())
                                .collect();
                            if next.is_empty() {
                                next.push(disp.id);
                            }
                            cfg.display_scope = DisplayScope::Selected;
                            cfg.selected_display_ids = next;
                        } else if let Some(pos) =
                            cfg.selected_display_ids.iter().position(|x| x == &disp.id)
                        {
                            if cfg.selected_display_ids.len() > 1 {
                                cfg.selected_display_ids.remove(pos);
                            }
                        } else {
                            cfg.selected_display_ids.push(disp.id);
                        }
                        self.update_config(cfg);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn run() {
        unsafe {
            let _ = SetProcessDPIAware();

            // Prevent duplicate instances
            let mutex_name = wide("Global\\VeilScreenAppMutex");
            let _mutex = CreateMutexW(std::ptr::null_mut(), TRUE, mutex_name.as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                return;
            }

            let hinst = GetModuleHandleW(std::ptr::null());
            let class_w = wide(APP_CLASS);
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as UINT,
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_w.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            RegisterClassExW(&wc);

            let title_w = wide("Veil");
            let hwnd = CreateWindowExW(
                0,
                class_w.as_ptr(),
                title_w.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                return;
            }

            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as DWORD;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_ID;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = LoadIconW(std::ptr::null_mut(), 32512usize as *const u16); // IDI_APPLICATION
            copy_wide_fixed("Veil — 一键息屏与防窥", &mut nid.szTip);
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let displays = enumerate_displays();
            let engine = VeilEngine::new();
            let state = Rc::new(RefCell::new(AppState {
                hwnd,
                settings_hwnd: std::ptr::null_mut(),
                engine,
                overlay: OverlayManager::new(),
                ddc: DdcController::new(),
                displays,
                nid,
            }));

            {
                let mut st = state.borrow_mut();
                if st.engine.has_pending_recovery() {
                    let _ = st.engine.clear_recovery();
                }
                st.apply_hotkeys();
                st.update_tray_tooltip();
            }

            let raw_state = Rc::into_raw(state.clone());
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_state as isize);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            {
                let mut st = state.borrow_mut();
                st.deactivate_veil();
                input_native::unregister_hotkeys(hwnd);
                let _ = Shell_NotifyIconW(NIM_DELETE, &st.nid);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Rc::from_raw(raw_state));
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<AppState>;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state_rc = {
            Rc::increment_strong_count(ptr);
            Rc::from_raw(ptr)
        };

        match msg {
            WM_HOTKEY => {
                let id = wparam as i32;
                let mut st = state_rc.borrow_mut();
                if id == HOTKEY_ID_TOGGLE {
                    st.toggle_veil();
                } else if id == HOTKEY_ID_WAKE {
                    st.deactivate_veil();
                }
                return 0;
            }
            WM_VEIL_WAKE_REQUEST => {
                state_rc.borrow_mut().deactivate_veil();
                return 0;
            }
            WM_VEIL_REFRESH => {
                state_rc.borrow_mut().settings_hwnd = std::ptr::null_mut();
                return 0;
            }
            WM_DISPLAYCHANGE => {
                let mut st = state_rc.borrow_mut();
                st.refresh_displays();
                if st.engine.is_active() {
                    st.activate_veil();
                }
                return 0;
            }
            WM_TRAYICON => {
                let event = (lparam & 0xFFFF) as UINT;
                if event == WM_RBUTTONUP {
                    let open_settings = state_rc.borrow_mut().show_tray_menu();
                    if open_settings {
                        open_settings_for(&state_rc);
                    }
                    return 0;
                } else if event == WM_LBUTTONUP {
                    open_settings_for(&state_rc);
                    return 0;
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }

        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    fn open_settings_for(state_rc: &Rc<RefCell<AppState>>) {
        let (owner, cfg, mut settings_hwnd) = {
            let st = state_rc.borrow();
            (st.hwnd, st.engine.config().clone(), st.settings_hwnd)
        };

        let rc_save = state_rc.clone();
        let rc_toggle = state_rc.clone();

        open_settings_window(
            owner,
            &mut settings_hwnd,
            &cfg,
            Box::new(move |new_cfg| {
                rc_save.borrow_mut().update_config(new_cfg);
            }),
            Box::new(move || {
                rc_toggle.borrow_mut().toggle_veil();
            }),
        );

        state_rc.borrow_mut().settings_hwnd = settings_hwnd;
    }

    unsafe fn append_item(menu: HMENU, id: usize, text: &str, checked: bool) {
        let w = wide(text);
        let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(menu, flags, id, w.as_ptr());
    }

    fn copy_wide_fixed<const N: usize>(s: &str, dst: &mut [u16; N]) {
        dst.fill(0);
        for (slot, ch) in dst.iter_mut().take(N.saturating_sub(1)).zip(s.encode_utf16()) {
            *slot = ch;
        }
    }

    fn mode_label(mode: VeilMode) -> &'static str {
        match mode {
            VeilMode::PureBlack => "全黑息屏",
            VeilMode::Stealth => "伪装屏保",
        }
    }
}
