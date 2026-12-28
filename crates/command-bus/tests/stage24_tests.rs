use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s24-bus", "دهکده", "Adventure bus")
}

#[test]
fn apply_adventure_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyAdventureTemplate {
            variant: "village".into(),
            seed: Some(24),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "adventure-village-v1");
    assert_eq!(p.adventure.template_id, "adventure-template-v1");
    assert_eq!(p.adventure.dialogues.len(), 3);
    assert_eq!(p.adventure.quests.len(), 1);
    assert_eq!(p.adventure.items.len(), 4);
    assert_eq!(p.adventure.npcs.len(), 3);
    assert!(p.scenes[0]
        .nodes
        .iter()
        .any(|n| n.id == p.adventure.player_node_id));
    assert!(validate_story(p).valid);
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);

    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyAdventureTemplate {
            variant: "village".into(),
            seed: Some(24),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_adventure_config_inverse_exact_and_agent_broad_confirmation() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyAdventureTemplate {
            variant: "village".into(),
            seed: Some(24),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().adventure.clone();
    next.accessibility.text_speed_chars_per_sec = 66.0;
    next.accessibility.text_speed_preset = "fast".into();
    next.inventory.layout = "list".into();
    next.inventory.capacity = 24;
    next.dialogues[0].lines[0].text_fa = "سلام تازه، مسافر دهکده!".into();
    next.quests[0].name_fa = "فانوس دهکده".into();
    next.items[1].max_stack = 12;
    let err = bus
        .apply(
            Actor::agent("adventure_draft_dialogue", 12),
            Command::SetAdventureConfig {
                adventure: next.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("adventure_draft_dialogue", 12),
            Command::SetAdventureConfig {
                adventure: next.clone(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("adventure_draft_dialogue"));
    assert_eq!(out.audit.token_cost, Some(12));
    assert_eq!(bus.project().adventure.inventory.capacity, 24);
    assert_eq!(
        bus.project().adventure.accessibility.text_speed_preset,
        "fast"
    );
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn adventure_template_version_update_preserves_edits_and_undo_exact() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyAdventureTemplate {
            variant: "village".into(),
            seed: Some(24),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().adventure.clone();
    cfg.accessibility.backlog_size = 120;
    cfg.items[0].name_en = "Copper lantern".into();
    cfg.template_version = 0;
    bus.apply(
        Actor::user(),
        Command::SetAdventureConfig { adventure: cfg },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let scene_before = bus.project().scenes[0].clone();
    bus.apply(Actor::user(), Command::UpdateAdventureTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().adventure.template_version, 1);
    assert_eq!(bus.project().adventure.accessibility.backlog_size, 120);
    assert_eq!(bus.project().adventure.items[0].name_en, "Copper lantern");
    assert_eq!(bus.project().scenes[0], scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn invalid_adventure_config_and_agent_template_confirmations_are_atomic() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("adventure_build_village", 16),
            Command::ApplyAdventureTemplate {
                variant: "village".into(),
                seed: Some(24),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("adventure_build_village", 16),
            Command::ApplyAdventureTemplate {
                variant: "village".into(),
                seed: Some(24),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("adventure_build_village"));

    let before_bad = bus.project_hash();
    let mut bad = bus.project().adventure.clone();
    bad.dialogues[0].lines[0].choices[0].next_line_id = Some("missing-line".into());
    let err = bus
        .apply(
            Actor::user(),
            Command::SetAdventureConfig { adventure: bad },
            true,
        )
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn random_adventure_ops_undo_redo_exact(speed in 5.0f64..200.0, cap in 1u32..64, cols in 1u32..8) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(Actor::user(), Command::ApplyAdventureTemplate { variant: "village".into(), seed: Some(24) }, true).unwrap();
        let h1 = bus.project_hash();
        let mut cfg = bus.project().adventure.clone();
        cfg.accessibility.text_speed_chars_per_sec = speed;
        bus.apply(Actor::user(), Command::SetAdventureConfig { adventure: cfg.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        cfg.inventory.capacity = cap;
        cfg.inventory.columns = cols;
        bus.apply(Actor::user(), Command::SetAdventureConfig { adventure: cfg }, true).unwrap();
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
