use command_bus::{Actor, Command, CommandBus};
use ir::agent::*;
use ir::agent_tools::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;

fn proj() -> Project {
    slice_project("proj-s31-bus", "ابزار", "Tools bus")
}

#[test]
fn scene_tool_commands_go_through_bus_with_undo_and_confirm() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let player = bus.project().scenes[0]
        .nodes
        .iter()
        .find(|n| n.tags.iter().any(|t| t == "player"))
        .unwrap()
        .id
        .clone();
    let box_cmd = build_scene_tool_commands(
        bus.project(),
        "place_box",
        &json!({"name":"Agent box","position":[0,2,0],"size":[2,0.4,2],"color":"#4dd4c6"}),
    )
    .unwrap();
    let cmds: Vec<Command> = box_cmd
        .into_iter()
        .map(|v| serde_json::from_value(v).unwrap())
        .collect();
    // Preview works, then execute audited agent batch.
    let pv = bus.preview_transaction(&cmds).unwrap();
    assert!(
        pv.diff.human_en.join(" ").contains("add")
            || !pv.diff.added_nodes.is_empty()
            || pv.diff.changed
    );
    let out = bus
        .apply_batch(Actor::agent("place_box", 4), cmds, true, None)
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("place_box"));
    assert_eq!(out.audit.token_cost, Some(4));
    assert_eq!(bus.project().scenes[0].nodes.len(), 17);
    // Move + material + rotate + scale through the same bus.
    for (tool, args) in [
        (
            "move_entity",
            json!({"nodeId":player,"position":[1.0,2.0,3.0]}),
        ),
        (
            "rotate_entity",
            json!({"nodeId":player,"rotationDeg":[0.0,45.0,0.0]}),
        ),
        (
            "scale_entity",
            json!({"nodeId":player,"scale":[1.2,1.2,1.2]}),
        ),
        (
            "set_material",
            json!({"nodeId":player,"color":"#ffb703","roughness":0.4,"metalness":0.2}),
        ),
        (
            "place_light",
            json!({"name":"Agent light","position":[0.0,4.0,0.0],"intensity":1.5}),
        ),
        (
            "place_camera",
            json!({"name":"Agent camera","position":[0.0,3.0,9.0],"fov":50.0}),
        ),
        (
            "place_spawn",
            json!({"name":"Agent spawn","position":[0.0,0.5,4.0]}),
        ),
    ] {
        let vals = build_scene_tool_commands(bus.project(), tool, &args).unwrap();
        let cs: Vec<Command> = vals
            .into_iter()
            .map(|v| serde_json::from_value(v).unwrap())
            .collect();
        bus.apply_batch(Actor::agent(tool, 4), cs, true, None)
            .unwrap();
    }
    let p = bus.project();
    let player_node = p.scenes[0].nodes.iter().find(|n| n.id == player).unwrap();
    assert_eq!(player_node.transform.position, [1.0, 2.0, 3.0]);
    assert_eq!(player_node.transform.rotation_euler_deg, [0.0, 45.0, 0.0]);
    assert_eq!(player_node.transform.scale, [1.2, 1.2, 1.2]);
    assert!(!has_errors(&validate_project(p)));
    // Terrain broad tool needs confirmation for agent actor.
    let h_before_terr = bus.project_hash();
    let terr = build_scene_tool_commands(
        bus.project(),
        "generate_terrain",
        &json!({"preset":"hills","seed":7,"amplitude":6.0}),
    )
    .unwrap();
    let tcmds: Vec<Command> = terr
        .into_iter()
        .map(|v| serde_json::from_value(v).unwrap())
        .collect();
    let denied = bus
        .apply_batch(
            Actor::agent("generate_terrain", 8),
            tcmds.clone(),
            false,
            None,
        )
        .unwrap_err();
    assert_eq!(denied.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), h_before_terr);
    bus.apply_batch(Actor::agent("generate_terrain", 8), tcmds, true, None)
        .unwrap();
    assert!(bus.project().scenes[0].terrain.is_some());
    // Undo everything -> exact initial hash.
    while bus.undo().is_ok() {}
    assert_eq!(bus.project_hash(), before);
    // SaveVisionRun inverse exact.
    let run = VisionRun {
        id: "vision-1-test".into(),
        brief: "room".into(),
        goal_fa: "اتاق".into(),
        goal_en: "Room".into(),
        source: "play".into(),
        viewpoint: "orbit".into(),
        status: "done".into(),
        max_iterations: 3,
        max_steps: 8,
        budget_tokens: 80,
        iterations: vec![],
        total_tokens: 4,
        stopped_reason_fa: "".into(),
        stopped_reason_en: "".into(),
        message_fa: "".into(),
        message_en: "".into(),
        created_seq: 1,
    };
    let mut bus2 = CommandBus::new(proj());
    let h0 = bus2.project_hash();
    bus2.apply(
        Actor::agent("agent_vision", 4),
        Command::SaveVisionRun { run: run.clone() },
        true,
    )
    .unwrap();
    assert_eq!(bus2.project().agent.vision_runs.len(), 1);
    let after = bus2.project_hash();
    bus2.undo().unwrap();
    assert_eq!(bus2.project_hash(), h0);
    bus2.redo().unwrap();
    assert_eq!(bus2.project_hash(), after);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn property_random_tool_sequences_undo_restores_exact_hash(ops in prop::collection::vec((0u8..6, 0.0f64..10.0), 1..8)) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let player = bus.project().scenes[0].nodes.iter().find(|n| n.tags.iter().any(|t| t == "player")).unwrap().id.clone();
        let mut nodes_created = 0;
        for (kind, val) in ops {
            let (tool, args) = match kind {
                0 => ("place_box", json!({"name": format!("B{}", nodes_created), "position":[val, 1.0, 0.0], "size":[1.0,1.0,1.0]})),
                1 => ("move_entity", json!({"nodeId": player, "position":[val, 2.0, 3.0]})),
                2 => ("rotate_entity", json!({"nodeId": player, "rotationDeg":[0.0, val * 10.0, 0.0]})),
                3 => ("scale_entity", json!({"nodeId": player, "scale":[1.0 + val*0.05, 1.0, 1.0]})),
                4 => ("set_material", json!({"nodeId": player, "color":"#4dd4c6", "roughness": (val/10.0)})),
                _ => ("place_light", json!({"name": format!("L{}", nodes_created), "position":[val, 3.0, 0.0]})),
            };
            if kind == 0 || kind == 5 { nodes_created += 1; }
            let vals = build_scene_tool_commands(bus.project(), tool, &args).unwrap();
            let cs: Vec<Command> = vals.into_iter().map(|v| serde_json::from_value(v).unwrap()).collect();
            bus.apply_batch(Actor::agent(tool, 4), cs, true, None).unwrap();
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), initial);
    }
}
