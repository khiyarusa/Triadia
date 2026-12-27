use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::sentences::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn proj() -> Project {
    slice_project("proj-s16", "جمله‌ها", "Sentences")
}
fn slots(project: &Project, who: &str, amount: f64) -> BTreeMap<String, serde_json::Value> {
    let _ = project;
    BTreeMap::from([
        ("who".to_string(), json!(who)),
        ("amount".to_string(), json!(amount)),
    ])
}

#[test]
fn sentence_commands_invert_exactly_and_sync_cards_and_text() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let target = p.scenes[0].nodes[0].id.clone();
    let slot_map = slots(&p, &target, 10.0);
    let inv = apply_command(
        &mut p,
        &Command::InsertSentence {
            template_id: "collect_coin".into(),
            slots: slot_map.clone(),
            seed: "s1".into(),
        },
    )
    .unwrap();
    assert_eq!(p.behaviors.len(), 9);
    let b = p.behaviors.last().unwrap();
    assert_eq!(b.target_node_id, target);
    assert_eq!(b.cards[0].card_type, "on_area_enter");
    assert_eq!(b.cards[1].card_type, "collect_self");
    assert_eq!(b.cards[1].params["value"], json!(10.0));
    assert!(b.sentence_fa.contains("۱۰"));
    assert!(b.sentence_en.contains("10"));
    let projection = extract_sentence(&p, b).unwrap();
    assert_eq!(projection.template_id, "collect_coin");
    for inv_cmd in inv.into_iter().rev() {
        apply_command(&mut p, &inv_cmd).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);

    // Insert, then edit sentence slots with SetSentence; both cards and text change.
    apply_command(
        &mut p,
        &Command::InsertSentence {
            template_id: "collect_coin".into(),
            slots: slot_map,
            seed: "s1".into(),
        },
    )
    .unwrap();
    let behavior_id = p.behaviors.last().unwrap().id.clone();
    let after_insert = content_hash(&p).unwrap();
    let inv = apply_command(
        &mut p,
        &Command::SetSentence {
            behavior_id: behavior_id.clone(),
            template_id: "damage_hazard".into(),
            slots: BTreeMap::from([
                ("who".to_string(), json!(target)),
                ("amount".to_string(), json!(25.0)),
            ]),
        },
    )
    .unwrap();
    let b = p.behaviors.iter().find(|b| b.id == behavior_id).unwrap();
    assert_eq!(b.cards.len(), 3);
    assert_eq!(b.cards[1].card_type, "damage_player");
    assert_eq!(b.cards[1].params["amount"], json!(25.0));
    assert!(b.sentence_fa.contains("۲۵") && b.sentence_fa.contains("جان"));
    assert!(b.sentence_en.contains("25") && b.sentence_en.contains("damage"));
    for inv_cmd in inv.into_iter().rev() {
        apply_command(&mut p, &inv_cmd).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), after_insert);

    // Editing a card directly updates the sentence (bidirectional sync) and undo exact.
    let inv = apply_command(
        &mut p,
        &Command::UpdateCard {
            behavior_id: behavior_id.clone(),
            card: CardDef {
                id: "c2".into(),
                card_type: "collect_self".into(),
                params: BTreeMap::from([("value".to_string(), json!(7.0))]),
                enabled: true,
                breakpoint: false,
            },
        },
    )
    .unwrap();
    let b = p.behaviors.iter().find(|b| b.id == behavior_id).unwrap();
    assert_eq!(b.cards[1].params["value"], json!(7.0));
    assert!(
        b.sentence_fa.contains("۷"),
        "sentence not synced: {}",
        b.sentence_fa
    );
    assert!(b.sentence_en.contains("7"));
    for inv_cmd in inv.into_iter().rev() {
        apply_command(&mut p, &inv_cmd).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), after_insert);
}

#[test]
fn invalid_sentence_slots_are_bilingual_and_atomic() {
    let mut bus = CommandBus::new(proj());
    let target = bus.project().scenes[0].nodes[0].id.clone();
    let before = bus.project_hash();
    for (cmd, code) in [
        (
            Command::InsertSentence {
                template_id: "collect_coin".into(),
                slots: BTreeMap::from([
                    ("who".into(), json!(target)),
                    ("amount".into(), json!(99999.0)),
                ]),
                seed: "x".into(),
            },
            "SLOT_RANGE",
        ),
        (
            Command::InsertSentence {
                template_id: "collect_coin".into(),
                slots: BTreeMap::from([
                    ("who".into(), json!("missing-node")),
                    ("amount".into(), json!(1.0)),
                ]),
                seed: "x".into(),
            },
            "SLOT_ENTITY_NOT_FOUND",
        ),
        (
            Command::InsertSentence {
                template_id: "collect_with_sound".into(),
                slots: BTreeMap::from([
                    ("who".into(), json!(target)),
                    ("sound".into(), json!("asset-missing")),
                    ("amount".into(), json!(1.0)),
                ]),
                seed: "x".into(),
            },
            "SLOT_SOUND_NOT_FOUND",
        ),
    ] {
        let err = bus.apply(Actor::user(), cmd, true).unwrap_err();
        assert_eq!(err.code, code);
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
        assert_eq!(bus.project_hash(), before);
    }
}

#[test]
fn agent_sentence_compose_needs_confirmation_and_audits() {
    let mut bus = CommandBus::new(proj());
    let target = bus.project().scenes[0].nodes[0].id.clone();
    let before = bus.project_hash();
    let cmd = Command::InsertSentence {
        template_id: "jump_pad".into(),
        slots: BTreeMap::from([("who".into(), json!(target)), ("power".into(), json!(12.0))]),
        seed: "agent".into(),
    };
    let err = bus
        .apply(Actor::agent("sentences_compose", 10), cmd.clone(), false)
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(Actor::agent("sentences_compose", 10), cmd, true)
        .unwrap();
    assert_eq!(out.audit.actor_kind, "agent");
    assert_eq!(out.audit.tool.as_deref(), Some("sentences_compose"));
    assert_eq!(out.audit.token_cost, Some(10));
    let added_hash = bus.project_hash();
    let bid = bus.project().behaviors.last().unwrap().id.clone();
    // Agent edits existing sentence slots -> confirmation too.
    let edit = Command::SetSentence {
        behavior_id: bid.clone(),
        template_id: "jump_pad".into(),
        slots: BTreeMap::from([("who".into(), json!(target)), ("power".into(), json!(18.0))]),
    };
    let err = bus
        .apply(Actor::agent("sentences_compose", 10), edit.clone(), false)
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    bus.apply(Actor::agent("sentences_compose", 10), edit, true)
        .unwrap();
    assert_ne!(bus.project_hash(), added_hash);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), added_hash);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);

    // Internal exact restore cannot be called from outside.
    let err = bus
        .apply(
            Actor::user(),
            Command::RestoreBehaviorExact {
                behavior: bus.project().behaviors[0].clone(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "INTERNAL_COMMAND");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_sentence_edits_undo_redo_exact(amount in -500.0f64..500.0, seconds in 0.1f64..50.0) {
        let mut bus = CommandBus::new(proj());
        let target = bus.project().scenes[0].nodes[0].id.clone();
        let initial = bus.project_hash();
        let insert = Command::InsertSentence {
            template_id: "collect_coin".into(),
            slots: BTreeMap::from([("who".into(), json!(target)), ("amount".into(), json!(amount))]),
            seed: "p".into(),
        };
        bus.apply(Actor::user(), insert, true).unwrap();
        let bid = bus.project().behaviors.last().unwrap().id.clone();
        let commands = vec![
            Command::SetSentence {
                behavior_id: bid.clone(),
                template_id: "timer_door".into(),
                slots: BTreeMap::from([("who".into(), json!(target)), ("seconds".into(), json!(seconds))]),
            },
            Command::SetSentence {
                behavior_id: bid.clone(),
                template_id: "dialogue_intro".into(),
                slots: BTreeMap::from([
                    ("who".into(), json!(target)),
                    ("message_fa".into(), json!("سلام دنیا")),
                    ("message_en".into(), json!("Hello world")),
                    ("seconds".into(), json!(seconds.clamp(0.5, 20.0))),
                ]),
            },
            Command::UpdateCard {
                behavior_id: bid.clone(),
                card: CardDef {
                    id: "c2".into(),
                    card_type: "show_dialogue".into(),
                    params: BTreeMap::from([
                        ("text_fa".into(), json!("پیام تازه")),
                        ("text_en".into(), json!("New message")),
                        ("seconds".into(), json!(seconds.clamp(0.5, 20.0))),
                    ]),
                    enabled: true,
                    breakpoint: false,
                },
            },
        ];
        let mut hashes = Vec::new();
        for cmd in commands {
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
