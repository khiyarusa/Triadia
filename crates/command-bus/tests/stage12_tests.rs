use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::materials::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn hash(p: &Project) -> String {
    content_hash(p).unwrap()
}

fn mat_project() -> Project {
    let mut p = blank_project("proj-s12", "متریال", "Materials");
    for (i, id) in ["red-box", "blue-box"].into_iter().enumerate() {
        p.scenes[0].nodes.push(Node {
            id: id.into(),
            parent_id: None,
            name: id.into(),
            transform: Transform::at(i as f64 * 3.0, 0.5, 0.0),
            kind: NodeKind::Prop,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Sphere { radius: 0.5 },
                },
                Component::Material {
                    color: "#7ec8e3".into(),
                    roughness: 0.5,
                    metalness: 0.2,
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
        });
        p.scenes[0].root_node_ids.push(id.into());
    }
    p
}

fn material_of(p: &Project, id: &str) -> MaterialParams {
    params_from_node(p.scenes[0].nodes.iter().find(|n| n.id == id).unwrap()).unwrap()
}

#[test]
fn material_commands_inverse_restore_exact_hash() {
    let mut p = mat_project();
    let before = hash(&p);
    let inv = apply_command(
        &mut p,
        &Command::ApplyMaterialPreset {
            scene_id: None,
            node_ids: vec!["red-box".into()],
            preset: "glass".into(),
        },
    )
    .unwrap();
    assert_eq!(material_of(&p, "red-box").transparency, 0.72);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let inv = apply_command(
        &mut p,
        &Command::CopyMaterial {
            from_node_id: "red-box".into(),
            to_node_ids: vec!["blue-box".into()],
        },
    )
    .unwrap();
    assert_eq!(material_of(&p, "blue-box").color, "#7ec8e3");
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let mut params = preset_params("metal").unwrap();
    params.normal_texture_asset_id = None;
    let def = MaterialDef {
        id: "mat-steel".into(),
        name_fa: "فولاد".into(),
        name_en: "Steel".into(),
        params,
        variants: vec![MaterialVariant {
            id: "brushed".into(),
            name_fa: "برس‌خورده".into(),
            name_en: "Brushed".into(),
            overrides: BTreeMap::from([("roughness".into(), serde_json::json!(0.6))]),
        }],
    };
    let inv = apply_command(
        &mut p,
        &Command::CreateMaterialDef {
            material: def.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.materials.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    apply_command(
        &mut p,
        &Command::CreateMaterialDef {
            material: def.clone(),
        },
    )
    .unwrap();
    let inv = apply_command(
        &mut p,
        &Command::ApplyMaterialDef {
            scene_id: None,
            node_ids: vec!["red-box".into()],
            material_id: "mat-steel".into(),
            variant: Some("brushed".into()),
        },
    )
    .unwrap();
    assert_eq!(material_of(&p, "red-box").metalness, 1.0);
    assert_eq!(material_of(&p, "red-box").roughness, 0.6);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(material_of(&p, "red-box").roughness, 0.5);

    apply_command(
        &mut p,
        &Command::ApplyMaterialDef {
            scene_id: None,
            node_ids: vec!["red-box".into()],
            material_id: "mat-steel".into(),
            variant: None,
        },
    )
    .unwrap();
    let inv = apply_command(
        &mut p,
        &Command::SetMaterialOverride {
            node_id: "red-box".into(),
            field: "color".into(),
            value: serde_json::json!("#ff0000"),
        },
    )
    .unwrap();
    assert_eq!(material_of(&p, "red-box").color, "#ff0000");
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    let inv = apply_command(
        &mut p,
        &Command::SetMaterialOverride {
            node_id: "red-box".into(),
            field: "color".into(),
            value: serde_json::json!("#ff0000"),
        },
    )
    .unwrap();
    assert_eq!(material_of(&p, "red-box").color, "#ff0000");
    let inv_reset = apply_command(
        &mut p,
        &Command::ResetMaterialOverrides {
            node_id: "red-box".into(),
        },
    )
    .unwrap();
    assert_eq!(material_of(&p, "red-box").color, "#bfc6d1");
    for i in inv_reset.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(material_of(&p, "red-box").color, "#bfc6d1");
}

#[test]
fn update_library_material_updates_linked_except_overrides_and_diff_reports() {
    let mut p = mat_project();
    let def = MaterialDef {
        id: "mat-wood".into(),
        name_fa: "چوب".into(),
        name_en: "Wood".into(),
        params: preset_params("wood").unwrap(),
        variants: vec![MaterialVariant {
            id: "dark".into(),
            name_fa: "تیره".into(),
            name_en: "Dark".into(),
            overrides: BTreeMap::from([("color".into(), serde_json::json!("#3a2410"))]),
        }],
    };
    apply_command(
        &mut p,
        &Command::CreateMaterialDef {
            material: def.clone(),
        },
    )
    .unwrap();
    for (id, variant) in [("red-box", None), ("blue-box", Some("dark"))] {
        apply_command(
            &mut p,
            &Command::ApplyMaterialDef {
                scene_id: None,
                node_ids: vec![id.into()],
                material_id: "mat-wood".into(),
                variant: variant.map(|v| v.into()),
            },
        )
        .unwrap();
    }
    apply_command(
        &mut p,
        &Command::SetMaterialOverride {
            node_id: "red-box".into(),
            field: "roughness".into(),
            value: serde_json::json!(0.25),
        },
    )
    .unwrap();
    let mut updated = def.clone();
    updated.params.color = "#123456".into();
    updated.params.roughness = 0.65;
    let mut bus = CommandBus::new(p);
    let err = bus
        .apply(
            Actor::user(),
            Command::UpdateMaterialDef {
                material: updated.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    let outcome = bus
        .apply(
            Actor::user(),
            Command::UpdateMaterialDef { material: updated },
            true,
        )
        .unwrap();
    let proj = bus.project();
    let red = material_of(proj, "red-box");
    assert_eq!(red.color, "#123456", "non-overridden field follows base");
    assert_eq!(red.roughness, 0.25, "override survives base edit");
    let blue = material_of(proj, "blue-box");
    assert_eq!(blue.color, "#3a2410", "variant override survives base edit");
    assert_eq!(
        blue.roughness, 0.65,
        "variant inherits base roughness change"
    );
    assert!(outcome
        .diff
        .human_en
        .iter()
        .any(|s| s.contains("linked entity")));
    assert!(outcome.diff.human_fa.iter().any(|s| s.contains("وابسته")));
    assert!(outcome
        .diff
        .changed_fields
        .iter()
        .any(|f| f.field == "material"));
    bus.undo().unwrap();
    assert_eq!(material_of(bus.project(), "red-box").color, "#8a5a2b");
    // Delete in use refused, then unlink? delete after replacing nodes with preset.
    let err = bus
        .apply(
            Actor::user(),
            Command::DeleteMaterialDef {
                material_id: "mat-wood".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "MATERIAL_IN_USE");
    assert!(err.message_fa.contains("استفاده") && err.message_en.contains("used"));
}

#[test]
fn internal_material_commands_rejected_and_corrupt_override_errors() {
    let mut bus = CommandBus::new(mat_project());
    let before = bus.project_hash();
    for cmd in [
        Command::RestoreNodeComponents {
            node_id: "red-box".into(),
            components: vec![],
        },
        Command::RemoveMaterialDef {
            material_id: "x".into(),
        },
        Command::RestoreMaterialDef {
            material: MaterialDef {
                id: "x".into(),
                name_fa: "x".into(),
                name_en: "x".into(),
                params: MaterialParams::default(),
                variants: vec![],
            },
        },
    ] {
        let err = bus
            .apply(Actor::agent("material_tool", 1), cmd, true)
            .unwrap_err();
        assert_eq!(err.code, "INTERNAL_COMMAND");
        assert_eq!(bus.project_hash(), before);
    }
    let err = bus
        .apply(
            Actor::user(),
            Command::SetMaterialOverride {
                node_id: "red-box".into(),
                field: "color".into(),
                value: serde_json::json!("#ff0000"),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "MATERIAL_NOT_LINKED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    let err = bus
        .apply(
            Actor::user(),
            Command::ApplyMaterialPreset {
                scene_id: None,
                node_ids: vec!["red-box".into()],
                preset: "sparkle".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "MATERIAL_PRESET");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]

    #[test]
    fn random_material_ops_undo_redo_exact(preset in proptest::sample::select(vec!["metal", "wood", "glass", "toon"]), r in 0.0f64..1.0) {
        let mut bus = CommandBus::new(mat_project());
        let initial = bus.project_hash();
        let def = MaterialDef {
            id: "mat-p".into(),
            name_fa: "متریال".into(),
            name_en: "Mat".into(),
            params: preset_params(preset).unwrap(),
            variants: vec![],
        };
        let mut hashes = Vec::new();
        for cmd in [
            Command::ApplyMaterialPreset { scene_id: None, node_ids: vec!["red-box".into()], preset: preset.into() },
            Command::CopyMaterial { from_node_id: "red-box".into(), to_node_ids: vec!["blue-box".into()] },
            Command::CreateMaterialDef { material: def.clone() },
            Command::ApplyMaterialDef { scene_id: None, node_ids: vec!["red-box".into()], material_id: "mat-p".into(), variant: None },
            Command::SetMaterialOverride { node_id: "red-box".into(), field: "roughness".into(), value: serde_json::json!(r) },
            Command::ResetMaterialOverrides { node_id: "red-box".into() },
        ] {
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
