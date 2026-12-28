use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s22-bus", "اول‌شخص", "FPS bus")
}

#[test]
fn apply_fps_template_one_transaction_and_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyFpsTemplate {
            variant: "waves".into(),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "fps-waves-v1");
    assert_eq!(p.fps.template_id, "fps-template-v1");
    assert_eq!(p.fps.tutorial_cards.len(), 6);
    assert!(p.scenes[0]
        .nodes
        .iter()
        .any(|n| n.id == p.fps.player_node_id));
    assert_eq!(p.ai.enemies.len(), 4);
    assert_eq!(p.combat.pickups.len(), 3);
    assert!(p.state_ui.hud.widgets.len() >= 4);
    assert!(p.state_ui.menus.screens.len() >= 5);
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);

    // Inverse replay exact via apply_command.
    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyFpsTemplate {
            variant: "range".into(),
        },
    )
    .unwrap();
    assert_eq!(p2.fps.variant, "range");
    assert!(p2.ai.enemies.is_empty());
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_fps_config_inverse_exact_and_broad_agent_confirmation() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyFpsTemplate {
            variant: "waves".into(),
        },
        true,
    )
    .unwrap();
    let before_cfg = bus.project_hash();
    let mut next = bus.project().fps.clone();
    next.controller.mouse_sensitivity = 2.25;
    next.controller.invert_y = true;
    next.controller.touch_controls = false;
    next.viewmodel.sway = 0.8;
    next.crosshair.style = "ring".into();
    let err = bus
        .apply(
            Actor::agent("fps_configure_controller", 8),
            Command::SetFpsConfig { fps: next.clone() },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before_cfg);
    let out = bus
        .apply(
            Actor::agent("fps_configure_controller", 8),
            Command::SetFpsConfig { fps: next.clone() },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("fps_configure_controller"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(bus.project().fps.controller.mouse_sensitivity, 2.25);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before_cfg);
}

#[test]
fn update_fps_template_preserves_edits_and_undo_exact() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyFpsTemplate {
            variant: "range".into(),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().fps.clone();
    cfg.controller.fov = 96.0;
    cfg.crosshair.style = "dot".into();
    cfg.template_version = 0;
    cfg.tutorial_cards.retain(|c| c.id != "tut-controller");
    bus.apply(Actor::user(), Command::SetFpsConfig { fps: cfg }, true)
        .unwrap();
    let before_update = bus.project_hash();
    let scene_before = bus.project().scenes[0].clone();
    bus.apply(Actor::user(), Command::UpdateFpsTemplate {}, true)
        .unwrap();
    let p = bus.project();
    assert_eq!(p.fps.template_version, ir::fps::FPS_TEMPLATE_VERSION);
    assert_eq!(p.fps.controller.fov, 96.0);
    assert_eq!(p.fps.crosshair.style, "dot");
    assert!(p.fps.tutorial("tut-controller").is_some());
    assert_eq!(p.scenes[0], scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before_update);
}

#[test]
fn template_agent_create_requires_confirmation_and_audits() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("fps_create_template", 18),
            Command::ApplyFpsTemplate {
                variant: "waves".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("fps_create_template", 18),
            Command::ApplyFpsTemplate {
                variant: "waves".into(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("fps_create_template"));
    assert_eq!(out.audit.token_cost, Some(18));
    assert_eq!(bus.project().fps.template_id, "fps-template-v1");
}

#[test]
fn invalid_variant_atomic_and_validation_gates_bad_config() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::ApplyFpsTemplate {
                variant: "racing".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "FPS_TEMPLATE_VARIANT");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);

    bus.apply(
        Actor::user(),
        Command::ApplyFpsTemplate {
            variant: "waves".into(),
        },
        true,
    )
    .unwrap();
    let before_bad = bus.project_hash();
    let mut bad = bus.project().fps.clone();
    bad.crosshair.color = "not-hex".into();
    let err = bus
        .apply(Actor::user(), Command::SetFpsConfig { fps: bad }, true)
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]
    #[test]
    fn random_fps_ops_undo_redo_exact(sens in 0.2f64..8.0, fov in 55.0f64..110.0, style in prop::sample::select(ir::fps::CROSSHAIR_STYLES.to_vec())) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(Actor::user(), Command::ApplyFpsTemplate { variant: "waves".into() }, true).unwrap();
        let h1 = bus.project_hash();
        let mut cfg = bus.project().fps.clone();
        cfg.controller.mouse_sensitivity = sens;
        cfg.controller.fov = fov;
        bus.apply(Actor::user(), Command::SetFpsConfig { fps: cfg.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        cfg.crosshair.style = style.into();
        bus.apply(Actor::user(), Command::SetFpsConfig { fps: cfg }, true).unwrap();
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
