use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::time::Instant;

fn hash(p: &Project) -> String {
    content_hash(p).unwrap()
}

fn box_node(id: &str, x: f64, y: f64, z: f64, sx: f64) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: id.into(),
        transform: Transform::at(x, y, z),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [sx, 1.0, 1.0],
                },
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

fn base_project() -> Project {
    let mut p = blank_project("proj-s11", "چیدمان", "Level");
    p.scenes[0]
        .nodes
        .push(box_node("box-a", 0.0, 0.5, 0.0, 2.0));
    p.scenes[0]
        .nodes
        .push(box_node("box-b", 4.0, 0.5, 0.0, 2.0));
    p.scenes[0]
        .nodes
        .push(box_node("box-c", 9.0, 0.5, 0.0, 2.0));
    p.scenes[0].root_node_ids = vec!["box-a".into(), "box-b".into(), "box-c".into()];
    p
}

fn project_with_prefab() -> Project {
    let mut p = base_project();
    apply_command(
        &mut p,
        &Command::CreatePrefabFromNodes {
            scene_id: None,
            node_ids: vec!["box-a".into()],
            name_fa: "جعبه".into(),
            name_en: "Box".into(),
            prefab_id: Some("prefab-box".into()),
        },
    )
    .unwrap();
    apply_command(
        &mut p,
        &Command::InsertPrefabInstance {
            scene_id: None,
            prefab_id: "prefab-box".into(),
            position: [10.0, 0.5, 0.0],
            rotation_deg: None,
            scale: None,
            name: Some("Box instance".into()),
            node_id: Some("inst-1".into()),
        },
    )
    .unwrap();
    p
}

#[test]
fn prefab_commands_inverse_restore_exact_hash() {
    let mut p = base_project();
    let before = hash(&p);
    let inv = apply_command(
        &mut p,
        &Command::CreatePrefabFromNodes {
            scene_id: None,
            node_ids: vec!["box-a".into()],
            name_fa: "جعبه".into(),
            name_en: "Box".into(),
            prefab_id: Some("prefab-box".into()),
        },
    )
    .unwrap();
    assert_eq!(p.prefabs.len(), 1);
    assert_eq!(p.prefabs[0].nodes.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let mut p = project_with_prefab();
    let before = hash(&p);
    let inv = apply_command(
        &mut p,
        &Command::InsertPrefabInstance {
            scene_id: None,
            prefab_id: "prefab-box".into(),
            position: [2.0, 1.0, 3.0],
            rotation_deg: Some([0.0, 45.0, 0.0]),
            scale: Some([1.5, 1.5, 1.5]),
            name: None,
            node_id: Some("inst-2".into()),
        },
    )
    .unwrap();
    let inst2 = p.scenes[0].nodes.iter().find(|n| n.id == "inst-2").unwrap();
    assert_eq!(inst2.transform.position, [2.0, 1.0, 3.0]);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    // Override set/clear inverse exact.
    let before = hash(&p);
    let inv = apply_command(
        &mut p,
        &Command::SetPrefabOverride {
            node_id: "inst-1".into(),
            prefab_node_id: "box-a".into(),
            field: "material.color".into(),
            value: serde_json::json!("#ff0000"),
        },
    )
    .unwrap();
    assert_ne!(hash(&p), before);
    let inv2 = apply_command(
        &mut p,
        &Command::SetPrefabOverride {
            node_id: "inst-1".into(),
            prefab_node_id: "box-a".into(),
            field: "material.color".into(),
            value: serde_json::json!("#00ff00"),
        },
    )
    .unwrap();
    for i in inv2.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);
    let inv = apply_command(
        &mut p,
        &Command::SetPrefabOverride {
            node_id: "inst-1".into(),
            prefab_node_id: "box-a".into(),
            field: "material.color".into(),
            value: serde_json::json!("#ff0000"),
        },
    )
    .unwrap();
    let inv_clear = apply_command(
        &mut p,
        &Command::ClearPrefabOverride {
            node_id: "inst-1".into(),
            prefab_node_id: "box-a".into(),
            field: "material.color".into(),
        },
    )
    .unwrap();
    assert_eq!(
        p.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id == "inst-1")
            .unwrap()
            .components
            .len(),
        1
    );
    for i in inv_clear.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    // Update prefab inverse exact.
    let mut new_prefab = p.prefabs[0].clone();
    new_prefab.name_en = "Updated Box".into();
    new_prefab.nodes[0].name = "Golden box".into();
    let inv = apply_command(&mut p, &Command::UpdatePrefab { prefab: new_prefab }).unwrap();
    assert_eq!(p.prefabs[0].name_en, "Updated Box");
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);
}

#[test]
fn prefab_update_updates_instances_except_overrides_and_diff_shows_override() {
    let mut p = project_with_prefab();
    apply_command(
        &mut p,
        &Command::SetPrefabOverride {
            node_id: "inst-1".into(),
            prefab_node_id: "box-a".into(),
            field: "material.color".into(),
            value: serde_json::json!("#ff0000"),
        },
    )
    .unwrap();
    let mut prefab = p.prefabs[0].clone();
    prefab.nodes[0].name = "Renamed def".into();
    if let Component::Material { color, .. } = &mut prefab.nodes[0].components[1] {
        *color = "#00aa00".into();
    }
    let old = p.clone();
    apply_command(&mut p, &Command::UpdatePrefab { prefab }).unwrap();
    let expanded = ir::level::expand_scene_nodes(&p, &p.scenes[0]).unwrap();
    let inst_box = expanded.iter().find(|n| n.id == "inst-1:box-a").unwrap();
    assert_eq!(inst_box.name, "Renamed def");
    let color = inst_box
        .components
        .iter()
        .find_map(|c| match c {
            Component::Material { color, .. } => Some(color.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(color, "#ff0000", "override must survive prefab edit");
    // Second instance has no override and follows prefab colour.
    apply_command(
        &mut p,
        &Command::InsertPrefabInstance {
            scene_id: None,
            prefab_id: "prefab-box".into(),
            position: [2.0, 0.5, 0.0],
            rotation_deg: None,
            scale: None,
            name: None,
            node_id: Some("inst-2".into()),
        },
    )
    .unwrap();
    let expanded = ir::level::expand_scene_nodes(&p, &p.scenes[0]).unwrap();
    let inst2_box = expanded.iter().find(|n| n.id == "inst-2:box-a").unwrap();
    let color2 = inst2_box
        .components
        .iter()
        .find_map(|c| match c {
            Component::Material { color, .. } => Some(color.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(color2, "#00aa00");

    // Diff on override change shows explicit Prefab override fields fa/en.
    let diff = command_bus::compute_diff(&old, &p, vec![]);
    assert!(diff
        .changed_fields
        .iter()
        .any(|c| c.field == "prefab" && c.label_en == "Prefab"));
    let mut bus = CommandBus::new(p);
    let out = bus
        .apply(
            Actor::user(),
            Command::SetPrefabOverride {
                node_id: "inst-1".into(),
                prefab_node_id: "box-a".into(),
                field: "material.color".into(),
                value: serde_json::json!("#0000ff"),
            },
            true,
        )
        .unwrap();
    assert!(out
        .diff
        .changed_fields
        .iter()
        .any(|c| c.field == "prefabOverride:box-a:material.color"
            && c.label_en == "Prefab override"
            && c.label_fa == "بازنویسی پیش‌ساز"));
    assert!(out
        .diff
        .human_en
        .iter()
        .any(|s| s.contains("Prefab override")));
    assert!(out.diff.human_fa.iter().any(|s| s.contains("بازنویسی")));
}

#[test]
fn delete_prefab_broad_confirmation_and_in_use_error() {
    let mut bus = CommandBus::new(project_with_prefab());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::DeletePrefab {
                prefab_id: "prefab-box".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "PREFAB_IN_USE");
    assert!(err.message_en.contains("instance"));
    assert!(err.message_fa.contains("نمونه"));
    assert_eq!(bus.project_hash(), before);
    // Remove instance, then confirmation gate applies and undo restores exact hash.
    let inst = bus.project().scenes[0]
        .nodes
        .iter()
        .find(|n| n.id == "inst-1")
        .unwrap()
        .id
        .clone();
    bus.apply(
        Actor::user(),
        Command::DeleteNodes {
            scene_id: None,
            node_ids: vec![inst],
        },
        true,
    )
    .unwrap();
    let before_delete = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::DeletePrefab {
                prefab_id: "prefab-box".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_delete);
    bus.apply(
        Actor::user(),
        Command::DeletePrefab {
            prefab_id: "prefab-box".into(),
        },
        true,
    )
    .unwrap();
    assert!(bus.project().prefabs.is_empty());
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before_delete);
}

#[test]
fn scatter_seeded_reroll_one_undo_and_surface_placement() {
    let mut p = project_with_prefab();
    p.scenes[0].terrain = Some(Terrain::flat(32, [40.0, 40.0], 4.0, 1));
    let mut bus = CommandBus::new(p);
    let far = Command::DeleteNodes {
        scene_id: None,
        node_ids: vec!["inst-1".into()],
    };
    bus.apply(Actor::user(), far, true).unwrap();
    // Scatter 16 broad action requires confirmation.
    let scatter_cmd = |seed: u64| Command::ScatterPlace {
        scene_id: None,
        prefab_id: "prefab-box".into(),
        count: 16,
        center: [0.0, 0.0, 0.0],
        radius: 8.0,
        seed,
        min_spacing: 1.5,
        scale_min: 0.8,
        scale_max: 1.2,
        random_rotation: true,
        group_tag: Some("scatter-test".into()),
    };
    let before = bus.project_hash();
    let err = bus.apply(Actor::user(), scatter_cmd(7), false).unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    bus.apply(Actor::user(), scatter_cmd(7), true).unwrap();
    let after_seed7 = bus.project_hash();
    let nodes7: Vec<Node> = bus.project().scenes[0]
        .nodes
        .iter()
        .filter(|n| n.tags.iter().any(|t| t == "scatter-test"))
        .cloned()
        .collect();
    assert_eq!(nodes7.len(), 16);
    // Deterministic: same seed on a fresh bus yields identical scene hash.
    let mut p2 = bus.project().clone();
    // Remove scatter nodes and apply seed 7 again directly.
    let ids: Vec<String> = nodes7.iter().map(|n| n.id.clone()).collect();
    apply_command(
        &mut p2,
        &Command::DeleteNodes {
            scene_id: None,
            node_ids: ids,
        },
    )
    .unwrap();
    let base_after_delete = hash(&p2);
    apply_command(&mut p2, &scatter_cmd(7)).unwrap();
    // IDs include scene.nodes.len() in stable_id? Scatter ids use group+seed+i, same.
    assert_eq!(
        hash(&p2),
        after_seed7,
        "same seed must reproduce exact placements"
    );
    assert_ne!(base_after_delete, after_seed7);
    // Re-roll with new seed replaces group in one undo step.
    let before_reroll = bus.project_hash();
    bus.apply(Actor::user(), scatter_cmd(8), true).unwrap();
    let after_seed8 = bus.project_hash();
    assert_ne!(after_seed8, before_reroll);
    let count8 = bus.project().scenes[0]
        .nodes
        .iter()
        .filter(|n| n.tags.iter().any(|t| t == "scatter-test"))
        .count();
    assert_eq!(count8, 16, "reroll replaces old group");
    let y_ok = bus.project().scenes[0]
        .nodes
        .iter()
        .filter(|n| n.tags.iter().any(|t| t == "scatter-test"))
        .all(|n| (n.transform.position[1]).abs() < 1e-6);
    assert!(y_ok, "flat terrain places at terrain height");
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before_reroll, "reroll is one undo step");
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after_seed8);
}

#[test]
fn align_distribute_exact_and_inverses() {
    let mut p = base_project();
    let before = hash(&p);
    // boxes widths 2 at centres 0,4,9 -> bounds x: -1..1, 3..5, 8..10
    let inv = apply_command(
        &mut p,
        &Command::AlignNodes {
            scene_id: None,
            node_ids: vec!["box-a".into(), "box-b".into(), "box-c".into()],
            mode: "minX".into(),
        },
    )
    .unwrap();
    for id in ["box-a", "box-b", "box-c"] {
        let n = p.scenes[0].nodes.iter().find(|n| n.id == id).unwrap();
        assert!(
            (n.transform.position[0]).abs() < 1e-9,
            "{id} centre aligns at 0 (left edge -1 with width 2)"
        );
    }
    for inv_cmd in inv.into_iter().rev() {
        apply_command(&mut p, &inv_cmd).unwrap();
    }
    assert_eq!(hash(&p), before);

    let inv = apply_command(
        &mut p,
        &Command::AlignNodes {
            scene_id: None,
            node_ids: vec!["box-a".into(), "box-b".into()],
            mode: "centerY".into(),
        },
    )
    .unwrap();
    for id in ["box-a", "box-b"] {
        let n = p.scenes[0].nodes.iter().find(|n| n.id == id).unwrap();
        assert_eq!(n.transform.position[1], 0.5);
    }
    for inv_cmd in inv.into_iter().rev() {
        apply_command(&mut p, &inv_cmd).unwrap();
    }
    assert_eq!(hash(&p), before);

    // Distribute even: centres 0,4,9 -> keep first 0 and last 9, middle 4 -> 4.5.
    let inv = apply_command(
        &mut p,
        &Command::DistributeNodes {
            scene_id: None,
            node_ids: vec!["box-c".into(), "box-a".into(), "box-b".into()],
            axis: "x".into(),
            mode: "even".into(),
            spacing: None,
        },
    )
    .unwrap();
    let b = p.scenes[0].nodes.iter().find(|n| n.id == "box-b").unwrap();
    assert!((b.transform.position[0] - 4.5).abs() < 1e-9);
    for inv_cmd in inv.into_iter().rev() {
        apply_command(&mut p, &inv_cmd).unwrap();
    }
    assert_eq!(hash(&p), before);

    // Spacing: first fixed 0, then 3, then 6.
    apply_command(
        &mut p,
        &Command::DistributeNodes {
            scene_id: None,
            node_ids: vec!["box-a".into(), "box-b".into(), "box-c".into()],
            axis: "x".into(),
            mode: "spacing".into(),
            spacing: Some(3.0),
        },
    )
    .unwrap();
    let xs: Vec<f64> = ["box-a", "box-b", "box-c"]
        .iter()
        .map(|id| {
            p.scenes[0]
                .nodes
                .iter()
                .find(|n| n.id == *id)
                .unwrap()
                .transform
                .position[0]
        })
        .collect();
    assert_eq!(xs, vec![0.0, 3.0, 6.0]);
}

#[test]
fn array_path_mirror_inverse_exact() {
    let mut p = base_project();
    let before = hash(&p);
    let inv = apply_command(
        &mut p,
        &Command::ArrayDuplicate {
            scene_id: None,
            node_ids: vec!["box-a".into()],
            copies: 3,
            offset: [0.0, 0.0, 2.0],
            id_namespace: "arr".into(),
        },
    )
    .unwrap();
    let added = p.scenes[0].nodes.len() - 3;
    assert_eq!(added, 3);
    let zs: Vec<f64> = p.scenes[0]
        .nodes
        .iter()
        .filter(|n| !["box-a", "box-b", "box-c"].contains(&n.id.as_str()))
        .map(|n| n.transform.position[2])
        .collect();
    assert_eq!(zs, vec![2.0, 4.0, 6.0]);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let inv = apply_command(
        &mut p,
        &Command::DuplicateAlongPath {
            scene_id: None,
            node_ids: vec!["box-a".into()],
            points: vec![[0.0, 0.0, 5.0], [0.0, 0.0, 8.0]],
            id_namespace: "path".into(),
        },
    )
    .unwrap();
    assert_eq!(p.scenes[0].nodes.len(), 5);
    assert!(p.scenes[0]
        .nodes
        .iter()
        .any(|n| n.transform.position == [0.0, 0.0, 5.0]));
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let inv = apply_command(
        &mut p,
        &Command::MirrorDuplicate {
            scene_id: None,
            node_ids: vec!["box-b".into()],
            axis: "x".into(),
            plane: 0.0,
            id_namespace: "mir".into(),
        },
    )
    .unwrap();
    let mirrored = p.scenes[0]
        .nodes
        .iter()
        .find(|n| !["box-a", "box-b", "box-c"].contains(&n.id.as_str()))
        .unwrap();
    assert_eq!(mirrored.transform.position[0], -4.0);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);
}

#[test]
fn internal_prefab_commands_rejected_from_outside() {
    let mut bus = CommandBus::new(project_with_prefab());
    let before = bus.project_hash();
    for cmd in [
        Command::RemovePrefabDef {
            prefab_id: "prefab-box".into(),
        },
        Command::RestorePrefabDef {
            prefab: bus.project().prefabs[0].clone(),
        },
    ] {
        let err = bus
            .apply(Actor::agent("level_tool", 1), cmd, true)
            .unwrap_err();
        assert_eq!(err.code, "INTERNAL_COMMAND");
        assert_eq!(bus.project_hash(), before);
    }
}

#[test]
fn twenty_thousand_scatter_instances_apply_and_revert_within_budget() {
    let base = project_with_prefab();
    let mut p = base.clone();
    let start = Instant::now();
    let inv = apply_command(
        &mut p,
        &Command::ScatterPlace {
            scene_id: None,
            prefab_id: "prefab-box".into(),
            count: 20_000,
            center: [0.0, 0.0, 0.0],
            radius: 200.0,
            seed: 42,
            min_spacing: 1.0,
            scale_min: 0.8,
            scale_max: 1.2,
            random_rotation: true,
            group_tag: Some("stress-20k".into()),
        },
    )
    .unwrap();
    let apply_ms = start.elapsed().as_secs_f64() * 1000.0;
    let count = p.scenes[0]
        .nodes
        .iter()
        .filter(|n| n.tags.iter().any(|t| t == "stress-20k"))
        .count();
    assert!(count > 19_000, "placed {count} of 20000");
    // Direct transform edit uses the spatial world-bounds path and stays fast.
    let edit_start = Instant::now();
    let edit_inv = apply_command(
        &mut p,
        &Command::SetTransform {
            node_id: "box-a".into(),
            transform: Transform::at(0.0, 1.0, 0.0),
        },
    )
    .unwrap();
    let edit_ms = edit_start.elapsed().as_secs_f64() * 1000.0;
    // Spatial index validation pass scales on the 20k scene.
    let val_start = Instant::now();
    let _issues = validate_project(&p);
    let val_ms = val_start.elapsed().as_secs_f64() * 1000.0;
    for cmd in edit_inv.into_iter().rev() {
        apply_command(&mut p, &cmd).unwrap();
    }
    // Inverse restores exact pre-scatter hash (full Command Bus undo verified).
    for cmd in inv.into_iter().rev() {
        apply_command(&mut p, &cmd).unwrap();
    }
    assert_eq!(hash(&p), hash(&base));
    eprintln!(
        "stage11 weak bench: scatter 20k apply {apply_ms:.1} ms, edit {edit_ms:.1} ms, validate {val_ms:.1} ms, count={count}"
    );
    assert!(
        apply_ms < 12000.0,
        "scatter 20k too slow in debug: {apply_ms} ms"
    );
    assert!(edit_ms < 500.0, "single edit too slow: {edit_ms} ms");
    assert!(val_ms < 5000.0, "20k validation too slow: {val_ms} ms");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]

    #[test]
    fn random_level_operations_undo_redo_exact(
        x in -10.0f64..10.0,
        seed in any::<u64>(),
        copies in 1u32..4,
        axis in proptest::sample::select(vec!["x", "y", "z"]),
    ) {
        let mut bus = CommandBus::new(project_with_prefab());
        let initial = bus.project_hash();
        let cmds = vec![
            Command::InsertPrefabInstance {
                scene_id: None,
                prefab_id: "prefab-box".into(),
                position: [x, 0.5, x],
                rotation_deg: None,
                scale: None,
                name: None,
                node_id: Some("inst-p".into()),
            },
            Command::SetPrefabOverride {
                node_id: "inst-p".into(),
                prefab_node_id: "box-a".into(),
                field: "transform.position".into(),
                value: serde_json::json!([x + 1.0, 0.0, 0.0]),
            },
            Command::ArrayDuplicate {
                scene_id: None,
                node_ids: vec!["inst-p".into()],
                copies,
                offset: [1.0, 0.0, 0.0],
                id_namespace: format!("p-{seed}"),
            },
            Command::MirrorDuplicate {
                scene_id: None,
                node_ids: vec!["inst-p".into()],
                axis: axis.to_string(),
                plane: 0.0,
                id_namespace: format!("m-{seed}"),
            },
            Command::AlignNodes {
                scene_id: None,
                node_ids: vec!["box-a".into(), "box-b".into()],
                mode: "centerX".into(),
            },
        ];
        let mut hashes = Vec::new();
        for cmd in cmds {
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() {
            bus.undo().unwrap();
        }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() {
            bus.redo().unwrap();
        }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
