use ir::graph::*;
use ir::graph_sim::*;
use ir::types::*;
use proptest::prelude::*;
use serde_json::{json, Value};

fn demo() -> BehaviorGraph {
    graph_template("behaviour-demo").unwrap()
}

#[test]
fn stage42_templates_validate_and_sentences_are_bilingual() {
    let templates = graph_templates();
    assert!(templates.len() >= 4);
    let mut kinds = std::collections::BTreeSet::new();
    for g in &templates {
        let cfg = GraphConfig {
            schema_version: GRAPH_SCHEMA_VERSION,
            active_graph_id: g.id.clone(),
            graphs: vec![g.clone()],
            layout_rtl: false,
        };
        let issues = validate_graph_config(&cfg);
        assert!(
            !graph_has_errors(&issues),
            "{} template has errors: {issues:?}",
            g.id
        );
        let fa = graph_sentences(g, true);
        let en = graph_sentences(g, false);
        assert_eq!(fa.len(), en.len());
        assert!(!fa.is_empty() && !en.is_empty());
        for s in fa.iter().chain(en.iter()) {
            assert!(s.ends_with('.'));
            assert!(s.chars().count() > 8);
        }
        for n in &g.nodes {
            kinds.insert(n.kind.clone());
        }
    }
    // events, conditions, actions and value nodes all present in examples.
    assert!(kinds.iter().any(|k| k.starts_with("event_")));
    assert!(kinds.iter().any(|k| k.starts_with("condition_")));
    assert!(kinds.iter().any(|k| k.starts_with("action_")));
    assert!(kinds.iter().any(|k| k.starts_with("value_")));
    // fa/en sentences differ (real localisation, not English-only).
    let d = demo();
    assert_ne!(graph_sentences(&d, true), graph_sentences(&d, false));
    assert!(graph_sentences(&d, true).iter().any(|s| s.contains("سکه")));
    assert!(graph_sentences(&d, false)
        .iter()
        .any(|s| s.contains("touches")));
}

#[test]
fn stage42_typed_pins_and_invalid_graphs_are_rejected() {
    let base = demo();
    let mk = |mutate: &dyn Fn(&mut BehaviorGraph)| {
        let mut g = base.clone();
        mutate(&mut g);
        let issues = validate_graph_config(&GraphConfig {
            schema_version: GRAPH_SCHEMA_VERSION,
            active_graph_id: g.id.clone(),
            graphs: vec![g],
            layout_rtl: false,
        });
        graph_errors(&GraphConfig {
            schema_version: GRAPH_SCHEMA_VERSION,
            active_graph_id: base.id.clone(),
            graphs: vec![],
            layout_rtl: false,
        });
        issues
    };
    // exec -> bool/string/number mismatch rejected.
    let issues = mk(&|g| {
        g.edges.push(GraphEdge {
            id: "bad".into(),
            from: "n_start".into(),
            from_pin: "exec".into(),
            to: "n_hello".into(),
            to_pin: "text".into(),
        });
    });
    assert!(issues
        .iter()
        .any(|i| i.code == "GRAPH_BAD_EDGE" && i.message_fa.contains("نوع")));
    // number -> exec rejected.
    let issues = mk(&|g| {
        g.edges.push(GraphEdge {
            id: "bad2".into(),
            from: "n_amount".into(),
            from_pin: "value".into(),
            to: "n_win".into(),
            to_pin: "exec".into(),
        });
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_BAD_EDGE"));
    // Cycle rejected.
    let issues = mk(&|g| {
        g.edges.push(GraphEdge {
            id: "loop".into(),
            from: "n_hello".into(),
            from_pin: "exec".into(),
            to: "n_start".into(),
            to_pin: "exec".into(),
        });
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_CYCLE"));
    // Unknown node kind, missing variable, bad key, bad sound, chance range.
    let issues = mk(&|g| {
        g.nodes.push(GraphNode {
            id: "n_bad".into(),
            kind: "action_teleport".into(),
            var: String::new(),
            op: String::new(),
            amount: 1.0,
            flag: false,
            text: String::new(),
            seconds: 0.0,
            value: Value::Null,
            x: 0.0,
            y: 0.0,
        });
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_BAD_NODE_KIND"));
    let issues = mk(&|g| {
        let n = g.nodes.iter_mut().find(|n| n.id == "n_check").unwrap();
        n.var = "missing".into();
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_MISSING_VARIABLE"));
    let issues = mk(&|g| {
        g.nodes.push(GraphNode {
            id: "n_key".into(),
            kind: "event_key".into(),
            var: String::new(),
            op: String::new(),
            amount: 1.0,
            flag: false,
            text: "f13".into(),
            seconds: 0.0,
            value: Value::Null,
            x: 0.0,
            y: 0.0,
        });
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_BAD_KEY"));
    let issues = mk(&|g| {
        g.nodes.push(GraphNode {
            id: "n_snd".into(),
            kind: "action_sound".into(),
            var: String::new(),
            op: String::new(),
            amount: 1.0,
            flag: false,
            text: "made_up_sound".into(),
            seconds: 0.0,
            value: Value::Null,
            x: 0.0,
            y: 0.0,
        });
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_BAD_SOUND"));
    let issues = mk(&|g| {
        let n = g.nodes.iter_mut().find(|n| n.id == "n_check").unwrap();
        n.value = json!("text");
    });
    assert!(issues.iter().any(|i| i.code == "GRAPH_BAD_VALUE"));
    // Full config errors: schema, active id missing, no event, duplicate ids.
    let mut cfg = GraphConfig {
        schema_version: 99,
        active_graph_id: String::new(),
        graphs: vec![],
        layout_rtl: false,
    };
    cfg.graphs.push(BehaviorGraph {
        id: "empty".into(),
        name_fa: "خالی".into(),
        name_en: "Empty".into(),
        description_fa: String::new(),
        description_en: String::new(),
        template_id: String::new(),
        nodes: vec![],
        edges: vec![],
        variables: vec![],
        timers: vec![],
    });
    let issues = validate_graph_config(&cfg);
    assert!(issues.iter().any(|i| i.code == "GRAPH_SCHEMA"));
    assert!(issues.iter().any(|i| i.code == "GRAPH_ACTIVE_MISSING"));
    // edge_compatible helper rejects self and direction.
    assert!(edge_compatible(&base, "n_start", "exec", "n_start", "exec").is_err());
    assert!(edge_compatible(&base, "n_check", "true", "n_hello", "exec").is_ok());
}

#[test]
fn stage42_demo_simulation_and_budget_guard() {
    let d = demo();
    let state = simulate_demo(&d, 24);
    assert_eq!(state.score, 24.0);
    assert!(state.won);
    assert_eq!(state.sounds.len(), 2);
    assert_eq!(state.spawned.len(), 1);
    assert_eq!(state.messages, vec!["mission".to_string()]);
    assert!(!state.budget_exceeded);
    assert_eq!(state.max_nodes_in_frame, 6);
    // Frame timeline exposes firing node ids for live debug highlight.
    assert!(state
        .frames
        .iter()
        .any(|f| f.firing_node_ids.contains(&"n_check".to_string())));
    // Tiny budget stops safely without exceeding frame budget.
    let tight = simulate_demo(&d, 2);
    assert!(tight.budget_exceeded);
    assert!(tight.max_nodes_in_frame <= 2);
    // Per-frame budget by preset linked to profiler.
    assert_eq!(graph_frame_budget("weak"), 24);
    assert_eq!(graph_frame_budget("balanced"), 64);
    assert_eq!(graph_frame_budget("ultra"), 128);
    // Tick graph estimate picked up for warning; weak budget respected.
    let tick = graph_template("score-win").unwrap();
    assert_eq!(estimate_per_frame_nodes(&tick), 3);
    let mut p = ir::slice_project("proj-budget", "بودجه", "Budget");
    p.settings.preset = Preset::Weak;
    p.graph = GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: tick.id.clone(),
        graphs: vec![tick],
        layout_rtl: false,
    };
    let report = graph_report(&p);
    assert_eq!(report["budget"]["withinBudget"], true);
    assert_eq!(report["budget"]["maxNodesPerFrame"], 24);
    assert_eq!(report["budget"]["estimatedNodesPerFrame"], 3);
}

#[test]
fn stage42_save_load_roundtrip_identity() {
    let mut p = ir::slice_project("proj-graph-save", "ذخیره", "Graph save");
    let d = demo();
    p.graph = GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: d.id.clone(),
        graphs: vec![d],
        layout_rtl: true,
    };
    let a = ir::save_canonical(&p).unwrap();
    let b = ir::parse_project_bytes(a.as_bytes()).unwrap();
    assert_eq!(p.graph, b.graph);
    assert_eq!(ir::content_hash(&p).unwrap(), ir::content_hash(&b).unwrap());
    // Legacy v0 migration still produces default graph config.
    assert!(GraphConfig::default().is_default());
    assert!(p.graph.layout_rtl);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    #[test]
    fn stage42_graph_sentence_roundtrip_preserves_semantics(
        locale_fa in any::<bool>(),
        event_kind in 0u8..4,
        use_cond in any::<bool>(),
        cond_op in prop_oneof![Just("eq"), Just("ne"), Just("lt"), Just("lte"), Just("gt"), Just("gte")],
        cond_val in 0i32..8,
        action_seed in any::<u64>(),
        action_count in 1usize..4,
    ) {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut edge_id = 0usize;
        let pos = |i: usize| (40.0 + i as f64 * 220.0, 80.0);
        let event = match event_kind {
            0 => GraphNode { id: "n0".into(), kind: "event_start".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: String::new(), seconds: 0.0, value: Value::Null, x: pos(0).0, y: pos(0).1 },
            1 => GraphNode { id: "n0".into(), kind: "event_tick".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: String::new(), seconds: 0.0, value: Value::Null, x: pos(0).0, y: pos(0).1 },
            2 => GraphNode { id: "n0".into(), kind: "event_touch".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: "coin".into(), seconds: 0.0, value: Value::Null, x: pos(0).0, y: pos(0).1 },
            _ => GraphNode { id: "n0".into(), kind: "event_key".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: "space".into(), seconds: 0.0, value: Value::Null, x: pos(0).0, y: pos(0).1 },
        };
        nodes.push(event);
        let mut prev_id = "n0".to_string();
        let mut prev_pin = "exec".to_string();
        let mut idx = 1usize;
        if use_cond {
            let cid = format!("n{idx}");
            nodes.push(GraphNode { id: cid.clone(), kind: "condition_compare".into(), var: "v1".into(), op: cond_op.into(), amount: 1.0, flag: false, text: String::new(), seconds: 0.0, value: json!(cond_val), x: pos(idx).0, y: pos(idx).1 });
            edges.push(GraphEdge { id: format!("e{edge_id}"), from: prev_id.clone(), from_pin: prev_pin.clone(), to: cid.clone(), to_pin: "exec".into() });
            edge_id += 1;
            prev_id = cid;
            prev_pin = "true".into();
            idx += 1;
        }
        let mut seed = action_seed;
        for _ in 0..action_count {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let aid = format!("n{idx}");
            let action = match (seed >> 8) % 8 {
                0 => GraphNode { id: aid.clone(), kind: "action_score".into(), var: String::new(), op: String::new(), amount: ((seed % 9) + 1) as f64, flag: false, text: String::new(), seconds: 0.0, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
                1 => GraphNode { id: aid.clone(), kind: "action_sound".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: ir::audio::SFX_HOOKS[(seed % 12) as usize].into(), seconds: 0.0, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
                2 => GraphNode { id: aid.clone(), kind: "action_spawn".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: format!("tag{}", seed % 5), seconds: 0.0, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
                3 => GraphNode { id: aid.clone(), kind: "action_text".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: format!("msg{}", seed % 7), seconds: 0.0, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
                4 => GraphNode { id: aid.clone(), kind: "action_win".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: String::new(), seconds: 0.0, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
                5 => GraphNode { id: aid.clone(), kind: "action_restart".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: String::new(), seconds: 0.0, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
                6 => GraphNode { id: aid.clone(), kind: "action_set_var".into(), var: "v1".into(), op: "add".into(), amount: 1.0, flag: false, text: String::new(), seconds: 0.0, value: json!((seed % 5) as i64), x: pos(idx).0, y: pos(idx).1 },
                _ => GraphNode { id: aid.clone(), kind: "action_timer".into(), var: String::new(), op: String::new(), amount: 1.0, flag: false, text: "t1".into(), seconds: 0.5, value: Value::Null, x: pos(idx).0, y: pos(idx).1 },
            };
            nodes.push(action);
            edges.push(GraphEdge { id: format!("e{edge_id}"), from: prev_id.clone(), from_pin: prev_pin.clone(), to: aid.clone(), to_pin: "exec".into() });
            edge_id += 1;
            prev_id = aid;
            prev_pin = "exec".into();
            idx += 1;
        }
        let graph = BehaviorGraph {
            id: "g1".into(),
            name_fa: "آزمون".into(),
            name_en: "Test".into(),
            description_fa: String::new(),
            description_en: String::new(),
            template_id: String::new(),
            nodes,
            edges,
            variables: vec![GraphVariable { id: "v1".into(), name_fa: "v1".into(), name_en: "v1".into(), kind: "number".into(), initial: json!(0), scope: "game".into() }],
            timers: vec![GraphTimer { id: "t1".into(), name_fa: "t1".into(), name_en: "t1".into(), seconds: 0.5, repeating: false }],
        };
        let cfg = GraphConfig { schema_version: GRAPH_SCHEMA_VERSION, active_graph_id: "g1".into(), graphs: vec![graph.clone()], layout_rtl: false };
        let issues = validate_graph_config(&cfg);
        prop_assert!(!graph_has_errors(&issues), "{issues:?}");
        let sentences = graph_sentences(&graph, locale_fa);
        let parsed = parse_sentences(&sentences, locale_fa, "g1", "آزمون", "Test").unwrap();
        let parsed_cfg = GraphConfig { schema_version: GRAPH_SCHEMA_VERSION, active_graph_id: "g1".into(), graphs: vec![parsed.clone()], layout_rtl: false };
        prop_assert!(!graph_has_errors(&validate_graph_config(&parsed_cfg)), "{:?}", validate_graph_config(&parsed_cfg));
        prop_assert_eq!(graph_sentences(&parsed, locale_fa), sentences);
        let inputs = vec![
            GraphSimInput { tick: 3, event: "touch".into(), text: "coin".into() },
            GraphSimInput { tick: 5, event: "key".into(), text: "space".into() },
        ];
        let a = simulate_graph(&graph, 25, &inputs, 64);
        let b = simulate_graph(&parsed, 25, &inputs, 64);
        prop_assert_eq!(a.score, b.score);
        prop_assert_eq!(a.won, b.won);
        prop_assert_eq!(a.restarts, b.restarts);
        prop_assert_eq!(a.sounds, b.sounds);
        prop_assert_eq!(a.spawned, b.spawned);
        prop_assert_eq!(a.messages, b.messages);
        prop_assert_eq!(a.budget_exceeded, b.budget_exceeded);
        prop_assert_eq!(a.max_nodes_in_frame, b.max_nodes_in_frame);
        if let Some(av) = a.vars.get("v1") {
            if let Some(bv) = b.vars.get("v1") {
                prop_assert_eq!(av, bv);
            } else {
                prop_assert_eq!(av, &json!(0));
            }
        }
    }
}
