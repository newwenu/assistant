mod common;

use assistant_config::constant::CONF_SUBDIR;
use assistant_config::orb_conf::OrbConf;
use common::conf_path;

#[test]
fn new_returns_valid_and_matches_default() {
    let conf = OrbConf::new();
    assert!(!conf.click_through);
    assert!(conf.always_on_top);
    assert_eq!(conf.opacity_percent, 100);
    assert_eq!(conf.idle_opacity_percent, 85);
    assert_eq!(conf.hover_delay_ms, 0);
    assert!(conf.position_x.is_none());
    assert!(conf.position_y.is_none());
    assert!(conf.validate().is_ok());

    let default = OrbConf::default();
    assert_eq!(conf.opacity_percent, default.opacity_percent);
    assert_eq!(conf.idle_opacity_percent, default.idle_opacity_percent);
}

#[test]
fn validate_bounds_boundary_values() {
    let mut conf = OrbConf::new();
    conf.opacity_percent = 9;
    assert!(conf.validate().is_err());
    conf.opacity_percent = 10;
    assert!(conf.validate().is_ok());
    conf.opacity_percent = 101;
    assert!(conf.validate().is_err());

    let mut conf = OrbConf::new();
    conf.hover_delay_ms = 5001;
    assert!(conf.validate().is_err());
    conf.hover_delay_ms = 5000;
    assert!(conf.validate().is_ok());

    let mut conf = OrbConf::new();
    conf.idle_opacity_percent = 9;
    assert!(conf.validate().is_err());
    conf.idle_opacity_percent = 10;
    assert!(conf.validate().is_ok());
    conf.idle_opacity_percent = 101;
    assert!(conf.validate().is_err());
}

#[test]
fn serialize_deserialize_roundtrip() {
    let original = OrbConf::new();
    let json = serde_json::to_string(&original).unwrap();
    let restored: OrbConf = serde_json::from_str(&json).unwrap();

    assert_eq!(original.opacity_percent, restored.opacity_percent);
    assert_eq!(original.idle_opacity_percent, restored.idle_opacity_percent);
    assert_eq!(original.position_x, restored.position_x);
    assert_eq!(original.position_y, restored.position_y);
}

#[test]
fn deserialize_missing_positional_fields() {
    let json = r#"{
        "click_through": false,
        "always_on_top": true,
        "opacity_percent": 100,
        "hide_on_pointer_hover": false,
        "hover_delay_ms": 0
    }"#;
    let conf: OrbConf = serde_json::from_str(json).unwrap();

    assert!(conf.position_x.is_none());
    assert!(conf.position_y.is_none());
    assert_eq!(conf.idle_opacity_percent, 85);
}

#[test]
fn get_conf_path_under_app_dir() {
    let dir = OrbConf::get_conf_dir().unwrap();
    let path = OrbConf::get_conf_path().unwrap();
    assert!(dir.to_string_lossy().contains("com.assistant"));
    assert!(dir.ends_with(CONF_SUBDIR), "配置目录以 config/ 收尾（I91）");
    assert!(path.starts_with(&dir));
    assert!(path.to_string_lossy().ends_with("orb-config.json"));
}

#[test]
fn load_from_creates_default_when_missing() {
    let (_dir, path) = conf_path("orb-config.json");
    let conf = OrbConf::load_from(&path).unwrap();
    assert_eq!(conf.opacity_percent, 100);
    assert!(path.exists());
}

#[test]
fn save_to_and_load_from_roundtrip() {
    let (_dir, path) = conf_path("orb-config.json");
    let mut conf = OrbConf::new();
    conf.opacity_percent = 80;
    conf.position_x = Some(100);
    conf.position_y = Some(200);

    conf.save_to(&path).unwrap();
    let loaded = OrbConf::load_from(&path).unwrap();

    assert_eq!(loaded.opacity_percent, 80);
    assert_eq!(loaded.position_x, Some(100));
    assert_eq!(loaded.position_y, Some(200));
}

#[test]
fn load_from_falls_back_on_corrupt_file() {
    let (_dir, path) = conf_path("orb-config.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"broken json").unwrap();

    let loaded = OrbConf::load_from(&path).unwrap();
    assert_eq!(loaded.opacity_percent, 100);
}

#[test]
fn load_from_recovers_from_temp_file() {
    let (_dir, path) = conf_path("orb-config.json");
    let conf = OrbConf::new();
    conf.save_to(&path).unwrap();

    let temp = path.with_extension("tmp");
    let mut modified = conf.clone();
    modified.opacity_percent = 80;
    let json = serde_json::to_string_pretty(&modified).unwrap();
    std::fs::write(&temp, json.as_bytes()).unwrap();

    let loaded = OrbConf::load_from(&path).unwrap();
    assert_eq!(loaded.opacity_percent, 80);
    assert!(!temp.exists());
}

#[test]
fn amend_single_field() {
    let conf = OrbConf::new();
    let patch = serde_json::json!({ "hover_delay_ms": 300 });
    let merged = conf.amend(patch).unwrap();
    assert_eq!(merged.hover_delay_ms, 300);
    assert_eq!(merged.opacity_percent, 100);
    assert!(!merged.click_through);
}

#[test]
fn amend_preserves_unpatched_fields() {
    let mut conf = OrbConf::new();
    conf.opacity_percent = 50;
    conf.position_x = Some(100);
    let patch = serde_json::json!({ "click_through": true });
    let merged = conf.amend(patch).unwrap();
    assert!(merged.click_through);
    assert_eq!(merged.opacity_percent, 50);
    assert_eq!(merged.position_x, Some(100));
}

#[test]
fn amend_type_mismatch_returns_error() {
    let conf = OrbConf::new();
    let patch = serde_json::json!({ "opacity_percent": "not_a_number" });
    assert!(conf.amend(patch).is_err());
}

#[test]
fn ball_window_logical_falls_back_to_square() {
    let conf = OrbConf::new();
    assert_eq!(conf.ball_window_logical(), (88, 88));
}

#[test]
fn ball_window_logical_uses_valid_pair() {
    let mut conf = OrbConf::new();
    conf.ball_width = Some(68);
    conf.ball_height = Some(84);
    assert_eq!(conf.ball_window_logical(), (72, 88));
}

#[test]
fn ball_window_logical_rejects_half_pair_and_out_of_range() {
    let mut conf = OrbConf::new();
    conf.ball_width = Some(68);
    assert_eq!(conf.ball_window_logical(), (88, 88));

    let mut conf = OrbConf::new();
    conf.ball_width = Some(23);
    conf.ball_height = Some(84);
    assert_eq!(conf.ball_window_logical(), (88, 88));

    let mut conf = OrbConf::new();
    conf.ball_width = Some(85);
    conf.ball_height = Some(84);
    assert_eq!(conf.ball_window_logical(), (88, 88));
}

#[test]
fn ball_size_roundtrip_and_defaults() {
    let mut conf = OrbConf::new();
    conf.ball_width = Some(68);
    conf.ball_height = Some(84);
    let json = serde_json::to_string(&conf).unwrap();
    let restored: OrbConf = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.ball_width, Some(68));
    assert_eq!(restored.ball_height, Some(84));

    let json = r#"{
        "click_through": false,
        "always_on_top": true,
        "opacity_percent": 100,
        "hide_on_pointer_hover": false,
        "hover_delay_ms": 0
    }"#;
    let legacy: OrbConf = serde_json::from_str(json).unwrap();
    assert!(legacy.ball_width.is_none());
    assert!(legacy.ball_height.is_none());
}

#[cfg(feature = "slow-tests")]
mod property {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn validate_opacity_bounds(opacity in 0u8..120) {
            let mut conf = OrbConf::new();
            conf.opacity_percent = opacity;
            assert_eq!(conf.validate().is_ok(), (10..=100).contains(&opacity));
        }

        #[test]
        fn validate_hover_delay_bounds(delay in 0u64..6000) {
            let mut conf = OrbConf::new();
            conf.hover_delay_ms = delay;
            assert_eq!(conf.validate().is_ok(), delay <= 5000);
        }

        #[test]
        fn validate_idle_opacity_bounds(idle_opacity in 0u8..120) {
            let mut conf = OrbConf::new();
            conf.idle_opacity_percent = idle_opacity;
            assert_eq!(conf.validate().is_ok(), (10..=100).contains(&idle_opacity));
        }

        #[test]
        fn serde_roundtrip_preserves_validate(
            opacity in 10u8..100,
            delay in 0u64..5000,
            idle_opacity in 10u8..100,
        ) {
            let mut conf = OrbConf::new();
            conf.opacity_percent = opacity;
            conf.hover_delay_ms = delay;
            conf.idle_opacity_percent = idle_opacity;
            let json = serde_json::to_string(&conf).unwrap();
            let decoded: OrbConf = serde_json::from_str(&json).unwrap();
            assert!(decoded.validate().is_ok());
            assert_eq!(conf.validate().is_ok(), decoded.validate().is_ok());
        }
    }
}
