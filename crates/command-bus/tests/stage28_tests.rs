use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::cutscene::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s28-bus", "سینمایی", "Cutscene bus")
}

#[test]
fn apply_cutscene_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyCutsceneTemplate {
            variant: "intro".into(),
            seed: Some(28),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "cutscene-intro-v1");
    assert_eq!(p.cutscene.template_id, CUTSCENE_TEMPLATE_ID);
    assert_eq!(p.cutscene.cutscenes.len(), 1);
    assert_eq!(p.cutscene.cutscenes[0].shots.len(), 3);
    assert_eq!(p.cutscene.cutscenes[0].tracks.len(), 7);
    assert_eq!(p.adventure.dialogues.len(), 1);
    assert!(p.audio.is_active());
    assert!(!has_errors(&validate_project(p)));
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);
    // Inverses replay to the exact initial hash.
    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyCutsceneTemplate {
            variant: "intro".into(),
            seed: Some(28),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_cutscene_config_preview_diff_agent_confirmation_and_undo() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyCutsceneTemplate {
            variant: "intro".into(),
            seed: Some(28),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().cutscene.clone();
    next.accessibility.subtitle_size = 1.4;
    next.accessibility.letterbox = false;
    next.accessibility.motion_sickness.enabled = true;
    next.cutscenes[0].shots[1].fov = 52.0;
    next.cutscenes[0].tracks[1].keyframes[1].easing = "easeOut".into();
    next.cutscenes[0].tracks[1].keyframes[1].value = serde_json::json!([0.5, 1.0, 0.2]);
    let diff = bus
        .preview(&Command::SetCutsceneConfig {
            cutscene: next.clone(),
        })
        .unwrap();
    assert!(diff.human_fa.join(" ").contains("تایم‌لاین سینمایی"));
    assert!(diff.human_en.join(" ").contains("Cutscene timeline change"));
    assert!(diff
        .changed_fields
        .iter()
        .any(|f| f.target_id == "cutscene"));
    let err = bus
        .apply(
            Actor::agent("cutscene_place_camera", 8),
            Command::SetCutsceneConfig {
                cutscene: next.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("cutscene_place_camera", 8),
            Command::SetCutsceneConfig {
                cutscene: next.clone(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("cutscene_place_camera"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(bus.project().cutscene.accessibility.subtitle_size, 1.4);
    assert_eq!(bus.project().cutscene.cutscenes[0].shots[1].fov, 52.0);
    assert!(!bus.project().cutscene.accessibility.letterbox);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn build_from_description_place_shot_and_errors_are_atomic_bilingual() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyCutsceneTemplate {
            variant: "intro".into(),
            seed: Some(28),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let bad = bus
        .apply(
            Actor::agent("cutscene_build_shots", 14),
            Command::BuildCutsceneFromDescription {
                description: "orbit around @missing-actor".into(),
                seed: Some(3),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(bad.code, "CUTSCENE_ACTOR");
    assert!(bad.message_fa.contains("missing-actor"));
    assert!(!bad.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    let empty = bus
        .apply(
            Actor::user(),
            Command::BuildCutsceneFromDescription {
                description: "  ".into(),
                seed: None,
            },
            true,
        )
        .unwrap_err();
    assert_eq!(empty.code, "CUTSCENE_DESCRIPTION");
    assert_eq!(bus.project_hash(), before);

    let hero = bus.project().scenes[0]
        .nodes
        .iter()
        .find(|n| n.tags.iter().any(|t| t == "hero"))
        .unwrap()
        .id
        .clone();
    let desc = format!("dolly in, orbit around @{hero}, then crane up");
    let pv = bus
        .preview(&Command::BuildCutsceneFromDescription {
            description: desc.clone(),
            seed: Some(9),
        })
        .unwrap();
    assert!(pv.human_en.join(" ").contains("Cutscene timeline change"));
    let un = bus
        .apply(
            Actor::agent("cutscene_build_shots", 14),
            Command::BuildCutsceneFromDescription {
                description: desc.clone(),
                seed: Some(9),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(un.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("cutscene_build_shots", 14),
            Command::BuildCutsceneFromDescription {
                description: desc.clone(),
                seed: Some(9),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("cutscene_build_shots"));
    assert_eq!(bus.project().cutscene.cutscenes.len(), 2);
    assert!(!has_errors(&validate_project(bus.project())));
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    let after = bus.project_hash();
    let mut inv = apply_command(
        &mut proj(),
        &Command::ApplyCutsceneTemplate {
            variant: "intro".into(),
            seed: Some(28),
        },
    )
    .unwrap();
    for i in inv.drain(..).rev() {
        apply_command(&mut proj(), &i).unwrap();
    }
    let _ = after;
}

#[test]
fn template_update_preserves_edits_and_invalid_variant_rejected() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyCutsceneTemplate {
            variant: "intro".into(),
            seed: Some(28),
        },
        true,
    )
    .unwrap();
    let before_bad = bus.project_hash();
    let bad = bus
        .apply(
            Actor::user(),
            Command::ApplyCutsceneTemplate {
                variant: "nope".into(),
                seed: None,
            },
            true,
        )
        .unwrap_err();
    assert_eq!(bad.code, "CUTSCENE_TEMPLATE_VARIANT");
    assert_eq!(bus.project_hash(), before_bad);

    let mut cfg = bus.project().cutscene.clone();
    cfg.accessibility.subtitle_size = 1.35;
    cfg.template_version = 0;
    bus.apply(
        Actor::user(),
        Command::SetCutsceneConfig { cutscene: cfg },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    bus.apply(Actor::user(), Command::UpdateCutsceneTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().cutscene.template_version, 1);
    assert_eq!(bus.project().cutscene.accessibility.subtitle_size, 1.35);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn property_random_cutscene_commands_undo_redo_exact(ops in prop::collection::vec((0u8..5, 0u64..10_000), 1..10)) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(
            Actor::user(),
            Command::ApplyCutsceneTemplate { variant: "intro".into(), seed: Some(28) },
            true,
        ).unwrap();
        let mut hashes = vec![bus.project_hash()];
        for (kind, seed) in ops {
            match kind {
                0 => {
                    let mut cfg = bus.project().cutscene.clone();
                    cfg.accessibility.subtitle_size = 0.5 + (seed % 20) as f64 * 0.1;
                    let _ = bus.apply(Actor::user(), Command::SetCutsceneConfig { cutscene: cfg }, true);
                }
                1 => {
                    let mut cfg = bus.project().cutscene.clone();
                    cfg.accessibility.letterbox = !cfg.accessibility.letterbox;
                    let _ = bus.apply(Actor::user(), Command::SetCutsceneConfig { cutscene: cfg }, true);
                }
                2 => {
                    let mut cfg = bus.project().cutscene.clone();
                    cfg.accessibility.motion_sickness.enabled = !cfg.accessibility.motion_sickness.enabled;
                    let _ = bus.apply(Actor::user(), Command::SetCutsceneConfig { cutscene: cfg }, true);
                }
                3 => {
                    let desc = if seed % 2 == 0 { "dolly and orbit" } else { "crane up static" };
                    let _ = bus.apply(Actor::user(), Command::BuildCutsceneFromDescription { description: desc.into(), seed: Some(seed) }, true);
                }
                4 => {
                    let _ = bus.apply(Actor::user(), Command::UpdateCutsceneTemplate {}, true);
                }
                _ => {}
            }
            hashes.push(bus.project_hash());
        }
        // Undo everything that applied successfully back to the initial state.
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), initial);
        // Redo everything back to the final state.
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), hashes.last().unwrap().clone());
    }
}
