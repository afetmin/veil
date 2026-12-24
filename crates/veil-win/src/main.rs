#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod ddc;
mod displays;
mod input;
mod l10n;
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
    use crate::l10n::tr;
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
        icon_app: HICON,
        icon_idle: HICON,
        icon_active: HICON,
        engine: VeilEngine,
        overlay: OverlayManager,
        ddc: DdcController,
        displays: Vec<WinDisplay>,
        nid: NOTIFYICONDATAW,
        warned_capture_affinity: bool,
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

        fn show_balloon(&mut self, title: &str, body: &str) {
            let prev_flags = self.nid.uFlags;
            self.nid.uFlags = NIF_INFO;
            self.nid.dwInfoFlags = NIIF_WARNING;
            copy_wide_fixed(title, &mut self.nid.szInfoTitle);
            copy_wide_fixed(body, &mut self.nid.szInfo);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &self.nid);
            }
            self.nid.uFlags = prev_flags;
            self.nid.szInfoTitle.fill(0);
            self.nid.szInfo.fill(0);
        }

        fn apply_hotkeys(&mut self) {
            let cfg = self.engine.config().clone();
            let separate = cfg.wake_mode == WakeMode::SpecificKey && cfg.use_separate_wake_hotkey;
            let (toggle_ok, wake_ok) = input_native::register_hotkeys(
                self.hwnd,
                &cfg.toggle_hotkey,
                Some(&cfg.wake_hotkey),
                separate,
            );
            if !toggle_ok {
                let msg = format!(
                    "{} ({})",
                    tr(
                        "全局快捷键已被其他应用占用，请在设置中更换快捷键",
                        "Global shortcut is in use by another app. Change it in Settings"
                    ),
                    cfg.toggle_hotkey.label
                );
                self.show_balloon("Veil", &msg);
            } else if separate && !wake_ok {
                let msg = format!(
                    "{} ({})",
                    tr(
                        "恢复快捷键已被占用，请更换快捷键",
                        "Wake shortcut is already in use. Please choose another"
                    ),
                    cfg.wake_hotkey.label
                );
                self.show_balloon("Veil", &msg);
            }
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
            let (window_ids, all_capture_excluded) = self.overlay.show(&targets, &cfg);

            if !all_capture_excluded && !self.warned_capture_affinity {
                self.warned_capture_affinity = true;
                self.show_balloon(
                    "Veil",
                    tr(
                        "当前 Windows 版本不支持对截屏隐藏遮罩（需要 Windows 10 2004 或 Windows 11）。",
                        "Your Windows version does not support WDA_EXCLUDEFROMCAPTURE (requires Windows 10 2004+ / Windows 11).",
                    ),
                );
            }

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
            self.update_tray_appearance();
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
            self.update_tray_appearance();
        }

        fn update_config(&mut self, cfg: AppConfig) {
            let _ = self.engine.set_config(cfg);
            self.apply_hotkeys();
            if self.engine.is_active() {
                self.activate_veil();
            } else {
                self.update_tray_appearance();
            }
        }

        fn update_tray_appearance(&mut self) {
            let active = self.engine.is_active();
            let tip = if active {
                format!(
                    "{} ({})",
                    tr("Veil（遮屏中）", "Veil (Active)"),
                    mode_label(self.engine.config().mode)
                )
            } else {
                format!(
                    "{} ({})",
                    tr("Veil — 一键息屏与防窥", "Veil — Instant Screen Blackout"),
                    self.engine.config().toggle_hotkey.label
                )
            };
            self.nid.hIcon = if active {
                self.icon_active
            } else {
                self.icon_idle
            };
            self.nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            copy_wide_fixed(&tip, &mut self.nid.szTip);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &self.nid);
                if !self.settings_hwnd.is_null() {
                    let _ = PostMessageW(
                        self.settings_hwnd,
                        WM_VEIL_STATE_SYNC,
                        usize::from(active),
                        0,
                    );
                }
            }
        }

        /// Builds the popup menu and returns `(owner_hwnd, hmenu)` so `TrackPopupMenu`
        /// runs WITHOUT holding a `RefCell` borrow (preventing re-entrant BorrowMutError).
        fn build_tray_menu(&mut self) -> (HWND, HMENU) {
            self.refresh_displays();
            let cfg = self.engine.config().clone();
            let active = self.engine.is_active();

            unsafe {
                let menu = CreatePopupMenu();
                let toggle_label = if active {
                    format!(
                        "{} ({})",
                        tr("立即恢复亮屏", "Restore Displays"),
                        cfg.toggle_hotkey.label
                    )
                } else {
                    format!(
                        "{} {} ({})",
                        tr("一键开启", "Activate"),
                        mode_label(cfg.mode),
                        cfg.toggle_hotkey.label
                    )
                };
                append_item(menu, MENU_TOGGLE, &toggle_label, false);
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(
                    menu,
                    MENU_MODE_PURE,
                    tr("全黑息屏", "Pure Black"),
                    cfg.mode == VeilMode::PureBlack,
                );
                append_item(
                    menu,
                    MENU_MODE_STEALTH,
                    tr("伪装屏保（壁纸/时钟）", "Stealth Screensaver"),
                    cfg.mode == VeilMode::Stealth,
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(
                    menu,
                    MENU_DISPLAY_ALL,
                    tr("全部屏幕", "All Displays"),
                    cfg.display_scope == DisplayScope::All,
                );
                for (idx, disp) in self.displays.iter().take(8).enumerate() {
                    let label = format!(
                        "{}{} ({})",
                        disp.name,
                        if disp.is_primary {
                            tr(" [主屏]", " [Main]")
                        } else {
                            ""
                        },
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
                    tr("亮屏方式：仅按快捷键", "Wake: Hotkey Only"),
                    cfg.wake_mode == WakeMode::SpecificKey,
                );
                append_item(
                    menu,
                    MENU_WAKE_ANY,
                    tr("亮屏方式：敲任意键（忽略 AI）", "Wake: Any Physical Key"),
                    cfg.wake_mode == WakeMode::AnyPhysicalKey,
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

                append_item(menu, MENU_SETTINGS, tr("设置…", "Settings…"), false);
                append_item(menu, MENU_EXIT, tr("退出 Veil", "Quit Veil"), false);

                (self.hwnd, menu)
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
                id if (MENU_DISPLAY_BASE..MENU_DISPLAY_BASE + 8).contains(&id) => {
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
            enable_app_dark_mode();

            // Prevent duplicate instances
            let mutex_name = wide("Global\\VeilScreenAppMutex");
            let _mutex = CreateMutexW(std::ptr::null_mut(), TRUE, mutex_name.as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                return;
            }

            let tray_sz = GetSystemMetrics(SM_CXSMICON).max(16);
            let icon_idle = create_veil_icon_sized(tray_sz, false);
            let icon_active = create_veil_icon_sized(tray_sz, true);
            let app_icon = create_veil_icon(false);

            let hinst = GetModuleHandleW(std::ptr::null());
            let class_w = wide(APP_CLASS);
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as UINT,
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: app_icon,
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_w.as_ptr(),
                hIconSm: icon_idle,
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
                let _ = DestroyIcon(icon_idle);
                let _ = DestroyIcon(icon_active);
                let _ = DestroyIcon(app_icon);
                return;
            }

            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as DWORD;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_ID;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = icon_idle;
            copy_wide_fixed(
                tr("Veil — 一键息屏与防窥", "Veil — Instant Screen Blackout"),
                &mut nid.szTip,
            );
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let displays = enumerate_displays();
            let engine = VeilEngine::new();
            let state = Rc::new(RefCell::new(AppState {
                hwnd,
                settings_hwnd: std::ptr::null_mut(),
                icon_app: app_icon,
                icon_idle,
                icon_active,
                engine,
                overlay: OverlayManager::new(),
                ddc: DdcController::new(),
                displays,
                nid,
                warned_capture_affinity: false,
            }));

            {
                let mut st = state.borrow_mut();
                if st.engine.has_pending_recovery() {
                    let hmons: Vec<isize> = st.displays.iter().map(|d| d.hmonitor).collect();
                    st.ddc.recover_monitors(&hmons);
                    let _ = st.engine.clear_recovery();
                }
                st.apply_hotkeys();
                st.update_tray_appearance();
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
                let _ = DestroyIcon(st.icon_app);
                let _ = DestroyIcon(st.icon_idle);
                let _ = DestroyIcon(st.icon_active);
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
                if let Ok(mut st) = state_rc.try_borrow_mut() {
                    if id == HOTKEY_ID_TOGGLE {
                        st.toggle_veil();
                    } else if id == HOTKEY_ID_WAKE {
                        st.deactivate_veil();
                    }
                }
                return 0;
            }
            WM_VEIL_WAKE_REQUEST => {
                if let Ok(mut st) = state_rc.try_borrow_mut() {
                    st.deactivate_veil();
                }
                return 0;
            }
            WM_POWERBROADCAST if wparam == PBT_APMSUSPEND => {
                if let Ok(mut st) = state_rc.try_borrow_mut() {
                    st.deactivate_veil();
                }
                return TRUE as LRESULT;
            }
            WM_VEIL_REFRESH => {
                if let Ok(mut st) = state_rc.try_borrow_mut() {
                    st.settings_hwnd = std::ptr::null_mut();
                }
                return 0;
            }
            WM_DISPLAYCHANGE => {
                if let Ok(mut st) = state_rc.try_borrow_mut() {
                    st.refresh_displays();
                    if st.engine.is_active() {
                        st.activate_veil();
                    }
                }
                return 0;
            }
            WM_TRAYICON => {
                let event = (lparam & 0xFFFF) as UINT;
                if event == WM_RBUTTONUP {
                    // Build menu under a short borrow, then drop borrow BEFORE modal TrackPopupMenu
                    let menu_pair = state_rc.try_borrow_mut().ok().map(|mut st| st.build_tray_menu());
                    if let Some((owner_hwnd, menu)) = menu_pair {
                        let mut pt = POINT::default();
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(owner_hwnd);
                        let cmd = TrackPopupMenu(
                            menu,
                            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
                            pt.x,
                            pt.y,
                            0,
                            owner_hwnd,
                            std::ptr::null(),
                        ) as usize;
                        DestroyMenu(menu);

                        if cmd == MENU_SETTINGS {
                            open_settings_for(&state_rc);
                        } else if cmd != 0 {
                            if let Ok(mut st) = state_rc.try_borrow_mut() {
                                st.handle_menu_command(cmd);
                            }
                        }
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
        let Ok((owner, cfg, mut settings_hwnd, app_icon, is_active)) = state_rc
            .try_borrow()
            .map(|st| {
                (
                    st.hwnd,
                    st.engine.config().clone(),
                    st.settings_hwnd,
                    st.icon_app,
                    st.engine.is_active(),
                )
            })
        else {
            return;
        };

        let rc_save = state_rc.clone();
        let rc_toggle = state_rc.clone();

        open_settings_window(
            owner,
            &mut settings_hwnd,
            app_icon,
            &cfg,
            is_active,
            Box::new(move |new_cfg| {
                if let Ok(mut st) = rc_save.try_borrow_mut() {
                    st.update_config(new_cfg);
                }
            }),
            Box::new(move || {
                if let Ok(mut st) = rc_toggle.try_borrow_mut() {
                    st.toggle_veil();
                }
            }),
        );

        if let Ok(mut st) = state_rc.try_borrow_mut() {
            st.settings_hwnd = settings_hwnd;
        }
    }

    unsafe fn append_item(menu: HMENU, id: usize, text: &str, checked: bool) {
        let w = wide(text);
        let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(menu, flags, id, w.as_ptr());
    }

    fn copy_wide_fixed<const N: usize>(s: &str, dst: &mut [u16; N]) {
        dst.fill(0);
        for (slot, ch) in dst
            .iter_mut()
            .take(N.saturating_sub(1))
            .zip(s.encode_utf16())
        {
            *slot = ch;
        }
    }

    fn mode_label(mode: VeilMode) -> &'static str {
        match mode {
            VeilMode::PureBlack => tr("全黑息屏", "Pure Black"),
            VeilMode::Stealth => tr("伪装屏保", "Stealth"),
        }
    }
}
