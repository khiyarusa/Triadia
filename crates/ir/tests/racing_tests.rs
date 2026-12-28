use ir::anim::AnimConfig;
use ir::characters::CharacterConfig;
use ir::fps::FpsConfig;
use ir::racing::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn template_project(seed: u64) -> Project {
    let mut p = slice_project("proj-s23", "مسابقه", "Racing");
    let build = build_racing_template(&p.scenes[0].id, &p.id, "circuit", seed);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.racing = build.racing;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.template_origin = "racing-circuit-v1".into();
    p
}

#[test]
fn racing_template_builds_valid_ir_with_spline_checkpoints_ai_and_hud() {
    let p = template_project(23);
    let errors: Vec<_> = validate_project(&p)
        .into_iter()
        .filter(|i| i.severity == ir::IssueSeverity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(p.racing.template_id, RACING_TEMPLATE_ID);
    assert_eq!(p.racing.track.seed, 23);
    assert!(p.racing.track.closed_loop);
    assert_eq!(p.racing.track.checkpoints.len(), 6);
    assert_eq!(p.racing.ai_racers.len(), 3);
    assert_eq!(p.state_ui.hud.widgets.len(), 4);
    assert!(!p.state_ui.menus.screens.is_empty());
    assert!(p.scenes[0]
        .nodes
        .iter()
        .any(|n| n.tags.contains(&"race_player".to_string())));
    assert_eq!(
        p.scenes[0]
            .nodes
            .iter()
            .filter(|n| n.tags.contains(&"race_ai".to_string()))
            .count(),
        3
    );
    assert!(
        p.scenes[0]
            .nodes
            .iter()
            .filter(|n| n.tags.contains(&"race_road".to_string()))
            .count()
            >= 16
    );
}

#[test]
fn seeded_track_generation_is_deterministic_and_changes_with_seed() {
    let a = generate_track(23, 9.0, 6.0, 24);
    let b = generate_track(23, 9.0, 6.0, 24);
    let c = generate_track(24, 9.0, 6.0, 24);
    assert_eq!(a, b);
    assert_eq!(track_hash(&a), track_hash(&b));
    assert_ne!(track_hash(&a), track_hash(&c));
    let samples = track_samples(&a);
    assert_eq!(samples.len(), 24);
    let line = racing_line(&a, 2.0);
    assert_eq!(line.len(), 24);
    assert_ne!(line[0][0], samples[0][0]);
}

#[test]
fn lap_simulation_timing_checkpoint_order_wrong_way_and_shortcuts() {
    let t = generate_track(23, 9.0, 6.0, 24);
    let cps: Vec<u32> = t.checkpoints.iter().map(|c| c.sample_index).collect();
    let mut seq = Vec::new();
    for _ in 0..2 {
        for j in 0..cps.len() {
            seq.push(cps[(j + 1) % cps.len()]);
        }
    }
    let ok = simulate_lap(&t, &seq, 0.5, 2);
    assert!(ok.valid, "{ok:#?}");
    assert_eq!(ok.laps_completed, 2);
    assert!((ok.lap_time_secs - cps.len() as f64 * 0.5).abs() < 1e-9);
    let wrong = simulate_lap(&t, &[cps[1], cps[0], cps[1]], 0.5, 1);
    assert!(wrong.wrong_way_events > 0);
    assert!(!wrong.valid);
    let shortcut = simulate_lap(&t, &[cps[1], cps[3], cps[0]], 0.5, 1);
    assert!(shortcut.shortcut_rejected > 0);
    assert!(shortcut.message_en.contains("invalid"));
}

#[test]
fn validation_flags_bad_handling_camera_checkpoints_and_ai() {
    let mut p = template_project(23);
    p.racing.vehicle.max_speed = 999.0;
    p.racing.vehicle.body_color = "red".into();
    p.racing.camera.fov = 5.0;
    p.racing.track.checkpoints[1].sample_index = 0;
    p.racing.track.laps = 0;
    p.racing.ai_racers[0].skill = 2.0;
    let issues = validate_racing(&p);
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    for c in [
        "RACE_VEHICLE_RANGE",
        "RACE_CAMERA_RANGE",
        "RACE_CHECKPOINT_ORDER",
        "RACE_FLOW_RANGE",
        "RACE_AI_RACER",
    ] {
        assert!(codes.contains(&c), "missing {c}: {codes:?}");
    }
}

#[test]
fn racing_config_roundtrips_and_version_update_preserves_edits() {
    let mut p = template_project(23);
    let json = canonical_json(&p).unwrap();
    let parsed: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(content_hash(&p).unwrap(), content_hash(&parsed).unwrap());
    p.racing.vehicle.steering = 2.1;
    p.racing.camera.kick_amount = 17.0;
    p.racing.template_version = 0;
    let scene_before = p.scenes[0].clone();
    let changes = upgrade_racing_template_preserving_edits(&mut p);
    assert!(changes.iter().any(|c| c == "templateVersion"));
    assert_eq!(p.racing.template_version, RACING_TEMPLATE_VERSION);
    assert_eq!(p.racing.vehicle.steering, 2.1);
    assert_eq!(p.racing.camera.kick_amount, 17.0);
    assert_eq!(p.scenes[0], scene_before);
}

proptest! {
    #[test]
    fn same_seed_always_same_track_hash(seed in 0u64..5000, width in 5.0f64..16.0) {
        let a = generate_track(seed, width, 6.0, 24);
        let b = generate_track(seed, width, 6.0, 24);
        prop_assert_eq!(track_hash(&a), track_hash(&b));
    }
    #[test]
    fn random_vehicle_presets_validate(max_speed in 8.0f64..90.0, grip in 1.0f64..16.0, preset in prop::sample::select(HANDLING_PRESETS.to_vec())) {
        let mut p = template_project(23);
        let v = vehicle_preset(preset, "car");
        p.racing.vehicle = v;
        p.racing.vehicle.max_speed = max_speed;
        p.racing.vehicle.grip = grip;
        let errs: Vec<_> = validate_racing(&p).into_iter().filter(|i| i.severity == ir::IssueSeverity::Error).collect();
        prop_assert!(errs.is_empty(), "{errs:#?}");
    }
}
