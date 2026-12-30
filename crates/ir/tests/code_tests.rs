use ir::code::*;
use ir::code_interp::*;
use ir::graph::*;
use ir::graph_sim::*;
use proptest::prelude::*;
use serde_json::json;

fn module(source: &str) -> CodeModule {
    CodeModule {
        id: "m1".into(),
        name_fa: "کد".into(),
        name_en: "Code".into(),
        language: CODE_LANGUAGE.into(),
        source: source.into(),
        enabled: true,
        history: vec![],
    }
}
fn cfg(source: &str) -> CodeConfig {
    CodeConfig {
        schema_version: CODE_SCHEMA_VERSION,
        modules: vec![module(source)],
    }
}

#[test]
fn stage43_snippets_and_hybrid_demo_are_valid() {
    for s in code_snippets() {
        let src = s["source"].as_str().unwrap();
        let a = analyze_source(src, "snippet");
        assert!(a.is_ok(), "snippet {} invalid: {:?}", s["id"], a.err());
    }
    let code = hybrid_demo_code();
    assert!(validate_code_config(&code).is_empty());
    let a = analyze_module(&code.modules[0]);
    assert!(a.valid);
    let names: Vec<&str> = a.functions.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"on_start") && names.contains(&"award_coin"));
    let g = hybrid_demo_graph();
    let cfg_g = GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: g.id.clone(),
        graphs: vec![g],
        layout_rtl: false,
    };
    let gi = validate_graph_config(&cfg_g);
    assert!(!graph_has_errors(&gi), "{gi:?}");
    assert_eq!(code_api_help().len(), 7);
}

#[test]
fn stage43_validation_translates_errors_with_hints_fa_en() {
    let cases: Vec<(&str, &str)> = vec![
        (
            "func on_start():\n    FileAccess.open(\"x\")\n",
            "CODE_BANNED_API",
        ),
        (
            "func on_start():\n    OS.execute(\"rm\")\n",
            "CODE_BANNED_API",
        ),
        (
            "func on_start():\n    var i = 0\n    while i < 3:\n        i = i + 1\n",
            "CODE_BANNED_API",
        ),
        (
            "func on_start():\n    api_add_score(unknown)\n",
            "CODE_UNKNOWN_VAR",
        ),
        (
            "func on_start():\n    api_add_score(\"unterminated)\n",
            "CODE_SYNTAX",
        ),
        ("func on_start():\n   api_add_score(1)\n", "CODE_INDENT"),
        (
            "var top = 1\nfunc on_start():\n    pass\n",
            "CODE_TOP_LEVEL",
        ),
        ("func on_start():\n    api_add_score()\n", "CODE_API_ARGS"),
        (
            "func on_start():\n    mystery_call(1)\n",
            "CODE_UNKNOWN_CALL",
        ),
        ("func on_start():\n    var i = 4\n", "CODE_OK_MARKER"),
    ];
    for (src, expected) in cases {
        if expected == "CODE_OK_MARKER" {
            assert!(analyze_source(src, "m1").is_ok());
            continue;
        }
        let errs = analyze_source(src, "m1").err().unwrap_or_default();
        assert!(
            errs.iter().any(|e| e.code == expected),
            "expected {expected} for {src:?}, got {errs:?}"
        );
        for e in &errs {
            assert!(!e.message_fa.is_empty() && !e.message_en.is_empty());
            assert!(!e.hint_fa.is_empty() && !e.hint_en.is_empty());
            assert!(!e.message_en.contains("Parser Error:"));
        }
    }
    // Recursion, loop bounds and duplicate functions across modules.
    let errs = analyze_source("func a():\n    b()\n\nfunc b():\n    a()\n", "m1").unwrap_err();
    assert!(errs.iter().any(|e| e.code == "CODE_RECURSION"));
    let errs = analyze_source(
        "func on_start():\n    for i in range(0, 300):\n        pass\n",
        "m1",
    )
    .unwrap_err();
    assert!(errs.iter().any(|e| e.code == "CODE_LOOP_LIMIT"));
    let mut c = cfg("func on_start():\n    pass\n");
    let mut m2 = module("func on_start():\n    pass\n");
    m2.id = "m2".into();
    c.modules.push(m2);
    let issues = validate_code_config(&c);
    assert!(issues.iter().any(|i| i.code == "CODE_DUPLICATE_FUNCTION"));
    // Over-limit source and unknown language.
    let long = format!(
        "func on_start():\n    pass\n# {}",
        "x".repeat(CODE_MAX_SOURCE_BYTES)
    );
    let errs = analyze_source(&long, "m1").unwrap_err();
    assert!(errs.iter().any(|e| e.code == "CODE_TOO_LONG"));
    let mut bad_lang = cfg("func on_start():\n    pass\n");
    bad_lang.modules[0].language = "python".into();
    assert!(validate_code_config(&bad_lang)
        .iter()
        .any(|i| i.code == "CODE_LANGUAGE"));
    // Runtime error translation never dumps raw compiler text.
    let (fa, en) = translate_runtime_error("Parser Error: Expected token");
    assert!(!fa.is_empty() && en.contains("syntax"), "fa={fa} en={en}");
}

#[test]
fn stage43_interpreter_handles_functions_branch_loop_and_api_effects() {
    let src = r#"func helper(x):
    if x >= 2:
        return x * 2
    return x + 1

func on_start():
    api_add_score(helper(3))
    var total = 0
    for i in range(1, 4):
        total = total + i
    api_set_var("total", total)
    var prev = api_get_var("total")
    api_set_var("seen", prev)
    api_log("score ready")
    api_play_sound("pickup")
    api_play_sound("not_a_sound")
    api_spawn("spark")
    api_trigger_graph("go")
"#;
    let prog = analyze_source(src, "m1").unwrap();
    let (_, effects) = run_function(&prog, "on_start", vec![], &Default::default(), 5000).unwrap();
    assert!(effects.contains(&CodeEffect::AddScore(6.0)));
    assert!(effects.contains(&CodeEffect::SetVar("total".into(), CVal::Num(6.0))));
    assert!(effects.contains(&CodeEffect::SetVar("seen".into(), CVal::Num(6.0))));
    assert!(effects.contains(&CodeEffect::Log("score ready".into())));
    assert_eq!(
        effects
            .iter()
            .filter(|e| matches!(e, CodeEffect::PlaySound(_)))
            .count(),
        1
    );
    assert!(effects.contains(&CodeEffect::Spawn("spark".into())));
    assert!(effects.contains(&CodeEffect::TriggerGraph("go".into(), String::new())));
    // Depth/ops limits: long loop bounded statically, runtime ops capped.
    let src2 = "func on_start():\n    for i in range(0, 64):\n        api_add_score(1)\n";
    let prog2 = analyze_source(src2, "m1").unwrap();
    let err = run_function(&prog2, "on_start", vec![], &Default::default(), 20).unwrap_err();
    assert_eq!(err.code, "CODE_RUNTIME_LIMIT");
}

#[test]
fn stage43_hybrid_graph_and_code_demo_matches_graph_only() {
    let graph_only = graph_template("behaviour-demo").unwrap();
    let g_only = simulate_demo(&graph_only, 24);
    let hybrid = simulate_demo_with_code(&hybrid_demo_graph(), &hybrid_demo_code(), 24);
    assert_eq!(g_only.score, hybrid.score);
    assert_eq!(g_only.won, hybrid.won);
    assert_eq!(g_only.sounds, hybrid.sounds);
    assert_eq!(g_only.spawned, hybrid.spawned);
    assert_eq!(g_only.messages, hybrid.messages);
    assert_eq!(g_only.vars, hybrid.vars);
    assert!(hybrid.code_errors.is_empty(), "{:?}", hybrid.code_errors);
    assert_eq!(hybrid.score, 24.0);
    assert!(hybrid.won);
    assert_eq!(hybrid.vars.get("coins").and_then(|v| v.as_f64()), Some(2.0));
    assert_eq!(hybrid.sounds.len(), 2);
    assert_eq!(hybrid.spawned.len(), 1);
    assert_eq!(hybrid.messages, vec!["mission".to_string()]);
}

#[test]
fn stage43_save_load_and_history_snapshots_identity() {
    let mut c = cfg("func on_start():\n    api_add_score(1)\n");
    c = upsert_module(c, module("func on_start():\n    api_add_score(2)\n"));
    assert_eq!(c.modules[0].history.len(), 1);
    assert!(c.modules[0].history[0].source.contains("api_add_score(1)"));
    let mut next = cfg("func on_start():\n    api_add_score(3)\n");
    next.modules[0].history.clear();
    record_history(&cfg("func on_start():\n    api_add_score(2)\n"), &mut next);
    assert_eq!(next.modules[0].history.len(), 1);
    assert!(next.modules[0].history[0]
        .source
        .contains("api_add_score(2)"));
    let mut p = ir::slice_project("proj-code-save", "کد", "Code save");
    p.code = c;
    let saved = ir::save_canonical(&p).unwrap();
    let loaded = ir::parse_project_bytes(saved.as_bytes()).unwrap();
    assert_eq!(p.code, loaded.code);
    assert_eq!(
        ir::content_hash(&p).unwrap(),
        ir::content_hash(&loaded).unwrap()
    );
    // Runtime report shape includes translated errors and api help.
    let report = code_report(&p);
    assert_eq!(report["language"], CODE_LANGUAGE);
    assert_eq!(report["apiHelp"].as_array().unwrap().len(), 7);
    assert_eq!(report["modules"][0]["analysis"]["valid"], true);
    assert!(report["runtimeErrors"]["syntax"]["en"]
        .as_str()
        .unwrap()
        .contains("syntax"));
    assert!(!report["runtimeErrors"]["syntax"]["fa"]
        .as_str()
        .unwrap()
        .is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage43_graph_code_parity_on_generated_behaviours(
        amount in 1i32..25,
        add in 0i32..8,
        hook_idx in 0usize..12,
        tag_n in 0u8..5,
        msg_n in 0u8..5,
    ) {
        let hook = ir::audio::SFX_HOOKS[hook_idx];
        let tag = format!("tag{tag_n}");
        let msg = format!("msg{msg_n}");
        let mk_node = |id: &str, kind: &str, text: &str, var: &str, op: &str, amount: f64, value: serde_json::Value, x: f64| GraphNode {
            id: id.into(), kind: kind.into(), var: var.into(), op: op.into(), amount,
            flag: false, text: text.into(), seconds: 0.0, value, x, y: 80.0,
        };
        let mk_edge = |id: &str, from: &str, to: &str| GraphEdge {
            id: id.into(), from: from.into(), from_pin: "exec".into(), to: to.into(), to_pin: "exec".into(),
        };
        let variables = vec![GraphVariable {
            id: "v1".into(), name_fa: "v1".into(), name_en: "v1".into(),
            kind: "number".into(), initial: json!(0), scope: "game".into(),
        }];
        let graph_only = BehaviorGraph {
            id: "parity-graph".into(), name_fa: "گراف".into(), name_en: "Graph".into(),
            description_fa: String::new(), description_en: String::new(), template_id: String::new(),
            nodes: vec![
                mk_node("n0", "event_start", "", "", "", 1.0, serde_json::Value::Null, 0.0),
                mk_node("n1", "action_score", "", "", "", amount as f64, serde_json::Value::Null, 200.0),
                mk_node("n2", "action_set_var", "", "v1", "add", 1.0, json!(add), 400.0),
                mk_node("n3", "action_sound", hook, "", "", 1.0, serde_json::Value::Null, 600.0),
                mk_node("n4", "action_spawn", &tag, "", "", 1.0, serde_json::Value::Null, 800.0),
                mk_node("n5", "action_text", &msg, "", "", 1.0, serde_json::Value::Null, 1000.0),
            ],
            edges: vec![
                mk_edge("e1", "n0", "n1"), mk_edge("e2", "n1", "n2"),
                mk_edge("e3", "n2", "n3"), mk_edge("e4", "n3", "n4"), mk_edge("e5", "n4", "n5"),
            ],
            variables: variables.clone(),
            timers: vec![],
        };
        let hybrid_graph = BehaviorGraph {
            id: "parity-hybrid".into(), name_fa: "ترکیبی".into(), name_en: "Hybrid".into(),
            description_fa: String::new(), description_en: String::new(), template_id: String::new(),
            nodes: vec![
                mk_node("n0", "event_start", "", "", "", 1.0, serde_json::Value::Null, 0.0),
                mk_node("n1", "action_call_code", "run_all", "", "", 1.0, serde_json::Value::Null, 200.0),
            ],
            edges: vec![mk_edge("e1", "n0", "n1")],
            variables,
            timers: vec![],
        };
        let source = format!(
            "func run_all():\n    api_add_score({amount})\n    var cur = api_get_var(\"v1\")\n    api_set_var(\"v1\", cur + {add})\n    api_play_sound(\"{hook}\")\n    api_spawn(\"{tag}\")\n    api_log(\"{msg}\")\n"
        );
        let code = cfg(&source);
        prop_assert!(validate_code_config(&code).is_empty(), "{:?}", validate_code_config(&code));
        let a = simulate_graph(&graph_only, 5, &[], 64);
        let b = simulate_graph_with_code(&hybrid_graph, Some(&code), 5, &[], 64);
        prop_assert_eq!(a.score, b.score);
        prop_assert_eq!(a.vars, b.vars);
        prop_assert_eq!(a.sounds, b.sounds);
        prop_assert_eq!(a.spawned, b.spawned);
        prop_assert_eq!(a.messages, b.messages);
        prop_assert_eq!(a.won, b.won);
        prop_assert!(b.code_errors.is_empty());
    }

    #[test]
    fn stage43_fuzzed_code_cannot_escape_api_sandbox(
        banned_idx in 0usize..10,
        call_style in 0u8..4,
        text in "[a-zA-Z0-9_\"()]{0,24}",
    ) {
        let banned = ["FileAccess", "OS", "HTTPRequest", "ClassDB", "Engine", "get_tree", "ResourceLoader", "Input", "DisplayServer", "ProjectSettings"][banned_idx];
        let src = match call_style {
            0 => format!("func on_start():\n    {banned}.x({text})\n"),
            1 => format!("func on_start():\n    {banned} = 1\n"),
            2 => format!("func on_start():\n    api_log(\"{text}\")\n    {banned}({text})\n"),
            _ => format!("func on_start():\n    # {banned} {text}\n    api_add_score(1)\n"),
        };
        match analyze_source(&src, "fuzz") {
            Err(errs) => {
                if call_style != 3 {
                    prop_assert!(errs.iter().any(|e| e.code.contains("CODE_")));
                }
            }
            Ok(prog) => {
                // Only safe effects can be produced by construction.
                if let Ok((_, effects)) = run_function(&prog, "on_start", vec![], &Default::default(), 2000) {
                    for e in effects {
                        let safe = matches!(e, CodeEffect::AddScore(_) | CodeEffect::SetVar(_, _) | CodeEffect::PlaySound(_) | CodeEffect::TriggerGraph(_, _) | CodeEffect::Log(_) | CodeEffect::Spawn(_));
                        prop_assert!(safe);
                    }
                }
                prop_assert_eq!(call_style, 3);
            }
        }
    }
}
