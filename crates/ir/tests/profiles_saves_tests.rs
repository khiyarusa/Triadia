use ir::profiles_saves::*;
use ir::types::*;
use proptest::prelude::*;
use serde_json::json;

fn project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s47", "ذخیره", "Profiles saves");
    p.settings.preset = preset;
    p
}

#[test]
fn stage47_presets_validate_report_and_privacy() {
    let p = project(Preset::Balanced);
    let presets = profile_save_presets();
    assert_eq!(presets.len(), 2);
    for pr in presets {
        let mut proj = p.clone();
        proj.profile_save = pr.config.clone();
        assert!(!pr.config.is_default());
        let issues = validate_profiles_saves(&pr.config);
        assert!(issues.is_empty(), "{} invalid: {:?}", pr.id, issues);
        assert!(!ir::has_errors(&ir::validate_project(&proj)));
        let report = profile_save_report(&proj);
        assert_eq!(report["privacy"]["telemetry"], false);
        assert!(report["saveFormat"].as_str().unwrap().contains("v2"));
        assert!(report["slotPreviews"].as_array().unwrap().len() >= 3);
        assert!(report["toastFa"].as_str().unwrap().contains("دستاورد"));
        assert!(report["toastEn"].as_str().unwrap().contains("Achievement"));
        assert!(!report["privacy"]["noteFa"].as_str().unwrap().is_empty());
    }
}

#[test]
fn stage47_validation_catches_bad_profiles_saves_achievements() {
    let mut cfg = profile_save_preset("starter_offline").unwrap();
    cfg.profiles.push(ProfileDef {
        id: "player".into(),
        name: "".into(),
        avatar: "dragon".into(),
        color: "blue".into(),
        locale: "fr".into(),
        settings: ProfileSettings {
            graphics_preset: "mega".into(),
            master_volume: 2.0,
            color_filter: "invert".into(),
            ..ProfileSettings::default()
        },
    });
    cfg.active_profile_id = "missing".into();
    cfg.achievements.push(AchievementDef {
        id: "first_score".into(),
        name_fa: String::new(),
        name_en: String::new(),
        description_fa: String::new(),
        description_en: String::new(),
        icon: "x".into(),
        trigger_kind: "magic".into(),
        trigger_key: String::new(),
        threshold: -1.0,
        hidden: false,
    });
    cfg.save.slots = 0;
    cfg.save.backup_rotation = 9;
    cfg.save.format_version = 99;
    cfg.save.thumbnail_size = 10;
    cfg.save.autosave_secs = 0.0;
    let codes: Vec<String> = validate_profiles_saves(&cfg)
        .into_iter()
        .map(|i| i.code)
        .collect();
    for c in [
        "PROFILE_BAD_ID",
        "PROFILE_BAD_NAME",
        "PROFILE_BAD_AVATAR",
        "PROFILE_BAD_COLOR",
        "PROFILE_BAD_LOCALE",
        "PROFILE_VOLUME_RANGE",
        "PROFILE_BAD_PRESET",
        "PROFILE_BAD_FILTER",
        "PROFILE_ACTIVE_MISSING",
        "ACHIEVEMENT_BAD_ID",
        "ACHIEVEMENT_BAD_NAME",
        "ACHIEVEMENT_BAD_DESCRIPTION",
        "ACHIEVEMENT_BAD_TRIGGER",
        "ACHIEVEMENT_MISSING_KEY",
        "ACHIEVEMENT_BAD_THRESHOLD",
        "SAVE_BAD_SLOTS",
        "SAVE_BAD_ROTATION",
        "SAVE_BAD_VERSION",
        "SAVE_BAD_THUMBNAIL",
        "SAVE_BAD_AUTOSAVE",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c}: {codes:?}");
    }
}

#[test]
fn stage47_save_migration_checksum_recovery_and_fuzz() {
    // Legacy v1 save migrates to v2 identity.
    let legacy = json!({
        "format": "triadia-save-v1", "version": 1, "slot": "1",
        "variables": {"coins": 2}, "entities": [], "score": 12.0
    });
    let migrated = migrate_save_value(&legacy).unwrap();
    assert_eq!(migrated.version, 2);
    assert_eq!(migrated.format, SAVE_FORMAT);
    assert_eq!(migrated.profile_id, "player");
    assert!(!migrated.checksum.is_empty());
    // Sealed current save round trips.
    let mut file = migrated.clone();
    file.slot = "2".into();
    file.profile_id = "guest".into();
    file.saved_at_unix = 1700000000;
    file.playtime_secs = 42.0;
    file.thumbnail = "#4f9be8".into();
    let sealed = seal_save(file.clone());
    let text = serde_json::to_string(&sealed).unwrap();
    assert_eq!(migrate_save_text(&text).unwrap(), sealed);
    // Tampered payload fails checksum.
    let tampered = text.replace("\"score\":12.0", "\"score\":999.0");
    assert_eq!(
        migrate_save_text(&tampered).unwrap_err().code,
        "SAVE_CHECKSUM_MISMATCH"
    );
    // Corrupt primary recovers from backup with clear fa/en message.
    let mut backups = Vec::new();
    rotate_backups(&mut backups, &text, 2);
    rotate_backups(&mut backups, "garbage", 2);
    assert_eq!(backups.len(), 2);
    let rec = recover_save("{broken", &backups);
    assert!(rec.ok);
    assert!(rec.recovered_from_backup);
    assert_eq!(rec.backup_index, 2);
    assert!(rec.message_en.contains("backup") && rec.message_fa.contains("پشتیبان"));
    let bad = recover_save("not json", &["also bad".into()]);
    assert!(!bad.ok);
    assert_eq!(bad.error_code, "SAVE_CORRUPT");
    assert!(bad.message_fa.contains("خراب"));
    // Wrong format / too new.
    assert_eq!(
        migrate_save_value(&json!({"format":"x","version":1}))
            .unwrap_err()
            .code,
        "SAVE_BAD_FORMAT"
    );
    assert_eq!(
        migrate_save_value(&json!({"format":"triadia-save-v2","version":99,"variables":{}}))
            .unwrap_err()
            .code,
        "SAVE_TOO_NEW"
    );
    assert!(migrate_save_value(&json!([])).is_err());
}

#[test]
fn stage47_achievements_unlock_once_and_profile_export_identity() {
    let cfg = profile_save_preset("starter_offline").unwrap();
    let mut st = ProfileState::new("player");
    assert_eq!(
        evaluate_achievements(&mut st, &cfg.achievements, "score", "", 5.0, 1, false).len(),
        0
    );
    let got = evaluate_achievements(&mut st, &cfg.achievements, "score", "", 12.0, 2, false);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].id, "first_score");
    assert_eq!(
        evaluate_achievements(&mut st, &cfg.achievements, "score", "", 50.0, 3, false).len(),
        0
    );
    let got = evaluate_achievements(
        &mut st,
        &cfg.achievements,
        "variable",
        "coins",
        3.0,
        4,
        false,
    );
    assert_eq!(got[0].id, "coin_collector");
    assert_eq!(
        evaluate_achievements(
            &mut st,
            &cfg.achievements,
            "variable",
            "coins",
            9.0,
            5,
            false
        )
        .len(),
        0
    );
    let got = evaluate_achievements(
        &mut st,
        &cfg.achievements,
        "graph_event",
        "win",
        1.0,
        6,
        false,
    );
    assert_eq!(got[0].id, "win_game");
    assert_eq!(
        evaluate_achievements(
            &mut st,
            &cfg.achievements,
            "graph_event",
            "win",
            1.0,
            7,
            false
        )
        .len(),
        0
    );
    // Export/import identity, no telemetry.
    let profile = &cfg.profiles[0];
    let exported = export_profile_file(profile, &st, &cfg, false);
    let imported = import_profile_file(&exported).unwrap();
    assert_eq!(imported.profile, *profile);
    assert_eq!(imported.state, st);
    assert!(!imported.telemetry);
    assert!(imported.achievements["first_score"]);
    assert!(!exported.contains("\"telemetry\": true"));
    // Bad import cases.
    assert_eq!(
        import_profile_file("{}").unwrap_err().code,
        "PROFILE_IMPORT_BAD_FORMAT"
    );
    let tel = exported.replace("\"telemetry\": false", "\"telemetry\": true");
    assert_eq!(
        import_profile_file(&tel).unwrap_err().code,
        "PROFILE_IMPORT_TELEMETRY"
    );
    // Reset clears unlock state.
    reset_profile_state(&mut st);
    assert!(st.unlocked.is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage47_random_save_fuzz_never_crashes(raw in prop::collection::vec(any::<u8>(), 0..256)) {
        let text = String::from_utf8_lossy(&raw).to_string();
        let res = migrate_save_text(&text);
        if let Ok(file) = res {
            prop_assert_eq!(file.version, SAVE_VERSION_SUPPORTED);
            prop_assert!(!file.slot.is_empty());
        }
    }

    #[test]
    fn stage47_achievement_trigger_fuzz_never_double_unlocks(
        events in prop::collection::vec((0usize..4, 0.0f64..30.0, 0.0f64..20.0, 0.0f64..20.0), 1..30),
    ) {
        let cfg = profile_save_preset("starter_offline").unwrap();
        let mut st = ProfileState::new("player");
        let mut seen = std::collections::BTreeSet::new();
        for (kind_idx, score, coins, won) in events {
            let kind = ["score", "variable", "graph_event", "manual"][kind_idx];
            let (key, val) = match kind {
                "score" => ("", score),
                "variable" => ("coins", coins),
                "graph_event" => ("win", won),
                _ => ("", 1.0),
            };
            for a in evaluate_achievements(&mut st, &cfg.achievements, kind, key, val, 100, false) {
                prop_assert!(seen.insert(a.id.clone()), "double unlock {}", a.id);
            }
        }
        prop_assert_eq!(seen.len(), st.unlocked.len());
    }

    #[test]
    fn stage47_profile_export_import_identity_fuzz(
        unlocked in prop::collection::vec("[a-z_]{1,10}", 0..5),
    ) {
        let cfg = profile_save_preset("family_two_profiles").unwrap();
        let mut st = ProfileState::new("player");
        for u in unlocked {
            st.unlocked.insert(u.clone());
            st.unlocked_at_unix.insert(u, 42);
        }
        let text = export_profile_file(&cfg.profiles[0], &st, &cfg, false);
        let back = import_profile_file(&text).unwrap();
        prop_assert_eq!(back.profile, cfg.profiles[0].clone());
        prop_assert_eq!(back.state, st);
    }
}
