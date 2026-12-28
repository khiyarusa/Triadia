use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::coop::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s29-bus", "دونفره", "Co-op bus")
}

#[test]
fn apply_coop_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyCoopTemplate {
            variant: "platformer".into(),
            seed: Some(29),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "coop-platformer-v1");
    assert_eq!(p.coop.template_id, COOP_TEMPLATE_ID);
    assert_eq!(p.coop.slots.len(), 2);
    assert_eq!(p.coop.mode, "shared");
    assert_eq!(
        p.scenes[0]
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Character)
            .count(),
        2
    );
    assert!(!has_errors(&validate_project(p)));
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);
    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyCoopTemplate {
            variant: "platformer".into(),
            seed: Some(29),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
    // Invalid variant rejected bilingually, hash unchanged.
    let before_bad = bus.project_hash();
    let bad = bus
        .apply(
            Actor::user(),
            Command::ApplyCoopTemplate {
                variant: "online".into(),
                seed: None,
            },
            true,
        )
        .unwrap_err();
    assert_eq!(bad.code, "COOP_TEMPLATE_VARIANT");
    assert!(!bad.message_fa.is_empty() && !bad.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

#[test]
fn set_coop_config_preview_agent_confirmation_and_undo() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyCoopTemplate {
            variant: "platformer".into(),
            seed: Some(29),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().coop.clone();
    next.camera.shared_leash_radius = 11.0;
    next.rules.friendly_fire = true;
    next.rules.revive_seconds = 4.0;
    next.slots[1].input.gamepad_id = 2;
    next.slots[1].shake_enabled = false;
    next.mode = "split".into();
    let diff = bus
        .preview(&Command::SetCoopConfig { coop: next.clone() })
        .unwrap();
    assert!(diff.human_fa.join(" ").contains("تنظیمات دونفره"));
    assert!(diff.human_en.join(" ").contains("Co-op settings change"));
    assert!(diff.changed_fields.iter().any(|f| f.target_id == "coop"));
    let err = bus
        .apply(
            Actor::agent("coop_assign_devices", 8),
            Command::SetCoopConfig { coop: next.clone() },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("coop_assign_devices", 8),
            Command::SetCoopConfig { coop: next.clone() },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("coop_assign_devices"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(bus.project().coop.camera.shared_leash_radius, 11.0);
    assert!(bus.project().coop.rules.friendly_fire);
    assert_eq!(bus.project().coop.slots[1].input.gamepad_id, 2);
    assert_eq!(bus.project().coop.mode, "split");
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn convert_scene_to_coop_command_undo_and_bilingual_errors() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let un = bus
        .apply(
            Actor::agent("coop_convert_scene", 12),
            Command::ConvertSceneToCoop {
                mode: "shared".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(un.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("coop_convert_scene", 12),
            Command::ConvertSceneToCoop {
                mode: "shared".into(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("coop_convert_scene"));
    assert_eq!(bus.project().coop.slots.len(), 2);
    assert_eq!(
        bus.project().scenes[0]
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Character)
            .count(),
        2
    );
    assert!(!has_errors(&validate_project(bus.project())));
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    let after = bus.project_hash();
    // Invalid mode error bilingual, hash unchanged.
    let bad = bus
        .apply(
            Actor::user(),
            Command::ConvertSceneToCoop {
                mode: "online".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(bad.code, "COOP_CONVERT");
    assert!(bad.message_fa.contains("online") && !bad.message_en.is_empty());
    assert_eq!(bus.project_hash(), after);
    // No player scene -> COOP_NO_PLAYER bilingual.
    let mut empty = CommandBus::new(blank_project("proj-s29-empty", "خالی", "Blank"));
    let h = empty.project_hash();
    let err = empty
        .apply(
            Actor::user(),
            Command::ConvertSceneToCoop {
                mode: "shared".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "COOP_NO_PLAYER");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(empty.project_hash(), h);
}

#[test]
fn template_update_preserves_edits() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyCoopTemplate {
            variant: "platformer".into(),
            seed: Some(29),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().coop.clone();
    cfg.camera.shared_leash_radius = 12.0;
    cfg.template_version = 0;
    bus.apply(Actor::user(), Command::SetCoopConfig { coop: cfg }, true)
        .unwrap();
    let before = bus.project_hash();
    bus.apply(Actor::user(), Command::UpdateCoopTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().coop.template_version, 1);
    assert_eq!(bus.project().coop.camera.shared_leash_radius, 12.0);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn property_random_coop_commands_undo_redo_exact(ops in prop::collection::vec((0u8..5, 0u64..10_000), 1..10)) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(
            Actor::user(),
            Command::ApplyCoopTemplate { variant: "platformer".into(), seed: Some(29) },
            true,
        ).unwrap();
        let mut hashes = vec![bus.project_hash()];
        for (kind, seed) in ops {
            match kind {
                0 => {
                    let mut cfg = bus.project().coop.clone();
                    cfg.camera.shared_leash_radius = 4.0 + (seed % 20) as f64 * 0.5;
                    let _ = bus.apply(Actor::user(), Command::SetCoopConfig { coop: cfg }, true);
                }
                1 => {
                    let mut cfg = bus.project().coop.clone();
                    cfg.rules.friendly_fire = !cfg.rules.friendly_fire;
                    let _ = bus.apply(Actor::user(), Command::SetCoopConfig { coop: cfg }, true);
                }
                2 => {
                    let mut cfg = bus.project().coop.clone();
                    cfg.slots[1].input.gamepad_id = (seed % 4) as i32;
                    let _ = bus.apply(Actor::user(), Command::SetCoopConfig { coop: cfg }, true);
                }
                3 => {
                    let mode = if seed % 2 == 0 { "shared" } else { "split" };
                    let _ = bus.apply(Actor::user(), Command::ConvertSceneToCoop { mode: mode.into() }, true);
                }
                _ => {
                    let _ = bus.apply(Actor::user(), Command::UpdateCoopTemplate {}, true);
                }
            }
            hashes.push(bus.project_hash());
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), hashes.last().unwrap().clone());
    }
}
