use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s26-bus", "جلوه‌ها", "VFX bus")
}

#[test]
fn apply_vfx_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyVfxTemplate {
            variant: "board".into(),
            seed: Some(26),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "vfx-board-v1");
    assert_eq!(p.vfx.template_id, "vfx-board-v1");
    assert_eq!(p.vfx.emitters.len(), 10);
    assert_eq!(p.vfx.trails.len(), 1);
    assert_eq!(p.vfx.decals.len(), 1);
    assert!(p.vfx.weather.enabled);
    assert_eq!(p.scenes[0].environment.time_of_day, 21.0);
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);

    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyVfxTemplate {
            variant: "board".into(),
            seed: Some(26),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_vfx_config_inverse_exact_and_agent_broad_confirmation() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyVfxTemplate {
            variant: "board".into(),
            seed: Some(26),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().vfx.clone();
    next.emitters[0].amount = 90;
    next.emitters[0].size_curve.easing = "ease_in_out".into();
    next.weather.density = 0.5;
    next.accessibility.flash_intensity_cap = 0.2;
    let err = bus
        .apply(
            Actor::agent("vfx_tune_curves", 8),
            Command::SetVfxConfig { vfx: next.clone() },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("vfx_tune_curves", 8),
            Command::SetVfxConfig { vfx: next.clone() },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("vfx_tune_curves"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(bus.project().vfx.emitters[0].amount, 90);
    assert_eq!(bus.project().vfx.accessibility.flash_intensity_cap, 0.2);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn vfx_template_version_update_preserves_edits_and_undo_exact() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyVfxTemplate {
            variant: "board".into(),
            seed: Some(26),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().vfx.clone();
    cfg.weather.kind = "snow".into();
    cfg.weather.density = 0.4;
    cfg.template_version = 0;
    bus.apply(Actor::user(), Command::SetVfxConfig { vfx: cfg }, true)
        .unwrap();
    let before = bus.project_hash();
    let scene_before = bus.project().scenes[0].clone();
    bus.apply(Actor::user(), Command::UpdateVfxTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().vfx.template_version, 1);
    assert_eq!(bus.project().vfx.weather.kind, "snow");
    assert_eq!(bus.project().vfx.weather.density, 0.4);
    assert_eq!(bus.project().scenes[0], scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn invalid_vfx_config_and_agent_template_confirmations_are_atomic() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("vfx_apply_board", 16),
            Command::ApplyVfxTemplate {
                variant: "board".into(),
                seed: Some(26),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("vfx_apply_board", 16),
            Command::ApplyVfxTemplate {
                variant: "board".into(),
                seed: Some(26),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("vfx_apply_board"));

    let before_bad = bus.project_hash();
    let mut bad = bus.project().vfx.clone();
    bad.emitters[0].amount = 0;
    bad.weather.kind = "hail".into();
    let err = bus
        .apply(Actor::user(), Command::SetVfxConfig { vfx: bad }, true)
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn random_vfx_ops_undo_redo_exact(amount in 1u32..500, density in 0.0f64..1.0, cap in 0.0f64..1.0) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(Actor::user(), Command::ApplyVfxTemplate { variant: "board".into(), seed: Some(26) }, true).unwrap();
        let h1 = bus.project_hash();
        let mut cfg = bus.project().vfx.clone();
        cfg.emitters[0].amount = amount;
        bus.apply(Actor::user(), Command::SetVfxConfig { vfx: cfg.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        cfg.weather.density = density;
        cfg.accessibility.flash_intensity_cap = cap;
        bus.apply(Actor::user(), Command::SetVfxConfig { vfx: cfg }, true).unwrap();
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
