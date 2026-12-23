//! Shared configuration model for Veil across macOS and Windows.

use crate::json::{self, JsonValue};
use std::collections::BTreeMap;

/// How the physical screen is concealed.
///
/// - `PureBlack`: On macOS, zeroes hardware Gamma LUT (+ optional DDC backlight dim)
///   like Umbra — invisible to all screen capture & Agent APIs, zero window overlay.
///   On Windows, uses a pure-black `WDA_EXCLUDEFROMCAPTURE` click-through layer (+ optional DDC).
/// - `Stealth`: Renders a customizable stealth overlay (wallpaper image, minimal clock,
///   solid color, or custom caption) that passes through mouse/keyboard events to the
///   real apps underneath and excludes itself from capture (natively via
///   `WDA_EXCLUDEFROMCAPTURE` on Windows; via `sharingType = .none` + exported
///   `CGWindowID`s in `runtime.json` for `ScreenCaptureKit` `SCContentFilter` on macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VeilMode {
    PureBlack,
    Stealth,
}

impl VeilMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            VeilMode::PureBlack => "pure_black",
            VeilMode::Stealth => "stealth",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "stealth" => VeilMode::Stealth,
            _ => VeilMode::PureBlack,
        }
    }
}

/// Visual content shown in Stealth mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealthStyle {
    Wallpaper,
    Clock,
    SolidColor,
}

impl StealthStyle {
    pub fn as_str(&self) -> &'static str {
        match self {
            StealthStyle::Wallpaper => "wallpaper",
            StealthStyle::Clock => "clock",
            StealthStyle::SolidColor => "solid_color",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "clock" => StealthStyle::Clock,
            "solid_color" => StealthStyle::SolidColor,
            _ => StealthStyle::Wallpaper,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperFit {
    Fill,
    Fit,
    Center,
}

impl WallpaperFit {
    pub fn as_str(&self) -> &'static str {
        match self {
            WallpaperFit::Fill => "fill",
            WallpaperFit::Fit => "fit",
            WallpaperFit::Center => "center",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "fit" => WallpaperFit::Fit,
            "center" => WallpaperFit::Center,
            _ => WallpaperFit::Fill,
        }
    }
}

/// How the screen wakes up from Veil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeMode {
    /// Any physical hardware key press wakes the screen (ignores synthetic Agent keystrokes).
    AnyPhysicalKey,
    /// Only the configured wake hotkey (or toggle hotkey) wakes the screen.
    SpecificKey,
}

impl WakeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            WakeMode::AnyPhysicalKey => "any_physical_key",
            WakeMode::SpecificKey => "specific_key",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "any_physical_key" => WakeMode::AnyPhysicalKey,
            _ => WakeMode::SpecificKey,
        }
    }
}

/// Which displays are affected when Veil activates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScope {
    All,
    Selected,
}

impl DisplayScope {
    pub fn as_str(&self) -> &'static str {
        match self {
            DisplayScope::All => "all",
            DisplayScope::Selected => "selected",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "selected" => DisplayScope::Selected,
            _ => DisplayScope::All,
        }
    }
}

/// Cross-platform keybinding descriptor.
///
/// Modifier bitmask (platform-neutral):
/// - bit 0 (1): Command (macOS) / Win (Windows)
/// - bit 1 (2): Option (macOS) / Alt (Windows)
/// - bit 2 (4): Control
/// - bit 3 (8): Shift
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeySpec {
    /// Platform virtual keycode (Carbon kVK_* on macOS, Win32 VK_* on Windows).
    pub key_code: u32,
    /// Platform-neutral modifier bitmask.
    pub modifiers: u32,
    /// Human-readable display label (e.g. "⌃⌥⌘B" or "Ctrl+Alt+Shift+B").
    pub label: String,
}

pub const MOD_META: u32 = 1 << 0;
pub const MOD_ALT: u32 = 1 << 1;
pub const MOD_CTRL: u32 = 1 << 2;
pub const MOD_SHIFT: u32 = 1 << 3;

impl HotkeySpec {
    pub fn default_toggle() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self {
                key_code: 0x42, // 'B'
                modifiers: MOD_CTRL | MOD_ALT | MOD_SHIFT,
                label: "Ctrl+Alt+Shift+B".to_string(),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self {
                key_code: 11, // kVK_ANSI_B
                modifiers: MOD_CTRL | MOD_ALT | MOD_META,
                label: "⌃⌥⌘B".to_string(),
            }
        }
    }

    pub fn default_wake() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self {
                key_code: 0x1B, // VK_ESCAPE
                modifiers: MOD_CTRL | MOD_ALT,
                label: "Ctrl+Alt+Esc".to_string(),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self {
                key_code: 53, // kVK_Escape
                modifiers: MOD_CTRL | MOD_ALT | MOD_META,
                label: "⌃⌥⌘⎋".to_string(),
            }
        }
    }

    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("key_code".into(), JsonValue::Number(self.key_code as f64));
        m.insert("modifiers".into(), JsonValue::Number(self.modifiers as f64));
        m.insert("label".into(), JsonValue::String(self.label.clone()));
        JsonValue::Object(m)
    }

    pub fn from_json(val: &JsonValue, fallback: Self) -> Self {
        let Some(obj) = val.as_object() else {
            return fallback;
        };
        let key_code = obj
            .get("key_code")
            .and_then(|v| v.as_u32())
            .unwrap_or(fallback.key_code);
        let modifiers = obj
            .get("modifiers")
            .and_then(|v| v.as_u32())
            .unwrap_or(fallback.modifiers);
        let label = obj
            .get("label")
            .and_then(|v| v.as_str())
            .map(String::from)
            .unwrap_or(fallback.label);
        Self {
            key_code,
            modifiers,
            label,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    pub version: u32,
    pub mode: VeilMode,
    pub display_scope: DisplayScope,
    /// Stringified display IDs (CGDirectDisplayID on macOS, device name/hash on Windows).
    pub selected_display_ids: Vec<String>,
    pub toggle_hotkey: HotkeySpec,
    pub wake_mode: WakeMode,
    /// When `wake_mode == SpecificKey`, if `true`, pressing the separate `wake_hotkey`
    /// wakes the screen (toggle_hotkey always works too).
    pub use_separate_wake_hotkey: bool,
    pub wake_hotkey: HotkeySpec,
    /// Ignore synthetic/injected keystrokes from AI Agents (SendInput / CGEventPost).
    pub ignore_injected_input: bool,
    /// Also dim physical backlight via DDC/CI in PureBlack mode when supported.
    pub ddc_dim_backlight: bool,
    /// Stealth appearance settings.
    pub stealth_style: StealthStyle,
    pub stealth_wallpaper_path: String,
    pub stealth_wallpaper_fit: WallpaperFit,
    pub stealth_solid_color: String,
    pub stealth_dim_opacity: f64,
    pub stealth_show_clock: bool,
    pub stealth_caption: String,
    /// Smooth fade duration in milliseconds for Stealth overlay.
    pub fade_duration_ms: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            mode: VeilMode::PureBlack,
            display_scope: DisplayScope::All,
            selected_display_ids: Vec::new(),
            toggle_hotkey: HotkeySpec::default_toggle(),
            wake_mode: WakeMode::SpecificKey,
            use_separate_wake_hotkey: false,
            wake_hotkey: HotkeySpec::default_wake(),
            ignore_injected_input: true,
            ddc_dim_backlight: true,
            stealth_style: StealthStyle::Wallpaper,
            stealth_wallpaper_path: String::new(),
            stealth_wallpaper_fit: WallpaperFit::Fill,
            stealth_solid_color: "#090B10".to_string(),
            stealth_dim_opacity: 0.15,
            stealth_show_clock: true,
            stealth_caption: String::new(),
            fade_duration_ms: 180,
        }
    }
}

impl AppConfig {
    pub fn to_json_value(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("version".into(), JsonValue::Number(self.version as f64));
        m.insert("mode".into(), JsonValue::String(self.mode.as_str().into()));
        m.insert(
            "display_scope".into(),
            JsonValue::String(self.display_scope.as_str().into()),
        );
        m.insert(
            "selected_display_ids".into(),
            JsonValue::Array(
                self.selected_display_ids
                    .iter()
                    .map(|s| JsonValue::String(s.clone()))
                    .collect(),
            ),
        );
        m.insert("toggle_hotkey".into(), self.toggle_hotkey.to_json());
        m.insert(
            "wake_mode".into(),
            JsonValue::String(self.wake_mode.as_str().into()),
        );
        m.insert(
            "use_separate_wake_hotkey".into(),
            JsonValue::Bool(self.use_separate_wake_hotkey),
        );
        m.insert("wake_hotkey".into(), self.wake_hotkey.to_json());
        m.insert(
            "ignore_injected_input".into(),
            JsonValue::Bool(self.ignore_injected_input),
        );
        m.insert(
            "ddc_dim_backlight".into(),
            JsonValue::Bool(self.ddc_dim_backlight),
        );
        m.insert(
            "stealth_style".into(),
            JsonValue::String(self.stealth_style.as_str().into()),
        );
        m.insert(
            "stealth_wallpaper_path".into(),
            JsonValue::String(self.stealth_wallpaper_path.clone()),
        );
        m.insert(
            "stealth_wallpaper_fit".into(),
            JsonValue::String(self.stealth_wallpaper_fit.as_str().into()),
        );
        m.insert(
            "stealth_solid_color".into(),
            JsonValue::String(self.stealth_solid_color.clone()),
        );
        m.insert(
            "stealth_dim_opacity".into(),
            JsonValue::Number(self.stealth_dim_opacity.clamp(0.0, 0.95)),
        );
        m.insert(
            "stealth_show_clock".into(),
            JsonValue::Bool(self.stealth_show_clock),
        );
        m.insert(
            "stealth_caption".into(),
            JsonValue::String(self.stealth_caption.clone()),
        );
        m.insert(
            "fade_duration_ms".into(),
            JsonValue::Number(self.fade_duration_ms as f64),
        );
        JsonValue::Object(m)
    }

    pub fn to_json_pretty(&self) -> String {
        self.to_json_value().to_json_string_pretty()
    }

    pub fn from_json_str(raw: &str) -> Result<Self, String> {
        let val = json::parse(raw).map_err(|e| e.to_string())?;
        let obj = val
            .as_object()
            .ok_or_else(|| "config root must be JSON object".to_string())?;
        let mut cfg = AppConfig::default();

        if let Some(v) = obj.get("version").and_then(|v| v.as_u32()) {
            cfg.version = v;
        }
        if let Some(v) = obj.get("mode").and_then(|v| v.as_str()) {
            cfg.mode = VeilMode::from_str_lossy(v);
        }
        if let Some(v) = obj.get("display_scope").and_then(|v| v.as_str()) {
            cfg.display_scope = DisplayScope::from_str_lossy(v);
        }
        if let Some(arr) = obj.get("selected_display_ids").and_then(|v| v.as_array()) {
            cfg.selected_display_ids = arr
                .iter()
                .filter_map(|item| item.as_str().map(String::from))
                .collect();
        }
        if let Some(v) = obj.get("toggle_hotkey") {
            cfg.toggle_hotkey = HotkeySpec::from_json(v, cfg.toggle_hotkey.clone());
        }
        if let Some(v) = obj.get("wake_mode").and_then(|v| v.as_str()) {
            cfg.wake_mode = WakeMode::from_str_lossy(v);
        }
        if let Some(v) = obj.get("use_separate_wake_hotkey").and_then(|v| v.as_bool()) {
            cfg.use_separate_wake_hotkey = v;
        }
        if let Some(v) = obj.get("wake_hotkey") {
            cfg.wake_hotkey = HotkeySpec::from_json(v, cfg.wake_hotkey.clone());
        }
        if let Some(v) = obj.get("ignore_injected_input").and_then(|v| v.as_bool()) {
            cfg.ignore_injected_input = v;
        }
        if let Some(v) = obj.get("ddc_dim_backlight").and_then(|v| v.as_bool()) {
            cfg.ddc_dim_backlight = v;
        }
        if let Some(v) = obj.get("stealth_style").and_then(|v| v.as_str()) {
            cfg.stealth_style = StealthStyle::from_str_lossy(v);
        }
        if let Some(v) = obj.get("stealth_wallpaper_path").and_then(|v| v.as_str()) {
            cfg.stealth_wallpaper_path = v.to_string();
        }
        if let Some(v) = obj.get("stealth_wallpaper_fit").and_then(|v| v.as_str()) {
            cfg.stealth_wallpaper_fit = WallpaperFit::from_str_lossy(v);
        }
        if let Some(v) = obj.get("stealth_solid_color").and_then(|v| v.as_str()) {
            cfg.stealth_solid_color = v.to_string();
        }
        if let Some(v) = obj.get("stealth_dim_opacity").and_then(|v| v.as_f64()) {
            cfg.stealth_dim_opacity = v.clamp(0.0, 0.95);
        }
        if let Some(v) = obj.get("stealth_show_clock").and_then(|v| v.as_bool()) {
            cfg.stealth_show_clock = v;
        }
        if let Some(v) = obj.get("stealth_caption").and_then(|v| v.as_str()) {
            cfg.stealth_caption = v.to_string();
        }
        if let Some(v) = obj.get("fade_duration_ms").and_then(|v| v.as_u32()) {
            cfg.fade_duration_ms = v.min(1500);
        }
        Ok(cfg)
    }

    /// Returns whether a given display ID should be veiled.
    pub fn should_veil_display(&self, display_id: &str) -> bool {
        match self.display_scope {
            DisplayScope::All => true,
            DisplayScope::Selected => self.selected_display_ids.iter().any(|id| id == display_id),
        }
    }
}

/// Parses `#RRGGBB` or `RRGGBB` into `(r, g, b)`. Defaults to obsidian `(9, 11, 16)`.
pub fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        ) {
            return (r, g, b);
        }
    }
    (9, 11, 16)
}
