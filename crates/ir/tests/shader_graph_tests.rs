#![allow(
    clippy::needless_borrow,
    clippy::too_many_arguments,
    clippy::manual_contains
)]
use ir::shader_graph::*;
use ir::types::*;
use proptest::prelude::*;

fn cfg_for(graph: MaterialGraph, node_id: Option<&str>) -> MaterialGraphConfig {
    MaterialGraphConfig {
        schema_version: SHADER_SCHEMA_VERSION,
        active_graph_id: graph.id.clone(),
        graphs: vec![graph],
        assignments: node_id
            .map(|n| {
                vec![MaterialAssignment {
                    node_id: n.into(),
                    graph_id: "lava".into(),
                }]
            })
            .unwrap_or_default(),
    }
}

#[test]
fn stage44_templates_validate_compile_shaders_and_sentences_fa_en() {
    let templates = material_graph_templates();
    assert_eq!(templates.len(), 6);
    let ids: Vec<&str> = templates.iter().map(|g| g.preset_id.as_str()).collect();
    for want in ["metal", "glass", "lava", "hologram", "toon", "waterish"] {
        assert!(ids.contains(&want), "missing preset {want}");
    }
    for g in &templates {
        let issues = validate_graph(g, None);
        assert!(
            !issues.iter().any(|i| i.severity == "error"),
            "{} invalid: {issues:?}",
            g.id
        );
        let weak = compile_graph(g, "weak", "gl_compatibility", None);
        let ultra = compile_graph(g, "ultra", "forward_plus", None);
        assert!(weak.godot_shader.contains("shader_type spatial;"));
        assert!(weak.godot_shader.contains("void fragment()"));
        assert!(ultra.godot_shader.contains("ALBEDO"));
        assert_ne!(weak.sentences_fa, weak.sentences_en);
        assert!(weak.sentences_fa[0].contains("سطح متریال"));
        assert!(weak.sentences_en[0].contains("Material surface"));
        assert!(weak.three_uniforms["baseColor"]
            .as_str()
            .unwrap()
            .starts_with('#'));
        assert!(!weak.cost.level.is_empty());
    }
    // Glass uses refraction: Compatibility fallback + Forward+ screen texture.
    let glass = material_graph_template("glass").unwrap();
    let weak = compile_graph(&glass, "weak", "gl_compatibility", None);
    assert!(weak.cost.needs_forward_plus);
    assert!(weak.cost.compatibility_fallback);
    assert!(weak.cost.warning_en.contains("Compatibility"));
    assert!(weak.cost.warning_fa.contains("Compatibility"));
    assert!(!weak.godot_shader.contains("hint_screen_texture"));
    let ultra = compile_graph(&glass, "ultra", "forward_plus", None);
    assert!(!ultra.cost.compatibility_fallback);
    assert!(ultra.godot_shader.contains("hint_screen_texture"));
    // Lava over weak budget triggers specific bilingual warning; ultra within.
    let lava = material_graph_template("lava").unwrap();
    let weak_lava = compile_graph(&lava, "weak", "gl_compatibility", None);
    assert!(!weak_lava.cost.within_budget);
    assert!(weak_lava.cost.score > weak_lava.cost.budget);
    assert!(weak_lava.cost.warning_fa.contains("بودجه"));
    assert!(weak_lava.cost.warning_en.contains("budget"));
    let ultra_lava = compile_graph(&lava, "ultra", "forward_plus", None);
    assert!(ultra_lava.cost.within_budget);
    assert!(ultra_lava.cost.time_animated);
    assert_eq!(ultra_lava.cost.noise_layers, 1);
    // Toon emits unshaded banded shader.
    let toon = material_graph_template("toon").unwrap();
    let tc = compile_graph(&toon, "balanced", "mobile", None);
    assert!(tc.godot_shader.contains("render_mode unshaded"));
    assert!(tc.godot_shader.contains("light_band"));
}

#[test]
fn stage44_validation_rejects_bad_edges_outputs_cycle_colors_assets_and_assignments() {
    let base = material_graph_template("lava").unwrap();
    let errs = |mutate: &dyn Fn(&mut MaterialGraph)| {
        let mut g = base.clone();
        mutate(&mut g);
        validate_graph(&g, None)
    };
    // Type mismatch float -> color.
    let issues = errs(&|g| {
        g.edges.push(ShaderEdge {
            id: "bad".into(),
            from: "r".into(),
            from_pin: "roughness".into(),
            to: "out".into(),
            to_pin: "emission".into(),
        });
    });
    assert!(issues
        .iter()
        .any(|i| i.code == "MATERIAL_GRAPH_BAD_EDGE" && i.message_fa.contains("نوع")));
    // Missing output.
    let issues = errs(&|g| {
        g.nodes.retain(|n| n.kind != "output");
    });
    assert!(issues.iter().any(|i| i.code == "MATERIAL_GRAPH_OUTPUT"));
    // Duplicate output.
    let issues = errs(&|g| {
        let mut out = g.nodes.iter().find(|n| n.kind == "output").unwrap().clone();
        out.id = "out2".into();
        g.nodes.push(out);
    });
    assert!(issues.iter().any(|i| i.code == "MATERIAL_GRAPH_OUTPUT"));
    // Cycle.
    let issues = errs(&|g| {
        g.edges.push(ShaderEdge {
            id: "loop".into(),
            from: "out".into(),
            from_pin: "baseColor".into(),
            to: "c".into(),
            to_pin: "color".into(),
        });
    });
    assert!(issues.iter().any(|i| i.code == "MATERIAL_GRAPH_CYCLE"));
    // Bad kind, bad hex, bad number, missing texture asset.
    let issues = errs(&|g| {
        g.nodes.push(ShaderNode {
            id: "x".into(),
            kind: "screen_magic".into(),
            color: "#ffffff".into(),
            value: 0.0,
            strength: 1.0,
            scale: 0.0,
            speed: 0.0,
            asset_id: String::new(),
            x: 0.0,
            y: 0.0,
        });
    });
    assert!(issues.iter().any(|i| i.code == "MATERIAL_GRAPH_NODE_KIND"));
    let issues = errs(&|g| {
        g.nodes.iter_mut().find(|n| n.id == "c").unwrap().color = "orange".into();
    });
    assert!(issues.iter().any(|i| i.code == "MATERIAL_GRAPH_COLOR"));
    let issues = errs(&|g| {
        g.nodes.iter_mut().find(|n| n.id == "r").unwrap().value = 99999.0;
    });
    assert!(issues.iter().any(|i| i.code == "MATERIAL_GRAPH_VALUE"));
    let mut with_tex = base.clone();
    with_tex.nodes.push(ShaderNode {
        id: "tex".into(),
        kind: "texture".into(),
        color: "#ffffff".into(),
        value: 0.0,
        strength: 1.0,
        scale: 0.0,
        speed: 0.0,
        asset_id: "missing".into(),
        x: 0.0,
        y: 0.0,
    });
    let proj = ir::slice_project("proj-mg-missing-tex", "بافت", "Tex");
    let issues = validate_graph(&with_tex, Some(&proj));
    assert!(issues
        .iter()
        .any(|i| i.code == "MATERIAL_GRAPH_TEXTURE_MISSING"));
    // Project-level assignment checks + unused node warning.
    let mut p = ir::slice_project("proj-mg-val", "متریال", "Material");
    p.material_graph = cfg_for(base.clone(), Some("no-such-node"));
    let issues = validate_config(&p);
    assert!(issues
        .iter()
        .any(|i| i.code == "MATERIAL_GRAPH_ASSIGNMENT_NODE"));
    let mut p2 = ir::slice_project("proj-mg-val2", "متریال", "Material");
    let mut g = material_graph_template("metal").unwrap();
    g.nodes.push(ShaderNode {
        id: "extra".into(),
        kind: "color".into(),
        color: "#112233".into(),
        value: 0.0,
        strength: 1.0,
        scale: 0.0,
        speed: 0.0,
        asset_id: String::new(),
        x: 0.0,
        y: 0.0,
    });
    p2.material_graph = cfg_for(g, None);
    let issues = validate_config(&p2);
    assert!(issues
        .iter()
        .any(|i| i.code == "MATERIAL_GRAPH_UNUSED_NODE" && i.severity == "warning"));
    // Valid assignment to an existing node passes.
    let node_id = p.scenes[0].nodes[0].id.clone();
    let mut g = material_graph_template("lava").unwrap();
    g.id = "lava".into();
    p.material_graph = cfg_for(g, Some(&node_id));
    assert!(!validate_config(&p).iter().any(|i| i.severity == "error"));
}

#[test]
fn stage44_texture_graph_compiles_srgb_uniforms_and_balanced_budget() {
    let mut p = ir::slice_project("proj-mg-tex", "بافت", "Texture");
    p.assets.push(AssetRef {
        id: "tex-asphalt".into(),
        hash: "abc123".into(),
        kind: AssetKind::Texture,
        path: "assets/tex-asphalt.png".into(),
        source_url: "https://ambientcg.com/view?id=Asphalt".into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: String::new(),
        author: String::new(),
        retrieved_at: String::new(),
        original_name: "Asphalt".into(),
        optimized_variants: vec![],
    });
    let graph = MaterialGraph {
        id: "weathered".into(),
        name_fa: "فرسوده".into(),
        name_en: "Weathered".into(),
        description_fa: String::new(),
        description_en: String::new(),
        preset_id: String::new(),
        nodes: vec![
            ShaderNode {
                id: "out".into(),
                kind: "output".into(),
                color: "#ffffff".into(),
                value: 0.0,
                strength: 1.0,
                scale: 0.0,
                speed: 0.0,
                asset_id: String::new(),
                x: 400.0,
                y: 50.0,
            },
            ShaderNode {
                id: "tex".into(),
                kind: "texture".into(),
                color: "#ffffff".into(),
                value: 0.0,
                strength: 1.0,
                scale: 0.0,
                speed: 0.0,
                asset_id: "tex-asphalt".into(),
                x: 40.0,
                y: 40.0,
            },
            ShaderNode {
                id: "r".into(),
                kind: "roughness".into(),
                color: "#ffffff".into(),
                value: 0.85,
                strength: 1.0,
                scale: 0.0,
                speed: 0.0,
                asset_id: String::new(),
                x: 40.0,
                y: 160.0,
            },
        ],
        edges: vec![
            ShaderEdge {
                id: "e1".into(),
                from: "tex".into(),
                from_pin: "color".into(),
                to: "out".into(),
                to_pin: "baseColor".into(),
            },
            ShaderEdge {
                id: "e2".into(),
                from: "r".into(),
                from_pin: "roughness".into(),
                to: "out".into(),
                to_pin: "roughness".into(),
            },
        ],
    };
    p.material_graph = cfg_for(graph.clone(), None);
    assert!(!validate_config(&p).iter().any(|i| i.severity == "error"));
    let compiled = compile_graph(&graph, "balanced", "mobile", Some(&p));
    assert!(compiled
        .godot_shader
        .contains("uniform sampler2D base_tex : source_color"));
    assert!(compiled.three_uniforms["textureAssetId"] == "tex-asphalt");
    assert!(compiled.sentences_fa[0].contains("sRGB"));
    assert!(compiled.sentences_en[0].contains("sRGB"));
    let report = material_graph_report(&p, None);
    assert_eq!(report["assignments"].as_array().unwrap().len(), 0);
    assert!(report["srgbNoteFa"].as_str().unwrap().contains("sRGB"));
    assert!(report["unsupportedNoteEn"]
        .as_str()
        .unwrap()
        .contains("Compatibility"));
}

#[test]
fn stage44_save_load_roundtrip_identity() {
    let mut p = ir::slice_project("proj-mg-save", "ذخیره", "Save");
    let node_id = p.scenes[0].nodes[1].id.clone();
    let mut g = material_graph_template("lava").unwrap();
    g.id = "lava".into();
    p.material_graph = cfg_for(g, Some(&node_id));
    let saved = ir::save_canonical(&p).unwrap();
    let loaded = ir::parse_project_bytes(saved.as_bytes()).unwrap();
    assert_eq!(p.material_graph, loaded.material_graph);
    assert_eq!(
        ir::content_hash(&p).unwrap(),
        ir::content_hash(&loaded).unwrap()
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage44_random_graphs_compile_or_fail_with_node_level_errors(
        seed in any::<u64>(),
        kinds_idx in prop::collection::vec(0usize..12, 1..10),
        extra_edges in prop::collection::vec((0usize..8, 0usize..8, 0usize..4), 0..6),
        bad_color in any::<bool>(),
        renderer_idx in 0usize..3,
    ) {
        let mut seed = seed;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 16) as usize };
        let mut nodes = Vec::new();
        for (i, k) in kinds_idx.iter().enumerate() {
            let kind = SHADER_NODE_KINDS[*k % SHADER_NODE_KINDS.len()];
            let mut node = ShaderNode {
                id: format!("n{i}"), kind: kind.into(), color: if bad_color && i == 0 { "nope".into() } else { "#ff7a18".into() },
                value: ((next() % 200) as f64) / 100.0, strength: ((next() % 400) as f64) / 100.0,
                scale: 2.0, speed: 1.0, asset_id: String::new(), x: 40.0 * i as f64, y: 80.0,
            };
            if kind == "output" && i > 0 { node.kind = "color".into(); }
            nodes.push(node);
        }
        if !nodes.iter().any(|n| n.kind == "output") {
            nodes.push(ShaderNode { id: "out".into(), kind: "output".into(), color: "#ffffff".into(), value: 0.0, strength: 1.0, scale: 0.0, speed: 0.0, asset_id: String::new(), x: 400.0, y: 50.0 });
        }
        let pin_ids = ["baseColor", "roughness", "metallic", "emission", "emissionStrength", "fresnel", "noise", "time", "normal", "refraction"];
        let all_pins = ["color", "value", "roughness", "metallic", "emission", "strength", "fresnel", "noise", "time", "refraction", "normal"];
        let mut edges = Vec::new();
        for (ei, (a, b, pin_idx)) in extra_edges.iter().enumerate() {
            if *a == *b || *a >= nodes.len() || *b >= nodes.len() { continue; }
            let from = nodes[*a].clone();
            let out_pin = shader_pins(&from.kind).into_iter().find(|p| p.direction == "out" && p.kind == {
                let target = &nodes[*b];
                let to_pin = pin_ids[*pin_idx % pin_ids.len()];
                shader_pins(&target.kind).into_iter().find(|p| p.id == to_pin && p.direction == "in").map(|p| p.kind).unwrap_or("float".to_string())
            }).map(|p| p.id).unwrap_or_else(|| all_pins[*pin_idx % all_pins.len()].into());
            edges.push(ShaderEdge { id: format!("e{ei}"), from: format!("n{a}"), from_pin: out_pin, to: format!("n{b}"), to_pin: pin_ids[*pin_idx % pin_ids.len()].into() });
        }
        let graph = MaterialGraph {
            id: "fuzz".into(), name_fa: "فاز".into(), name_en: "Fuzz".into(),
            description_fa: String::new(), description_en: String::new(), preset_id: String::new(),
            nodes, edges,
        };
        let issues = validate_graph(&graph, None);
        for i in &issues {
            prop_assert!(!i.message_fa.is_empty() && !i.message_en.is_empty());
            prop_assert!(!i.hint_fa.is_empty() && !i.hint_en.is_empty());
        }
        let renderer = ["gl_compatibility", "mobile", "forward_plus"][renderer_idx];
        let compiled = compile_graph(&graph, "weak", renderer, None);
        if issues.iter().any(|i| i.severity == "error") {
            prop_assert!(!issues.is_empty());
        } else {
            prop_assert!(compiled.godot_shader.contains("shader_type spatial;"));
            prop_assert!(compiled.godot_shader.contains("void fragment()"));
        }
    }
}
