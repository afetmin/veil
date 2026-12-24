//! Native Windows 10/11 Dark Mode Settings Window for Veil.
//! Uses GDI+ anti-aliased elevated cards, owner-drawn option cards / checkboxes / buttons,
//! dark-themed comboboxes, rounded input shells, and Per-Monitor DPI scaling.

use crate::displays::{enumerate_displays, WinDisplay};
use crate::l10n::tr;
use crate::win32::*;
use std::mem::size_of;
use veil_core::{
    parse_hex_rgb, AppConfig, DisplayScope, HotkeySpec, StealthStyle, VeilMode, WakeMode,
    WallpaperFit, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT,
};

const SETTINGS_CLASS: &str = "VeilSettingsWindowClass";
const SAVE_TOAST_TIMER_ID: usize = 301;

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

// Palette constants (3-tier dark elevation hierarchy)
const COL_GROUND: (u8, u8, u8) = (15, 17, 23); // #0F1117
const COL_HEADER: (u8, u8, u8) = (19, 22, 31); // #13161F
const COL_CARD: (u8, u8, u8) = (22, 26, 36); // #161A24
const COL_CARD_BORDER: (u8, u8, u8) = (37, 44, 61); // #252C3D
const COL_INPUT_BG: (u8, u8, u8) = (16, 20, 29); // #10141D
const COL_INPUT_BORDER: (u8, u8, u8) = (44, 52, 72); // #2C3448
const COL_COMBO_BG: (u8, u8, u8) = (26, 32, 45); // #1A202D
const COL_DIVIDER: (u8, u8, u8) = (34, 40, 56); // #222838

const COL_TEXT_PRIMARY: (u8, u8, u8) = (242, 244, 248); // #F2F4F8
const COL_TEXT_BODY: (u8, u8, u8) = (214, 220, 232); // #D6DCE8
const COL_TEXT_SECONDARY: (u8, u8, u8) = (138, 149, 171); // #8A95AB
const COL_TEXT_MUTED: (u8, u8, u8) = (96, 108, 132); // #606C84
const COL_TEXT_DISABLED: (u8, u8, u8) = (78, 88, 108); // #4E586C

const COL_ACCENT: (u8, u8, u8) = (59, 130, 246); // #3B82F6
const COL_ACCENT_HOVER: (u8, u8, u8) = (79, 145, 255); // #4F91FF
const COL_ACCENT_PRESS: (u8, u8, u8) = (37, 99, 235); // #2563EB
const COL_AMBER: (u8, u8, u8) = (245, 158, 11); // #F59E0B
const COL_AMBER_BTN: (u8, u8, u8) = (217, 119, 6); // #D97706
const COL_AMBER_HOVER: (u8, u8, u8) = (235, 138, 22);
const COL_AMBER_PRESS: (u8, u8, u8) = (180, 83, 9);
const COL_SUCCESS: (u8, u8, u8) = (52, 211, 153); // #34D399

#[derive(Clone, Copy)]
struct LayoutMetrics {
    client_w: i32,
    client_h: i32,
    header_h: i32,
    card1_y: i32,
    card1_h: i32,
    card2_y: i32,
    card2_h: i32,
    card3_y: i32,
    card3_h: i32,
    card4_y: i32,
    card4_h: i32,
    footer_y: i32,
    wp_input_rc: (i32, i32, i32, i32),
    color_input_rc: (i32, i32, i32, i32),
    color_swatch_rc: (i32, i32, i32, i32),
    caption_input_rc: (i32, i32, i32, i32),
}

impl LayoutMetrics {
    fn compute(display_count: usize) -> Self {
        let client_w = 600;
        let header_h = 52;

        let card1_y = header_h + 10;
        let card1_h = 108;

        let display_rows = display_count.min(6).div_ceil(2).max(1) as i32;
        let card2_y = card1_y + card1_h + 8;
        let card2_h = 40 + display_rows * 24;

        let card3_y = card2_y + card2_h + 8;
        let card3_h = 158;

        let card4_y = card3_y + card3_h + 8;
        let card4_h = 134;

        let footer_y = card4_y + card4_h + 10;
        let footer_h = 52;
        let client_h = footer_y + footer_h;

        let r2 = card3_y + 64;
        let r3 = card3_y + 95;
        let r4 = card3_y + 126;

        Self {
            client_w,
            client_h,
            header_h,
            card1_y,
            card1_h,
            card2_y,
            card2_h,
            card3_y,
            card3_h,
            card4_y,
            card4_h,
            footer_y,
            wp_input_rc: (82, r2, 398, 25),
            color_input_rc: (82, r3, 108, 25),
            color_swatch_rc: (198, r3 + 2, 24, 21),
            caption_input_rc: (82, r4, 486, 25),
        }
    }
}

struct SettingsState {
    owner_hwnd: HWND,
    dpi: i32,
    layout: LayoutMetrics,
    base_config: AppConfig,
    displays: Vec<WinDisplay>,
    // Live UI form states for owner-drawn controls
    mode: VeilMode,
    ddc_dim: bool,
    scope_all: bool,
    display_checked: Vec<bool>,
    stealth_style: StealthStyle,
    show_clock: bool,
    wake_mode: WakeMode,
    autostart: bool,
    is_active: bool,
    saved_toast: bool,
    hovered_id: i32,
    focused_edit_id: i32,
    // GDI resources
    ground_brush: HBRUSH,
    input_brush: HBRUSH,
    combo_brush: HBRUSH,
    font_title: HFONT,
    font_section: HFONT,
    font_body: HFONT,
    font_bold: HFONT,
    font_small: HFONT,
    font_badge: HFONT,
    brand_icon_idle: HICON,
    brand_icon_active: HICON,
    on_save: Box<dyn Fn(AppConfig)>,
    on_toggle: Box<dyn Fn()>,
}

impl Drop for SettingsState {
    fn drop(&mut self) {
        unsafe {
            for brush in [self.ground_brush, self.input_brush, self.combo_brush] {
                if !brush.is_null() {
                    DeleteObject(brush as HGDIOBJ);
                }
            }
            for font in [
                self.font_title,
                self.font_section,
                self.font_body,
                self.font_bold,
                self.font_small,
                self.font_badge,
            ] {
                if !font.is_null() {
                    DeleteObject(font as HGDIOBJ);
                }
            }
            if !self.brand_icon_idle.is_null() {
                let _ = DestroyIcon(self.brand_icon_idle);
            }
            if !self.brand_icon_active.is_null() {
                let _ = DestroyIcon(self.brand_icon_active);
            }
        }
    }
}

#[inline]
fn dpi_scale(val: i32, dpi: i32) -> i32 {
    (val * dpi + 48) / 96
}

#[inline]
fn rgb_t(c: (u8, u8, u8)) -> COLORREF {
    rgb(c.0, c.1, c.2)
}

#[inline]
fn argb_t(a: u8, c: (u8, u8, u8)) -> u32 {
    argb(a, c.0, c.1, c.2)
}

unsafe fn make_font(dpi: i32, px: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    CreateFontW(
        -dpi_scale(px, dpi),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        0,
        0,
        CLEARTYPE_QUALITY,
        0,
        face.as_ptr(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn open_settings_window(
    owner_hwnd: HWND,
    current_hwnd: &mut HWND,
    app_icon: HICON,
    config: &AppConfig,
    is_active: bool,
    on_save: Box<dyn Fn(AppConfig)>,
    on_toggle: Box<dyn Fn()>,
) {
    unsafe {
        if !current_hwnd.is_null() {
            ShowWindow(*current_hwnd, SW_RESTORE);
            SetForegroundWindow(*current_hwnd);
            PostMessageW(
                *current_hwnd,
                WM_VEIL_STATE_SYNC,
                usize::from(is_active),
                0,
            );
            return;
        }

        let dpi = query_system_dpi();
        let sc = |v: i32| dpi_scale(v, dpi);
        let displays = enumerate_displays();
        let layout = LayoutMetrics::compute(displays.len());

        let hinst = GetModuleHandleW(std::ptr::null());
        let class_w = wide(SETTINGS_CLASS);
        let ground_brush = CreateSolidBrush(rgb_t(COL_GROUND));
        let input_brush = CreateSolidBrush(rgb_t(COL_INPUT_BG));
        let combo_brush = CreateSolidBrush(rgb_t(COL_COMBO_BG));

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(settings_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: app_icon,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW_ID as *const u16),
            hbrBackground: ground_brush,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_w.as_ptr(),
            hIconSm: app_icon,
        };
        RegisterClassExW(&wc);

        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut win_rc = RECT {
            left: 0,
            top: 0,
            right: sc(layout.client_w),
            bottom: sc(layout.client_h),
        };
        let _ = AdjustWindowRectEx(&mut win_rc, style, FALSE, 0);
        let win_w = win_rc.right - win_rc.left;
        let win_h = win_rc.bottom - win_rc.top;

        // Center cleanly in primary monitor work area
        let mut work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 800,
        };
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            (&mut work as *mut RECT) as *mut std::ffi::c_void,
            0,
        );
        let pos_x = (work.left + ((work.right - work.left) - win_w) / 2).max(work.left + 8);
        let pos_y = (work.top + ((work.bottom - work.top) - win_h) / 2).max(work.top + 8);

        let title_w = wide(tr("Veil 设置", "Veil Settings"));
        let hwnd = CreateWindowExW(
            0,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            pos_x,
            pos_y,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            DeleteObject(ground_brush as HGDIOBJ);
            DeleteObject(input_brush as HGDIOBJ);
            DeleteObject(combo_brush as HGDIOBJ);
            return;
        }

        if !app_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, app_icon as LPARAM);
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, app_icon as LPARAM);
        }

        apply_dark_window_chrome(
            hwnd,
            rgb_t(COL_HEADER),
            rgb_t(COL_CARD_BORDER),
            rgb_t(COL_TEXT_PRIMARY),
        );

        let font_title = make_font(dpi, 16, FW_BOLD);
        let font_section = make_font(dpi, 13, FW_SEMIBOLD);
        let font_body = make_font(dpi, 13, FW_NORMAL);
        let font_bold = make_font(dpi, 13, FW_SEMIBOLD);
        let font_small = make_font(dpi, 11, FW_NORMAL);
        let font_badge = make_font(dpi, 10, FW_SEMIBOLD);

        let icon_px = sc(30).clamp(24, 64);
        let brand_icon_idle = create_veil_icon_sized(icon_px, false);
        let brand_icon_active = create_veil_icon_sized(icon_px, true);

        let display_checked: Vec<bool> = displays
            .iter()
            .take(6)
            .map(|d| config.should_veil_display(&d.id))
            .collect();

        let state = Box::new(SettingsState {
            owner_hwnd,
            dpi,
            layout,
            base_config: config.clone(),
            displays: displays.clone(),
            mode: config.mode,
            ddc_dim: config.ddc_dim_backlight,
            scope_all: config.display_scope == DisplayScope::All,
            display_checked,
            stealth_style: config.stealth_style,
            show_clock: config.stealth_show_clock,
            wake_mode: config.wake_mode,
            autostart: is_autostart_enabled(),
            is_active,
            saved_toast: false,
            hovered_id: 0,
            focused_edit_id: 0,
            ground_brush,
            input_brush,
            combo_brush,
            font_title,
            font_section,
            font_body,
            font_bold,
            font_small,
            font_badge,
            brand_icon_idle,
            brand_icon_active,
            on_save,
            on_toggle,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        build_controls(hwnd, hinst, font_body, dpi, &layout, config, &displays);
        sync_control_enabled_states(hwnd);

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
        WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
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
    match class {
        "COMBOBOX" => {
            apply_dark_combobox_theme(ctrl);
            SendMessageW(ctrl, CB_SETITEMHEIGHT, usize::MAX, dpi_scale(20, dpi) as LPARAM);
            SendMessageW(ctrl, CB_SETITEMHEIGHT, 0, dpi_scale(24, dpi) as LPARAM);
        }
        "EDIT" => {
            apply_dark_theme(ctrl);
        }
        "BUTTON" if (style & BS_OWNERDRAW) == BS_OWNERDRAW => {
            let prev = SetWindowLongPtrW(
                ctrl,
                GWLP_WNDPROC,
                hover_button_proc as *const () as isize,
            );
            SetWindowLongPtrW(ctrl, GWLP_USERDATA, prev);
        }
        _ => {}
    }
    ctrl
}

unsafe fn build_controls(
    hwnd: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    dpi: i32,
    layout: &LayoutMetrics,
    cfg: &AppConfig,
    displays: &[WinDisplay],
) {
    // Card 1: Blackout Mode
    let mode_y = layout.card1_y + 32;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("全黑息屏", "Pure Black"),
        BS_OWNERDRAW | WS_TABSTOP,
        32,
        mode_y,
        263,
        44,
        IDC_MODE_PURE,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("伪装屏保", "Stealth Screensaver"),
        BS_OWNERDRAW | WS_TABSTOP,
        305,
        mode_y,
        263,
        44,
        IDC_MODE_STEALTH,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr(
            "全黑息屏时同步关闭屏幕背光（DDC/CI，亮屏自动还原）",
            "Dim backlight via DDC/CI in Pure Black (auto-restores)",
        ),
        BS_OWNERDRAW | WS_TABSTOP,
        32,
        mode_y + 50,
        536,
        22,
        IDC_DDC_CHECK,
    );

    // Card 2: Target Displays
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("全部屏幕", "All Displays"),
        BS_OWNERDRAW | WS_TABSTOP,
        462,
        layout.card2_y + 8,
        106,
        22,
        IDC_SCOPE_ALL,
    );

    let disp_y = layout.card2_y + 34;
    for (idx, disp) in displays.iter().take(6).enumerate() {
        let col = (idx % 2) as i32;
        let row = (idx / 2) as i32;
        let label = format!(
            "{}{}  {}",
            disp.name,
            if disp.is_primary {
                tr(" [主屏]", " [Main]")
            } else {
                ""
            },
            disp.resolution_label()
        );
        add_ctrl(
            hwnd,
            hinst,
            font,
            dpi,
            "BUTTON",
            &label,
            BS_OWNERDRAW | WS_TABSTOP,
            32 + col * 272,
            disp_y + row * 24,
            264,
            22,
            IDC_DISPLAY_BASE + idx as i32,
        );
    }

    // Card 3: Stealth Appearance
    let r1 = layout.card3_y + 33;
    let style_cb = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP,
        82,
        r1,
        174,
        130,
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

    let fit_cb = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP,
        320,
        r1,
        248,
        130,
        IDC_FIT_COMBO,
    );
    for item in [
        tr("铺满屏幕", "Fill Screen"),
        tr("完整显示", "Fit Inside"),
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

    let (wx, wy, ww, wh) = layout.wp_input_rc;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "EDIT",
        &cfg.stealth_wallpaper_path,
        ES_AUTOHSCROLL | WS_TABSTOP,
        wx + 8,
        wy + 4,
        ww - 16,
        wh - 8,
        IDC_WALLPAPER_EDIT,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("选择…", "Browse…"),
        BS_OWNERDRAW | WS_TABSTOP,
        488,
        wy,
        80,
        wh,
        IDC_WALLPAPER_BROWSE,
    );

    let (cx, cy, cw, ch) = layout.color_input_rc;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "EDIT",
        &cfg.stealth_solid_color,
        ES_AUTOHSCROLL | WS_TABSTOP,
        cx + 8,
        cy + 4,
        cw - 16,
        ch - 8,
        IDC_COLOR_EDIT,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("显示时间与日期", "Show Clock & Date"),
        BS_OWNERDRAW | WS_TABSTOP,
        236,
        cy + 1,
        210,
        22,
        IDC_CLOCK_CHECK,
    );

    let (cap_x, cap_y, cap_w, cap_h) = layout.caption_input_rc;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "EDIT",
        &cfg.stealth_caption,
        ES_AUTOHSCROLL | WS_TABSTOP,
        cap_x + 8,
        cap_y + 4,
        cap_w - 16,
        cap_h - 8,
        IDC_CAPTION_EDIT,
    );

    // Card 4: Hotkey & Wake
    let hk_y = layout.card4_y + 33;
    let hk_cb = add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP,
        90,
        hk_y,
        204,
        150,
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

    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("开机自动启动 Veil", "Launch Veil at startup"),
        BS_OWNERDRAW | WS_TABSTOP,
        312,
        hk_y + 2,
        256,
        22,
        IDC_AUTOSTART_CHECK,
    );

    let wake_y = layout.card4_y + 68;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("仅按快捷键亮屏", "Hotkey Only"),
        BS_OWNERDRAW | WS_TABSTOP,
        32,
        wake_y,
        263,
        44,
        IDC_WAKE_SPECIFIC,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("敲任意键亮屏", "Any Physical Key"),
        BS_OWNERDRAW | WS_TABSTOP,
        305,
        wake_y,
        263,
        44,
        IDC_WAKE_ANY,
    );

    // Bottom Action Bar
    let btn_y = layout.footer_y + 10;
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("保存并应用", "Save & Apply"),
        BS_OWNERDRAW | WS_TABSTOP,
        336,
        btn_y,
        112,
        32,
        IDC_BTN_SAVE,
    );
    add_ctrl(
        hwnd,
        hinst,
        font,
        dpi,
        "BUTTON",
        tr("一键开启遮屏", "Activate Veil"),
        BS_OWNERDRAW | WS_TABSTOP,
        456,
        btn_y,
        126,
        32,
        IDC_BTN_TOGGLE,
    );
}

unsafe fn set_ctrl_enabled(hwnd: HWND, id: i32, enabled: bool) {
    let ctrl = GetDlgItem(hwnd, id);
    if !ctrl.is_null() {
        EnableWindow(ctrl, if enabled { TRUE } else { FALSE });
        InvalidateRect(ctrl, std::ptr::null(), FALSE);
    }
}

unsafe fn sync_control_enabled_states(hwnd: HWND) {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsState;
    let Some(st) = state_ptr.as_ref() else {
        return;
    };

    let is_pure = st.mode == VeilMode::PureBlack;
    let is_stealth = !is_pure;
    let is_wp = is_stealth && st.stealth_style == StealthStyle::Wallpaper;
    let is_solid = is_stealth && st.stealth_style == StealthStyle::SolidColor;
    let is_clock_toggleable = is_stealth && st.stealth_style != StealthStyle::Clock;

    set_ctrl_enabled(hwnd, IDC_DDC_CHECK, is_pure);

    for idx in 0..st.displays.len().min(6) {
        set_ctrl_enabled(hwnd, IDC_DISPLAY_BASE + idx as i32, !st.scope_all);
    }

    set_ctrl_enabled(hwnd, IDC_STYLE_COMBO, is_stealth);
    set_ctrl_enabled(hwnd, IDC_FIT_COMBO, is_wp);
    set_ctrl_enabled(hwnd, IDC_WALLPAPER_EDIT, is_wp);
    set_ctrl_enabled(hwnd, IDC_WALLPAPER_BROWSE, is_wp);
    set_ctrl_enabled(hwnd, IDC_COLOR_EDIT, is_solid);
    set_ctrl_enabled(hwnd, IDC_CLOCK_CHECK, is_clock_toggleable);
    set_ctrl_enabled(hwnd, IDC_CAPTION_EDIT, is_stealth);

    InvalidateRect(hwnd, std::ptr::null(), FALSE);
}

unsafe extern "system" fn hover_button_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let prev_raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    let prev: WNDPROC = if prev_raw != 0 {
        std::mem::transmute::<isize, WNDPROC>(prev_raw)
    } else {
        None
    };

    match msg {
        WM_MOUSEMOVE => {
            let parent = GetParent(hwnd);
            let id = GetDlgCtrlID(hwnd);
            if !parent.is_null() {
                let st_ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut SettingsState;
                if let Some(st) = st_ptr.as_mut() {
                    if st.hovered_id != id {
                        st.hovered_id = id;
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        InvalidateRect(hwnd, std::ptr::null(), FALSE);
                    }
                }
            }
        }
        WM_MOUSELEAVE => {
            let parent = GetParent(hwnd);
            let id = GetDlgCtrlID(hwnd);
            if !parent.is_null() {
                let st_ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut SettingsState;
                if let Some(st) = st_ptr.as_mut() {
                    if st.hovered_id == id {
                        st.hovered_id = 0;
                        InvalidateRect(hwnd, std::ptr::null(), FALSE);
                    }
                }
            }
        }
        _ => {}
    }

    if prev.is_some() {
        CallWindowProcW(prev, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;

    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(st) = state_ptr.as_ref() {
                paint_settings_window(hwnd, hdc, st);
            }
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_MEASUREITEM => {
            let mis = &mut *(lparam as *mut MEASUREITEMSTRUCT);
            if mis.CtlType == ODT_COMBOBOX {
                let dpi = state_ptr.as_ref().map(|s| s.dpi).unwrap_or(96);
                mis.itemHeight = dpi_scale(24, dpi) as UINT;
                return TRUE as LRESULT;
            }
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            if let Some(st) = state_ptr.as_ref() {
                if dis.CtlType == ODT_BUTTON {
                    draw_owner_button(dis, st);
                    return TRUE as LRESULT;
                } else if dis.CtlType == ODT_COMBOBOX {
                    draw_owner_combobox_item(dis, st);
                    return TRUE as LRESULT;
                }
            }
        }
        WM_CTLCOLOREDIT => {
            if let Some(st) = state_ptr.as_ref() {
                let hdc = wparam as HDC;
                let ctrl = lparam as HWND;
                let enabled = IsWindowEnabled(ctrl) != 0;
                SetTextColor(
                    hdc,
                    if enabled {
                        rgb_t(COL_TEXT_PRIMARY)
                    } else {
                        rgb_t(COL_TEXT_DISABLED)
                    },
                );
                SetBkMode(hdc, OPAQUE);
                SetBkColor(hdc, rgb_t(COL_INPUT_BG));
                return st.input_brush as LRESULT;
            }
        }
        WM_CTLCOLORLISTBOX => {
            if let Some(st) = state_ptr.as_ref() {
                let hdc = wparam as HDC;
                SetTextColor(hdc, rgb_t(COL_TEXT_PRIMARY));
                SetBkMode(hdc, OPAQUE);
                SetBkColor(hdc, rgb_t(COL_COMBO_BG));
                return st.combo_brush as LRESULT;
            }
        }
        WM_VEIL_STATE_SYNC => {
            if let Some(st) = state_ptr.as_mut() {
                st.is_active = wparam != 0;
                InvalidateRect(hwnd, std::ptr::null(), FALSE);
                let toggle_btn = GetDlgItem(hwnd, IDC_BTN_TOGGLE);
                if !toggle_btn.is_null() {
                    InvalidateRect(toggle_btn, std::ptr::null(), FALSE);
                }
            }
            return 0;
        }
        WM_TIMER if wparam == SAVE_TOAST_TIMER_ID => {
            KillTimer(hwnd, SAVE_TOAST_TIMER_ID);
            if let Some(st) = state_ptr.as_mut() {
                st.saved_toast = false;
                InvalidateRect(hwnd, std::ptr::null(), FALSE);
            }
            return 0;
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            if let Some(st) = state_ptr.as_mut() {
                // Track focus borders & live color swatch for EDIT controls
                if matches!(id, IDC_WALLPAPER_EDIT | IDC_COLOR_EDIT | IDC_CAPTION_EDIT) {
                    if code == EN_SETFOCUS {
                        st.focused_edit_id = id;
                        InvalidateRect(hwnd, std::ptr::null(), FALSE);
                    } else if code == EN_KILLFOCUS {
                        if st.focused_edit_id == id {
                            st.focused_edit_id = 0;
                        }
                        InvalidateRect(hwnd, std::ptr::null(), FALSE);
                    } else if code == EN_CHANGE && id == IDC_COLOR_EDIT {
                        InvalidateRect(hwnd, std::ptr::null(), FALSE);
                    }
                    return 0;
                }

                if id == IDC_STYLE_COMBO && code == CBN_SELCHANGE {
                    let sel = SendMessageW(GetDlgItem(hwnd, IDC_STYLE_COMBO), CB_GETCURSEL, 0, 0);
                    st.stealth_style = match sel {
                        1 => StealthStyle::Clock,
                        2 => StealthStyle::SolidColor,
                        _ => StealthStyle::Wallpaper,
                    };
                    sync_control_enabled_states(hwnd);
                    return 0;
                }

                if code != BN_CLICKED {
                    return 0;
                }

                match id {
                    IDC_MODE_PURE => {
                        st.mode = VeilMode::PureBlack;
                        InvalidateRect(GetDlgItem(hwnd, IDC_MODE_PURE), std::ptr::null(), FALSE);
                        InvalidateRect(GetDlgItem(hwnd, IDC_MODE_STEALTH), std::ptr::null(), FALSE);
                        sync_control_enabled_states(hwnd);
                        return 0;
                    }
                    IDC_MODE_STEALTH => {
                        st.mode = VeilMode::Stealth;
                        InvalidateRect(GetDlgItem(hwnd, IDC_MODE_PURE), std::ptr::null(), FALSE);
                        InvalidateRect(GetDlgItem(hwnd, IDC_MODE_STEALTH), std::ptr::null(), FALSE);
                        sync_control_enabled_states(hwnd);
                        return 0;
                    }
                    IDC_DDC_CHECK => {
                        st.ddc_dim = !st.ddc_dim;
                        InvalidateRect(GetDlgItem(hwnd, IDC_DDC_CHECK), std::ptr::null(), FALSE);
                        return 0;
                    }
                    IDC_SCOPE_ALL => {
                        st.scope_all = !st.scope_all;
                        if st.scope_all {
                            for checked in &mut st.display_checked {
                                *checked = true;
                            }
                        }
                        InvalidateRect(GetDlgItem(hwnd, IDC_SCOPE_ALL), std::ptr::null(), FALSE);
                        sync_control_enabled_states(hwnd);
                        return 0;
                    }
                    d if (IDC_DISPLAY_BASE..IDC_DISPLAY_BASE + 6).contains(&d) => {
                        let idx = (d - IDC_DISPLAY_BASE) as usize;
                        if idx < st.display_checked.len() {
                            let currently = st.display_checked[idx];
                            let checked_count = st.display_checked.iter().filter(|&&v| v).count();
                            // Always keep at least 1 display selected
                            if !currently || checked_count > 1 {
                                st.display_checked[idx] = !currently;
                            }
                            InvalidateRect(GetDlgItem(hwnd, d), std::ptr::null(), FALSE);
                        }
                        return 0;
                    }
                    IDC_CLOCK_CHECK => {
                        st.show_clock = !st.show_clock;
                        InvalidateRect(GetDlgItem(hwnd, IDC_CLOCK_CHECK), std::ptr::null(), FALSE);
                        return 0;
                    }
                    IDC_WAKE_SPECIFIC => {
                        st.wake_mode = WakeMode::SpecificKey;
                        InvalidateRect(GetDlgItem(hwnd, IDC_WAKE_SPECIFIC), std::ptr::null(), FALSE);
                        InvalidateRect(GetDlgItem(hwnd, IDC_WAKE_ANY), std::ptr::null(), FALSE);
                        return 0;
                    }
                    IDC_WAKE_ANY => {
                        st.wake_mode = WakeMode::AnyPhysicalKey;
                        InvalidateRect(GetDlgItem(hwnd, IDC_WAKE_SPECIFIC), std::ptr::null(), FALSE);
                        InvalidateRect(GetDlgItem(hwnd, IDC_WAKE_ANY), std::ptr::null(), FALSE);
                        return 0;
                    }
                    IDC_AUTOSTART_CHECK => {
                        st.autostart = !st.autostart;
                        InvalidateRect(
                            GetDlgItem(hwnd, IDC_AUTOSTART_CHECK),
                            std::ptr::null(),
                            FALSE,
                        );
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
                        let cfg = read_config_from_controls(hwnd, st);
                        st.base_config = cfg.clone();
                        set_autostart(st.autostart);
                        (st.on_save)(cfg);
                        st.saved_toast = true;
                        SetTimer(hwnd, SAVE_TOAST_TIMER_ID, 2500, std::ptr::null());
                        InvalidateRect(hwnd, std::ptr::null(), FALSE);
                        return 0;
                    }
                    IDC_BTN_TOGGLE => {
                        let cfg = read_config_from_controls(hwnd, st);
                        st.base_config = cfg.clone();
                        set_autostart(st.autostart);
                        (st.on_save)(cfg);
                        (st.on_toggle)();
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_CLOSE => {
            KillTimer(hwnd, SAVE_TOAST_TIMER_ID);
            if let Some(st) = state_ptr.as_ref() {
                let _ = PostMessageW(st.owner_hwnd, WM_VEIL_REFRESH, 0, 0);
            }
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            KillTimer(hwnd, SAVE_TOAST_TIMER_ID);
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

unsafe fn paint_settings_window(hwnd: HWND, hdc: HDC, st: &SettingsState) {
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let w = (client.right - client.left).max(1);
    let h = (client.bottom - client.top).max(1);

    // Double-buffered paint for zero flicker
    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as HGDIOBJ);

    let sc = |v: i32| dpi_scale(v, st.dpi);
    let scf = |v: i32| dpi_scale(v, st.dpi) as f32;

    // 1. Base obsidian canvas
    FillRect(mem_dc, &client, st.ground_brush);

    // 2. Top header bar
    let header_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: sc(st.layout.header_h),
    };
    let header_brush = CreateSolidBrush(rgb_t(COL_HEADER));
    FillRect(mem_dc, &header_rc, header_brush);
    DeleteObject(header_brush as HGDIOBJ);

    // Subtle divider under header & above footer
    let div_brush = CreateSolidBrush(rgb_t(COL_DIVIDER));
    let top_div = RECT {
        left: 0,
        top: sc(st.layout.header_h),
        right: w,
        bottom: sc(st.layout.header_h) + 1,
    };
    FillRect(mem_dc, &top_div, div_brush);
    let bot_div = RECT {
        left: 0,
        top: sc(st.layout.footer_y),
        right: w,
        bottom: sc(st.layout.footer_y) + 1,
    };
    FillRect(mem_dc, &bot_div, div_brush);
    DeleteObject(div_brush as HGDIOBJ);

    // Brand crescent icon in header
    let icon = if st.is_active {
        st.brand_icon_active
    } else {
        st.brand_icon_idle
    };
    if !icon.is_null() {
        let icon_sz = sc(30);
        let _ = DrawIconEx(
            mem_dc,
            sc(18),
            sc(11),
            icon,
            icon_sz,
            icon_sz,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        );
    }

    // GDI+ anti-aliased layer for elevated cards, status pill, input shells, and color swatch
    let mut graphics: *mut GpGraphics = std::ptr::null_mut();
    if GdipCreateFromHDC(mem_dc, &mut graphics) == 0 && !graphics.is_null() {
        let _ = GdipSetSmoothingMode(graphics, SMOOTHING_MODE_ANTI_ALIAS);

        // Status pill in header right
        let pill_x = scf(488);
        let pill_y = scf(14);
        let pill_w = scf(94);
        let pill_h = scf(24);
        let pill_bg = if st.is_active {
            argb(42, 245, 158, 11)
        } else {
            argb(255, 28, 34, 48)
        };
        let pill_border = if st.is_active {
            argb(120, 245, 158, 11)
        } else {
            argb(255, 45, 54, 74)
        };
        gdip_fill_round_rect(graphics, pill_x, pill_y, pill_w, pill_h, pill_h * 0.5, pill_bg);
        gdip_stroke_round_rect(
            graphics,
            pill_x,
            pill_y,
            pill_w,
            pill_h,
            pill_h * 0.5,
            pill_border,
            1.0,
        );

        // Status dot inside pill
        let dot_d = scf(7);
        let dot_color = if st.is_active {
            argb_t(255, COL_AMBER)
        } else {
            argb_t(255, COL_SUCCESS)
        };
        let mut dot_brush: *mut GpSolidFill = std::ptr::null_mut();
        if GdipCreateSolidFill(dot_color, &mut dot_brush) == 0 && !dot_brush.is_null() {
            let _ = GdipFillEllipse(
                graphics,
                dot_brush,
                pill_x + scf(12),
                pill_y + (pill_h - dot_d) * 0.5,
                dot_d,
                dot_d,
            );
            let _ = GdipDeleteBrush(dot_brush);
        }

        // 4 Elevated Section Cards
        let card_x = scf(18);
        let card_w = scf(564);
        let card_r = scf(10);
        for &(cy, ch) in &[
            (st.layout.card1_y, st.layout.card1_h),
            (st.layout.card2_y, st.layout.card2_h),
            (st.layout.card3_y, st.layout.card3_h),
            (st.layout.card4_y, st.layout.card4_h),
        ] {
            gdip_fill_round_rect(
                graphics,
                card_x,
                scf(cy),
                card_w,
                scf(ch),
                card_r,
                argb_t(255, COL_CARD),
            );
            gdip_stroke_round_rect(
                graphics,
                card_x,
                scf(cy),
                card_w,
                scf(ch),
                card_r,
                argb_t(255, COL_CARD_BORDER),
                1.0,
            );
        }

        // Rounded dark input frames for EDIT controls
        let is_stealth = st.mode == VeilMode::Stealth;
        let wp_enabled = is_stealth && st.stealth_style == StealthStyle::Wallpaper;
        let solid_enabled = is_stealth && st.stealth_style == StealthStyle::SolidColor;
        for &(id, rect_l, enabled) in &[
            (IDC_WALLPAPER_EDIT, st.layout.wp_input_rc, wp_enabled),
            (IDC_COLOR_EDIT, st.layout.color_input_rc, solid_enabled),
            (IDC_CAPTION_EDIT, st.layout.caption_input_rc, is_stealth),
        ] {
            let focused = enabled && st.focused_edit_id == id;
            let border = if focused {
                argb_t(255, COL_ACCENT)
            } else if enabled {
                argb_t(255, COL_INPUT_BORDER)
            } else {
                argb(255, 32, 38, 52)
            };
            gdip_fill_round_rect(
                graphics,
                scf(rect_l.0),
                scf(rect_l.1),
                scf(rect_l.2),
                scf(rect_l.3),
                scf(6),
                argb_t(255, COL_INPUT_BG),
            );
            gdip_stroke_round_rect(
                graphics,
                scf(rect_l.0),
                scf(rect_l.1),
                scf(rect_l.2),
                scf(rect_l.3),
                scf(6),
                border,
                if focused { 1.4 } else { 1.0 },
            );
        }

        // Live color preview swatch next to hex color input
        let color_str = read_edit_text(hwnd, IDC_COLOR_EDIT);
        let (cr, cg, cb) = parse_hex_rgb(if color_str.trim().is_empty() {
            &st.base_config.stealth_solid_color
        } else {
            &color_str
        });
        let sw = st.layout.color_swatch_rc;
        let sw_alpha = if solid_enabled { 255 } else { 110 };
        gdip_fill_round_rect(
            graphics,
            scf(sw.0),
            scf(sw.1),
            scf(sw.2),
            scf(sw.3),
            scf(5),
            argb(sw_alpha, cr, cg, cb),
        );
        gdip_stroke_round_rect(
            graphics,
            scf(sw.0),
            scf(sw.1),
            scf(sw.2),
            scf(sw.3),
            scf(5),
            argb(if solid_enabled { 110 } else { 45 }, 255, 255, 255),
            1.0,
        );

        let _ = GdipDeleteGraphics(graphics);
    }

    // 3. Crisp ClearType Text Layer
    SetBkMode(mem_dc, TRANSPARENT);

    // Header title & subtitle
    draw_text_line(
        mem_dc,
        st.font_title,
        rgb_t(COL_TEXT_PRIMARY),
        "Veil",
        sc(58),
        sc(9),
        sc(120),
        sc(20),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        rgb_t(COL_TEXT_SECONDARY),
        tr("一键息屏与防窥设置", "Screen Blackout & Privacy Settings"),
        sc(58),
        sc(29),
        sc(320),
        sc(16),
        DT_LEFT,
    );

    // Status pill label
    draw_text_line(
        mem_dc,
        st.font_badge,
        if st.is_active {
            rgb_t(COL_AMBER)
        } else {
            rgb_t(COL_TEXT_BODY)
        },
        if st.is_active {
            tr("遮屏中", "Active")
        } else {
            tr("待命中", "Ready")
        },
        sc(508),
        sc(14),
        sc(68),
        sc(24),
        DT_LEFT,
    );

    // Card 1 Header
    draw_text_line(
        mem_dc,
        st.font_section,
        rgb_t(COL_TEXT_PRIMARY),
        tr("遮屏方式", "Blackout Mode"),
        sc(32),
        sc(st.layout.card1_y + 9),
        sc(180),
        sc(18),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        rgb_t(COL_TEXT_MUTED),
        tr(
            "AI 与远程工具始终照常看清并操作",
            "Invisible to AI Agents & remote tools",
        ),
        sc(220),
        sc(st.layout.card1_y + 10),
        sc(348),
        sc(16),
        DT_RIGHT,
    );

    // Card 2 Header
    draw_text_line(
        mem_dc,
        st.font_section,
        rgb_t(COL_TEXT_PRIMARY),
        tr("目标屏幕", "Target Displays"),
        sc(32),
        sc(st.layout.card2_y + 9),
        sc(180),
        sc(18),
        DT_LEFT,
    );

    // Card 3 Header & Field Labels
    let is_stealth = st.mode == VeilMode::Stealth;
    let wp_enabled = is_stealth && st.stealth_style == StealthStyle::Wallpaper;
    let solid_enabled = is_stealth && st.stealth_style == StealthStyle::SolidColor;
    draw_text_line(
        mem_dc,
        st.font_section,
        if is_stealth {
            rgb_t(COL_TEXT_PRIMARY)
        } else {
            rgb_t(COL_TEXT_SECONDARY)
        },
        tr("伪装画面", "Stealth Appearance"),
        sc(32),
        sc(st.layout.card3_y + 9),
        sc(180),
        sc(18),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        if is_stealth {
            rgb_t(COL_ACCENT_HOVER)
        } else {
            rgb_t(COL_TEXT_MUTED)
        },
        if is_stealth {
            tr("伪装屏保模式生效中", "Active in Stealth Mode")
        } else {
            tr("仅伪装屏保模式下生效", "Applies in Stealth Mode only")
        },
        sc(240),
        sc(st.layout.card3_y + 10),
        sc(328),
        sc(16),
        DT_RIGHT,
    );

    let lbl_col = |en: bool| {
        if en {
            rgb_t(COL_TEXT_SECONDARY)
        } else {
            rgb_t(COL_TEXT_DISABLED)
        }
    };
    draw_text_line(
        mem_dc,
        st.font_small,
        lbl_col(is_stealth),
        tr("风格", "Style"),
        sc(32),
        sc(st.layout.card3_y + 36),
        sc(46),
        sc(20),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        lbl_col(wp_enabled),
        tr("适配", "Fit"),
        sc(274),
        sc(st.layout.card3_y + 36),
        sc(42),
        sc(20),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        lbl_col(wp_enabled),
        tr("壁纸", "Image"),
        sc(32),
        sc(st.layout.wp_input_rc.1 + 3),
        sc(46),
        sc(20),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        lbl_col(solid_enabled),
        tr("颜色", "Color"),
        sc(32),
        sc(st.layout.color_input_rc.1 + 3),
        sc(46),
        sc(20),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        lbl_col(is_stealth),
        tr("提示语", "Caption"),
        sc(32),
        sc(st.layout.caption_input_rc.1 + 3),
        sc(48),
        sc(20),
        DT_LEFT,
    );

    // Card 4 Header & Shortcut Label
    draw_text_line(
        mem_dc,
        st.font_section,
        rgb_t(COL_TEXT_PRIMARY),
        tr("快捷键与恢复", "Hotkey & Wake"),
        sc(32),
        sc(st.layout.card4_y + 9),
        sc(180),
        sc(18),
        DT_LEFT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        rgb_t(COL_TEXT_MUTED),
        tr(
            "防锁死：随时连按 3 次 Esc 强制恢复亮屏",
            "Safety: triple-Esc always restores",
        ),
        sc(220),
        sc(st.layout.card4_y + 10),
        sc(348),
        sc(16),
        DT_RIGHT,
    );
    draw_text_line(
        mem_dc,
        st.font_small,
        rgb_t(COL_TEXT_SECONDARY),
        tr("快捷键", "Shortcut"),
        sc(32),
        sc(st.layout.card4_y + 36),
        sc(54),
        sc(20),
        DT_LEFT,
    );

    // Footer left status / saved toast
    if st.saved_toast {
        draw_text_line(
            mem_dc,
            st.font_bold,
            rgb_t(COL_SUCCESS),
            tr("✓ 设置已保存并生效", "✓ Settings saved & applied"),
            sc(20),
            sc(st.layout.footer_y + 16),
            sc(280),
            sc(20),
            DT_LEFT,
        );
    } else {
        draw_text_line(
            mem_dc,
            st.font_small,
            rgb_t(COL_TEXT_MUTED),
            concat!("Veil v", env!("CARGO_PKG_VERSION")),
            sc(20),
            sc(st.layout.footer_y + 17),
            sc(180),
            sc(18),
            DT_LEFT,
        );
    }

    let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as HGDIOBJ);
    DeleteDC(mem_dc);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text_line(
    hdc: HDC,
    font: HFONT,
    color: COLORREF,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    align: UINT,
) {
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    let mut rc = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let wide_txt = wide(text);
    DrawTextW(
        hdc,
        wide_txt.as_ptr(),
        -1,
        &mut rc,
        align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old);
}

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT, st: &SettingsState) {
    let id = dis.CtlID as i32;
    let w = (dis.rcItem.right - dis.rcItem.left).max(1);
    let h = (dis.rcItem.bottom - dis.rcItem.top).max(1);
    let hovered = st.hovered_id == id;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let disabled = (dis.itemState & ODS_DISABLED) != 0;

    // Off-screen buffer for crisp anti-aliased owner-draw rendering
    let mem_dc = CreateCompatibleDC(dis.hDC);
    let mem_bmp = CreateCompatibleBitmap(dis.hDC, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as HGDIOBJ);

    // Fill backdrop matching parent surface (footer buttons sit on ground; card items sit on card)
    let parent_col = if matches!(id, IDC_BTN_SAVE | IDC_BTN_TOGGLE) {
        COL_GROUND
    } else {
        COL_CARD
    };
    let bg_br = CreateSolidBrush(rgb_t(parent_col));
    let local_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    FillRect(mem_dc, &local_rc, bg_br);
    DeleteObject(bg_br as HGDIOBJ);

    match id {
        IDC_MODE_PURE => draw_option_card(
            mem_dc,
            w,
            h,
            st,
            st.mode == VeilMode::PureBlack,
            hovered,
            pressed,
            tr("全黑息屏", "Pure Black"),
            Some(tr("推荐", "Rec")),
            tr("纯黑画面，AI 照常可见", "Pure black, AI sees desktop"),
        ),
        IDC_MODE_STEALTH => draw_option_card(
            mem_dc,
            w,
            h,
            st,
            st.mode == VeilMode::Stealth,
            hovered,
            pressed,
            tr("伪装屏保", "Stealth Mode"),
            None,
            tr("自定义壁纸 / 时钟 / 纯色", "Wallpaper, clock, or color"),
        ),
        IDC_WAKE_SPECIFIC => draw_option_card(
            mem_dc,
            w,
            h,
            st,
            st.wake_mode == WakeMode::SpecificKey,
            hovered,
            pressed,
            tr("仅按快捷键亮屏", "Hotkey Only"),
            Some(tr("推荐", "Rec")),
            tr("移动鼠标不亮屏，防误触", "Mouse never wakes display"),
        ),
        IDC_WAKE_ANY => draw_option_card(
            mem_dc,
            w,
            h,
            st,
            st.wake_mode == WakeMode::AnyPhysicalKey,
            hovered,
            pressed,
            tr("敲任意键亮屏", "Any Physical Key"),
            None,
            tr("自动忽略 AI 模拟输入", "Ignores synthetic AI input"),
        ),
        IDC_DDC_CHECK => draw_checkbox(
            mem_dc,
            w,
            h,
            st,
            st.ddc_dim,
            hovered,
            disabled,
            &read_window_text(dis.hwndItem),
        ),
        IDC_SCOPE_ALL => draw_checkbox(
            mem_dc,
            w,
            h,
            st,
            st.scope_all,
            hovered,
            disabled,
            &read_window_text(dis.hwndItem),
        ),
        IDC_CLOCK_CHECK => draw_checkbox(
            mem_dc,
            w,
            h,
            st,
            st.show_clock || st.stealth_style == StealthStyle::Clock,
            hovered,
            disabled,
            &read_window_text(dis.hwndItem),
        ),
        IDC_AUTOSTART_CHECK => draw_checkbox(
            mem_dc,
            w,
            h,
            st,
            st.autostart,
            hovered,
            disabled,
            &read_window_text(dis.hwndItem),
        ),
        d if (IDC_DISPLAY_BASE..IDC_DISPLAY_BASE + 6).contains(&d) => {
            let idx = (d - IDC_DISPLAY_BASE) as usize;
            let checked = st.scope_all || st.display_checked.get(idx).copied().unwrap_or(false);
            draw_checkbox(
                mem_dc,
                w,
                h,
                st,
                checked,
                hovered,
                disabled,
                &read_window_text(dis.hwndItem),
            );
        }
        IDC_BTN_TOGGLE => {
            let label = if st.is_active {
                tr("立即恢复亮屏", "Restore Displays")
            } else {
                tr("一键开启遮屏", "Activate Veil")
            };
            draw_styled_button(
                mem_dc,
                w,
                h,
                st,
                label,
                if st.is_active {
                    ButtonKind::AmberPrimary
                } else {
                    ButtonKind::AccentPrimary
                },
                hovered,
                pressed,
                disabled,
            );
        }
        IDC_BTN_SAVE => draw_styled_button(
            mem_dc,
            w,
            h,
            st,
            tr("保存并应用", "Save & Apply"),
            ButtonKind::Secondary,
            hovered,
            pressed,
            disabled,
        ),
        IDC_WALLPAPER_BROWSE => draw_styled_button(
            mem_dc,
            w,
            h,
            st,
            tr("选择…", "Browse…"),
            ButtonKind::SecondaryCompact,
            hovered,
            pressed,
            disabled,
        ),
        _ => {}
    }

    let _ = BitBlt(
        dis.hDC,
        dis.rcItem.left,
        dis.rcItem.top,
        w,
        h,
        mem_dc,
        0,
        0,
        SRCCOPY,
    );
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as HGDIOBJ);
    DeleteDC(mem_dc);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_option_card(
    hdc: HDC,
    w: i32,
    h: i32,
    st: &SettingsState,
    selected: bool,
    hovered: bool,
    pressed: bool,
    title: &str,
    badge: Option<&str>,
    subtitle: &str,
) {
    let sc = |v: i32| dpi_scale(v, st.dpi);
    let scf = |v: i32| dpi_scale(v, st.dpi) as f32;

    let bg = if selected {
        if pressed {
            argb(255, 24, 38, 66)
        } else if hovered {
            argb(255, 31, 47, 78)
        } else {
            argb(255, 26, 39, 64)
        }
    } else if pressed {
        argb(255, 24, 29, 41)
    } else if hovered {
        argb(255, 34, 41, 56)
    } else {
        argb(255, 28, 33, 46)
    };
    let border = if selected {
        argb_t(255, COL_ACCENT)
    } else if hovered {
        argb(255, 62, 74, 102)
    } else {
        argb(255, 44, 52, 72)
    };

    let mut graphics: *mut GpGraphics = std::ptr::null_mut();
    if GdipCreateFromHDC(hdc, &mut graphics) == 0 && !graphics.is_null() {
        let _ = GdipSetSmoothingMode(graphics, SMOOTHING_MODE_ANTI_ALIAS);
        let r = scf(8);
        gdip_fill_round_rect(graphics, 0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, r, bg);
        gdip_stroke_round_rect(
            graphics,
            0.5,
            0.5,
            w as f32 - 1.0,
            h as f32 - 1.0,
            r,
            border,
            if selected { 1.4 } else { 1.0 },
        );

        // Radio indicator circle on left
        let radio_d = scf(14);
        let rx = scf(12);
        let ry = (h as f32 - radio_d) * 0.5;
        if selected {
            let mut br: *mut GpSolidFill = std::ptr::null_mut();
            if GdipCreateSolidFill(argb_t(255, COL_ACCENT), &mut br) == 0 && !br.is_null() {
                let _ = GdipFillEllipse(graphics, br, rx, ry, radio_d, radio_d);
                let _ = GdipDeleteBrush(br);
            }
            let inner_d = scf(6);
            let mut inner_br: *mut GpSolidFill = std::ptr::null_mut();
            if GdipCreateSolidFill(argb(255, 255, 255, 255), &mut inner_br) == 0
                && !inner_br.is_null()
            {
                let _ = GdipFillEllipse(
                    graphics,
                    inner_br,
                    rx + (radio_d - inner_d) * 0.5,
                    ry + (radio_d - inner_d) * 0.5,
                    inner_d,
                    inner_d,
                );
                let _ = GdipDeleteBrush(inner_br);
            }
        } else {
            let mut pen: *mut GpPen = std::ptr::null_mut();
            if GdipCreatePen1(argb(255, 86, 98, 124), 1.4, UNIT_PIXEL, &mut pen) == 0
                && !pen.is_null()
            {
                let _ = GdipDrawEllipse(graphics, pen, rx, ry, radio_d, radio_d);
                let _ = GdipDeletePen(pen);
            }
        }

        // Optional "Recommended" pill on top-right
        if badge.is_some() {
            let bw = scf(34);
            let bh = scf(16);
            let bx = w as f32 - bw - scf(10);
            let by = scf(7);
            let pill_fill = if selected {
                argb(65, 59, 130, 246)
            } else {
                argb(38, 148, 163, 184)
            };
            gdip_fill_round_rect(graphics, bx, by, bw, bh, bh * 0.5, pill_fill);
        }

        let _ = GdipDeleteGraphics(graphics);
    }

    SetBkMode(hdc, TRANSPARENT);
    let text_x = sc(34);
    let title_w = w - text_x - if badge.is_some() { sc(48) } else { sc(10) };
    draw_text_line(
        hdc,
        st.font_bold,
        if selected {
            rgb_t(COL_TEXT_PRIMARY)
        } else {
            rgb_t(COL_TEXT_BODY)
        },
        title,
        text_x,
        sc(6),
        title_w,
        sc(17),
        DT_LEFT,
    );
    draw_text_line(
        hdc,
        st.font_small,
        if selected {
            rgb(164, 186, 224)
        } else {
            rgb_t(COL_TEXT_MUTED)
        },
        subtitle,
        text_x,
        sc(23),
        w - text_x - sc(10),
        sc(15),
        DT_LEFT,
    );

    if let Some(badge_txt) = badge {
        let bw = sc(34);
        draw_text_line(
            hdc,
            st.font_badge,
            if selected {
                rgb(147, 197, 253)
            } else {
                rgb_t(COL_TEXT_SECONDARY)
            },
            badge_txt,
            w - bw - sc(10),
            sc(7),
            bw,
            sc(16),
            DT_CENTER,
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_checkbox(
    hdc: HDC,
    w: i32,
    h: i32,
    st: &SettingsState,
    checked: bool,
    hovered: bool,
    disabled: bool,
    label: &str,
) {
    let sc = |v: i32| dpi_scale(v, st.dpi);
    let scf = |v: i32| dpi_scale(v, st.dpi) as f32;

    let box_sz = scf(15);
    let bx = 1.0f32;
    let by = (h as f32 - box_sz) * 0.5;

    let mut graphics: *mut GpGraphics = std::ptr::null_mut();
    if GdipCreateFromHDC(hdc, &mut graphics) == 0 && !graphics.is_null() {
        let _ = GdipSetSmoothingMode(graphics, SMOOTHING_MODE_ANTI_ALIAS);
        let r = scf(4);

        if checked {
            let fill = if disabled {
                argb(255, 42, 60, 92)
            } else if hovered {
                argb_t(255, COL_ACCENT_HOVER)
            } else {
                argb_t(255, COL_ACCENT)
            };
            gdip_fill_round_rect(graphics, bx, by, box_sz, box_sz, r, fill);

            // Crisp rounded checkmark
            let check_col = if disabled {
                argb(255, 130, 145, 170)
            } else {
                argb(255, 255, 255, 255)
            };
            let mut pen: *mut GpPen = std::ptr::null_mut();
            if GdipCreatePen1(check_col, (box_sz * 0.14).max(1.6), UNIT_PIXEL, &mut pen) == 0
                && !pen.is_null()
            {
                let _ = GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                let _ = GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                let _ = GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                let pts = [
                    GpPointF {
                        x: bx + box_sz * 0.24,
                        y: by + box_sz * 0.52,
                    },
                    GpPointF {
                        x: bx + box_sz * 0.44,
                        y: by + box_sz * 0.72,
                    },
                    GpPointF {
                        x: bx + box_sz * 0.78,
                        y: by + box_sz * 0.30,
                    },
                ];
                let _ = GdipDrawLines(graphics, pen, pts.as_ptr(), pts.len() as i32);
                let _ = GdipDeletePen(pen);
            }
        } else {
            let fill = if disabled {
                argb(255, 18, 22, 31)
            } else if hovered {
                argb(255, 34, 41, 58)
            } else {
                argb_t(255, COL_INPUT_BG)
            };
            let border = if disabled {
                argb(255, 42, 48, 64)
            } else if hovered {
                argb(255, 92, 108, 142)
            } else {
                argb(255, 68, 79, 104)
            };
            gdip_fill_round_rect(graphics, bx, by, box_sz, box_sz, r, fill);
            gdip_stroke_round_rect(graphics, bx, by, box_sz, box_sz, r, border, 1.2);
        }

        let _ = GdipDeleteGraphics(graphics);
    }

    SetBkMode(hdc, TRANSPARENT);
    let text_col = if disabled {
        rgb_t(COL_TEXT_DISABLED)
    } else if hovered {
        rgb_t(COL_TEXT_PRIMARY)
    } else {
        rgb_t(COL_TEXT_BODY)
    };
    draw_text_line(
        hdc,
        st.font_body,
        text_col,
        label,
        sc(23),
        0,
        w - sc(24),
        h,
        DT_LEFT,
    );
}

#[derive(Clone, Copy)]
enum ButtonKind {
    AccentPrimary,
    AmberPrimary,
    Secondary,
    SecondaryCompact,
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_styled_button(
    hdc: HDC,
    w: i32,
    h: i32,
    st: &SettingsState,
    label: &str,
    kind: ButtonKind,
    hovered: bool,
    pressed: bool,
    disabled: bool,
) {
    let scf = |v: i32| dpi_scale(v, st.dpi) as f32;

    let (fill, border, text_col, font) = match kind {
        ButtonKind::AccentPrimary => {
            let f = if disabled {
                argb(255, 36, 44, 62)
            } else if pressed {
                argb_t(255, COL_ACCENT_PRESS)
            } else if hovered {
                argb_t(255, COL_ACCENT_HOVER)
            } else {
                argb_t(255, COL_ACCENT)
            };
            (
                f,
                argb(38, 255, 255, 255),
                if disabled {
                    rgb_t(COL_TEXT_DISABLED)
                } else {
                    rgb(255, 255, 255)
                },
                st.font_bold,
            )
        }
        ButtonKind::AmberPrimary => {
            let f = if pressed {
                argb_t(255, COL_AMBER_PRESS)
            } else if hovered {
                argb_t(255, COL_AMBER_HOVER)
            } else {
                argb_t(255, COL_AMBER_BTN)
            };
            (f, argb(48, 255, 255, 255), rgb(255, 255, 255), st.font_bold)
        }
        ButtonKind::Secondary | ButtonKind::SecondaryCompact => {
            let f = if disabled {
                argb(255, 22, 26, 36)
            } else if pressed {
                argb(255, 28, 34, 48)
            } else if hovered {
                argb(255, 44, 52, 72)
            } else {
                argb(255, 34, 41, 56)
            };
            let b = if disabled {
                argb(255, 36, 42, 56)
            } else if hovered {
                argb(255, 72, 84, 114)
            } else {
                argb(255, 52, 62, 86)
            };
            (
                f,
                b,
                if disabled {
                    rgb_t(COL_TEXT_DISABLED)
                } else {
                    rgb_t(COL_TEXT_PRIMARY)
                },
                if matches!(kind, ButtonKind::SecondaryCompact) {
                    st.font_small
                } else {
                    st.font_bold
                },
            )
        }
    };

    let mut graphics: *mut GpGraphics = std::ptr::null_mut();
    if GdipCreateFromHDC(hdc, &mut graphics) == 0 && !graphics.is_null() {
        let _ = GdipSetSmoothingMode(graphics, SMOOTHING_MODE_ANTI_ALIAS);
        let r = scf(if matches!(kind, ButtonKind::SecondaryCompact) {
            6
        } else {
            7
        });
        gdip_fill_round_rect(graphics, 0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, r, fill);
        gdip_stroke_round_rect(
            graphics,
            0.5,
            0.5,
            w as f32 - 1.0,
            h as f32 - 1.0,
            r,
            border,
            1.0,
        );
        let _ = GdipDeleteGraphics(graphics);
    }

    SetBkMode(hdc, TRANSPARENT);
    draw_text_line(hdc, font, text_col, label, 4, 0, w - 8, h, DT_CENTER);
}

unsafe fn draw_owner_combobox_item(dis: &DRAWITEMSTRUCT, st: &SettingsState) {
    let disabled = (dis.itemState & ODS_DISABLED) != 0;
    let selected = (dis.itemState & ODS_SELECTED) != 0;
    let in_edit_box = (dis.itemState & ODS_COMBOBOXEDIT) != 0;

    let bg_color = if in_edit_box {
        rgb_t(COL_COMBO_BG)
    } else if selected {
        rgb_t(COL_ACCENT_PRESS)
    } else {
        rgb_t(COL_COMBO_BG)
    };
    let br = CreateSolidBrush(bg_color);
    FillRect(dis.hDC, &dis.rcItem, br);
    DeleteObject(br as HGDIOBJ);

    if dis.itemID == u32::MAX {
        return;
    }

    let len = SendMessageW(dis.hwndItem, CB_GETLBTEXTLEN, dis.itemID as WPARAM, 0);
    if len <= 0 || len > 512 {
        return;
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    SendMessageW(
        dis.hwndItem,
        CB_GETLBTEXT,
        dis.itemID as WPARAM,
        buf.as_mut_ptr() as LPARAM,
    );
    let text = from_wide(&buf);

    let pad = dpi_scale(8, st.dpi);
    SetBkMode(dis.hDC, TRANSPARENT);
    let text_col = if disabled {
        rgb_t(COL_TEXT_DISABLED)
    } else if selected && !in_edit_box {
        rgb(255, 255, 255)
    } else {
        rgb_t(COL_TEXT_PRIMARY)
    };
    draw_text_line(
        dis.hDC,
        st.font_body,
        text_col,
        &text,
        dis.rcItem.left + pad,
        dis.rcItem.top,
        (dis.rcItem.right - dis.rcItem.left - pad * 2).max(1),
        (dis.rcItem.bottom - dis.rcItem.top).max(1),
        DT_LEFT,
    );
}

unsafe fn read_window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

unsafe fn read_edit_text(hwnd: HWND, id: i32) -> String {
    let ctrl = GetDlgItem(hwnd, id);
    if ctrl.is_null() {
        return String::new();
    }
    read_window_text(ctrl)
}

unsafe fn read_config_from_controls(hwnd: HWND, st: &SettingsState) -> AppConfig {
    let mut cfg = st.base_config.clone();
    cfg.mode = st.mode;
    cfg.ddc_dim_backlight = st.ddc_dim;

    if st.scope_all {
        cfg.display_scope = DisplayScope::All;
        cfg.selected_display_ids = st.displays.iter().map(|d| d.id.clone()).collect();
    } else {
        cfg.display_scope = DisplayScope::Selected;
        let mut selected = Vec::new();
        for (idx, disp) in st.displays.iter().take(6).enumerate() {
            if st.display_checked.get(idx).copied().unwrap_or(false) {
                selected.push(disp.id.clone());
            }
        }
        if selected.is_empty() {
            if let Some(first) = st.displays.first() {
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
    cfg.stealth_show_clock = st.show_clock;
    cfg.stealth_caption = read_edit_text(hwnd, IDC_CAPTION_EDIT);

    let hk_sel = SendMessageW(GetDlgItem(hwnd, IDC_HOTKEY_COMBO), CB_GETCURSEL, 0, 0) as usize;
    if let Some(&(label, vk, mods)) = HOTKEY_PRESETS.get(hk_sel) {
        cfg.toggle_hotkey = HotkeySpec {
            key_code: vk,
            modifiers: mods,
            label: label.to_string(),
        };
    }

    cfg.wake_mode = st.wake_mode;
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
