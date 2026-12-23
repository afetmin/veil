//! Minimal locale helper for Windows UI (Simplified Chinese vs English).

#[cfg(windows)]
pub fn is_chinese() -> bool {
    use std::sync::OnceLock;
    static IS_ZH: OnceLock<bool> = OnceLock::new();
    *IS_ZH.get_or_init(|| unsafe { (crate::win32::GetUserDefaultUILanguage() & 0x03FF) == 0x04 })
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn is_chinese() -> bool {
    true
}

#[allow(dead_code)]
pub fn tr<'a>(zh: &'a str, en: &'a str) -> &'a str {
    if is_chinese() {
        zh
    } else {
        en
    }
}
