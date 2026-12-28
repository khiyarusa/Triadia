use ir::adventure::*;
use ir::types::*;
use ir::{content_hash, save_canonical, validate_project, IssueSeverity};

fn village() -> Project {
    let mut p = ir::slice_project("proj-s24-ir", "دهکده", "Village");
    let build = build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.adventure = build.adventure;
    p.behaviors.clear();
    p.template_origin = "adventure-village-v1".into();
    p
}

#[test]
fn village_template_is_deterministic_valid_and_bilingual_complete() {
    let a = village();
    let b = village();
    assert_eq!(content_hash(&a).unwrap(), content_hash(&b).unwrap());
    assert_eq!(a.adventure.template_id, ADVENTURE_TEMPLATE_ID);
    assert_eq!(a.adventure.dialogues.len(), 3);
    assert_eq!(a.adventure.quests.len(), 1);
    assert_eq!(a.adventure.items.len(), 4);
    assert_eq!(a.adventure.npcs.len(), 3);
    assert!(missing_translations(&a.adventure).is_empty());
    let issues = validate_project(&a);
    let errors: Vec<_> = issues
        .iter()
        .filter(|i| i.code.starts_with("ADVENTURE_") && i.severity == IssueSeverity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let story = validate_story(&a);
    assert!(story.valid, "{story:?}");
    assert_eq!(story.dialogue_simulations.len(), 3);
    assert!(story.dialogue_simulations.iter().all(|s| s.reached_ending));
    assert_eq!(story.quest_simulations[0].stages_completed, 3);
    assert!(story.quest_simulations[0].completed);
    assert_eq!(
        story.quest_simulations[0].steps[0..3],
        [
            "talk:".to_string() + &a.adventure.npcs[0].npc_node_id,
            "fetch:lantern".into(),
            "return:".to_string() + &a.adventure.npcs[0].npc_node_id
        ]
    );
    // Elder dialogue endings: accept -> accepted -> turn_in, and goodbye.
    let elder = &a.adventure.dialogues[0];
    let ret = simulate_dialogue(
        elder,
        &["help".into(), "accept".into(), "return_lantern".into()],
    );
    assert!(ret.reached_ending && !ret.softlocked);
    assert!(ret.path.contains(&"turn_in".to_string()));
    assert!(ret
        .effects
        .iter()
        .any(|e| e.kind == "advanceQuest" && e.target == "lost_lantern"));
    // Item icons carry real CC0 source/licence/hash records.
    for it in &a.adventure.items {
        assert!(it.icon_licence.contains("CC0"));
        assert!(it.icon_source_url.starts_with("https://polyhaven.com/"));
        assert_eq!(it.icon_hash.len(), 64);
    }
}

#[test]
fn validation_flags_softlock_missing_targets_unreachable_and_translation() {
    let mut p = village();
    // Soft-lock: remove all ends from the child dialogue.
    let child = p
        .adventure
        .dialogues
        .iter_mut()
        .find(|d| d.id == "child_dialogue")
        .unwrap();
    child.lines[0].choices[0].next_line_id = Some("nowhere".into());
    for l in &mut child.lines {
        l.ending = false;
    }
    // Missing item and NPC in the quest.
    p.adventure.quests[0].stages[1].objectives[0].target = "ghost_item".into();
    p.adventure.quests[0].stages[0].objectives[0].target = "ghost_npc".into();
    // Unreachable stage by detaching the chain and adding an orphan.
    p.adventure.quests[0].stages[0].next_stage_id = None;
    p.adventure.quests[0].stages.push(QuestStage {
        id: "orphan".into(),
        name_fa: "یatim".into(),
        name_en: "".into(),
        objectives: vec![QuestObjective {
            id: "o".into(),
            kind: "custom".into(),
            target: "x".into(),
            count: 1,
            text_fa: "کار".into(),
            text_en: "Task".into(),
            marker_node_id: None,
            marker_radius: 1.5,
            optional: false,
        }],
        next_stage_id: None,
        rewards: vec![],
    });
    // Unknown icon licence.
    p.adventure.items[0].icon_asset_id = Some("unknown:icon".into());
    p.adventure.items[0].name_en.clear();
    let codes: Vec<String> = validate_project(&p).into_iter().map(|i| i.code).collect();
    for c in [
        "ADVENTURE_SOFTLOCK",
        "ADVENTURE_CHOICE_TARGET",
        "ADVENTURE_QUEST_MISSING_ITEM",
        "ADVENTURE_QUEST_MISSING_NPC",
        "ADVENTURE_QUEST_UNREACHABLE",
        "ADVENTURE_ICON_LICENCE",
        "ADVENTURE_TRANSLATION",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c} in {codes:?}");
    }
    assert!(!missing_translations(&p.adventure).is_empty());
    assert!(!validate_story(&p).valid);
}

#[test]
fn adventure_round_trip_canonical_save_load_is_byte_identical() {
    let mut p = village();
    p.adventure.quests.reverse();
    p.adventure.items.reverse();
    let bytes = save_canonical(&p).unwrap();
    let loaded = ir::parse_project_bytes(bytes.as_bytes()).unwrap();
    let bytes2 = ir::save_canonical(&loaded).unwrap();
    assert_eq!(bytes, bytes2);
    assert_eq!(content_hash(&p).unwrap(), content_hash(&loaded).unwrap());
    // Corrupt inputs return a structured error, never panic.
    let err = ir::parse_project_bytes(b"{not json").unwrap_err();
    assert!(!err.message_fa().is_empty() && !err.message_en().is_empty());
}

#[test]
fn dialogue_cycle_softlocks_and_upgrade_preserves_edits() {
    let mut p = village();
    let mut tree = p.adventure.dialogues[2].clone();
    tree.lines[0].choices = vec![DialogueChoice {
        id: "loop".into(),
        text_fa: "دور".into(),
        text_en: "Loop".into(),
        next_line_id: Some("start".into()),
        conditions: vec![],
        effects: vec![],
        once: false,
    }];
    for l in &mut tree.lines {
        l.ending = false;
        l.next_line_id = None;
    }
    let sim = simulate_dialogue(&tree, &[]);
    assert!(sim.softlocked && !sim.reached_ending);
    assert!(!sim.message_fa.is_empty() && !sim.message_en.is_empty());

    p.adventure.template_version = 0;
    p.adventure.accessibility.text_speed_preset = "fast".into();
    let before = content_hash(&p).unwrap();
    let changes = upgrade_adventure_template_preserving_edits(&mut p);
    assert_eq!(changes, vec!["templateVersion".to_string()]);
    assert_eq!(p.adventure.template_version, ADVENTURE_TEMPLATE_VERSION);
    assert_eq!(p.adventure.accessibility.text_speed_preset, "fast");
    assert_ne!(content_hash(&p).unwrap(), before);
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(8))]
    #[test]
    fn accessibility_and_inventory_edits_validate_or_flag(workspace in 1u32..65, cols in 0u32..10, speed in 1.0f64..250.0) {
        let mut p = village();
        p.adventure.inventory.capacity = workspace;
        p.adventure.inventory.columns = cols;
        p.adventure.accessibility.text_speed_chars_per_sec = speed;
        let issues = validate_project(&p);
        let inv_bad = !(1..=8).contains(&cols) || workspace > 64;
        let speed_bad = !(5.0..=200.0).contains(&speed);
        let codes: Vec<_> = issues.iter().map(|i| i.code.as_str()).collect();
        if inv_bad { proptest::prop_assert!(codes.contains(&"ADVENTURE_INVENTORY")); }
        if speed_bad { proptest::prop_assert!(codes.contains(&"ADVENTURE_ACCESSIBILITY")); }
    }
}
