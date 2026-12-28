use ir::platformer::*;
use ir::types::*;
use ir::{content_hash, save_canonical, validate_project, IssueSeverity};

fn pack() -> Project {
    let mut p = ir::slice_project("proj-s25-ir", "پلتفرمر", "Platformer");
    p.settings.preset = Preset::Weak;
    let build = build_platformer_template(&p.scenes[0].id, &p.id, "level-pack", 25);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.platformer = build.platformer;
    p.behaviors.clear();
    p.template_origin = "platformer-level-pack-v1".into();
    p
}

#[test]
fn template_is_deterministic_valid_three_levels_and_all_kinds() {
    let a = pack();
    let b = pack();
    assert_eq!(content_hash(&a).unwrap(), content_hash(&b).unwrap());
    let p = &a.platformer;
    assert_eq!(p.template_id, PLATFORMER_TEMPLATE_ID);
    assert_eq!(p.levels.len(), 3);
    assert_eq!(p.levels[0].difficulty, 1);
    assert_eq!(p.levels[2].difficulty, 3);
    assert!(p.levels[1].unlock_after.as_deref() == Some("level-1"));
    let issues = validate_project(&a);
    let errs: Vec<_> = issues
        .iter()
        .filter(|i| i.code.starts_with("PF_") && i.severity == IssueSeverity::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    assert_eq!(issues.iter().filter(|i| i.code == "PF_BUDGET").count(), 0);
    let report = reachability_report(&a);
    assert!(report.valid, "{report:?}");
    assert!(report.levels.iter().all(|l| l.valid));
    assert_eq!(
        report
            .levels
            .iter()
            .map(|l| l.checked_gaps)
            .collect::<Vec<_>>(),
        vec![2, 3, 4]
    );
    let mut kinds = std::collections::BTreeSet::new();
    let mut hkinds = std::collections::BTreeSet::new();
    for lv in &p.levels {
        for pl in &lv.platforms {
            kinds.insert(pl.kind.clone());
        }
        for h in &lv.hazards {
            hkinds.insert(h.kind.clone());
        }
    }
    for k in ["moving", "falling", "rotating", "bounce", "conveyor"] {
        assert!(kinds.contains(k), "platform kind {k} missing");
    }
    for k in ["spikes", "lava", "water", "crusher", "laser"] {
        assert!(hkinds.contains(k), "hazard kind {k} missing");
    }
    assert!(
        a.scenes[0].nodes.len() <= 180,
        "dense nodes {}",
        a.scenes[0].nodes.len()
    );
    let jump = simulate_jump(&p.movement);
    assert!(jump.max_height > 2.8 && jump.max_height < 3.05);
    assert!(jump.distance_flat > 6.5 && jump.distance_flat < 7.3);
    assert!(jump.air_time_secs > 0.9 && jump.air_time_secs < 1.0);
    // Carrying zero drift for every moving platform at 60 Hz for 5 seconds.
    for lv in &p.levels {
        for pl in &lv.platforms {
            let r = simulate_platform_carry(pl, [0.0, 1.0, 0.0], 300, 1.0 / 60.0);
            assert!(r.ok, "drift {} on {}", r.drift, pl.id);
            assert_eq!(r.drift, 0.0);
        }
    }
}

#[test]
fn validation_flags_unreachable_gaps_missing_nodes_and_ranges() {
    let mut p = pack();
    p.platformer.levels[1].gaps[0].gap_x = 30.0;
    p.platformer.levels[2].gaps[1].rise_y = 12.0;
    p.platformer.levels[0].platforms[0].node_id = "missing-plat".into();
    p.platformer.levels[0].hazards[0].node_id = "missing-hazard".into();
    p.platformer.levels[0].collectibles[0].node_id = "missing-pickup".into();
    p.platformer.levels[1].unlock_after = Some("level-9".into());
    p.platformer.movement.coyote_time = 5.0;
    let codes: Vec<String> = validate_project(&p).into_iter().map(|i| i.code).collect();
    for c in [
        "PF_UNREACHABLE_GAP",
        "PF_PLATFORM",
        "PF_HAZARD",
        "PF_COLLECTIBLE",
        "PF_UNLOCK",
        "PF_MOVEMENT_RANGE",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c} in {codes:?}");
    }
    let report = reachability_report(&p);
    assert!(!report.valid);
    assert!(report.message_fa.contains("پرش") && !report.message_en.is_empty());
}

#[test]
fn economy_grades_and_feel_presets_are_ordered() {
    let eco = EconomyConfig::default();
    let s = simulate_grade(&eco, 5, 2, 1, 200, 10.0, 30.0);
    assert_eq!(s.grade, "S");
    assert!(s.score >= 250);
    let fail = simulate_grade(&eco, 0, 0, 0, 200, 100.0, 30.0);
    assert_eq!(fail.grade, "fail");
    for name in FEEL_PRESETS {
        let m = movement_preset(name);
        assert_eq!(m.preset, name);
        let arc = simulate_jump(&m);
        assert!(arc.max_height > 2.5 && arc.distance_flat > 6.0);
    }
    let tight = simulate_jump(&movement_preset("tight"));
    let floaty = simulate_jump(&movement_preset("floaty"));
    assert!(floaty.air_time_secs > tight.air_time_secs);
    assert!(floaty.max_height > tight.max_height);
}

#[test]
fn platformer_roundtrip_canonical_and_upgrade_preserves_edits() {
    let mut p = pack();
    p.platformer.levels.reverse();
    let bytes = save_canonical(&p).unwrap();
    let loaded = ir::parse_project_bytes(bytes.as_bytes()).unwrap();
    let bytes2 = save_canonical(&loaded).unwrap();
    assert_eq!(bytes, bytes2);
    assert_eq!(content_hash(&p).unwrap(), content_hash(&loaded).unwrap());
    p.platformer.template_version = 0;
    p.platformer.movement.run_speed = 8.5;
    let changes = upgrade_platformer_template_preserving_edits(&mut p);
    assert_eq!(changes, vec!["templateVersion".to_string()]);
    assert_eq!(p.platformer.template_version, PLATFORMER_TEMPLATE_VERSION);
    assert_eq!(p.platformer.movement.run_speed, 8.5);
    let err = ir::parse_project_bytes(b"{bad").unwrap_err();
    assert!(!err.message_fa().is_empty() && !err.message_en().is_empty());
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(8))]
    #[test]
    fn carry_zero_drift_for_random_paths(seed in 1u64..1000, steps in 1u32..300) {
        let pl = PlatformDef {
            id: format!("p-{seed}"),
            move_distance: (seed % 10) as f64 + 0.5,
            speed: ((seed % 7) as f64 + 1.0) * 0.5,
            ..PlatformDef::default()
        };
        let r = simulate_platform_carry(&pl, [1.25, 2.0, -0.5], steps, 1.0 / 60.0);
        proptest::prop_assert!(r.ok);
        proptest::prop_assert_eq!(r.drift, 0.0);
    }
}
