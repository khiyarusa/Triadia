use command_bus::{Actor, Command, CommandBus};
use ir::content_hash;
use ir::shader_graph::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    ir::slice_project("proj-s44-bus", "متریال", "Material bus")
}
fn config_for(_p: &Project, preset_id: &str, node_id: &str) -> MaterialGraphConfig {
    let mut g = material_graph_template(preset_id).unwrap();
    g.id = preset_id.into();
    MaterialGraphConfig {
        schema_version: SHADER_SCHEMA_VERSION,
        active_graph_id: g.id.clone(),
        graphs: vec![g],
        assignments: vec![MaterialAssignment {
            node_id: node_id.into(),
            graph_id: preset_id.into(),
        }],
    }
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage44_material_graph_command_preview_diff_undo_redo_and_invalid_rejected() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let node = bus.project().scenes[0].nodes[0].id.clone();
    let cfg = config_for(bus.project(), "lava", &node);
    let cmd = Command::SetMaterialGraphConfig {
        config: cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview.diff.summary_en.contains("material graph(s) added"));
    assert!(preview.diff.summary_fa.contains("گراف متریال"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    let out = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(out.diff.summary_en.contains("Material assignment changed"));
    assert_eq!(bus.project().material_graph, cfg);
    let h1 = content_hash(bus.project()).unwrap();
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    // Invalid graph (wrong pin type) rejected by bus, hash unchanged.
    let mut bad = cfg.clone();
    bad.graphs[0].edges.push(ShaderEdge {
        id: "bad".into(),
        from: "r".into(),
        from_pin: "roughness".into(),
        to: "out".into(),
        to_pin: "emission".into(),
    });
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetMaterialGraphConfig { config: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "MATERIAL_GRAPH_BAD_EDGE");
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage44_undo_all_after_material_sequences_restores_hash(
        steps in prop::collection::vec((0u8..6, 0usize..10), 1..7),
    ) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let node = bus.project().scenes[0].nodes[0].id.clone();
        let presets = ["metal", "glass", "lava", "hologram", "toon", "waterish"];
        for (preset_idx, _) in steps {
            let preset = presets[preset_idx as usize % presets.len()];
            let cfg = config_for(bus.project(), preset, &node);
            let _ = bus.apply_batch(actor(), vec![Command::SetMaterialGraphConfig { config: cfg }], true, None);
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
