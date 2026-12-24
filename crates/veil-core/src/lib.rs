pub mod config;
pub mod ffi;
pub mod json;
pub mod state;

pub use config::{
    parse_hex_rgb, AppConfig, DisplayScope, HotkeySpec, StealthStyle, VeilMode,
    WallpaperFit, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT,
};
pub use state::VeilEngine;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("veil-test-{name}-{nonce}"))
    }

    #[test]
    fn config_roundtrip_utf8_and_fields() {
        let cfg = AppConfig {
            mode: VeilMode::Stealth,
            display_scope: DisplayScope::Selected,
            selected_display_ids: vec!["69733248".into(), "DISPLAY2".into()],
            use_separate_wake_hotkey: true,
            stealth_style: StealthStyle::Wallpaper,
            stealth_wallpaper_path: "/Users/demo/壁纸/夜空.png".into(),
            stealth_caption: "系统正在后台运行 · Agent Stealth".into(),
            stealth_dim_opacity: 0.25,
            ..Default::default()
        };

        let encoded = cfg.to_json_pretty();
        let decoded = AppConfig::from_json_str(&encoded).expect("valid config json");
        assert_eq!(cfg, decoded);
        assert!(decoded.should_veil_display("69733248"));
        assert!(!decoded.should_veil_display("99999"));

        // Legacy configs containing removed wake_mode field must still parse cleanly
        let legacy = r#"{"mode":"pure_black","wake_mode":"any_physical_key"}"#;
        let legacy_cfg = AppConfig::from_json_str(legacy).expect("legacy config json");
        assert_eq!(legacy_cfg.mode, VeilMode::PureBlack);
    }

    #[test]
    fn engine_recovery_and_runtime_export() {
        let dir = temp_dir("recovery");
        let mut engine = VeilEngine::with_dir(dir.clone());
        assert!(!engine.has_pending_recovery());

        engine.mark_recovery_active(&[1, 2]).unwrap();
        assert!(engine.has_pending_recovery());

        engine
            .write_runtime_state(true, "stealth", &[1, 2], &[4091, 4092])
            .unwrap();
        let runtime_raw = fs::read_to_string(engine.runtime_path()).unwrap();
        assert!(runtime_raw.contains("4091"));
        assert!(runtime_raw.contains("\"active\": true"));

        engine.clear_recovery().unwrap();
        assert!(!engine.has_pending_recovery());

        // Triple-Esc safety valve
        assert!(!engine.register_escape_press(1000));
        assert!(!engine.register_escape_press(1400));
        assert!(engine.register_escape_press(1800));
        // Stale presses outside 1.2s window should not trigger
        assert!(!engine.register_escape_press(5000));
        assert!(!engine.register_escape_press(6500));
        assert!(!engine.register_escape_press(8000));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hex_rgb_and_json_edge_cases() {
        assert_eq!(parse_hex_rgb("#090B10"), (9, 11, 16));
        assert_eq!(parse_hex_rgb("FF8800"), (255, 136, 0));
        assert_eq!(parse_hex_rgb("invalid"), (9, 11, 16));

        let raw = r#"{"text":"line1\n\"quoted\"\\path \u4e2d\u6587 \uD83D\uDE00","nums":[-1,0,3.5],"empty":[]}"#;
        let parsed = json::parse(raw).expect("parse edge JSON");
        let obj = parsed.as_object().unwrap();
        assert_eq!(
            obj.get("text").unwrap().as_str().unwrap(),
            "line1\n\"quoted\"\\path 中文 😀"
        );
        assert!(json::parse("{bad json").is_err());
    }

    #[test]
    fn c_abi_lifecycle_and_escape_detector() {
        unsafe {
            let h = ffi::veil_create();
            assert!(!h.is_null());
            assert!(!ffi::veil_is_active(h));
            ffi::veil_set_active(h, true);
            assert!(ffi::veil_is_active(h));

            let cfg_ptr = ffi::veil_get_config_json(h);
            assert!(!cfg_ptr.is_null());
            let cfg_str = std::ffi::CStr::from_ptr(cfg_ptr).to_str().unwrap();
            assert!(cfg_str.contains("\"mode\""));
            ffi::veil_string_free(cfg_ptr);

            assert!(!ffi::veil_register_escape_press(h, 100));
            assert!(!ffi::veil_register_escape_press(h, 400));
            assert!(ffi::veil_register_escape_press(h, 700));

            ffi::veil_destroy(h);
        }
    }
}
