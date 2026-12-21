//! Core state machine, atomic config persistence, crash recovery, and Agent runtime metadata.

use crate::config::AppConfig;
use crate::json::{self, JsonValue};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct VeilEngine {
    base_dir: PathBuf,
    config: AppConfig,
    active: bool,
    escape_timestamps: Vec<u64>,
}

impl VeilEngine {
    pub fn new() -> Self {
        let base_dir = default_config_dir();
        Self::with_dir(base_dir)
    }

    pub fn with_dir(base_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&base_dir);
        let config_path = base_dir.join("config.json");
        let config = fs::read_to_string(&config_path)
            .ok()
            .and_then(|raw| AppConfig::from_json_str(&raw).ok())
            .unwrap_or_default();

        let engine = Self {
            base_dir,
            config,
            active: false,
            escape_timestamps: Vec::with_capacity(4),
        };

        // Ensure config file exists on first launch.
        if !config_path.exists() {
            let _ = engine.save_config();
        }
        // Write initial inactive runtime state so Agents can always discover runtime.json.
        let _ = engine.write_runtime_state(false, engine.config.mode.as_str(), &[], &[]);
        engine
    }

    pub fn config_path(&self) -> PathBuf {
        self.base_dir.join("config.json")
    }

    pub fn runtime_path(&self) -> PathBuf {
        self.base_dir.join("runtime.json")
    }

    pub fn recovery_path(&self) -> PathBuf {
        self.base_dir.join("recovery.json")
    }

    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: AppConfig) -> Result<(), String> {
        self.config = config;
        self.save_config()
    }

    pub fn set_config_json(&mut self, raw: &str) -> Result<(), String> {
        let parsed = AppConfig::from_json_str(raw)?;
        self.set_config(parsed)
    }

    pub fn save_config(&self) -> Result<(), String> {
        atomic_write(&self.config_path(), &self.config.to_json_pretty())
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        if !active {
            self.escape_timestamps.clear();
        }
    }

    /// Exports live overlay window IDs and veiled display IDs to `~/.config/veil/runtime.json`.
    ///
    /// On macOS 15+, ScreenCaptureKit ignores legacy `NSWindow.sharingType = .none`, so an
    /// AI Agent's capture layer can read `overlay_window_ids` from this file and pass them
    /// directly into `SCContentFilter(display:excludingWindows:)`.
    pub fn write_runtime_state(
        &self,
        active: bool,
        mode: &str,
        display_ids: &[u32],
        overlay_window_ids: &[u32],
    ) -> Result<(), String> {
        let mut m = BTreeMap::new();
        m.insert("active".into(), JsonValue::Bool(active));
        m.insert("mode".into(), JsonValue::String(mode.to_string()));
        m.insert(
            "pid".into(),
            JsonValue::Number(std::process::id() as f64),
        );
        m.insert(
            "updated_at_ms".into(),
            JsonValue::Number(now_millis() as f64),
        );
        m.insert(
            "veiled_display_ids".into(),
            JsonValue::Array(
                display_ids
                    .iter()
                    .map(|id| JsonValue::Number(*id as f64))
                    .collect(),
            ),
        );
        m.insert(
            "overlay_window_ids".into(),
            JsonValue::Array(
                overlay_window_ids
                    .iter()
                    .map(|id| JsonValue::Number(*id as f64))
                    .collect(),
            ),
        );
        atomic_write(
            &self.runtime_path(),
            &JsonValue::Object(m).to_json_string_pretty(),
        )
    }

    /// Checks whether a previous session crashed while hardware Gamma/DDC was active.
    pub fn has_pending_recovery(&self) -> bool {
        let path = self.recovery_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return false;
        };
        json::parse(&raw)
            .ok()
            .and_then(|v| v.as_object().and_then(|o| o.get("dirty")?.as_bool()))
            .unwrap_or(false)
    }

    /// Marks displays as hardware-veiled on disk so a relaunch restores them if killed.
    pub fn mark_recovery_active(&self, display_ids: &[u32]) -> Result<(), String> {
        let mut m = BTreeMap::new();
        m.insert("dirty".into(), JsonValue::Bool(true));
        m.insert(
            "display_ids".into(),
            JsonValue::Array(
                display_ids
                    .iter()
                    .map(|id| JsonValue::Number(*id as f64))
                    .collect(),
            ),
        );
        m.insert(
            "marked_at_ms".into(),
            JsonValue::Number(now_millis() as f64),
        );
        atomic_write(
            &self.recovery_path(),
            &JsonValue::Object(m).to_json_string_pretty(),
        )
    }

    pub fn clear_recovery(&self) -> Result<(), String> {
        let path = self.recovery_path();
        if path.exists() {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Emergency triple-Esc safety valve: pressing physical Escape 3 times within 1.2s
    /// ALWAYS restores all screens regardless of wake configuration.
    pub fn register_escape_press(&mut self, timestamp_ms: u64) -> bool {
        const WINDOW_MS: u64 = 1200;
        self.escape_timestamps
            .retain(|&ts| timestamp_ms.saturating_sub(ts) <= WINDOW_MS);
        self.escape_timestamps.push(timestamp_ms);
        if self.escape_timestamps.len() >= 3 {
            self.escape_timestamps.clear();
            true
        } else {
            false
        }
    }

    pub fn reset_escape_counter(&mut self) {
        self.escape_timestamps.clear();
    }
}

impl Default for VeilEngine {
    fn default() -> Self {
        Self::new()
    }
}

pub fn default_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Veil");
        }
        if let Ok(home) = std::env::var("USERPROFILE") {
            return PathBuf::from(home).join(".config").join("veil");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("veil");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("veil");
        }
    }
    PathBuf::from(".veil")
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content.as_bytes()).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }
    if let Err(err) = fs::rename(&tmp, path) {
        // Fallback if cross-device or locked briefly on Windows
        let _ = fs::remove_file(&tmp);
        fs::write(path, content.as_bytes()).map_err(|_| err.to_string())?;
    }
    Ok(())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
