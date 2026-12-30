use ir::accessibility::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s48", "دسترس‌پذیری", "Accessibility");
    p.settings.preset = Preset::Balanced;
    p
}

#[test]
fn stage48_presets_contrast_checker_and_validation() {
    let p = project();
    assert_eq!(contrast_ratio("#000000", "#ffffff"), 21.0);
    assert!(contrast_ratio("#111820", "#eef4fb") >= 4.5);
    for (id, _, _, _, _, cfg) in accessibility_presets() {
        let mut proj = p.clone();
        proj.accessibility = cfg.clone();
        assert!(!proj.accessibility.is_default() || id == "standard");
        let issues = validate_accessibility(&proj);
        assert!(
            !issues.iter().any(|i| i.severity == "error"),
            "{id} invalid: {issues:?}"
        );
        let rows = accessibility_checker(&proj);
        assert_eq!(rows.len(), 7);
        for row in &rows {
            assert!(row.status == "ok" || row.status == "warn" || row.status == "fail");
        }
        let contrast_row = rows.iter().find(|r| r.id == "contrast").unwrap();
        assert_eq!(contrast_row.status, "ok");
        let report = accessibility_report(&proj);
        assert!(report["contrastRatio"].as_f64().unwrap() >= 4.5);
        assert!(
            report["subtitleCoverage"]["coverageRatio"]
                .as_f64()
                .unwrap()
                > 0.0
        );
    }
    // Seeded violations are caught.
    let mut bad = p.clone();
    bad.accessibility = AccessibilityConfig {
        ui_scale: 9.0,
        min_font_px: 2.0,
        ui_background: "#777777".into(),
        ui_text: "#888888".into(),
        subtitle_size: "giant".into(),
        subtitle_background: 5.0,
        color_filter: "invert".into(),
        flash_rate_hz: 12.0,
        flash_intensity_cap: 3.0,
        keyboard_remaps: [
            ("jump".into(), "Space".into()),
            ("run".into(), "space".into()),
        ]
        .into_iter()
        .collect(),
        subtitle_cues: vec![SubtitleCue {
            id: "".into(),
            kind: "sfx".into(),
            key: "".into(),
            text_fa: "".into(),
            text_en: "".into(),
        }],
        ..AccessibilityConfig::default()
    };
    bad.vfx.weather.enabled = true;
    bad.vfx.weather.kind = "rain".into();
    bad.vfx.weather.gameplay_hooks = vec!["audio_rain".into()];
    let issues = validate_accessibility(&bad);
    let codes: Vec<String> = issues.iter().map(|i| i.code.clone()).collect();
    for c in [
        "A11Y_UI_SCALE_RANGE",
        "A11Y_FONT_RANGE",
        "A11Y_CONTRAST_LOW",
        "A11Y_BAD_SUBTITLE_SIZE",
        "A11Y_SUBTITLE_BG_RANGE",
        "A11Y_BAD_FILTER",
        "A11Y_FLASH_RATE_HIGH",
        "A11Y_FLASH_CAP_RANGE",
        "A11Y_REMAP_DUPLICATE",
        "A11Y_BAD_SUBTITLE_CUE",
        "A11Y_SUBTITLE_COVERAGE",
        "A11Y_UNBOUND_ACTION",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c}: {codes:?}");
    }
    let rows = accessibility_checker(&bad);
    assert_eq!(
        rows.iter().find(|r| r.id == "contrast").unwrap().status,
        "fail"
    );
    assert_eq!(
        rows.iter().find(|r| r.id == "flashing").unwrap().status,
        "fail"
    );
    assert_eq!(
        rows.iter().find(|r| r.id == "ui_scale").unwrap().status,
        "fail"
    );
    // Remap with keybind from profile settings overrides.
    let mut with_profile = p.clone();
    with_profile.accessibility = accessibility_presets()[0].5.clone();
    with_profile.profile_save = ir::profiles_saves::profile_save_preset("starter_offline").unwrap();
    with_profile.profile_save.profiles[0]
        .settings
        .keybinds
        .insert("jump".into(), "J".into());
    assert_eq!(
        effective_keybinds(&with_profile, Some("player"))["jump"],
        "J"
    );
}

#[test]
fn stage48_subtitle_coverage_and_save_roundtrip() {
    let mut p = project();
    let build = ir::adventure::build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
    p.adventure = build.adventure;
    p.accessibility = accessibility_presets()[0].5.clone();
    let cov = subtitle_coverage(&p);
    assert!(cov.dialogue_lines > 0);
    assert_eq!(cov.dialogue_covered, cov.dialogue_lines);
    assert!(cov.coverage_ratio >= 1.0 || cov.missing.is_empty());
    let json = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    // Missing cue for weather audio flagged.
    p.vfx.weather.enabled = true;
    p.vfx.weather.kind = "rain".into();
    p.vfx.weather.gameplay_hooks = vec!["audio_rain".into()];
    p.accessibility.subtitle_cues.retain(|c| c.key != "rain");
    let cov = subtitle_coverage(&p);
    assert!(cov.missing.iter().any(|m| m.starts_with("weather:")));
    // Reduce motion caps.
    assert_eq!(safe_flash_rate_hz(10.0, true, 3.0), 1.0);
    assert_eq!(safe_flash_rate_hz(10.0, false, 3.0), 3.0);
    assert_eq!(safe_flash_rate_hz(2.0, false, 3.0), 2.0);
    assert_eq!(safe_flash_rate_hz(-1.0, false, 3.0), 0.0);
    assert!(safe_flash_intensity(1.0, true, 0.6) <= 0.3);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage48_random_themes_contrast_verdict_matches_ratio(
        fg in "[0-9a-f]{6}",
        bg in "[0-9a-f]{6}",
        accent in "[0-9a-f]{6}",
    ) {
        let mut p = project();
        let fg = format!("#{fg}");
        let bg = format!("#{bg}");
        let accent = format!("#{accent}");
        p.accessibility = AccessibilityConfig {
            ui_text: fg.clone(),
            ui_background: bg.clone(),
            ui_accent: accent,
            subtitle_cues: default_subtitle_cues(),
            ..AccessibilityConfig::default()
        };
        let ratio = contrast_ratio(&fg, &bg);
        let row = accessibility_checker(&p).into_iter().find(|r| r.id == "contrast").unwrap();
        prop_assert_eq!(row.status == "ok", ratio >= MIN_CONTRAST_NORMAL);
        prop_assert!((1.0..=21.0).contains(&ratio));
    }

    #[test]
    fn stage48_flash_limiter_caps_random_effect_parameters(
        requested in 0.0f64..200.0,
        reduce in any::<bool>(),
        cap in 0.1f64..10.0,
    ) {
        let out = safe_flash_rate_hz(requested, reduce, cap);
        prop_assert!(out <= MAX_FLASH_HZ + 1e-9);
        prop_assert!(out <= cap + 1e-9);
        if reduce { prop_assert!(out <= 1.0 + 1e-9); }
        prop_assert!(out >= 0.0);
        let inten = safe_flash_intensity(requested / 100.0, reduce, cap.min(1.0));
        prop_assert!((0.0..=1.0).contains(&inten));
    }

    #[test]
    fn stage48_remap_fuzz_no_action_left_unbound_without_warning(
        masked in prop::collection::vec(any::<bool>(), 9),
    ) {
        let mut p = project();
        let actions = remap_actions(&p);
        let mut remaps = std::collections::BTreeMap::new();
        for (i, action) in actions.iter().enumerate() {
            if masked.get(i).copied().unwrap_or(false) {
                remaps.insert(action.clone(), format!("Key{}", i + 1));
            }
        }
        p.accessibility = AccessibilityConfig {
            keyboard_remaps: remaps,
            subtitle_cues: default_subtitle_cues(),
            ..AccessibilityConfig::default()
        };
        let issues = validate_accessibility(&p);
        let unbound_warnings: Vec<_> = issues.iter().filter(|i| i.code == "A11Y_UNBOUND_ACTION").collect();
        let expected_unbound = actions
            .iter()
            .filter(|a| !p.accessibility.keyboard_remaps.contains_key(*a) && !p.settings.input.get(*a).map(|k| !k.is_empty()).unwrap_or(false))
            .count();
        prop_assert_eq!(unbound_warnings.len(), expected_unbound);
    }
}
