use ir::ai::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn enemy_node(id: &str, pos: [f64; 3]) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: "Enemy".into(),
        transform: Transform::at(pos[0], pos[1], pos[2]),
        kind: NodeKind::Enemy,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.4,
                    height: 1.7,
                },
            },
            Component::Collider {
                shape: "capsule".into(),
                size: [0.8, 1.7, 0.8],
                radius: 0.4,
                height: 1.7,
                trigger: false,
                layer: "Enemy".into(),
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["enemy".into()],
    }
}

fn ai_project(archetype: &str) -> Project {
    let mut p = slice_project("proj-s18-ir", "هوش", "AI IR");
    p.scenes[0]
        .nodes
        .push(enemy_node("enemy-1", [0.0, 0.05, 0.0]));
    p.scenes[0].root_node_ids.push("enemy-1".into());
    let mut e = archetype_agent(archetype);
    e.id = "enemy-1".into();
    e.node_id = "enemy-1".into();
    e.patrol_points = vec![[-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    p.ai.enemies.push(e);
    p
}

#[test]
fn nav_grid_is_deterministic_reachable_and_blocks_off_nav_and_unreachable() {
    let p = ai_project("patroller");
    let scene = &p.scenes[0];
    let g1 = bake_walk_grid(&p, scene, &p.ai.nav);
    let g2 = bake_walk_grid(&p, scene, &p.ai.nav);
    assert_eq!(g1, g2);
    assert_eq!(g1.signature, g2.signature);
    assert_eq!(g1.signature, navmesh_signature(&p, scene, &p.ai.nav));
    assert!(g1.walkable_cells() > 500);
    assert!(g1.reachable([0.0, 0.0, 0.0], [-4.0, 0.0, 0.0]));
    assert!(g1.reachable([-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]));
    let path = g1.find_path([-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]).unwrap();
    assert!(path.len() >= 2);
    // Off-navmesh far point.
    assert!(!g1.point_on_navmesh([80.0, 0.0, 0.0]));
    // A patrol point placed off the navmesh is rejected with bilingual errors.
    let mut bad = p.clone();
    bad.ai.enemies[0].patrol_points = vec![[-4.0, 0.0, 0.0], [80.0, 0.0, 0.0]];
    let issues = validate_project(&bad);
    let issue = issues
        .iter()
        .find(|i| i.code == "AI_PATROL_OFF_NAV")
        .expect("off nav issue");
    assert!(!issue.message_fa.trim().is_empty() && !issue.message_en.trim().is_empty());
    // A high isolated collider top is reachable only as its own island.
    let mut island = p.clone();
    island.scenes[0].nodes.push(Node {
        id: "island".into(),
        parent_id: None,
        name: "Island".into(),
        transform: Transform::at(8.0, 5.0, 0.0),
        kind: NodeKind::Platform,
        components: vec![Component::Collider {
            shape: "box".into(),
            size: [2.0, 1.0, 2.0],
            radius: 0.5,
            height: 1.0,
            trigger: false,
            layer: "World".into(),
        }],
        visible: true,
        locked: false,
        tags: vec![],
    });
    island.scenes[0].root_node_ids.push("island".into());
    island.ai.enemies[0].patrol_points = vec![[8.0, 5.5, 0.0], [-4.0, 0.0, 0.0]];
    let issues = validate_project(&island);
    assert!(
        issues.iter().any(|i| i.code == "AI_UNREACHABLE"),
        "{issues:#?}"
    );
}

#[test]
fn validation_covers_kind_patrol_required_ranges_stale_bake_difficulty_and_budget() {
    let mut p = ai_project("patroller");
    // Not baked yet -> warning, not error.
    let issues = validate_project(&p);
    assert!(!has_errors(&issues), "{issues:#?}");
    assert!(issues.iter().any(|i| i.code == "AI_NAV_NOT_BAKED"));
    // Bake signature -> no stale warning; move geometry -> stale warning.
    p.ai.nav.baked_signature = navmesh_signature(&p, &p.scenes[0], &p.ai.nav);
    let issues = validate_project(&p);
    assert!(!issues
        .iter()
        .any(|i| i.code == "AI_NAV_STALE" || i.code == "AI_NAV_NOT_BAKED"));
    p.scenes[0].nodes[0].transform.position[0] += 1.0;
    let issues = validate_project(&p);
    assert!(issues.iter().any(|i| i.code == "AI_NAV_STALE"));
    let stale = issues.iter().find(|i| i.code == "AI_NAV_STALE").unwrap();
    assert!(!stale.message_fa.trim().is_empty() && !stale.message_en.trim().is_empty());

    // Wrong node kind and missing patrol points.
    let mut kind = ai_project("patroller");
    kind.scenes[0].nodes[0].kind = NodeKind::Prop;
    kind.ai.enemies[0].node_id = kind.scenes[0].nodes[0].id.clone();
    kind.ai.enemies[0].patrol_points = vec![[0.0, 0.0, 0.0]];
    let codes: Vec<String> = validate_project(&kind)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(
        codes.contains(&"AI_ENEMY_NODE_KIND".to_string()),
        "{codes:?}"
    );
    assert!(
        codes.contains(&"AI_PATROL_REQUIRED".to_string()),
        "{codes:?}"
    );

    // Out-of-range senses, difficulty and global difficulty.
    let mut ranges = ai_project("chaser");
    ranges.ai.enemies[0].senses.sight_cone_deg = 5.0;
    ranges.ai.enemies[0].difficulty.accuracy = 2.0;
    ranges.ai.difficulty.reaction_secs = -1.0;
    let codes: Vec<String> = validate_project(&ranges)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"AI_SENSES_RANGE".to_string()));
    assert!(codes.contains(&"AI_DIFFICULTY_RANGE".to_string()));

    // Weak preset enemy budget warning.
    let mut crowded = ai_project("patroller");
    crowded.settings.preset = Preset::Weak;
    for i in 1..=budget_for(Preset::Weak).max_enemies + 1 {
        let id = format!("enemy-extra-{i}");
        let x = -8.0 + (i as f64 % 16.0);
        crowded.scenes[0]
            .nodes
            .push(enemy_node(&id, [x, 0.05, 2.0]));
        crowded.scenes[0].root_node_ids.push(id.clone());
        let mut e = archetype_agent("patroller");
        e.id = id.clone();
        e.node_id = id;
        e.patrol_points = vec![[x, 0.0, 2.0], [x, 0.0, 4.0]];
        crowded.ai.enemies.push(e);
    }
    let issues = validate_project(&crowded);
    assert!(issues
        .iter()
        .any(|i| i.code == "OVER_BUDGET_ENEMIES" && i.severity == IssueSeverity::Warning));
}

#[test]
fn difficulty_defaults_are_exposed_as_game_variables_and_can_bind_hud() {
    let mut p = ai_project("chaser");
    let diffs = difficulty_variables(&p);
    assert_eq!(diffs.len(), 3);
    assert_eq!(diffs[0].0, "ai_reaction_time");
    assert_eq!(diffs[1].0, "ai_accuracy");
    assert_eq!(diffs[2].0, "ai_damage");
    p.ai.difficulty.reaction_secs = 0.8;
    p.ai.difficulty.accuracy = 0.6;
    p.ai.difficulty.damage_multiplier = 1.5;
    p.state_ui.hud.widgets.push(HudWidget {
        id: "w-ai-acc".into(),
        kind: "counter".into(),
        variable: "ai_accuracy".into(),
        label_fa: "دقت دشمن".into(),
        label_en: "Enemy accuracy".into(),
        anchor: "top_left".into(),
        x: 10.0,
        y: 10.0,
        width: 180.0,
        height: 40.0,
        color: "#ffffff".into(),
        max: 1.0,
        icon: String::new(),
        visible: true,
    });
    let issues = validate_project(&p);
    assert!(!has_errors(&issues), "{issues:#?}");
    assert_eq!(difficulty_variables(&p)[0].1, 0.8);
    assert_eq!(difficulty_variables(&p)[1].1, 0.6);
    assert_eq!(difficulty_variables(&p)[2].1, 1.5);
    // Library exposes bilingual difficulty variable metadata and presets.
    let lib = ai_library();
    assert_eq!(lib["difficultyVariables"].as_array().unwrap().len(), 3);
    for a in lib["archetypes"].as_array().unwrap() {
        assert!(!a["nameFa"].as_str().unwrap().trim().is_empty());
        assert!(!a["nameEn"].as_str().unwrap().trim().is_empty());
    }
}

#[test]
fn patrol_behaviour_is_deterministic_for_same_inputs_and_roundtrips() {
    let p = ai_project("patroller");
    let a = patrol_trace_hash(&p, &p.scenes[0], "enemy-1", 12.0, 0.05);
    let b = patrol_trace_hash(&p, &p.scenes[0], "enemy-1", 12.0, 0.05);
    assert_eq!(a, b);
    let trace = simulate_patrol_trace(&p, &p.scenes[0], "enemy-1", 12.0, 0.05);
    assert_eq!(trace.len(), 240);
    assert!(trace.last().unwrap()[0].abs() <= 4.2);
    // Changing route changes trace.
    let mut other = p.clone();
    other.ai.enemies[0].speed = 3.0;
    assert_ne!(
        patrol_trace_hash(&other, &other.scenes[0], "enemy-1", 12.0, 0.05),
        a
    );
    // Canonical save -> load -> save is byte-identical with AI fields.
    let mut p = p;
    p.ai.nav.baked_signature = navmesh_signature(&p, &p.scenes[0], &p.ai.nav);
    let canonical = canonical_json(&p).unwrap();
    let loaded = parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(canonical_json(&loaded).unwrap(), canonical);
    assert_eq!(loaded.ai, p.ai);
}

#[test]
fn enemy_tuning_cards_and_sentences_resolve_onto_ai_config() {
    let p = ai_project("patroller");
    let enemy_node = "enemy-1";
    let mut slots = BTreeMap::new();
    slots.insert("who".into(), json!(enemy_node));
    slots.insert("sight".into(), json!(22.0));
    slots.insert("speed".into(), json!(1.2));
    slots.insert("chase_speed".into(), json!(5.0));
    let behavior =
        ir::sentences::build_sentence_behavior(&p, "enemy_chaser", &slots, "s1").unwrap();
    assert!(behavior
        .cards
        .iter()
        .any(|c| c.card_type == "enemy_ai_brain"));
    let mut with_card = p.clone();
    with_card.behaviors.push(behavior);
    let resolved = resolve_enemy_with_cards(&with_card, &with_card.ai.enemies[0]);
    assert_eq!(resolved.archetype, "chaser");
    assert_eq!(resolved.senses.sight_radius, 22.0);
    assert_eq!(resolved.speed, 1.2);
    assert_eq!(resolved.chase_speed, 5.0);
    assert!(resolved.brain.contains(&"chase".to_string()));
    // Disabled card stack does not tune.
    let mut disabled = with_card.clone();
    disabled.behaviors.last_mut().unwrap().enabled = false;
    let plain = resolve_enemy_with_cards(&disabled, &disabled.ai.enemies[0]);
    assert_eq!(plain.archetype, "patroller");
    assert_eq!(plain.senses.sight_radius, 12.0);
}

#[test]
fn corrupt_and_random_ai_configs_never_panic_and_keep_bilingual_errors() {
    let bytes = br#"{"irVersion":1,"id":"x","nameFa":"x","nameEn":"x","ai":{"nav":{"cellSize":-2},"enemies":[{"id":"e","nodeId":"nope","senses":{"sightRadius":-5},"difficulty":{"accuracy":7}}]}}"#;
    let p = parse_project_bytes(bytes).unwrap();
    let issues = validate_project(&p);
    assert!(has_errors(&issues));
    for i in issues.iter().filter(|i| i.code.starts_with("AI_")) {
        assert!(!i.message_fa.trim().is_empty(), "fa empty for {}", i.code);
        assert!(!i.message_en.trim().is_empty(), "en empty for {}", i.code);
    }
    let _ = parse_project_bytes(b"{\"ai\":");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn arbitrary_ai_parameters_never_panic(
        radius in -5.0f64..10.0,
        height in -2.0f64..12.0,
        cone in 0.0f64..400.0,
        speed in -1.0f64..100.0,
        accuracy in -1.0f64..3.0,
        point_x in -60.0f64..60.0,
        point_z in -60.0f64..60.0,
    ) {
        let mut p = ai_project("chaser");
        p.ai.nav.agent_radius = radius;
        p.ai.nav.agent_height = height;
        p.ai.enemies[0].senses.sight_cone_deg = cone;
        p.ai.enemies[0].speed = speed;
        p.ai.enemies[0].difficulty.accuracy = accuracy;
        p.ai.enemies[0].patrol_points = vec![[point_x, 0.0, point_z], [0.0, 0.0, 0.0]];
        let issues = validate_project(&p);
        for i in issues {
            prop_assert!(!i.message_fa.trim().is_empty());
            prop_assert!(!i.message_en.trim().is_empty());
        }
        let _ = canonical_json(&p);
        let _ = simulate_patrol_trace(&p, &p.scenes[0], "enemy-1", 2.0, 0.1);
    }
}

#[test]
fn ai_slice_golden_contract_matches_committed_fixture() {
    let mut p = ai_project("patroller");
    p.ai.nav.baked_signature = navmesh_signature(&p, &p.scenes[0], &p.ai.nav);
    p.ai.enemies[0].senses.sight_radius = 14.0;
    p.ai.enemies[0].senses.sight_cone_deg = 85.0;
    let canonical = canonical_json(&p).unwrap();
    let hash = content_hash(&p).unwrap();
    let grid = bake_walk_grid(&p, &p.scenes[0], &p.ai.nav);
    let fixture_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    if std::env::var("UPDATE_AI_GOLDEN").ok().as_deref() == Some("1") {
        std::fs::write(fixture_dir.join("ai_slice.canonical.json"), &canonical).unwrap();
        std::fs::write(fixture_dir.join("ai_slice.hash"), &hash).unwrap();
        std::fs::write(
            fixture_dir.join("ai_slice.grid.txt"),
            format!("{}\n", grid_summary(&grid)),
        )
        .unwrap();
    }
    let want = std::fs::read_to_string(fixture_dir.join("ai_slice.canonical.json")).unwrap();
    assert_eq!(canonical.trim(), want.trim());
    let want_hash = std::fs::read_to_string(fixture_dir.join("ai_slice.hash")).unwrap();
    assert_eq!(hash.trim(), want_hash.trim());
    let want_grid = std::fs::read_to_string(fixture_dir.join("ai_slice.grid.txt")).unwrap();
    assert_eq!(grid_summary(&grid), want_grid.trim());
}

fn grid_summary(g: &WalkGrid) -> String {
    format!(
        "signature={}:width={}:height={}:cell={}:walkable={}:min={},{}",
        g.signature,
        g.width,
        g.height,
        g.cell,
        g.walkable_cells(),
        g.min_x,
        g.min_z
    )
}
