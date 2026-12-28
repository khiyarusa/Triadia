use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s23-bus", "مسابقه", "Racing bus")
}

#[test]
fn apply_racing_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyRacingTemplate {
            variant: "circuit".into(),
            seed: Some(31),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "racing-circuit-v1");
    assert_eq!(p.racing.template_id, "racing-template-v1");
    assert_eq!(p.racing.track.seed, 31);
    assert_eq!(p.racing.track.checkpoints.len(), 6);
    assert_eq!(p.racing.ai_racers.len(), 3);
    assert!(p.scenes[0]
        .nodes
        .iter()
        .any(|n| n.id == p.racing.player_node_id));
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);

    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyRacingTemplate {
            variant: "circuit".into(),
            seed: Some(31),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_racing_config_inverse_exact_and_agent_broad_confirmation() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyRacingTemplate {
            variant: "circuit".into(),
            seed: Some(23),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().racing.clone();
    next.vehicle.preset = "drift".into();
    next.vehicle.steering = 2.2;
    next.camera.kick_amount = 18.0;
    next.track.laps = 5;
    let err = bus
        .apply(
            Actor::agent("racing_tune_handling", 10),
            Command::SetRacingConfig {
                racing: next.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("racing_tune_handling", 10),
            Command::SetRacingConfig {
                racing: next.clone(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("racing_tune_handling"));
    assert_eq!(out.audit.token_cost, Some(10));
    assert_eq!(bus.project().racing.vehicle.steering, 2.2);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn racing_template_version_update_preserves_edits_and_undo_exact() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyRacingTemplate {
            variant: "circuit".into(),
            seed: Some(23),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().racing.clone();
    cfg.vehicle.max_speed = 41.0;
    cfg.camera.fov = 78.0;
    cfg.template_version = 0;
    bus.apply(
        Actor::user(),
        Command::SetRacingConfig { racing: cfg },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let scene_before = bus.project().scenes[0].clone();
    bus.apply(Actor::user(), Command::UpdateRacingTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().racing.template_version, 1);
    assert_eq!(bus.project().racing.vehicle.max_speed, 41.0);
    assert_eq!(bus.project().racing.camera.fov, 78.0);
    assert_eq!(bus.project().scenes[0], scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn invalid_racing_config_and_agent_template_confirmations_are_atomic() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("racing_generate_track", 18),
            Command::ApplyRacingTemplate {
                variant: "circuit".into(),
                seed: Some(23),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("racing_generate_track", 18),
            Command::ApplyRacingTemplate {
                variant: "circuit".into(),
                seed: Some(23),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("racing_generate_track"));

    let before_bad = bus.project_hash();
    let mut bad = bus.project().racing.clone();
    bad.track.checkpoints[1].sample_index = 0;
    let err = bus
        .apply(
            Actor::user(),
            Command::SetRacingConfig { racing: bad },
            true,
        )
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn random_racing_ops_undo_redo_exact(seed in 1u64..1000, laps in 1u32..6, fov in 50.0f64..100.0) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(Actor::user(), Command::ApplyRacingTemplate { variant: "circuit".into(), seed: Some(seed) }, true).unwrap();
        let h1 = bus.project_hash();
        let mut cfg = bus.project().racing.clone();
        cfg.track.laps = laps;
        cfg.race.laps = laps;
        bus.apply(Actor::user(), Command::SetRacingConfig { racing: cfg.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        cfg.camera.fov = fov;
        bus.apply(Actor::user(), Command::SetRacingConfig { racing: cfg }, true).unwrap();
        let h3 = bus.project_hash();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2.clone());
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h1.clone());
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2.clone());
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h3);
        bus.undo().unwrap();
        bus.undo().unwrap();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), initial);
    }
}
