use super::{
    apply_patch, decode_obf_hex, runtime_or_embedded_obf, AppSettings, SettingsPatch,
    UploadPlacement,
};

#[test]
fn has_the_expected_defaults() {
    let s = AppSettings::default();
    assert_eq!(s.drive_letter, "V");
    assert!(s.zero_bit_export);
    assert_eq!(s.cache_bytes, 512 * 1024 * 1024);
    assert_eq!(s.default_account_id, None);
    assert!(!s.onboarded);
    assert!(!s.intro_seen);
    assert_eq!(s.upload_placement, UploadPlacement::MostFree);
    assert!(s.launch_at_startup);
    assert!(s.auto_mount_on_launch);
}

#[test]
fn an_empty_patch_changes_nothing() {
    let patched = apply_patch(AppSettings::default(), SettingsPatch::default());
    assert_eq!(
        serde_json::to_value(patched).unwrap(),
        serde_json::to_value(AppSettings::default()).unwrap()
    );
}

#[test]
fn a_patch_overrides_the_given_fields() {
    let patch = SettingsPatch {
        zero_bit_export: Some(false),
        cache_bytes: Some(1024),
        default_account_id: Some(Some("account-a".into())),
        onboarded: Some(true),
        intro_seen: Some(true),
        upload_placement: Some(UploadPlacement::Ask),
        launch_at_startup: Some(false),
        auto_mount_on_launch: Some(false),
        ..Default::default()
    };
    let s = apply_patch(AppSettings::default(), patch);
    assert!(!s.zero_bit_export);
    assert_eq!(s.cache_bytes, 1024);
    assert_eq!(s.default_account_id.as_deref(), Some("account-a"));
    assert!(s.onboarded);
    assert!(s.intro_seen);
    assert_eq!(s.upload_placement, UploadPlacement::Ask);
    assert!(!s.launch_at_startup);
    assert!(!s.auto_mount_on_launch);
}

#[test]
fn a_patch_can_clear_the_default_account() {
    let current = AppSettings {
        default_account_id: Some("account-a".into()),
        ..Default::default()
    };
    let patch = SettingsPatch {
        default_account_id: Some(None),
        ..Default::default()
    };
    assert_eq!(apply_patch(current, patch).default_account_id, None);
}

#[test]
fn normalizes_the_drive_letter() {
    for (input, expected) in [("x", "X"), ("z:\\", "Z"), ("", "V")] {
        let patch = SettingsPatch {
            drive_letter: Some(input.into()),
            ..Default::default()
        };
        let s = apply_patch(AppSettings::default(), patch);
        assert_eq!(s.drive_letter, expected, "input: {input:?}");
    }
}

#[test]
fn fills_defaults_for_fields_missing_from_older_settings() {
    let raw = r#"{
        "drive_letter": "S",
        "zero_bit_export": false,
        "cache_bytes": 10,
        "default_account_id": null,
        "onboarded": true
    }"#;
    let s: AppSettings = serde_json::from_str(raw).unwrap();
    assert_eq!(s.drive_letter, "S");
    assert!(!s.intro_seen);
    assert_eq!(s.upload_placement, UploadPlacement::MostFree);
    assert!(s.launch_at_startup);
    assert!(s.auto_mount_on_launch);
}

#[test]
fn rejects_invalid_settings_json() {
    assert!(serde_json::from_str::<AppSettings>("not json").is_err());
    assert!(serde_json::from_str::<AppSettings>("{}").is_err());
}

#[test]
fn rejects_malformed_embedded_values() {
    assert_eq!(decode_obf_hex("abc"), None);
    assert_eq!(decode_obf_hex("zz"), None);
    assert_eq!(runtime_or_embedded_obf("STORBYTE_TEST_UNSET_KEY", None), "");
}
