//! Windows Stealth Overlay Manager:
//! Creates per-monitor borderless, click-through, non-activating, capture-excluded windows:
//!   - `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` -> invisible to Agent screenshots & remote desktop
//!   - `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW` -> 100% click/focus pass-through
//!   - Native GDI+ rendering for Pure Black, Custom Wallpaper, Minimal Clock, Solid Color, and Custom Caption.

#[cfg(windows)]
use crate::displays::{compute_wallpaper_rect, WinDisplay};
#[cfg(windows)]
use crate::win32::*;
#[cfg(windows)]
use std::mem::size_of;
#[cfg(windows)]
use veil_core::{parse_hex_rgb, AppConfig, StealthStyle, VeilMode};

#[cfg(windows)]
const OVERLAY_CLASS: &str = "VeilStealthOverlayWindow";
#[cfg(windows)]
const CLOCK_TIMER_ID: usize = 101;

#[cfg(windows)]
struct OverlayPaintState {
    config: AppConfig,
    image: *mut GpImage,
    image_w: u32,
    image_h: u32,
}

#[cfg(windows)]
impl Drop for OverlayPaintState {
    fn drop(&mut self) {
        if !self.image.is_null() {
            unsafe {
                GdipDisposeImage(self.image);
            }
            self.image = std::ptr::null_mut();
        }
    }
}

#[cfg(windows)]
pub struct OverlayManager {
    gdiplus_token: usize,
    class_registered: bool,
    windows: Vec<HWND>,
}

#[cfg(windows)]
impl OverlayManager {
    pub fn new() -> Self {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: std::ptr::null(),
            SuppressBackgroundThread: FALSE,
            SuppressExternalCodecs: FALSE,
        };
        unsafe {
            let _ = GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        }
        Self {
            gdiplus_token: token,
            class_registered: false,
            windows: Vec::new(),
        }
    }

    pub fn show(&mut self, displays: &[WinDisplay], config: &AppConfig) -> (Vec<u32>, bool) {
        self.hide_all();
        self.ensure_class_registered();

        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_w = wide(OVERLAY_CLASS);
        let title_w = wide("Veil");

        let mut hwnd_ids = Vec::with_capacity(displays.len());
        let mut all_capture_excluded = true;

        for display in displays {
            let mut image: *mut GpImage = std::ptr::null_mut();
            let mut img_w = 0u32;
            let mut img_h = 0u32;

            if config.mode == VeilMode::Stealth
                && config.stealth_style == StealthStyle::Wallpaper
                && !config.stealth_wallpaper_path.is_empty()
            {
                let path_w = wide(&config.stealth_wallpaper_path);
                unsafe {
                    if GdipLoadImageFromFile(path_w.as_ptr(), &mut image) == 0 && !image.is_null() {
                        let _ = GdipGetImageWidth(image, &mut img_w);
                        let _ = GdipGetImageHeight(image, &mut img_h);
                    }
                }
            }

            let state = Box::new(OverlayPaintState {
                config: config.clone(),
                image,
                image_w: img_w,
                image_h: img_h,
            });
            let state_ptr = Box::into_raw(state);

            unsafe {
                let hwnd = CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOPMOST
                        | WS_EX_TOOLWINDOW,
                    class_w.as_ptr(),
                    title_w.as_ptr(),
                    WS_POPUP,
                    display.rect.left,
                    display.rect.top,
                    display.rect.width(),
                    display.rect.height(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null_mut(),
                );

                if hwnd.is_null() {
                    drop(Box::from_raw(state_ptr));
                    continue;
                }

                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

                // Exclude from all Windows compositor screen-capture APIs (BitBlt, DXGI, WGC, OBS, RustDesk)
                if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) == 0 {
                    all_capture_excluded = false;
                }
                let _ = SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);

                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    display.rect.left,
                    display.rect.top,
                    display.rect.width(),
                    display.rect.height(),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                UpdateWindow(hwnd);

                if config.mode == VeilMode::Stealth
                    && (config.stealth_style == StealthStyle::Clock || config.stealth_show_clock)
                {
                    SetTimer(hwnd, CLOCK_TIMER_ID, 1000, std::ptr::null());
                }

                self.windows.push(hwnd);
                hwnd_ids.push(hwnd as usize as u32);
            }
        }

        (hwnd_ids, all_capture_excluded)
    }

    pub fn hide_all(&mut self) {
        for hwnd in self.windows.drain(..) {
            unsafe {
                KillTimer(hwnd, CLOCK_TIMER_ID);
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayPaintState;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                DestroyWindow(hwnd);
            }
        }
    }

    fn ensure_class_registered(&mut self) {
        if self.class_registered {
            return;
        }
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let class_w = wide(OVERLAY_CLASS);
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as UINT,
                style: 0,
                lpfnWndProc: Some(overlay_wnd_proc),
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
        }
        self.class_registered = true;
    }
}

#[cfg(windows)]
impl Drop for OverlayManager {
    fn drop(&mut self) {
        self.hide_all();
        if self.gdiplus_token != 0 {
            unsafe {
                GdiplusShutdown(self.gdiplus_token);
            }
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT,
        WM_ERASEBKGND => 1,
        WM_TIMER if wparam == CLOCK_TIMER_ID => {
            InvalidateRect(hwnd, std::ptr::null(), FALSE);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);

            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const OverlayPaintState;
            if let Some(state) = state_ptr.as_ref() {
                paint_overlay(hdc, &rc, state);
            } else {
                let brush = CreateSolidBrush(rgb(0, 0, 0));
                FillRect(hdc, &rc, brush);
                DeleteObject(brush as HGDIOBJ);
            }

            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(windows)]
unsafe fn paint_overlay(hdc: HDC, rc: &RECT, state: &OverlayPaintState) {
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let cfg = &state.config;

    // 1. Base background fill
    let (br, bg, bb) = match cfg.mode {
        VeilMode::PureBlack => (0u8, 0u8, 0u8),
        VeilMode::Stealth => match cfg.stealth_style {
            StealthStyle::SolidColor => parse_hex_rgb(&cfg.stealth_solid_color),
            StealthStyle::Clock => (9, 11, 16),
            StealthStyle::Wallpaper => (9, 11, 16),
        },
    };
    let bg_brush = CreateSolidBrush(rgb(br, bg, bb));
    FillRect(hdc, rc, bg_brush);
    DeleteObject(bg_brush as HGDIOBJ);

    if cfg.mode == VeilMode::PureBlack {
        return;
    }

    // 2. Wallpaper image + optional dim scrim via GDI+
    if cfg.stealth_style == StealthStyle::Wallpaper && !state.image.is_null() {
        let mut graphics: *mut GpGraphics = std::ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut graphics) == 0 && !graphics.is_null() {
            let _ = GdipSetInterpolationMode(graphics, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
            let (dx, dy, dw, dh) = compute_wallpaper_rect(
                state.image_w,
                state.image_h,
                w,
                h,
                cfg.stealth_wallpaper_fit,
            );
            let _ = GdipDrawImageRectI(graphics, state.image, dx, dy, dw, dh);

            let alpha = (cfg.stealth_dim_opacity.clamp(0.0, 0.95) * 255.0).round() as u8;
            if alpha > 0 {
                let mut scrim: *mut GpSolidFill = std::ptr::null_mut();
                if GdipCreateSolidFill(argb(alpha, 0, 0, 0), &mut scrim) == 0 && !scrim.is_null() {
                    let _ = GdipFillRectangleI(graphics, scrim, 0, 0, w, h);
                    let _ = GdipDeleteBrush(scrim);
                }
            }
            let _ = GdipDeleteGraphics(graphics);
        }
    }

    // 3. Minimal clock and/or custom caption
    let show_clock = cfg.stealth_style == StealthStyle::Clock || cfg.stealth_show_clock;
    let caption = cfg.stealth_caption.trim();
    if !show_clock && caption.is_empty() {
        return;
    }

    SetBkMode(hdc, TRANSPARENT);
    let font_face = wide("Segoe UI");

    let center_y = h / 2;
    let scale = (h as f32 / 1080.0).clamp(0.75, 2.5);
    let px = |v: i32| ((v as f32) * scale).round() as i32;

    if show_clock {
        let mut st = SYSTEMTIME::default();
        GetLocalTime(&mut st);
        let time_str = format!("{:02}:{:02}", st.wHour, st.wMinute);
        let date_str = if crate::l10n::is_chinese() {
            format!(
                "{}月{}日 {}",
                st.wMonth,
                st.wDay,
                weekday_zh(st.wDayOfWeek)
            )
        } else {
            format!(
                "{}, {} {}",
                weekday_en(st.wDayOfWeek),
                month_en(st.wMonth),
                st.wDay
            )
        };

        let clock_font = CreateFontW(
            -px(112),
            0,
            0,
            0,
            FW_LIGHT,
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
        let old_font = SelectObject(hdc, clock_font as HGDIOBJ);
        SetTextColor(hdc, rgb(240, 242, 248));
        let mut time_rc = RECT {
            left: 0,
            top: center_y - px(90),
            right: w,
            bottom: center_y + px(30),
        };
        let time_w = wide(&time_str);
        DrawTextW(
            hdc,
            time_w.as_ptr(),
            -1,
            &mut time_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
        DeleteObject(clock_font as HGDIOBJ);

        let date_font = CreateFontW(
            -px(24),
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
        let old_font = SelectObject(hdc, date_font as HGDIOBJ);
        SetTextColor(hdc, rgb(180, 188, 204));
        let mut date_rc = RECT {
            left: 0,
            top: center_y + px(34),
            right: w,
            bottom: center_y + px(74),
        };
        let date_w = wide(&date_str);
        DrawTextW(
            hdc,
            date_w.as_ptr(),
            -1,
            &mut date_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
        DeleteObject(date_font as HGDIOBJ);
    }

    if !caption.is_empty() {
        let cap_font = CreateFontW(
            -px(20),
            0,
            0,
            0,
            FW_SEMIBOLD,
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
        let old_font = SelectObject(hdc, cap_font as HGDIOBJ);
        SetTextColor(hdc, rgb(206, 214, 226));
        let top = if show_clock {
            center_y + px(92)
        } else {
            center_y - px(20)
        };
        let pad_x = px(48);
        let mut cap_rc = RECT {
            left: pad_x,
            top,
            right: w - pad_x,
            bottom: top + px(40),
        };
        let cap_w = wide(caption);
        DrawTextW(
            hdc,
            cap_w.as_ptr(),
            -1,
            &mut cap_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
        DeleteObject(cap_font as HGDIOBJ);
    }
}

#[cfg(windows)]
fn weekday_zh(dow: u16) -> &'static str {
    match dow {
        0 => "星期日",
        1 => "星期一",
        2 => "星期二",
        3 => "星期三",
        4 => "星期四",
        5 => "星期五",
        6 => "星期六",
        _ => "",
    }
}

#[cfg(windows)]
fn weekday_en(dow: u16) -> &'static str {
    match dow {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "",
    }
}

#[cfg(windows)]
fn month_en(month: u16) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}
