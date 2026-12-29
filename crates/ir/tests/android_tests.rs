use ir::android::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

#[test]
fn stage38_package_identity_renderer_permissions_and_keystore_guidance() {
    assert_eq!(
        validate_package_id("com.triadia.mygame").unwrap(),
        "com.triadia.mygame"
    );
    assert!(validate_package_id("com").is_err());
    assert!(validate_package_id("com.Example.bad").is_err());
    assert!(validate_package_id("com.1bad.game").is_err());
    assert!(validate_package_id("com.example.class").is_err());
    assert!(validate_package_id("").is_err());
    assert!(validate_version_name("1.0.0").is_ok());
    assert!(validate_version_name("v1").is_err());
    let mut p = slice_project("proj-s38-ir", "بازی من", "My Game");
    let suggested = suggest_package_id(&p);
    assert!(validate_package_id(&suggested).is_ok(), "{suggested}");
    assert!(suggested.starts_with("com."));
    // Permissions strictly follow features: no extras, no network.
    let perms = android_permission_flags(&p);
    assert!(!perms["internet"] && !perms["camera"] && !perms["record_audio"]);
    assert!(!perms["vibrate"]);
    assert!(android_permissions(&p).is_empty());
    p.touch = ir::touch::build_touch_preset(&p, "joystick_buttons", "auto", false);
    p.touch.haptics = true;
    let flags = android_permission_flags(&p);
    assert!(flags["vibrate"]);
    assert!(!flags["internet"] && !flags["camera"] && !flags["record_audio"]);
    let list = android_permissions(&p);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "android.permission.VIBRATE");
    // Renderer guidance per preset.
    assert_eq!(
        renderer_guidance(Preset::Weak).renderer_method,
        "gl_compatibility"
    );
    assert_eq!(
        renderer_guidance(Preset::Balanced).renderer_method,
        "mobile"
    );
    assert_eq!(
        renderer_guidance(Preset::Ultra).renderer_method,
        "forward_plus"
    );
    assert!(renderer_guidance(Preset::Weak).weak_safe);
    assert!(!renderer_guidance(Preset::Ultra).weak_safe);
    // Keystore guidance carries backup warning and release env mode.
    let test = keystore_guidance(false);
    assert_eq!(test.mode, "test_debug");
    assert!(test.backup_warning_en.contains("lose"));
    assert!(test
        .steps_en
        .iter()
        .any(|s| s.contains("never writes them")));
    let rel = keystore_guidance(true);
    assert_eq!(rel.mode, "release_env");
    assert!(rel.release_configured);
    // Failure catalogue covers representative raw logs.
    for (log, code) in [
        (
            "JAVA_HOME is not set; java: not found",
            "JDK_MISSING_OR_WRONG",
        ),
        (
            "Android SDK not found: platforms/android-36 missing",
            "ANDROID_SDK_MISSING",
        ),
        (
            "apksigner not found in build-tools",
            "ANDROID_BUILD_TOOLS_MISSING",
        ),
        ("keystore password incorrect", "KEYSTORE_FAILED"),
        (
            "gradle build failed while creating .aab bundle",
            "GRADLE_BUILD_FAILED",
        ),
        ("export template version mismatch", "TEMPLATE_MISMATCH"),
        ("package/unique_name invalid", "PACKAGE_ID_INVALID"),
        ("apksigner verify signature failed", "APK_VERIFY_FAILED"),
        ("No space left on device", "DISK_SPACE_LOW"),
    ] {
        let f = classify_android_failure(log).unwrap_or_else(|| panic!("no match for {log}"));
        assert_eq!(f.code, code, "{log}");
        assert!(!f.fix_fa.is_empty() && !f.fix_en.is_empty());
    }
    assert!(classify_android_failure("all good, nothing failed").is_none());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn property_random_project_metadata_yields_valid_package_id(
        name_fa in ".*",
        name_en in "[a-zA-Z0-9 _-]{0,30}",
        creator in "[a-zA-Z0-9 _-]{0,20}",
        haptics in any::<bool>(),
    ) {
        let mut p = slice_project("proj-s38-prop", &name_fa, &name_en);
        if !creator.trim().is_empty() {
            p.meta.creator_corner.insert("name".into(), creator);
        }
        p.touch = ir::touch::build_touch_preset(&p, "twin_stick", "auto", false);
        p.touch.haptics = haptics;
        let id = suggest_package_id(&p);
        prop_assert!(validate_package_id(&id).is_ok(), "invalid suggested id {id}");
        prop_assert_eq!(suggest_package_id(&p), id.clone());
        let flags = android_permission_flags(&p);
        prop_assert_eq!(flags.get("vibrate").copied(), Some(haptics));
        prop_assert_eq!(flags.get("internet").copied(), Some(false));
        prop_assert_eq!(flags.get("camera").copied(), Some(false));
        prop_assert_eq!(flags.get("record_audio").copied(), Some(false));
        prop_assert_eq!(flags.get("read_external_storage").copied(), Some(false));
        let perms = android_permissions(&p);
        prop_assert_eq!(perms.len(), if haptics { 1 } else { 0 });
    }

    #[test]
    fn property_validate_package_id_never_panics_and_accepts_output(raw in ".{0,80}") {
        if let Ok(id) = validate_package_id(&raw) {
            prop_assert!(validate_package_id(&id).is_ok());
            prop_assert!(id.split('.').count() >= 2);
        }
    }
}
