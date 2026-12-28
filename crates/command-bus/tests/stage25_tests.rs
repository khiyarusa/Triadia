use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s25-bus", "پلتفرمر", "Platformer bus")
}

#[test]
fn apply_platformer_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyPlatformerTemplate {
            variant: "level-pack".into(),
            seed: Some(25),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "platformer-level-pack-v1");
    assert_eq!(p.platformer.template_id, "platformer-template-v1");
    assert_eq!(p.platformer.levels.len(), 3);
    assert!(p.scenes[0]
        .nodes
        .iter()
        .any(|n| n.id == p.platformer.player_node_id));
    assert!(platformer::reachability_report(p).valid);
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);

    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyPlatformerTemplate {
            variant: "level-pack".into(),
            seed: Some(25),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_platformer_config_inverse_exact_and_agent_broad_confirmation() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyPlatformerTemplate {
            variant: "level-pack".into(),
            seed: Some(25),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().platformer.clone();
    next.movement = platformer::movement_preset("floaty");
    next.camera.lookahead = 3.5;
    next.economy.grade_s = 85.0;
    next.flow.max_lives = 5;
    next.levels[0].gaps[0].gap_x = 5.0;
    let err = bus
        .apply(
            Actor::agent("platformer_tune_movement", 8),
            Command::SetPlatformerConfig {
                platformer: next.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("platformer_tune_movement", 8),
            Command::SetPlatformerConfig {
                platformer: next.clone(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("platformer_tune_movement"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(bus.project().platformer.movement.preset, "floaty");
    assert_eq!(bus.project().platformer.flow.max_lives, 5);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn platformer_template_version_update_preserves_edits_and_undo_exact() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyPlatformerTemplate {
            variant: "level-pack".into(),
            seed: Some(25),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().platformer.clone();
    cfg.movement.run_speed = 8.5;
    cfg.levels[1].name_en = "Wind bridge".into();
    cfg.template_version = 0;
    bus.apply(
        Actor::user(),
        Command::SetPlatformerConfig { platformer: cfg },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let scene_before = bus.project().scenes[0].clone();
    bus.apply(Actor::user(), Command::UpdatePlatformerTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().platformer.template_version, 1);
    assert_eq!(bus.project().platformer.movement.run_speed, 8.5);
    assert_eq!(bus.project().platformer.levels[1].name_en, "Wind bridge");
    assert_eq!(bus.project().scenes[0], scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn invalid_platformer_config_and_agent_template_confirmations_are_atomic() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("platformer_generate_levels", 16),
            Command::ApplyPlatformerTemplate {
                variant: "level-pack".into(),
                seed: Some(25),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("platformer_generate_levels", 16),
            Command::ApplyPlatformerTemplate {
                variant: "level-pack".into(),
                seed: Some(25),
            },
            true,
        )
        .unwrap();
    assert_eq!(
        out.audit.tool.as_deref(),
        Some("platformer_generate_levels")
    );

    let before_bad = bus.project_hash();
    let mut bad = bus.project().platformer.clone();
    bad.levels[0].gaps[0].gap_x = 50.0;
    let err = bus
        .apply(
            Actor::user(),
            Command::SetPlatformerConfig { platformer: bad },
            true,
        )
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn random_platformer_ops_undo_redo_exact(run in 7.0f64..9.0, look in 0.0f64..6.0, lives in 1u32..9) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(Actor::user(), Command::ApplyPlatformerTemplate { variant: "level-pack".into(), seed: Some(25) }, true).unwrap();
        let h1 = bus.project_hash();
        let mut cfg = bus.project().platformer.clone();
        cfg.movement.run_speed = run;
        bus.apply(Actor::user(), Command::SetPlatformerConfig { platformer: cfg.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        cfg.camera.lookahead = look;
        cfg.flow.max_lives = lives;
        bus.apply(Actor::user(), Command::SetPlatformerConfig { platformer: cfg }, true).unwrap();
        let h3 = bus.project_hash();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2.clone());
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h1.clone());
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2);
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h3);
        bus.undo().unwrap();
        bus.undo().unwrap();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), initial);
    }
}
