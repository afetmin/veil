//! Native Windows 10/11 Dark Mode Settings Window for Veil (DPI-scaled & bilingual).
#![cfg(windows)]

use crate::displays::{enumerate_displays, WinDisplay};
use crate::l10n::tr;
use crate::win32::*;
use std::mem::size_of;
use veil_core::{
    AppConfig, DisplayScope, HotkeySpec, StealthStyle, VeilMode, WakeMode, WallpaperFit, MOD_ALT,
    MOD_CTRL, MOD_META, MOD_SHIFT,
};

const SETTINGS_CLASS: &str = "VeilSettingsWindowClass";

const IDC_MODE_PURE: i32 = 1001;
const IDC_MODE_STEALTH: i32 = 1002;
const IDC_DDC_CHECK: i32 = 1003;
const IDC_SCOPE_ALL: i32 = 1010;
const IDC_DISPLAY_BASE: i32 = 1020; // up to 6 monitors
const IDC_STYLE_COMBO: i32 = 1030;
const IDC_FIT_COMBO: i32 = 1031;
const IDC_WALLPAPER_EDIT: i32 = 1032;
const IDC_WALLPAPER_BROWSE: i32 = 1033;
const IDC_COLOR_EDIT: i32 = 1034;
const IDC_CLOCK_CHECK: i32 = 1035;
const IDC_CAPTION_EDIT: i32 = 1036;
const IDC_WAKE_SPECIFIC: i32 = 1040;
const IDC_WAKE_ANY: i32 = 1041;
const IDC_HOTKEY_COMBO: i32 = 1042;
const IDC_AUTOSTART_CHECK: i32 = 1043;
const IDC_BTN_SAVE: i32 = 1050;
const IDC_BTN_TOGGLE: i32 = 1051;

const HOTKEY_PRESETS: &[(&str, u32, u32)] = &[
    ("Ctrl+Alt+Shift+B", 0x42, MOD_CTRL | MOD_ALT | MOD_SHIFT),
    ("Ctrl+Alt+B", 0x42, MOD_CTRL | MOD_ALT),
    ("Ctrl+Alt+H", 0x48, MOD_CTRL | MOD_ALT),
    ("Ctrl+Shift+F12", 0x7B, MOD_CTRL | MOD_SHIFT),
    ("Win+Alt+B", 0x42, MOD_META | MOD_ALT),
];

struct SettingsState {
    owner_hwnd: HWND,
    base_config: AppConfig,
    displays: Vec<WinDisplay>,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    font: HFONT,
    on_save: Box<dyn Fn(AppConfig)>,
    on_toggle: Box<dyn Fn()>,
}

impl Drop for SettingsState {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush as HGDIOBJ);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush as HGDIOBJ);
            }
            if !self.font.is_null() {
                DeleteObject(self.font as HGDIOBJ);
            }
        }
    }
}

#[inline]
fn dpi_scale(val: i32, dpi: i32) -> i32 {
    (val * dpi + 48) / 96
}

pub fn open_settings_window(
    owner_hwnd: HWND,
    current_hwnd: &mut HWND,
    app_icon: HICON,
    config: &AppConfig,
    on_save: Box<dyn Fn(AppConfig)>,
    on_toggle: Box<dyn Fn()>,
) {
    unsafe {
        if !current_hwnd.is_null() {
            ShowWindow(*current_hwnd, SW_RESTORE);
            SetForegroundWindow(*current_hwnd);
            return;
        }

        let dpi = query_system_dpi();
        let sc = |v: i32| dpi_scale(v, dpi);

        let hinst = GetModuleHandleW(std::ptr::null());
        let class_w = wide(SETTINGS_CLASS);
        let bg_brush = CreateSolidBrush(rgb(28, 30, 36));
        let edit_brush = CreateSolidBrush(rgb(40, 44, 54));

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(settings_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: app_icon,
            hCursor: LoadCursorW(std::ptr::null_mut(), 32512usize as *const u16),
            hbrBackground: bg_brush,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_w.as_ptr(),
            hIconSm: app_icon,
        };
        RegisterClassExW(&wc);

        let title_w = wide(tr("Veil 设置", "Veil Settings"));
        let hwnd = CreateWindowExW(
            0,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            sc(180),
            sc(120),
            sc(570),
            sc(625),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            DeleteObject(bg_brush as HGDIOBJ);
            DeleteObject(edit_brush as HGDIOBJ);
            return;
        }

        if !app_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, app_icon as LPARAM);
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, app_icon as LPARAM);
        }

        // Enable native Windows 10/11 dark titlebar
        let dark: BOOL = TRUE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const BOOL) as *const std::ffi::c_void,
            size_of::<BOOL>() as DWORD,
        );

        let font_face = wide("Segoe UI");
        let font = CreateFontW(
            -sc(14),
            0,
            0,
            0,
            FW_NORMAL,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            font_face.as_ptr(),
        );

        let displays = enumerate_displays();
        build_controls(hwnd, hinst, font, dpi, config, &displays);

        let state = Box::new(SettingsState {
            owner_hwnd,
            base_config: config.clone(),
            displays,
            bg_brush,
            edit_brush,
            font,
            on_save,
            on_toggle,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        *current_hwnd = hwnd;
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn add_ctrl(
    parent: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    dpi: i32,
    class: &str,
    text: &str,
    style: DWORD,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
) -> HWND {
    let cls = wide(class);
    let txt = wide(text);
    let ctrl = CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        dpi_scale(x, dpi),
        dpi_scale(y, dpi),
        dpi_scale(w, dpi),
        dpi_scale(h, dpi),
        parent,
        id as isize as HMENU,
        hinst,
        std::ptr::null_mut(),
    );
    SendMessageW(ctrl, WM_SETFONT, font as WPARAM, TRUE as LPARAM);
    if matches!(class, "BUTTON" | "COMBOBOX" | "EDIT") {
        apply_dark_theme(ctrl);
    }
    ctrl
}

unsafe fn sync_display_checkboxes_enabled(hwnd: HWND, count: usize, all_checked: bool) {
    for idx in 0..count.min(6) {
        let ctrl = GetDlgItem(hwnd, IDC_DISPLAY_BASE + idx as i32);
        if !ctrl.is_null() {
            if all_checked {
                SendMessageW(ctrl, BM_SETCHECK, BST_CHECKED, 0);
            }
            EnableWindow(ctrl, if all_checked { FALSE } else { TRUE });
        }
    }
}

unsafe fn build_controls(
    hwnd: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    dpi: i32,
    cfg: &AppConfig,
    displays: &[WinDisplay],
) {
    let mut y = 16;

    // Section 1: Mode
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr(
            "一、遮屏方式（AI 和远程软件始终照常看清并操作）",
            "1. Blackout Mode (invisible to AI Agents & remote tools)",
        ),
        0,
        20,
        y,
        515,
        20,
        0,
    );
    y += 24;
    let r_pure = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("全黑息屏（推荐）", "Pure Black (Recommended)"),
        BS_AUTORADIOBUTTON | WS_GROUP | WS_TABSTOP,
        24,
        y,
        195,
        22,
        IDC_MODE_PURE,
    );
    let r_stealth = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("伪装屏保（壁纸/时钟/纯色）", "Stealth Screensaver (Wallpaper/Clock)"),
        BS_AUTORADIOBUTTON,
        225,
        y,
        305,
        22,
        IDC_MODE_STEALTH,
    );
    SendMessageW(
        if cfg.mode == VeilMode::PureBlack {
            r_pure
        } else {
            r_stealth
        },
        BM_SETCHECK,
        BST_CHECKED,
        0,
    );
    y += 28;
    let ddc = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr(
            "全黑息屏时同步关闭屏幕背光（DDC/CI，亮屏后自动还原亮度）",
            "Dim monitor backlight via DDC/CI in Pure Black (auto-restores on wake)",
        ),
        BS_AUTOCHECKBOX | WS_TABSTOP,
        24,
        y,
        510,
        22,
        IDC_DDC_CHECK,
    );
    SendMessageW(
        ddc,
        BM_SETCHECK,
        if cfg.ddc_dim_backlight {
            BST_CHECKED
        } else {
            BST_UNCHECKED
        },
        0,
    );

    // Section 2: Displays
    y += 34;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("二、选择遮挡屏幕", "2. Target Displays"),
        0,
        20,
        y,
        150,
        20,
        0,
    );
    let all_chk = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("全部屏幕", "All Displays"),
        BS_AUTOCHECKBOX | WS_TABSTOP,
        175,
        y - 1,
        130,
        22,
        IDC_SCOPE_ALL,
    );
    let is_all = cfg.display_scope == DisplayScope::All;
    SendMessageW(
        all_chk,
        BM_SETCHECK,
        if is_all { BST_CHECKED } else { BST_UNCHECKED },
        0,
    );
    y += 26;

    for (idx, disp) in displays.iter().take(6).enumerate() {
        let col = (idx % 2) as i32;
        let row = (idx / 2) as i32;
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
        let chk = add_ctrl(
            hwnd,
            hinst,
            font,
            dpi,
            "BUTTON",
            &label,
            BS_AUTOCHECKBOX | WS_TABSTOP,
            24 + col * 260,
            y + row * 24,
            250,
            22,
            IDC_DISPLAY_BASE + idx as i32,
        );
        let checked = cfg.should_veil_display(&disp.id);
        SendMessageW(
            chk,
            BM_SETCHECK,
            if checked { BST_CHECKED } else { BST_UNCHECKED },
            0,
        );
    }
    sync_display_checkboxes_enabled(hwnd, displays.len(), is_all);
    let rows = displays.len().min(6).div_ceil(2).max(1) as i32;
    y += rows * 24 + 12;

    // Section 3: Stealth Appearance
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr(
            "三、伪装画面（仅在「伪装屏保」下生效）",
            "3. Stealth Appearance (Stealth Mode only)",
        ),
        0,
        20,
        y,
        400,
        20,
        0,
    );
    y += 24;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("风格：", "Style:"),
        0,
        24,
        y + 3,
        52,
        20,
        0,
    );
    let style_cb = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
        82,
        y,
        155,
        120,
        IDC_STYLE_COMBO,
    );
    for item in [
        tr("自定义壁纸", "Wallpaper"),
        tr("极简时钟", "Minimal Clock"),
        tr("纯色背景", "Solid Color"),
    ] {
        let w = wide(item);
        SendMessageW(style_cb, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    let style_idx = match cfg.stealth_style {
        StealthStyle::Wallpaper => 0,
        StealthStyle::Clock => 1,
        StealthStyle::SolidColor => 2,
    };
    SendMessageW(style_cb, CB_SETCURSEL, style_idx, 0);

    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("显示：", "Fit:"),
        0,
        255,
        y + 3,
        52,
        20,
        0,
    );
    let fit_cb = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
        310,
        y,
        155,
        120,
        IDC_FIT_COMBO,
    );
    for item in [
        tr("铺满屏幕", "Fill Screen"),
        tr("完整显示", "Fit"),
        tr("原始大小", "Center"),
    ] {
        let w = wide(item);
        SendMessageW(fit_cb, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    let fit_idx = match cfg.stealth_wallpaper_fit {
        WallpaperFit::Fill => 0,
        WallpaperFit::Fit => 1,
        WallpaperFit::Center => 2,
    };
    SendMessageW(fit_cb, CB_SETCURSEL, fit_idx, 0);

    y += 32;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("壁纸：", "Image:"),
        0,
        24,
        y + 3,
        52,
        20,
        0,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "EDIT",
        &cfg.stealth_wallpaper_path,
        WS_BORDER | ES_AUTOHSCROLL | WS_TABSTOP,
        82,
        y,
        350,
        24,
        IDC_WALLPAPER_EDIT,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("选择…", "Browse…"),
        BS_PUSHBUTTON | WS_TABSTOP,
        442,
        y - 1,
        82,
        26,
        IDC_WALLPAPER_BROWSE,
    );

    y += 32;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("颜色：", "Color:"),
        0,
        24,
        y + 3,
        52,
        20,
        0,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "EDIT",
        &cfg.stealth_solid_color,
        WS_BORDER | ES_AUTOHSCROLL | WS_TABSTOP,
        82,
        y,
        112,
        24,
        IDC_COLOR_EDIT,
    );
    let clk = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("显示时间与日期", "Show Clock & Date"),
        BS_AUTOCHECKBOX | WS_TABSTOP,
        215,
        y + 1,
        180,
        22,
        IDC_CLOCK_CHECK,
    );
    SendMessageW(
        clk,
        BM_SETCHECK,
        if cfg.stealth_show_clock {
            BST_CHECKED
        } else {
            BST_UNCHECKED
        },
        0,
    );

    y += 32;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("提示语：", "Caption:"),
        0,
        24,
        y + 3,
        58,
        20,
        0,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "EDIT",
        &cfg.stealth_caption,
        WS_BORDER | ES_AUTOHSCROLL | WS_TABSTOP,
        82,
        y,
        442,
        24,
        IDC_CAPTION_EDIT,
    );

    // Section 4: Hotkey & Wake
    y += 38;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr(
            "四、快捷键与恢复亮屏（移动鼠标不亮屏，防误触）",
            "4. Hotkey & Wake (mouse never wakes the display)",
        ),
        0,
        20,
        y,
        500,
        20,
        0,
    );
    y += 24;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "STATIC",
        tr("开启 / 恢复快捷键：", "Toggle Shortcut:"),
        0,
        24,
        y + 3,
        135,
        20,
        0,
    );
    let hk_cb = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
        165,
        y,
        210,
        140,
        IDC_HOTKEY_COMBO,
    );
    let mut selected_hk = 0usize;
    for (idx, (label, vk, mods)) in HOTKEY_PRESETS.iter().enumerate() {
        let w = wide(label);
        SendMessageW(hk_cb, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        if cfg.toggle_hotkey.key_code == *vk && cfg.toggle_hotkey.modifiers == *mods {
            selected_hk = idx;
        }
    }
    SendMessageW(hk_cb, CB_SETCURSEL, selected_hk, 0);

    y += 32;
    let w_spec = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("仅按快捷键亮屏（推荐）", "Hotkey Only (Recommended)"),
        BS_AUTORADIOBUTTON | WS_GROUP | WS_TABSTOP,
        24,
        y,
        215,
        22,
        IDC_WAKE_SPECIFIC,
    );
    let w_any = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr(
            "敲任意键亮屏（自动忽略 AI 输入）",
            "Any Physical Key (ignores AI input)",
        ),
        BS_AUTORADIOBUTTON,
        245,
        y,
        285,
        22,
        IDC_WAKE_ANY,
    );
    SendMessageW(
        if cfg.wake_mode == WakeMode::AnyPhysicalKey {
            w_any
        } else {
            w_spec
        },
        BM_SETCHECK,
        BST_CHECKED,
        0,
    );

    y += 28;
    let auto_chk = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr(
            "开机自动启动 Veil（随时连按 3 次 Esc 可强制亮屏）",
            "Launch at startup (triple-Esc always force-restores)",
        ),
        BS_AUTOCHECKBOX | WS_TABSTOP,
        24,
        y,
        490,
        22,
        IDC_AUTOSTART_CHECK,
    );
    SendMessageW(
        auto_chk,
        BM_SETCHECK,
        if is_autostart_enabled() {
            BST_CHECKED
        } else {
            BST_UNCHECKED
        },
        0,
    );

    // Bottom buttons
    y += 42;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("保存并应用", "Save & Apply"),
        BS_PUSHBUTTON | WS_TABSTOP,
        295,
        y,
        110,
        32,
        IDC_BTN_SAVE,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("一键开启 / 恢复", "Toggle Veil"),
        BS_PUSHBUTTON | WS_TABSTOP,
        415,
        y,
        115,
        32,
        IDC_BTN_TOGGLE,
    );
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;

    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLORDLG => {
            if let Some(st) = state_ptr.as_ref() {
                let hdc = wparam as HDC;
                SetTextColor(hdc, rgb(232, 236, 244));
                SetBkMode(hdc, TRANSPARENT);
                return st.bg_brush as LRESULT;
            }
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            if let Some(st) = state_ptr.as_ref() {
                let hdc = wparam as HDC;
                SetTextColor(hdc, rgb(240, 242, 248));
                SetBkMode(hdc, TRANSPARENT);
                return st.edit_brush as LRESULT;
            }
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            if let Some(st) = state_ptr.as_mut() {
                match id {
                    IDC_SCOPE_ALL => {
                        let all_checked = is_checked(hwnd, IDC_SCOPE_ALL);
                        sync_display_checkboxes_enabled(hwnd, st.displays.len(), all_checked);
                        return 0;
                    }
                    IDC_WALLPAPER_BROWSE => {
                        if let Some(path) = browse_wallpaper_file(hwnd) {
                            let w = wide(&path);
                            SetWindowTextW(GetDlgItem(hwnd, IDC_WALLPAPER_EDIT), w.as_ptr());
                        }
                        return 0;
                    }
                    IDC_BTN_SAVE => {
                        let cfg = read_config_from_controls(hwnd, &st.base_config, &st.displays);
                        st.base_config = cfg.clone();
                        let autostart = is_checked(hwnd, IDC_AUTOSTART_CHECK);
                        set_autostart(autostart);
                        (st.on_save)(cfg);
                        return 0;
                    }
                    IDC_BTN_TOGGLE => {
                        let cfg = read_config_from_controls(hwnd, &st.base_config, &st.displays);
                        st.base_config = cfg.clone();
                        (st.on_save)(cfg);
                        (st.on_toggle)();
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_CLOSE => {
            if let Some(st) = state_ptr.as_ref() {
                let _ = PostMessageW(st.owner_hwnd, WM_VEIL_REFRESH, 0, 0);
            }
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            if !state_ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(state_ptr));
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn is_checked(hwnd: HWND, id: i32) -> bool {
    SendMessageW(GetDlgItem(hwnd, id), BM_GETCHECK, 0, 0) as WPARAM == BST_CHECKED
}

unsafe fn read_edit_text(hwnd: HWND, id: i32) -> String {
    let mut buf = [0u16; 1024];
    let len = GetWindowTextW(GetDlgItem(hwnd, id), buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

unsafe fn read_config_from_controls(
    hwnd: HWND,
    base: &AppConfig,
    displays: &[WinDisplay],
) -> AppConfig {
    let mut cfg = base.clone();
    cfg.mode = if is_checked(hwnd, IDC_MODE_STEALTH) {
        VeilMode::Stealth
    } else {
        VeilMode::PureBlack
    };
    cfg.ddc_dim_backlight = is_checked(hwnd, IDC_DDC_CHECK);

    if is_checked(hwnd, IDC_SCOPE_ALL) {
        cfg.display_scope = DisplayScope::All;
        cfg.selected_display_ids = displays.iter().map(|d| d.id.clone()).collect();
    } else {
        cfg.display_scope = DisplayScope::Selected;
        let mut selected = Vec::new();
        for (idx, disp) in displays.iter().take(6).enumerate() {
            if is_checked(hwnd, IDC_DISPLAY_BASE + idx as i32) {
                selected.push(disp.id.clone());
            }
        }
        if selected.is_empty() {
            if let Some(first) = displays.first() {
                selected.push(first.id.clone());
            }
        }
        cfg.selected_display_ids = selected;
    }

    let style_sel = SendMessageW(GetDlgItem(hwnd, IDC_STYLE_COMBO), CB_GETCURSEL, 0, 0);
    cfg.stealth_style = match style_sel {
        1 => StealthStyle::Clock,
        2 => StealthStyle::SolidColor,
        _ => StealthStyle::Wallpaper,
    };

    let fit_sel = SendMessageW(GetDlgItem(hwnd, IDC_FIT_COMBO), CB_GETCURSEL, 0, 0);
    cfg.stealth_wallpaper_fit = match fit_sel {
        1 => WallpaperFit::Fit,
        2 => WallpaperFit::Center,
        _ => WallpaperFit::Fill,
    };

    cfg.stealth_wallpaper_path = read_edit_text(hwnd, IDC_WALLPAPER_EDIT);
    let color = read_edit_text(hwnd, IDC_COLOR_EDIT);
    if !color.trim().is_empty() {
        cfg.stealth_solid_color = color.trim().to_string();
    }
    cfg.stealth_show_clock = is_checked(hwnd, IDC_CLOCK_CHECK);
    cfg.stealth_caption = read_edit_text(hwnd, IDC_CAPTION_EDIT);

    let hk_sel = SendMessageW(GetDlgItem(hwnd, IDC_HOTKEY_COMBO), CB_GETCURSEL, 0, 0) as usize;
    if let Some(&(label, vk, mods)) = HOTKEY_PRESETS.get(hk_sel) {
        cfg.toggle_hotkey = HotkeySpec {
            key_code: vk,
            modifiers: mods,
            label: label.to_string(),
        };
    }

    cfg.wake_mode = if is_checked(hwnd, IDC_WAKE_ANY) {
        WakeMode::AnyPhysicalKey
    } else {
        WakeMode::SpecificKey
    };
    cfg.ignore_injected_input = true;
    cfg
}

unsafe fn browse_wallpaper_file(owner: HWND) -> Option<String> {
    let mut file_buf = [0u16; 1024];
    let filter_str = tr(
        "图片文件 (*.png;*.jpg;*.jpeg;*.bmp)\0*.png;*.jpg;*.jpeg;*.bmp\0所有文件 (*.*)\0*.*\0\0",
        "Image Files (*.png;*.jpg;*.jpeg;*.bmp)\0*.png;*.jpg;*.jpeg;*.bmp\0All Files (*.*)\0*.*\0\0",
    );
    let filter: Vec<u16> = filter_str.encode_utf16().collect();
    let title = wide(tr("选择伪装壁纸图片", "Choose Stealth Wallpaper"));

    let mut ofn: OPENFILENAMEW = std::mem::zeroed();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as DWORD;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as DWORD;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    if GetOpenFileNameW(&mut ofn) != 0 {
        let path = from_wide(&file_buf);
        if !path.is_empty() {
            return Some(path);
        }
    }
    None
}

unsafe fn is_autostart_enabled() -> bool {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let val_name = wide("Veil");
    let mut hkey: HKEY = std::ptr::null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
        return false;
    }
    let mut cb: DWORD = 0;
    let ok = RegQueryValueExW(
        hkey,
        val_name.as_ptr(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        &mut cb,
    ) == 0;
    RegCloseKey(hkey);
    ok
}

unsafe fn set_autostart(enabled: bool) {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let val_name = wide("Veil");
    let mut hkey: HKEY = std::ptr::null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey) != 0 {
        return;
    }
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let quoted = format!("\"{}\"", exe.to_string_lossy());
            let data = wide(&quoted);
            let bytes = (data.len() * 2) as DWORD;
            let _ = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                bytes,
            );
        }
    } else {
        let _ = RegDeleteValueW(hkey, val_name.as_ptr());
    }
    RegCloseKey(hkey);
}
