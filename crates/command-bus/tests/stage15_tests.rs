use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::cards::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn proj() -> Project {
    slice_project("proj-s15", "کارت‌ها", "Cards")
}
fn card(id: &str, card_type: &str, params: &[(&str, serde_json::Value)]) -> CardDef {
    let mut merged = card_default_params(card_type);
    for (k, v) in params {
        merged.insert((*k).to_string(), v.clone());
    }
    CardDef {
        id: id.into(),
        card_type: card_type.into(),
        params: merged,
        enabled: true,
        breakpoint: false,
    }
}
fn stack(behavior_id: &str, target: &str, cards: Vec<CardDef>) -> BehaviorDef {
    BehaviorDef {
        id: behavior_id.into(),
        target_node_id: target.into(),
        card_kind: "card_stack".into(),
        params: BTreeMap::new(),
        sentence_fa: "دفتر آزمون".into(),
        sentence_en: "Test stack".into(),
        cards,
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    }
}

#[test]
fn card_commands_invert_exactly_and_keep_scene_nodes_untouched() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let scene_before = scene_hash(&p.scenes[0]).unwrap();
    let target = p.scenes[0].nodes[0].id.clone();

    let recipe_inv = apply_command(
        &mut p,
        &Command::InsertCardRecipe {
            recipe_id: "jump_pad".into(),
            target_node_id: target.clone(),
            seed: "seed-1".into(),
        },
    )
    .unwrap();
    assert!(p.behaviors.iter().any(|b| b.card_kind == "card_stack"
        && b.cards.len() == 2
        && b.cards[0].card_type == "on_area_enter"));
    assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
    for inv in recipe_inv.into_iter().rev() {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);

    // Full stack add + granular edits.
    apply_command(
        &mut p,
        &Command::AddBehaviorCard {
            behavior: stack(
                "b-stack",
                &target,
                vec![
                    card("t", "on_start", &[]),
                    card("a", "add_score", &[("value", json!(1))]),
                    card("c", "show_dialogue", &[]),
                ],
            ),
        },
    )
    .unwrap();
    let mid = content_hash(&p).unwrap();

    let inv = apply_command(
        &mut p,
        &Command::AddCard {
            behavior_id: "b-stack".into(),
            card: card("n", "always", &[]),
            index: Some(1),
        },
    )
    .unwrap();
    assert_eq!(
        p.behaviors
            .iter()
            .find(|b| b.id == "b-stack")
            .unwrap()
            .cards[1]
            .id,
        "n"
    );
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), mid);

    let inv = apply_command(
        &mut p,
        &Command::UpdateCard {
            behavior_id: "b-stack".into(),
            card: card("a", "add_score", &[("value", json!(5))]),
        },
    )
    .unwrap();
    assert_eq!(
        p.behaviors
            .iter()
            .find(|b| b.id == "b-stack")
            .unwrap()
            .cards[1]
            .params["value"],
        json!(5)
    );
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), mid);

    let inv = apply_command(
        &mut p,
        &Command::ReorderCards {
            behavior_id: "b-stack".into(),
            card_ids: vec!["t".into(), "c".into(), "a".into()],
        },
    )
    .unwrap();
    assert_eq!(
        p.behaviors
            .iter()
            .find(|b| b.id == "b-stack")
            .unwrap()
            .cards[1]
            .id,
        "c"
    );
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), mid);

    for cmd in [
        Command::SetCardEnabled {
            behavior_id: "b-stack".into(),
            card_id: "a".into(),
            enabled: false,
        },
        Command::SetCardBreakpoint {
            behavior_id: "b-stack".into(),
            card_id: "c".into(),
            breakpoint: true,
        },
        Command::SetBehaviorRuntime {
            behavior_id: "b-stack".into(),
            enabled: Some(false),
            once: Some(true),
            cooldown_secs: Some(2.5),
            priority: Some(3),
        },
        Command::RemoveCard {
            behavior_id: "b-stack".into(),
            card_id: "c".into(),
        },
        Command::RemoveCardFromStack {
            behavior_id: "b-stack".into(),
            card_id: "c".into(),
        },
    ] {
        let inv = apply_command(&mut p, &cmd).unwrap();
        assert_ne!(content_hash(&p).unwrap(), mid, "{cmd:?}");
        for i in inv.into_iter().rev() {
            apply_command(&mut p, &i).unwrap();
        }
        assert_eq!(content_hash(&p).unwrap(), mid, "{cmd:?}");
    }
    assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
    let _ = before;
}

#[test]
fn invalid_card_stacks_rejected_with_bilingual_validation_and_preview_diff() {
    let mut bus = CommandBus::new(proj());
    let target = bus.project().scenes[0].nodes[0].id.clone();
    let before = bus.project_hash();
    let bad = stack(
        "bad-stack",
        &target,
        vec![
            card("c", "always", &[]),
            card("t", "on_tick", &[("interval", json!(0.0))]),
            card("a", "spawn_entity", &[("entity", json!(target.clone()))]),
        ],
    );
    let err = bus
        .apply(
            Actor::user(),
            Command::AddBehaviorCard {
                behavior: bad.clone(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert!(err.message_fa.contains("کارت") || err.message_fa.contains("CARD"));
    assert!(!err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);

    let good = stack(
        "good-stack",
        &target,
        vec![
            card("t", "on_start", &[]),
            card("a", "add_score", &[("value", json!(2))]),
        ],
    );
    let preview = bus
        .preview_transaction(&[Command::AddBehaviorCard {
            behavior: good.clone(),
        }])
        .unwrap();
    assert!(preview.diff.changed);
    assert!(preview
        .diff
        .human_en
        .join(" ")
        .to_lowercase()
        .contains("behavior"));
    assert!(preview.diff.human_fa.join(" ").contains("رفتار"));
    let _ = good;
}

#[test]
fn agent_card_actions_need_confirmation_and_audit() {
    let mut bus = CommandBus::new(proj());
    let target = bus.project().scenes[0].nodes[0].id.clone();
    let before = bus.project_hash();
    let good = stack(
        "agent-stack",
        &target,
        vec![card("t", "on_start", &[]), card("a", "show_dialogue", &[])],
    );
    let err = bus
        .apply(
            Actor::agent("cards_compose_stack", 16),
            Command::AddBehaviorCard {
                behavior: good.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("cards_compose_stack", 16),
            Command::AddBehaviorCard { behavior: good },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.actor_kind, "agent");
    assert_eq!(out.audit.tool.as_deref(), Some("cards_compose_stack"));
    assert_eq!(out.audit.token_cost, Some(16));
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);

    // Agent recipe insert also requires confirmation.
    let err = bus
        .apply(
            Actor::agent("cards_insert_recipe", 12),
            Command::InsertCardRecipe {
                recipe_id: "collect_coin".into(),
                target_node_id: target.clone(),
                seed: "a".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    bus.apply(
        Actor::agent("cards_insert_recipe", 12),
        Command::InsertCardRecipe {
            recipe_id: "collect_coin".into(),
            target_node_id: target.clone(),
            seed: "a".into(),
        },
        true,
    )
    .unwrap();
    assert_ne!(bus.project_hash(), before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    let _ = after;

    // Removing a card stack by agent needs delete confirmation.
    bus.apply(
        Actor::user(),
        Command::AddBehaviorCard {
            behavior: stack(
                "s-del",
                &target,
                vec![card("t", "on_start", &[]), card("a", "win_game", &[])],
            ),
        },
        true,
    )
    .unwrap();
    let h = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("cards_remove_stack", 6),
            Command::RemoveBehaviorCard {
                behavior_id: "s-del".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), h);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_card_ops_undo_redo_exact(toggle in prop::bool::ANY, val in -50.0f64..50.0) {
        let mut bus = CommandBus::new(proj());
        let target = bus.project().scenes[0].nodes[0].id.clone();
        let initial = bus.project_hash();
        let behavior = stack(
            "p-stack",
            &target,
            vec![
                card("t", "on_start", &[]),
                card("a", "add_score", &[("value", json!(val))]),
                card("c", "show_dialogue", &[]),
            ],
        );
        let cmds = vec![
            Command::AddBehaviorCard { behavior: behavior.clone() },
            Command::SetCardEnabled { behavior_id: "p-stack".into(), card_id: "a".into(), enabled: toggle },
            Command::SetCardBreakpoint { behavior_id: "p-stack".into(), card_id: "c".into(), breakpoint: toggle },
            Command::ReorderCards { behavior_id: "p-stack".into(), card_ids: vec!["t".into(), "c".into(), "a".into()] },
            Command::SetBehaviorRuntime { behavior_id: "p-stack".into(), enabled: None, once: Some(toggle), cooldown_secs: Some(1.5), priority: Some(1) },
            Command::AddCard { behavior_id: "p-stack".into(), card: card("n", "always", &[]), index: Some(1) },
        ];
        let mut hashes = Vec::new();
        for cmd in cmds {
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
