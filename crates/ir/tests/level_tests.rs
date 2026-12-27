use ir::level::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn box_node(id: &str, pos: [f64; 3], size: [f64; 3]) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: id.into(),
        transform: Transform {
            position: pos,
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box { size },
            },
            Component::Material {
                color: "#7ec8e3".into(),
                roughness: 0.6,
                metalness: 0.1,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec![],
    }
}

fn project_with_prefab() -> Project {
    let mut p = blank_project("proj-level", "چیدمان", "Level");
    let pid = p.scenes[0].id.clone();
    let prefab = PrefabDef {
        id: "prefab-pillar".into(),
        name_fa: "ستون".into(),
        name_en: "Pillar".into(),
        nodes: vec![
            box_node("base", [0.0, 0.5, 0.0], [1.0, 1.0, 1.0]),
            Node {
                id: "top".into(),
                parent_id: Some("base".into()),
                name: "Top".into(),
                transform: Transform::at(0.0, 1.0, 0.0),
                kind: NodeKind::Prop,
                components: vec![Component::Mesh {
                    shape: MeshShape::Sphere { radius: 0.4 },
                }],
                visible: true,
                locked: false,
                tags: vec!["cap".into()],
            },
        ],
    };
    p.prefabs.push(prefab);
    p.scenes[0].nodes.push(Node {
        id: "inst-1".into(),
        parent_id: None,
        name: "Pillar 1".into(),
        transform: Transform::at(3.0, 0.0, -2.0),
        kind: NodeKind::Group,
        components: vec![Component::PrefabInstance {
            prefab_id: "prefab-pillar".into(),
            overrides: vec![PrefabOverride {
                node_id: "base".into(),
                field: "material.color".into(),
                value: serde_json::json!("#ff0000"),
            }],
        }],
        visible: true,
        locked: false,
        tags: vec![],
    });
    p.scenes[0].root_node_ids.push("inst-1".into());
    p.behaviors.clear();
    let _ = pid;
    p
}

#[test]
fn override_paths_apply_get_and_reject_bad_values() {
    let mut n = box_node("n", [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    for (field, value) in [
        ("name", serde_json::json!("Renamed")),
        ("visible", serde_json::json!(false)),
        ("locked", serde_json::json!(true)),
        ("tags", serde_json::json!(["a", "b"])),
        ("transform.position", serde_json::json!([1.0, 2.0, 3.0])),
        ("transform.scale", serde_json::json!([2.0, 2.0, 2.0])),
        ("material.color", serde_json::json!("#112233")),
        ("material.roughness", serde_json::json!(0.2)),
        ("mesh.size", serde_json::json!([4.0, 2.0, 6.0])),
    ] {
        apply_override_to_node(&mut n, field, &value).unwrap();
        assert_eq!(get_override_value(&n, field).unwrap(), value, "{field}");
    }
    assert_eq!(n.name, "Renamed");
    assert!(!n.visible && n.locked);
    assert_eq!(n.tags, vec!["a", "b"]);
    assert_eq!(n.transform.position, [1.0, 2.0, 3.0]);
    assert!(apply_override_to_node(&mut n, "material.roughness", &serde_json::json!(5)).is_ok());
    // roughness clamps; invalid type is rejected
    assert!(apply_override_to_node(&mut n, "material.color", &serde_json::json!(12)).is_err());
    assert!(apply_override_to_node(&mut n, "visible", &serde_json::json!("yes")).is_err());
    assert!(apply_override_to_node(&mut n, "bogus.field", &serde_json::json!(1)).is_err());
    assert!(
        apply_override_to_node(&mut n, "transform.position", &serde_json::json!([1.0, 2.0]))
            .is_err()
    );
    assert!(get_override_value(&n, "nope").is_err());
}

#[test]
fn prefab_instances_expand_with_parenting_overrides_and_nesting() {
    let mut p = project_with_prefab();
    let nodes = expand_scene_nodes(&p, &p.scenes[0]).unwrap();
    assert_eq!(nodes.len(), 3, "instance + 2 prefab nodes");
    let base = nodes.iter().find(|n| n.id == "inst-1:base").unwrap();
    assert_eq!(base.parent_id.as_deref(), Some("inst-1"));
    let top = nodes.iter().find(|n| n.id == "inst-1:top").unwrap();
    assert_eq!(top.parent_id.as_deref(), Some("inst-1:base"));
    let color = base
        .components
        .iter()
        .find_map(|c| match c {
            Component::Material { color, .. } => Some(color.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(color, "#ff0000");
    assert_eq!(p.prefabs[0].nodes[0].components.len(), 2);

    // Nested prefab: outer prefab contains an instance of inner prefab.
    let outer = PrefabDef {
        id: "prefab-outer".into(),
        name_fa: "بیرونی".into(),
        name_en: "Outer".into(),
        nodes: vec![
            box_node("frame", [0.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
            Node {
                id: "inner-inst".into(),
                parent_id: None,
                name: "Inner".into(),
                transform: Transform::at(1.0, 0.0, 0.0),
                kind: NodeKind::Group,
                components: vec![Component::PrefabInstance {
                    prefab_id: "prefab-pillar".into(),
                    overrides: vec![PrefabOverride {
                        node_id: "top".into(),
                        field: "name".into(),
                        value: serde_json::json!("Nested top"),
                    }],
                }],
                visible: true,
                locked: false,
                tags: vec![],
            },
        ],
    };
    p.prefabs.push(outer);
    p.scenes[0].nodes.push(Node {
        id: "outer-1".into(),
        parent_id: None,
        name: "Outer 1".into(),
        transform: Transform::at(0.0, 0.0, 5.0),
        kind: NodeKind::Group,
        components: vec![Component::PrefabInstance {
            prefab_id: "prefab-outer".into(),
            overrides: vec![PrefabOverride {
                node_id: "frame".into(),
                field: "name".into(),
                value: serde_json::json!("Frame override"),
            }],
        }],
        visible: true,
        locked: false,
        tags: vec![],
    });
    p.scenes[0].root_node_ids.push("outer-1".into());
    let expanded = expand_scene_nodes(&p, &p.scenes[0]).unwrap();
    assert!(expanded
        .iter()
        .any(|n| n.id == "outer-1:frame" && n.name == "Frame override"));
    let nested = expanded
        .iter()
        .find(|n| n.id == "outer-1:inner-inst:top")
        .unwrap();
    assert_eq!(nested.name, "Nested top");
    assert_eq!(nested.parent_id.as_deref(), Some("outer-1:inner-inst:base"));
    // Editing prefab updates instances except overrides.
    let mut updated = p.clone();
    updated.prefabs[0].nodes[0].name = "RenamedBase".into();
    let exp2 = expand_scene_nodes(&updated, &updated.scenes[0]).unwrap();
    assert!(exp2
        .iter()
        .any(|n| n.id == "inst-1:base" && n.name == "RenamedBase"));
    assert!(exp2
        .iter()
        .any(|n| n.id == "outer-1:inner-inst:base" && n.name == "RenamedBase"));
}

#[test]
fn prefab_cycle_and_validation_errors_have_bilingual_messages() {
    let mut p = project_with_prefab();
    p.prefabs[0].nodes.push(Node {
        id: "loop".into(),
        parent_id: None,
        name: "Loop".into(),
        transform: Transform::default(),
        kind: NodeKind::Group,
        components: vec![Component::PrefabInstance {
            prefab_id: "prefab-pillar".into(),
            overrides: vec![],
        }],
        visible: true,
        locked: false,
        tags: vec![],
    });
    let issues = validate_project(&p);
    assert!(issues.iter().any(|i| i.code == "PREFAB_CYCLE"));
    let err = expand_scene_nodes(&p, &p.scenes[0]).err().unwrap();
    assert!(err.contains("prefab"));
    assert!(issues
        .iter()
        .any(|i| i.code == "PREFAB_CYCLE" && !i.message_fa.is_empty() && !i.message_en.is_empty()));

    let mut bad_override = project_with_prefab();
    if let Some(Component::PrefabInstance { overrides, .. }) =
        bad_override.scenes[0].nodes[0].components.first_mut()
    {
        overrides.push(PrefabOverride {
            node_id: "missing".into(),
            field: "name".into(),
            value: serde_json::json!("x"),
        });
    }
    let issues = validate_project(&bad_override);
    assert!(issues.iter().any(|i| i.code == "PREFAB_OVERRIDE"));
}

#[test]
fn snap_engine_grid_angle_vertex_surface_deterministic() {
    let req = SnapRequest {
        point: [1.24, 0.3, -2.76],
        grid: 0.5,
        angle_step: 15.0,
        mode: "grid".into(),
        grid_enabled: true,
        surface: false,
        candidates: vec![],
        vertex_threshold: 0.35,
        terrain_points: vec![],
    };
    let r = snap_point(&req);
    assert_eq!(r.point, [1.0, 0.5, -3.0]);
    assert_eq!(r.snapped_to, "grid");
    assert_eq!(snap_grid(-0.76, 0.5), -1.0);
    assert_eq!(snap_angle(37.4, 15.0), 30.0);
    assert_eq!(snap_angle(38.0, 15.0), 45.0);

    let vertex = snap_point(&SnapRequest {
        point: [0.1, 0.1, 0.05],
        mode: "vertex".into(),
        grid_enabled: false,
        candidates: vec![[0.2, 0.0, 0.1], [5.0, 0.0, 0.0]],
        ..req.clone()
    });
    assert_eq!(vertex.point, [0.2, 0.0, 0.1]);
    assert_eq!(vertex.snapped_to, "vertex");

    let surface = snap_point(&SnapRequest {
        point: [1.1, 0.0, 1.2],
        mode: "surface".into(),
        surface: true,
        grid_enabled: false,
        terrain_points: vec![[1.0, 2.5, 1.0], [2.0, 4.0, 2.0]],
        ..req.clone()
    });
    assert_eq!(surface.point[1], 2.5);
    assert_eq!(surface.snapped_to, "surface");
}

#[test]
fn scatter_positions_seeded_min_spaced_and_surface_scatter_bounds() {
    let a = scatter_positions([1.0, 0.0, -2.0], 12.0, 40, 77, 2.0);
    let b = scatter_positions([1.0, 0.0, -2.0], 12.0, 40, 77, 2.0);
    let c = scatter_positions([1.0, 0.0, -2.0], 12.0, 40, 78, 2.0);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.len(), 40);
    for p in &a {
        let dx = p[0] - 1.0;
        let dz = p[2] + 2.0;
        assert!(dx * dx + dz * dz <= 12.0 * 12.0 + 1e-6);
    }
    for i in 0..a.len() {
        for j in i + 1..a.len() {
            let d = ((a[i][0] - a[j][0]).powi(2) + (a[i][2] - a[j][2]).powi(2)).sqrt();
            assert!(d >= 2.0 - 1e-6, "min spacing violated: {d}");
        }
    }
}

#[test]
fn transform_compose_bounds_and_spatial_grid() {
    let parent = Transform {
        position: [10.0, 0.0, 0.0],
        rotation_euler_deg: [0.0, 90.0, 0.0],
        scale: [1.0, 1.0, 1.0],
    };
    let child = Transform {
        position: [0.0, 2.0, 1.0],
        rotation_euler_deg: [0.0, 0.0, 0.0],
        scale: [2.0, 2.0, 2.0],
    };
    let composed = compose_transforms(&parent, &child);
    // Y 90deg maps local +z to world +x.
    assert!((composed.position[0] - 11.0).abs() < 1e-6);
    assert!((composed.position[1] - 2.0).abs() < 1e-6);
    assert!((composed.position[2]).abs() < 1e-6);
    assert!((composed.rotation_euler_deg[1] - 90.0).abs() < 1e-6);

    let nodes = vec![
        box_node("a", [0.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
        box_node("b", [5.0, 0.0, 0.0], [2.0, 2.0, 2.0]),
    ];
    let sel = selection_bounds(&nodes, &["a".into(), "b".into()]).unwrap();
    assert_eq!(sel.min, [-1.0, -1.0, -1.0]);
    assert_eq!(sel.max, [6.0, 1.0, 1.0]);
    assert_eq!(sel.center(), [2.5, 0.0, 0.0]);

    let mut grid = SpatialGrid::new(1.0);
    assert!(grid.is_empty());
    grid.insert([0.0, 0.0, 0.0]);
    grid.insert([5.0, 0.0, 0.0]);
    assert_eq!(grid.len(), 2);
    assert!(grid.any_within([0.4, 0.0, 0.0], 0.5).is_some());
    assert!(grid.any_within([2.5, 0.0, 0.0], 0.5).is_none());
}

#[test]
fn layout_validation_warns_overlap_floating_and_out_of_bounds() {
    let mut p = project_with_prefab();
    let mut t = Terrain::flat(32, [20.0, 20.0], 4.0, 1);
    t.height_scale = 0.5;
    p.scenes[0].terrain = Some(t);
    // Two overlapping colliders near origin.
    for id in ["ov-a", "ov-b"] {
        let mut n = box_node(id, [0.0, 0.5, 0.0], [2.0, 2.0, 2.0]);
        n.components.push(Component::Collider {
            shape: "box".into(),
            size: [2.0, 2.0, 2.0],
            radius: 1.0,
            height: 2.0,
            trigger: false,
            layer: "World".into(),
        });
        p.scenes[0].nodes.push(n);
        p.scenes[0].root_node_ids.push(id.into());
    }
    // Floating object high above terrain.
    let mut float = box_node("floater", [0.0, 20.0, 0.0], [1.0, 1.0, 1.0]);
    float.components.push(Component::Collider {
        shape: "box".into(),
        size: [1.0, 1.0, 1.0],
        radius: 0.5,
        height: 1.0,
        trigger: false,
        layer: "World".into(),
    });
    p.scenes[0].nodes.push(float);
    p.scenes[0].root_node_ids.push("floater".into());
    // Out of bounds.
    let mut far = box_node("far", [50.0, 0.5, 0.0], [1.0, 1.0, 1.0]);
    far.components.push(Component::Collider {
        shape: "box".into(),
        size: [1.0, 1.0, 1.0],
        radius: 0.5,
        height: 1.0,
        trigger: false,
        layer: "World".into(),
    });
    p.scenes[0].nodes.push(far);
    p.scenes[0].root_node_ids.push("far".into());
    let issues = validate_project(&p);
    for code in ["OVERLAPPING_COLLIDERS", "FLOATING_OBJECT", "OUT_OF_BOUNDS"] {
        assert!(
            issues
                .iter()
                .any(|i| i.code == code && !i.message_fa.is_empty() && !i.message_en.is_empty()),
            "missing {code}: {issues:#?}"
        );
    }
    // Without terrain no floating/out-of-bounds noise for old projects.
    let p2 = full_fixture_project();
    let issues2 = validate_project(&p2);
    assert!(!issues2.iter().any(|i| i.code == "FLOATING_OBJECT"));
    assert!(!issues2.iter().any(|i| i.code == "OUT_OF_BOUNDS"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn random_scatter_and_snap_are_deterministic(
        seed in any::<u64>(),
        radius in 3.0f64..40.0,
        count in 1u32..80,
        x in -50.0f64..50.0,
        z in -50.0f64..50.0,
        grid in proptest::sample::select(vec![0.25f64, 0.5, 1.0, 2.0]),
    ) {
        let a = scatter_positions([0.0, 0.0, 0.0], radius, count, seed, radius / 20.0);
        let b = scatter_positions([0.0, 0.0, 0.0], radius, count, seed, radius / 20.0);
        prop_assert_eq!(a.clone(), b);
        prop_assert!(a.len() <= count as usize);
        let req = SnapRequest {
            point: [x, 0.2, z],
            grid,
            angle_step: 15.0,
            mode: "grid".into(),
            grid_enabled: true,
            surface: false,
            candidates: vec![],
            vertex_threshold: 0.35,
            terrain_points: vec![],
        };
        let s1 = snap_point(&req);
        let s2 = snap_point(&req);
        prop_assert_eq!(s1.clone(), s2);
        prop_assert!(s1.point.iter().all(|v| v.is_finite()));
    }
}
