use ir::procedural::*;
use ir::types::*;
use proptest::prelude::*;

fn apply_generated(mut p: Project, generator: &str, seed: u64, params: &ProcParams) -> Project {
    let out = generate_proc(&p, generator, seed, params, 0).unwrap();
    p.scenes[0]
        .root_node_ids
        .push(out.batch.root_node_id.clone());
    p.scenes[0].nodes.extend(out.nodes);
    p.procedural.batches.push(out.batch);
    p
}

#[test]
fn stage34_generators_are_deterministic_editable_and_within_caps() {
    for preset in [Preset::Weak, Preset::Balanced, Preset::Ultra] {
        let caps = preset_caps(preset);
        for gen in ["city", "forest", "room"] {
            let mut p = ir::slice_project("proj-s34-ir", "رویه‌ای", "Procedural");
            p.settings.preset = preset;
            let params = ProcParams {
                density: 1.0,
                floors: 8,
                ..ProcParams::default()
            };
            let g1 = generate_proc(&p, gen, 17, &params, 0).unwrap();
            let g2 = generate_proc(&p, gen, 17, &params, 0).unwrap();
            assert_eq!(g1.batch, g2.batch, "{gen} batch must be deterministic");
            assert_eq!(
                serde_json::to_string(&g1.nodes).unwrap(),
                serde_json::to_string(&g2.nodes).unwrap(),
                "{gen} nodes must be deterministic"
            );
            assert!(g1.nodes.len() <= caps.max_nodes, "{gen} node cap");
            assert!(g1.batch.stats.nodes <= caps.max_nodes);
            assert!(g1.batch.stats.instanced <= caps.max_instances);
            assert!(g1.batch.stats.estimated_triangles <= caps.max_triangles);
            // Root group + every item editable under it.
            assert_eq!(g1.nodes[0].id, g1.batch.root_node_id);
            assert!(g1
                .nodes
                .iter()
                .skip(1)
                .all(|n| n.parent_id.as_deref() == Some(g1.batch.root_node_id.as_str())));
            let p2 = apply_generated(p, gen, 17, &params);
            assert!(!ir::has_errors(&ir::validate_project(&p2)));
            // Same seed on an identical fresh project gives identical hash.
            let mut p3 = ir::slice_project("proj-s34-ir", "رویه‌ای", "Procedural");
            p3.settings.preset = preset;
            let p3 = apply_generated(p3, gen, 17, &params);
            assert_eq!(
                ir::content_hash(&p2).unwrap(),
                ir::content_hash(&p3).unwrap()
            );
        }
    }
    // Different seeds produce different layouts.
    let p = ir::slice_project("proj-s34-ir", "رویه‌ای", "Procedural");
    let a = generate_proc(&p, "city", 1, &ProcParams::default(), 0).unwrap();
    let b = generate_proc(&p, "city", 2, &ProcParams::default(), 0).unwrap();
    assert_ne!(a.batch.id, b.batch.id);
    assert_ne!(
        serde_json::to_string(&a.nodes).unwrap(),
        serde_json::to_string(&b.nodes).unwrap()
    );
}

#[test]
fn stage34_validation_rejects_bad_params_and_missing_nodes() {
    let p = ir::slice_project("proj-s34-val", "رویه‌ای", "Procedural");
    let bad = ProcParams {
        density: 5.0,
        ..ProcParams::default()
    };
    assert_eq!(
        generate_proc(&p, "city", 1, &bad, 0).unwrap_err().code,
        "PROCGEN_DENSITY"
    );
    assert_eq!(
        generate_proc(&p, "nope", 1, &ProcParams::default(), 0)
            .unwrap_err()
            .code,
        "PROCGEN_GENERATOR"
    );
    assert_eq!(
        generate_proc(
            &p,
            "room",
            1,
            &ProcParams {
                width: 1.0,
                ..ProcParams::default()
            },
            0
        )
        .unwrap_err()
        .code,
        "PROCGEN_ROOM_SIZE"
    );
    let mut p2 = apply_generated(p, "room", 3, &ProcParams::default());
    p2.procedural.batches[0].stats.nodes = 9999;
    assert!(ir::validate_project(&p2)
        .iter()
        .any(|i| i.code == "PROCGEN_BUDGET" && i.severity == ir::IssueSeverity::Error));
    p2.procedural.batches[0].stats.nodes = 0;
    p2.scenes[0]
        .nodes
        .retain(|n| n.id != p2.procedural.batches[0].node_ids[0]);
    assert!(ir::validate_project(&p2)
        .iter()
        .any(|i| i.code == "PROCGEN_NODE_MISSING"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn property_random_procgen_stays_in_preset_caps_and_deterministic(
        gen in prop_oneof![Just("city"), Just("forest"), Just("room")],
        seed in 0u64..10000,
        density in 0.1f64..1.0,
        size in 12.0f64..120.0,
        floors in 1u32..6,
        preset in prop_oneof![Just(Preset::Weak), Just(Preset::Balanced), Just(Preset::Ultra)],
    ) {
        let mut p = ir::slice_project("proj-s34-prop", "رویه‌ای", "Procedural");
        p.settings.preset = preset;
        let params = ProcParams { size, density, floors, ..ProcParams::default() };
        let caps = preset_caps(preset);
        let a = generate_proc(&p, gen, seed, &params, 0).unwrap();
        let b = generate_proc(&p, gen, seed, &params, 0).unwrap();
        prop_assert_eq!(&a.batch, &b.batch);
        prop_assert!(a.batch.stats.nodes <= caps.max_nodes);
        prop_assert!(a.batch.stats.instanced <= caps.max_instances);
        prop_assert!(a.batch.stats.estimated_triangles <= caps.max_triangles);
        let q = apply_generated(p, gen, seed, &params);
        prop_assert!(!ir::has_errors(&ir::validate_project(&q)));
        let json = serde_json::to_string(&q).unwrap();
        let loaded: Project = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(serde_json::to_string(&loaded).unwrap(), json);
    }
}
