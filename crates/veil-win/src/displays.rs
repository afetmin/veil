//! Multi-monitor enumeration and wallpaper aspect-fit geometry.

use veil_core::WallpaperFit;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl DisplayRect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

#[derive(Debug, Clone)]
pub struct WinDisplay {
    pub id: String,
    pub numeric_id: u32,
    pub hmonitor: isize,
    pub name: String,
    pub rect: DisplayRect,
    pub is_primary: bool,
}

impl WinDisplay {
    pub fn resolution_label(&self) -> String {
        format!("{} × {}", self.rect.width(), self.rect.height())
    }
}

/// Computes destination rectangle `(x, y, width, height)` for drawing an image of
/// `(img_w, img_h)` inside a screen of `(scr_w, scr_h)` under `fit`.
pub fn compute_wallpaper_rect(
    img_w: u32,
    img_h: u32,
    scr_w: i32,
    scr_h: i32,
    fit: WallpaperFit,
) -> (i32, i32, i32, i32) {
    if img_w == 0 || img_h == 0 || scr_w <= 0 || scr_h <= 0 {
        return (0, 0, scr_w.max(0), scr_h.max(0));
    }
    let iw = img_w as f64;
    let ih = img_h as f64;
    let sw = scr_w as f64;
    let sh = scr_h as f64;

    match fit {
        WallpaperFit::Fill => {
            let scale = (sw / iw).max(sh / ih);
            let dw = (iw * scale).round() as i32;
            let dh = (ih * scale).round() as i32;
            ((scr_w - dw) / 2, (scr_h - dh) / 2, dw, dh)
        }
        WallpaperFit::Fit => {
            let scale = (sw / iw).min(sh / ih);
            let dw = (iw * scale).round() as i32;
            let dh = (ih * scale).round() as i32;
            ((scr_w - dw) / 2, (scr_h - dh) / 2, dw, dh)
        }
        WallpaperFit::Center => {
            let dw = img_w as i32;
            let dh = img_h as i32;
            ((scr_w - dw) / 2, (scr_h - dh) / 2, dw, dh)
        }
    }
}

#[cfg(windows)]
pub fn enumerate_displays() -> Vec<WinDisplay> {
    use crate::win32::*;
    use std::mem::size_of;

    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let out = &mut *(lparam as *mut Vec<WinDisplay>);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFOEXW>() as DWORD;

        if GetMonitorInfoW(hmon, &mut info) == 0 {
            return TRUE;
        }

        let dev_name = from_wide(&info.szDevice);
        let friendly = query_monitor_friendly_name(&info.szDevice).unwrap_or_else(|| {
            format!(
                "{} {}",
                crate::l10n::tr("显示器", "Display"),
                out.len() + 1
            )
        });

        let id = dev_name.trim_start_matches("\\\\.\\").to_string();
        let numeric_id = stable_hash(&id);

        out.push(WinDisplay {
            id,
            numeric_id,
            hmonitor: hmon as isize,
            name: friendly,
            rect: DisplayRect {
                left: info.rcMonitor.left,
                top: info.rcMonitor.top,
                right: info.rcMonitor.right,
                bottom: info.rcMonitor.bottom,
            },
            is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
        });
        TRUE
    }

    let mut displays: Vec<WinDisplay> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(enum_proc),
            (&mut displays as *mut Vec<WinDisplay>) as LPARAM,
        );
    }

    displays.sort_by(|a, b| {
        a.rect
            .left
            .cmp(&b.rect.left)
            .then(a.rect.top.cmp(&b.rect.top))
    });
    displays
}

#[cfg(windows)]
fn query_monitor_friendly_name(device_name: &[u16; 32]) -> Option<String> {
    use crate::win32::*;
    use std::mem::size_of;

    unsafe {
        let mut dd: DISPLAY_DEVICEW = std::mem::zeroed();
        dd.cb = size_of::<DISPLAY_DEVICEW>() as DWORD;
        if EnumDisplayDevicesW(device_name.as_ptr(), 0, &mut dd, 0) != 0 {
            let s = from_wide(&dd.DeviceString);
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn enumerate_displays() -> Vec<WinDisplay> {
    Vec::new()
}

pub fn stable_hash(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_fit_calculations() {
        // 16:9 image on ultrawide 2560x1080
        let fill = compute_wallpaper_rect(1920, 1080, 2560, 1080, WallpaperFit::Fill);
        assert_eq!(fill, (0, -180, 2560, 1440));

        let fit = compute_wallpaper_rect(1920, 1080, 2560, 1080, WallpaperFit::Fit);
        assert_eq!(fit, (320, 0, 1920, 1080));

        let center = compute_wallpaper_rect(800, 600, 1920, 1080, WallpaperFit::Center);
        assert_eq!(center, (560, 240, 800, 600));
    }
}
