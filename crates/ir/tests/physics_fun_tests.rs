use ir::physics_fun::*;
use ir::types::*;
use proptest::prelude::*;

fn project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s46", "فیزیک", "Physics fun");
    p.settings.preset = preset;
    p
}

#[test]
fn stage46_presets_validate_cost_and_sentences_fa_en() {
    let p = project(Preset::Balanced);
    let presets = physics_presets(&p);
    assert_eq!(presets.len(), 3);
    for pr in presets {
        let mut proj = p.clone();
        proj.physics_fun = pr.config.clone();
        assert!(!pr.config.is_default());
        let issues = validate_physics_fun(&proj);
        assert!(
            !issues.iter().any(|i| i.severity == "error"),
            "{} preset invalid: {:?}",
            pr.id,
            issues
        );
        assert!(
            !ir::has_errors(&ir::validate_project(&proj)),
            "{} project invalid",
            pr.id
        );
        let fa = physics_sentences(&pr.config, true);
        let en = physics_sentences(&pr.config, false);
        assert_eq!(fa.len(), en.len());
        assert!(!fa.is_empty() && fa[0] != en[0]);
        let cost = physics_cost(&proj);
        assert!(cost.within_budget, "{} cost {:?}", pr.id, cost);
        assert!(cost.max_debris <= physics_budget(Preset::Balanced).max_debris);
        let report = physics_report(&proj);
        assert!(report["safety"]["safeSpeed"].as_f64().unwrap() > 0.0);
        assert!(report["fracturePipeline"]["mode"]
            .as_str()
            .unwrap()
            .contains("pre-cut"));
    }
}

#[test]
fn stage46_validation_catches_bad_physics() {
    let mut p = project(Preset::Weak);
    p.physics_fun = PhysicsFunConfig {
        destructibles: vec![
            DestructibleDef {
                id: "d1".into(),
                node_id: "missing-node".into(),
                preset: "steel".into(),
                health: 0.0,
                debris_pieces: 1,
                debris_lifetime_secs: 0.1,
                fade_secs: 99.0,
                impulse_threshold: -1.0,
                collider_size: [0.0, 1.0, 1.0],
                pre_cut_asset_id: "ghost-asset".into(),
            },
            DestructibleDef {
                id: "d1".into(),
                node_id: String::new(),
                preset: "crate".into(),
                health: 10.0,
                debris_pieces: 99,
                debris_lifetime_secs: 2.0,
                fade_secs: 1.0,
                impulse_threshold: 1.0,
                collider_size: [1.0; 3],
                pre_cut_asset_id: String::new(),
            },
        ],
        joints: vec![JointDef {
            id: "j".into(),
            kind: "spring".into(),
            node_a: "x".into(),
            node_b: "x".into(),
            anchor_a: [f64::NAN, 0.0, 0.0],
            anchor_b: [0.0; 3],
            axis: [0.0; 3],
            lower_limit: 2.0,
            upper_limit: 1.0,
            max_length: 0.0,
            segments: 99,
            stiffness: 9.0,
        }],
        ragdolls: vec![RagdollDef {
            id: "".into(),
            character_id: "nobody".into(),
            node_id: "missing".into(),
            root_bone: "hips".into(),
            bone_nodes: vec![],
            blend_in_secs: 9.0,
            blend_out_secs: 9.0,
            max_angular_speed: 99.0,
            auto_on_fall: true,
        }],
    };
    let codes: Vec<String> = validate_physics_fun(&p)
        .into_iter()
        .map(|i| i.code)
        .collect();
    for c in [
        "PHYS_BAD_ID",
        "PHYS_BAD_FRACTURE_PRESET",
        "PHYS_NODE_MISSING",
        "PHYS_HEALTH_RANGE",
        "PHYS_DEBRIS_RANGE",
        "PHYS_LIFETIME_RANGE",
        "PHYS_FADE_RANGE",
        "PHYS_THRESHOLD_RANGE",
        "PHYS_SIZE_RANGE",
        "PHYS_PRECUT_ASSET_MISSING",
        "PHYS_JOINT_BAD_KIND",
        "PHYS_JOINT_BAD_NODES",
        "PHYS_JOINT_NAN",
        "PHYS_JOINT_LIMIT_RANGE",
        "PHYS_JOINT_LENGTH_RANGE",
        "PHYS_JOINT_SEGMENTS_RANGE",
        "PHYS_JOINT_STIFFNESS_RANGE",
        "PHYS_RAGDOLL_BAD_ID",
        "PHYS_RAGDOLL_NO_TARGET",
        "PHYS_RAGDOLL_BLEND_RANGE",
        "PHYS_RAGDOLL_ANGULAR_RANGE",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c}: {codes:?}");
    }
    let err = physics_errors(&p);
    assert!(err.iter().any(|i| i.code == "PHYS_BAD_ID"));
}

#[test]
fn stage46_simulation_debris_cap_speed_and_blend_continuity() {
    let mut p = project(Preset::Weak);
    p.physics_fun = PhysicsFunConfig {
        destructibles: (0..4)
            .map(|i| DestructibleDef {
                id: format!("c{i}"),
                node_id: p.scenes[0].nodes[0].id.clone(),
                preset: "crate".into(),
                health: 50.0,
                debris_pieces: 20,
                debris_lifetime_secs: 1.0,
                fade_secs: 0.5,
                impulse_threshold: 2.0,
                collider_size: [1.0; 3],
                pre_cut_asset_id: String::new(),
            })
            .collect(),
        joints: vec![],
        ragdolls: vec![RagdollDef {
            id: "r".into(),
            character_id: String::new(),
            node_id: p.scenes[0].nodes[0].id.clone(),
            root_bone: "hips".into(),
            bone_nodes: vec!["hips".into(), "head".into()],
            blend_in_secs: 0.25,
            blend_out_secs: 0.25,
            max_angular_speed: 10.0,
            auto_on_fall: true,
        }],
    };
    let ids: Vec<String> = p
        .physics_fun
        .destructibles
        .iter()
        .map(|d| d.id.clone())
        .collect();
    let sim = simulate_physics(&p, 90, &ids, 7);
    assert!(sim.finite);
    assert!(sim.debris_spawned <= sim.max_debris_cap);
    assert!(sim.debris_live <= sim.max_debris_cap);
    assert!(sim.max_speed_seen <= sim.max_speed_cap + 1e-6);
    assert!(sim.ragdoll_blend > 0.0 && sim.ragdoll_blend <= 1.0);
    // Blend starts exactly at 0 so there is no pose jump.
    assert_eq!(ragdoll_blend(0.0, 0.25, 0.25, None), 0.0);
    assert!(ragdoll_blend(0.25, 0.25, 0.25, None) == 1.0);
    assert_eq!(ragdoll_blend(0.0, 0.25, 0.25, Some(0.0)), 1.0);
    // Safety tunnelling limit.
    let safe = tunnelling_safe_speed(0.5, 0.25, PHYSICS_DT);
    assert!(safe <= 0.0); // radius 0.5 (diameter 1m) cannot fit 0.25m wall => preset cap applies
    assert!(body_safe_speed(&p, 0.1) <= physics_budget(Preset::Weak).max_speed);
    let clamped = clamp_body_speed([1000.0, 0.0, 0.0], 18.0);
    assert!((clamped[0] - 18.0).abs() < 1e-6);
    assert_eq!(
        clamp_body_speed([f64::NAN, 1.0, 0.0], 18.0),
        [0.0, 0.0, 0.0]
    );
}

#[test]
fn stage46_save_load_roundtrip_identity() {
    let mut p = project(Preset::Ultra);
    p.physics_fun = physics_preset_for(&p, "breakable_crate_wall").unwrap();
    let json = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    assert!(physics_report(&back)["presets"].as_array().unwrap().len() == 3);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage46_random_joint_setups_never_nan_or_explode(
        preset_idx in 0usize..3,
        lengths in prop::collection::vec(0.1f64..20.0, 0..6),
        segments in prop::collection::vec(2u32..24, 0..6),
        stiffness in prop::collection::vec(0.05f64..2.0, 0..6),
        anchors in prop::collection::vec((prop::array::uniform3(-10.0f64..10.0), prop::array::uniform3(-10.0f64..10.0)), 0..6),
        seed in any::<u64>(),
    ) {
        let preset = [Preset::Weak, Preset::Balanced, Preset::Ultra][preset_idx];
        let mut proj = project(preset);
        let nid = proj.scenes[0].nodes[0].id.clone();
        let mut joints = Vec::new();
        let kinds = ["hinge", "slider", "rope", "chain"];
        for i in 0..lengths.len() {
            let (a, b) = anchors.get(i % anchors.len().max(1)).copied().unwrap_or(([0.0; 3], [0.0; 3]));
            joints.push(JointDef {
                id: format!("j{i}"),
                kind: kinds[i % kinds.len()].into(),
                node_a: nid.clone(),
                node_b: nid.clone(),
                anchor_a: a,
                anchor_b: b,
                axis: [0.0, 1.0, 0.0],
                lower_limit: -1.0,
                upper_limit: 1.0,
                max_length: lengths[i],
                segments: *segments.get(i).unwrap_or(&4) % 24 + 2,
                stiffness: stiffness.get(i).copied().unwrap_or(1.0),
            });
        }
        // Same node_a/node_b would be invalid; use pairs of real nodes when available.
        let nodes: Vec<String> = proj.scenes[0].nodes.iter().map(|n| n.id.clone()).collect();
        for (i, j) in joints.iter_mut().enumerate() {
            if nodes.len() >= 2 {
                j.node_a = nodes[i % nodes.len()].clone();
                j.node_b = nodes[(i + 1) % nodes.len()].clone();
            }
        }
        proj.physics_fun = PhysicsFunConfig { destructibles: vec![], joints, ragdolls: vec![] };
        let sim = simulate_physics(&proj, 120, &[], seed);
        prop_assert!(sim.finite);
        prop_assert!(sim.max_speed_seen <= physics_budget(preset).max_speed + 1e-6);
        for b in &sim.bodies {
            prop_assert!(b.pos.iter().all(|v| v.is_finite()));
            prop_assert!(b.vel.iter().all(|v| v.is_finite()));
        }
    }
}
