#![allow(clippy::field_reassign_with_default)]
use ir::materials::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn mat_node() -> Node {
    let mut p = blank_project("proj-mat", "متریال", "Material");
    apply_mat(&mut p.scenes[0].nodes);
    p.scenes[0].nodes[0].clone()
}

fn apply_mat(nodes: &mut Vec<Node>) {
    nodes.push(Node {
        id: "n-mat".into(),
        parent_id: None,
        name: "Mat".into(),
        transform: Transform::default(),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 1.0 },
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
}

#[test]
fn presets_are_real_distinct_parameter_sets() {
    assert_eq!(MATERIAL_PRESETS.len(), 7);
    let mut hashes = std::collections::BTreeSet::new();
    for name in MATERIAL_PRESETS {
        let p = preset_params(name).unwrap();
        assert_eq!(p.material_preset, name);
        assert!(p.roughness >= 0.0 && p.roughness <= 1.0);
        assert!(p.metalness >= 0.0 && p.metalness <= 1.0);
        assert!(p.transparency >= 0.0 && p.transparency <= 1.0);
        assert!(p.color.starts_with('#') && p.color.len() == 7);
        hashes.insert(serde_json::to_string(&p).unwrap());
    }
    assert_eq!(hashes.len(), 7);
    assert_eq!(preset_params("metal").unwrap().metalness, 1.0);
    assert!(preset_params("glass").unwrap().transparency > 0.5);
    assert!(preset_params("emissive").unwrap().emissive_strength > 1.0);
    let toon = preset_params("toon").unwrap();
    assert!(toon.toon && toon.outline);
    assert!(preset_params("unknown").is_err());
}

#[test]
fn params_roundtrip_onto_node_and_ext_preserves_library_link() {
    let mut node = mat_node();
    let mut params = preset_params("metal").unwrap();
    params.normal_texture_asset_id = Some("asset-n".into());
    params.roughness_texture_asset_id = Some("asset-r".into());
    params.ao_texture_asset_id = Some("asset-ao".into());
    params.height_texture_asset_id = Some("asset-h".into());
    params.parallax_depth = 0.03;
    params.uv_offset = [0.25, -0.5];
    params.triplanar = true;
    params.toon = true;
    params.outline = true;
    params.outline_color = "#112233".into();
    let overrides = BTreeMap::from([("roughness".to_string(), serde_json::json!(0.9))]);
    apply_params_to_node(
        &mut node,
        &params,
        Some("mat-1"),
        Some("worn"),
        Some(&overrides),
    )
    .unwrap();
    let back = params_from_node(&node).unwrap();
    assert_eq!(back.color, params.color);
    assert_eq!(back.normal_texture_asset_id.as_deref(), Some("asset-n"));
    assert_eq!(back.roughness_texture_asset_id.as_deref(), Some("asset-r"));
    assert_eq!(back.ao_texture_asset_id.as_deref(), Some("asset-ao"));
    assert_eq!(back.height_texture_asset_id.as_deref(), Some("asset-h"));
    assert_eq!(back.parallax_depth, 0.03);
    assert_eq!(back.uv_offset, [0.25, -0.5]);
    assert!(back.triplanar && back.toon && back.outline);
    assert_eq!(back.outline_color, "#112233");
    assert_eq!(
        node.components
            .iter()
            .filter(|c| matches!(c, Component::MaterialExt { .. }))
            .count(),
        1
    );
    let ext = node
        .components
        .iter()
        .find_map(|c| match c {
            Component::MaterialExt {
                material_id,
                material_variant,
                material_overrides,
                ..
            } => Some((
                material_id.clone(),
                material_variant.clone(),
                material_overrides.clone(),
            )),
            _ => None,
        })
        .unwrap();
    assert_eq!(ext.0.as_deref(), Some("mat-1"));
    assert_eq!(ext.1.as_deref(), Some("worn"));
    assert_eq!(ext.2.get("roughness").unwrap(), &serde_json::json!(0.9));
}

#[test]
fn library_variants_resolve_and_validate() {
    let base = preset_params("stone").unwrap();
    let mut variant = BTreeMap::new();
    variant.insert("color".to_string(), serde_json::json!("#aabbcc"));
    variant.insert("roughness".to_string(), serde_json::json!(0.4));
    let def = MaterialDef {
        id: "mat-stone".into(),
        name_fa: "سنگ".into(),
        name_en: "Stone".into(),
        params: base.clone(),
        variants: vec![MaterialVariant {
            id: "mossy".into(),
            name_fa: "خزه‌ای".into(),
            name_en: "Mossy".into(),
            overrides: variant,
        }],
    };
    let inst = BTreeMap::from([("color".to_string(), serde_json::json!("#ff0000"))]);
    let resolved = resolve_material(&def, Some("mossy"), &inst).unwrap();
    assert_eq!(resolved.roughness, 0.4);
    assert_eq!(resolved.color, "#ff0000");
    let base_only = resolve_material(&def, None, &BTreeMap::new()).unwrap();
    assert_eq!(base_only.color, base.color);
    assert!(apply_param_overrides(
        &base,
        &BTreeMap::from([("nope".into(), serde_json::json!(1))])
    )
    .is_err());
    assert!(apply_param_overrides(
        &base,
        &BTreeMap::from([("roughness".into(), serde_json::json!("x"))])
    )
    .is_err());
    // Texture memory budget estimate scales with preset and slot count.
    let mut textured = base.clone();
    textured.texture_asset_id = Some("a".into());
    textured.normal_texture_asset_id = Some("b".into());
    textured.roughness_texture_asset_id = Some("c".into());
    textured.ao_texture_asset_id = Some("d".into());
    textured.height_texture_asset_id = Some("e".into());
    textured.metallic_texture_asset_id = Some("f".into());
    assert_eq!(
        estimated_texture_bytes(&textured, Preset::Weak),
        6 * 512 * 512 * 4
    );
    assert!(
        estimated_texture_bytes(&textured, Preset::Weak) > material_texture_budget(Preset::Weak)
    );
}

#[test]
fn validation_checks_material_defs_ext_and_budget() {
    let mut p = blank_project("proj-mv", "متریال", "Material");
    let mut node = mat_node();
    node.components.push(Component::MaterialExt {
        normal_texture_asset_id: Some("missing".into()),
        roughness_texture_asset_id: None,
        metallic_texture_asset_id: None,
        ao_texture_asset_id: None,
        height_texture_asset_id: None,
        parallax_depth: 0.5,
        uv_offset: [f64::NAN, 0.0],
        triplanar: false,
        toon: false,
        outline: false,
        outline_color: "nothex".into(),
        material_preset: "sparkle".into(),
        material_id: None,
        material_variant: None,
        material_overrides: BTreeMap::from([("bogus".into(), serde_json::json!(1))]),
    });
    p.scenes[0].nodes.push(node);
    p.scenes[0].root_node_ids.push("n-mat".into());
    p.materials.push(MaterialDef {
        id: "mat-bad".into(),
        name_fa: "".into(),
        name_en: "".into(),
        params: {
            let mut q = MaterialParams::default();
            q.roughness = 3.0;
            q.color = "oops".into();
            q
        },
        variants: vec![MaterialVariant {
            id: "v".into(),
            name_fa: "v".into(),
            name_en: "v".into(),
            overrides: BTreeMap::from([("badKey".into(), serde_json::json!(1))]),
        }],
    });
    let issues = validate_project(&p);
    for code in [
        "DANGLING_ASSET_REF",
        "MATERIAL_EXT_RANGE",
        "MATERIAL_OVERRIDE_FIELD",
        "MATERIAL_NAME",
        "MATERIAL_PARAMS",
        "MATERIAL_VARIANT_VALUE",
    ] {
        assert!(
            issues.iter().any(|i| i.code == code),
            "missing {code}: {issues:#?}"
        );
    }
    // Budget warning when linked slots exceed weak cap.
    let mut p2 = blank_project("proj-mb", "متریال", "Material");
    p2.settings.preset = Preset::Weak;
    for i in 0..7 {
        p2.assets.push(AssetRef {
            id: format!("tex-{i}"),
            hash: "a".repeat(64),
            kind: AssetKind::Texture,
            path: format!("assets/{i}.png"),
            source_url: "https://example.invalid/t.png".into(),
            licence: "CC0".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            author: "Tester".into(),
            retrieved_at: "2026-12-27".into(),
            original_name: format!("t{i}.png"),
            optimized_variants: vec![],
        });
    }
    let mut node = mat_node();
    let mut params = MaterialParams::default();
    params.texture_asset_id = Some("tex-0".into());
    params.normal_texture_asset_id = Some("tex-1".into());
    params.roughness_texture_asset_id = Some("tex-2".into());
    params.metallic_texture_asset_id = Some("tex-3".into());
    params.ao_texture_asset_id = Some("tex-4".into());
    params.height_texture_asset_id = Some("tex-5".into());
    apply_params_to_node(&mut node, &params, None, None, None).unwrap();
    p2.scenes[0].nodes.push(node);
    p2.scenes[0].root_node_ids.push("n-mat".into());
    let issues2 = validate_project(&p2);
    assert!(issues2
        .iter()
        .any(|i| i.code == "OVER_BUDGET_MATERIAL_TEXTURE"));
}

proptest! {
    #[test]
    fn override_merge_is_deterministic_and_preserves_other_fields(color in "#[0-9a-f]{6}", r in 0.0f64..1.0) {
        let base = preset_params("wood").unwrap();
        let ov = BTreeMap::from([
            ("color".to_string(), serde_json::json!(color)),
            ("roughness".to_string(), serde_json::json!(r)),
        ]);
        let a = apply_param_overrides(&base, &ov).unwrap();
        let b = apply_param_overrides(&base, &ov).unwrap();
        prop_assert_eq!(a.clone(), b);
        prop_assert_eq!(a.metalness, base.metalness);
    }
}
