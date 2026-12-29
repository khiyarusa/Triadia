use ir::agent::*;
use ir::agent_tools::*;
use ir::types::*;
use ir::{parse_project_bytes, save_canonical, validate_project, IssueSeverity};
use proptest::prelude::*;
use serde_json::json;

fn proj() -> Project {
    ir::slice_project("proj-s31-ir", "ابزار", "Tools")
}

#[test]
fn registry_has_schemas_units_ranges_bilingual_examples_and_errors() {
    let tools = scene_tool_registry();
    assert!(tools.len() >= 9, "{}", tools.len());
    let ids: std::collections::BTreeSet<&str> = tools.iter().map(|t| t.id.as_str()).collect();
    for need in [
        "place_box",
        "move_entity",
        "rotate_entity",
        "scale_entity",
        "set_material",
        "place_light",
        "place_camera",
        "generate_terrain",
        "place_spawn",
    ] {
        assert!(ids.contains(need), "missing tool {need}");
    }
    for t in &tools {
        assert!(
            !t.name_fa.trim().is_empty() && !t.name_en.trim().is_empty(),
            "{}",
            t.id
        );
        assert!(!t.description_fa.trim().is_empty() && !t.description_en.trim().is_empty());
        assert!(t.input_schema["type"] == "object", "{}", t.id);
        assert!(t.input_schema["properties"].is_object(), "{}", t.id);
        assert!(!t.error_codes.is_empty(), "{}", t.id);
        assert!(
            !t.examples_fa.is_empty() && !t.examples_en.is_empty(),
            "{}",
            t.id
        );
        assert!(t.cost_tokens > 0, "{}", t.id);
        assert!(!t.command_kinds.is_empty(), "{}", t.id);
        assert!(["none", "broad", "delete", "download"].contains(&t.confirmation.as_str()));
    }
    let pb = scene_tool_def("place_box").unwrap();
    assert_eq!(pb.input_schema["properties"]["position"]["unit"], "m");
    assert_eq!(
        pb.input_schema["properties"]["size"]["items"]["minimum"],
        0.1
    );
    assert_eq!(
        pb.input_schema["properties"]["size"]["items"]["maximum"],
        100.0
    );
    let rot = scene_tool_def("rotate_entity").unwrap();
    assert_eq!(rot.input_schema["properties"]["rotationDeg"]["unit"], "deg");
    let cam = scene_tool_def("place_camera").unwrap();
    assert_eq!(cam.input_schema["properties"]["fov"]["unit"], "deg");
    assert_eq!(cam.input_schema["properties"]["fov"]["minimum"], 20.0);
    assert_eq!(cam.input_schema["properties"]["fov"]["maximum"], 110.0);
    // viewports deterministic fa/en neutral.
    let p = proj();
    for vp in VISION_VIEWPOINTS {
        let a = vision_viewpoint(&p, vp).unwrap();
        let b = vision_viewpoint(&p, vp).unwrap();
        assert_eq!(a, b);
        assert!(a.position.iter().all(|v| v.is_finite()));
        assert!(a.fov >= 20.0 && a.fov <= 110.0);
        assert!(!a.name_fa.is_empty() && !a.name_en.is_empty());
    }
    assert_ne!(
        vision_viewpoint(&p, "top").unwrap().position,
        vision_viewpoint(&p, "front").unwrap().position
    );
    let err = vision_viewpoint(&p, "roof").unwrap_err();
    assert_eq!(err.code, "AGENT_VISION_VIEWPOINT");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
}

#[test]
fn tool_argument_validation_is_strict_never_clamps_and_bilingual() {
    let p = proj();
    let box_ok = build_scene_tool_commands(
        &p,
        "place_box",
        &json!({"name":"A","position":[0,1,0],"size":[2,0.4,3],"color":"#4dd4c6"}),
    )
    .unwrap();
    assert_eq!(box_ok.len(), 1);
    assert_eq!(box_ok[0]["type"], "createNode");
    let player = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.tags.iter().any(|t| t == "player"))
        .unwrap()
        .id
        .clone();
    let mv = build_scene_tool_commands(
        &p,
        "move_entity",
        &json!({"nodeId":player,"position":[1,2,3]}),
    )
    .unwrap();
    assert_eq!(mv[0]["type"], "setTransform");
    assert_eq!(mv[0]["transform"]["position"], json!([1.0, 2.0, 3.0]));
    let mt = build_scene_tool_commands(
        &p,
        "set_material",
        &json!({"nodeId":player,"color":"#ff0000","roughness":0.4}),
    )
    .unwrap();
    assert_eq!(mt.len(), 3);
    // Out of range rejected (not clamped).
    let e = build_scene_tool_commands(
        &p,
        "place_box",
        &json!({"name":"A","position":[0,1,0],"size":[200,1,1]}),
    )
    .unwrap_err();
    assert_eq!(e.code, "AGENT_TOOL_RANGE");
    assert!(e.message_en.contains("rejected"));
    assert!(!e.message_fa.is_empty());
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "rotate_entity",
            &json!({"nodeId":player,"rotationDeg":[4000,0,0]})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_RANGE"
    );
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "scale_entity",
            &json!({"nodeId":player,"scale":[0.01,1,1]})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_RANGE"
    );
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "place_camera",
            &json!({"name":"C","position":[0,1,0],"fov":200})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_RANGE"
    );
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "generate_terrain",
            &json!({"preset":"moon","seed":1,"amplitude":5})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_ARGS"
    );
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "move_entity",
            &json!({"nodeId":"ghost","position":[0,0,0]})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_NODE_MISSING"
    );
    let camera = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Camera)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "set_material",
            &json!({"nodeId":camera,"color":"#ff0000"})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_COMPONENT_MISSING"
    );
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "place_box",
            &json!({"name":"A","position":[0,0,0],"size":[1,1,1],"extra":1})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_ARGS"
    );
    assert_eq!(
        build_scene_tool_commands(&p, "place_box", &json!({"name":"A","position":[0,0,0]}))
            .unwrap_err()
            .code,
        "AGENT_TOOL_ARGS"
    );
    assert_eq!(
        build_scene_tool_commands(
            &p,
            "place_box",
            &json!({"name":"A","position":[0,0,0],"size":[1,1,1],"color":"red"})
        )
        .unwrap_err()
        .code,
        "AGENT_TOOL_ARGS"
    );
    assert_eq!(
        build_scene_tool_commands(&p, "nope", &json!({}))
            .unwrap_err()
            .code,
        "AGENT_TOOL_UNKNOWN"
    );
    let terr = build_scene_tool_commands(
        &p,
        "generate_terrain",
        &json!({"preset":"hills","seed":7,"amplitude":8}),
    )
    .unwrap();
    assert_eq!(terr.last().unwrap()["type"], "terrainGenerate");
}

#[test]
fn vision_brief_fa_en_parity_critique_and_run_roundtrip() {
    let p = proj();
    let fa = vision_brief_calls("یک اتاق کوچک ۴×۴ با نور و نقطهٔ شروع بساز", &p);
    let en = vision_brief_calls("build a small 4x4 room with light and spawn", &p);
    assert_eq!(fa.len(), en.len());
    assert_eq!(fa.len(), 7);
    for (a, b) in fa.iter().zip(en.iter()) {
        assert_eq!(a.tool, b.tool);
        assert_eq!(a.args["size"], b.args["size"]);
    }
    assert_eq!(fa[0].tool, "place_box");
    assert_eq!(fa[5].tool, "place_light");
    assert_eq!(fa[6].tool, "place_spawn");
    let before = vision_critique(&p, "build a room with light and spawn", "abc", 20000);
    assert!(!before.passed);
    assert!(before
        .checks
        .iter()
        .any(|c| !c.passed && c.id == "room_shell"));
    // Simulate built room in project IR tags.
    let mut built = p.clone();
    for i in 0..5 {
        let mut n = built.scenes[0].nodes[0].clone();
        n.id = format!("vision-box-{i}");
        n.tags = vec!["agent_tool".into(), "vision".into(), "agent_room".into()];
        built.scenes[0].root_node_ids.push(n.id.clone());
        built.scenes[0].nodes.push(n);
    }
    let mut light = built.scenes[0].nodes.last().unwrap().clone();
    light.id = "vision-light".into();
    light.kind = NodeKind::Light;
    light.tags = vec!["agent_tool".into(), "vision_light".into()];
    built.scenes[0].root_node_ids.push(light.id.clone());
    built.scenes[0].nodes.push(light);
    let mut spawn = built.scenes[0].nodes.last().unwrap().clone();
    spawn.id = "vision-spawn".into();
    spawn.kind = NodeKind::Spawn;
    spawn.tags = vec!["agent_tool".into(), "vision_spawn".into()];
    built.scenes[0].root_node_ids.push(spawn.id.clone());
    built.scenes[0].nodes.push(spawn);
    let after = vision_critique(&built, "build a room with light and spawn", "abc", 20000);
    assert!(after.passed, "{after:?}");
    let small = vision_critique(&built, "build a room with light and spawn", "abc", 100);
    assert!(!small.passed);
    // Save/load round-trip with vision run in IR + validation.
    let run = VisionRun {
        id: "vision-1-abcd".into(),
        brief: "build a room".into(),
        goal_fa: "ساخت اتاق".into(),
        goal_en: "Build a room".into(),
        source: "play".into(),
        viewpoint: "orbit".into(),
        status: "done".into(),
        max_iterations: 3,
        max_steps: 10,
        budget_tokens: 80,
        iterations: vec![VisionIteration {
            index: 1,
            source: "play".into(),
            viewpoint: "orbit".into(),
            screenshot_hash: "abc".into(),
            screenshot_bytes: 20000,
            passed: true,
            checks: after.checks.clone(),
            critique_fa: after.critique_fa.clone(),
            critique_en: after.critique_en.clone(),
            corrections: vec![],
            tokens_spent: 0,
        }],
        total_tokens: 4,
        stopped_reason_fa: "تمام".into(),
        stopped_reason_en: "Done".into(),
        message_fa: "تمام".into(),
        message_en: "Done".into(),
        created_seq: 1,
    };
    built.agent.vision_runs.push(run);
    let errs: Vec<String> = validate_project(&built)
        .into_iter()
        .filter(|i| i.severity == IssueSeverity::Error)
        .map(|i| format!("{} {}", i.code, i.message_en))
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let bytes = save_canonical(&built).unwrap();
    let parsed = parse_project_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(save_canonical(&parsed).unwrap(), bytes);
    assert_eq!(parsed.agent.vision_runs.len(), 1);
    // Over-cap run validation flagged.
    let mut bad = built.clone();
    bad.agent.vision_runs[0].max_iterations = 99;
    bad.agent.vision_runs[0].total_tokens = 999;
    let codes: Vec<String> = validate_project(&bad).into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"AGENT_VISION".into()));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn property_tool_args_roundtrip_and_out_of_range_rejected(pos in prop::array::uniform3(-500.0f64..500.0), sz in prop::array::uniform3(0.1f64..100.0)) {
        let p = proj();
        let args = json!({"name":"Box","position":pos,"size":sz});
        let cmds = build_scene_tool_commands(&p, "place_box", &args).unwrap();
        let node = &cmds[0]["node"];
        prop_assert!((node["transform"]["position"][0].as_f64().unwrap() - pos[0]).abs() < 1e-9);
        let bad = json!({"name":"Box","position":[pos[0], pos[1], pos[2]+1000.0],"size":sz});
        prop_assert_eq!(build_scene_tool_commands(&p, "place_box", &bad).unwrap_err().code, "AGENT_TOOL_RANGE");
    }
}
