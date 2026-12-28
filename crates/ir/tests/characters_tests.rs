use ir::characters::*;
use ir::slice_project;
use ir::types::*;
use proptest::prelude::*;

fn project_with_character() -> Project {
    let mut p = slice_project("proj-s21", "شخصیت‌ها", "Characters");
    let mut def = default_character("char-1", "char-node-1", "قهرمان", "Hero", "hero");
    ensure_outfit_prefabs(&mut p);
    let node = character_scene_node(&def, [2.0, 0.9, 5.0]);
    p.scenes[0].nodes.push(node);
    p.scenes[0].root_node_ids.push(def.node_id.clone());
    p.scenes[0].nodes.push(outfit_instance_node(&def));
    def.measurements.test_animation = true;
    p.characters.characters.push(def);
    p
}

#[test]
fn presets_derive_capsule_and_outfit_parts() {
    for preset in CHARACTER_PRESET_IDS {
        let def = default_character("c", "n", "نام", "Name", preset);
        assert_eq!(def.kind, "procedural");
        assert_eq!(def.capsule.height, def.proportions.height_m);
        assert!(def.capsule.camera_height > def.proportions.height_m * 0.6);
        assert!(def.measurements.triangles > 300);
        assert!(OUTFIT_STYLES.contains(&def.outfit_style.as_str()));
        assert!(outfit_prefab(&def.outfit_style).is_some());
    }
}

#[test]
fn procedural_character_validates_and_has_outfit_prefab_entities() {
    let p = project_with_character();
    let issues = validate_characters(&p);
    assert!(
        issues
            .iter()
            .all(|i| i.severity != ir::IssueSeverity::Error),
        "{issues:#?}"
    );
    assert!(issues.iter().any(|i| i.code == "CHAR_CLIPS_MISSING"));
    let prefab = p
        .prefabs
        .iter()
        .find(|x| x.id == "outfit-adventurer")
        .unwrap();
    assert!(prefab.nodes.len() >= 12);
    let expanded = ir::level::expand_scene_nodes(&p, &p.scenes[0]).unwrap();
    assert!(expanded.iter().any(|n| n.id.ends_with(":torso")));
    assert!(expanded.iter().any(|n| n.id.ends_with(":head")));
}

#[test]
fn validation_flags_missing_asset_unnormalized_weights_and_budgets() {
    let mut p = project_with_character();
    p.settings.preset = Preset::Weak;
    let mut imported = default_character("imp-1", "imp-node", "واردشده", "Imported", "hero");
    imported.kind = "imported".into();
    imported.source_asset_id = Some("missing-asset".into());
    imported.measurements.weights_normalized = false;
    imported.measurements.bones = 200;
    imported.measurements.triangles = 999_999;
    imported.outfit_prefab_id = String::new();
    let node = character_scene_node(&imported, [4.0, 1.0, 5.0]);
    p.scenes[0].nodes.push(node);
    p.characters.characters.push(imported);
    let issues = validate_characters(&p);
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    assert!(codes.contains(&"CHAR_SOURCE_ASSET"));
    assert!(codes.contains(&"CHAR_WEIGHTS_UNNORMALIZED"));
    assert!(codes.contains(&"CHAR_BONE_BUDGET"));
    assert!(codes.contains(&"CHAR_TRIANGLE_BUDGET"));
}

#[test]
fn rig_check_reports_weights_scale_facing_and_capsule() {
    let input = RigCheckInput {
        asset_id: Some("asset-rig".into()),
        height_m: 180.0,
        bones: 18,
        triangles: 4000,
        weights_normalized: true,
        animations: vec!["Walk".into()],
        morph_targets: 0,
        scale_factor: 1.0,
        facing_deg: 0.0,
        mapped_bones: 18,
        unit_guess: "centimetres".into(),
    };
    let report = rig_check(Preset::Weak, &input);
    assert!(!report.ok);
    assert!((report.suggested_scale - 0.01).abs() < 1e-9);
    assert!(report.checks.iter().any(|c| c.id == "scale" && !c.ok));
    assert!(report.checks.iter().any(|c| c.id == "weights" && c.ok));
    assert!(report.fixes_en.iter().any(|f| f.contains("0.010")));

    let bad = RigCheckInput {
        height_m: 1.8,
        bones: 40,
        triangles: 20_000,
        weights_normalized: false,
        animations: vec![],
        scale_factor: 1.0,
        facing_deg: 45.0,
        mapped_bones: 0,
        ..input
    };
    let r = rig_check(Preset::Weak, &bad);
    assert!(!r.ok);
    let failed: Vec<&str> = r
        .checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| c.id.as_str())
        .collect();
    for id in [
        "weights",
        "boneBudget",
        "triangleBudget",
        "clips",
        "boneMap",
        "facing",
    ] {
        assert!(failed.contains(&id), "missing {id}: {failed:?}");
    }
    assert_eq!(r.capsule.height, 1.8);
}

#[test]
fn character_configuration_roundtrips_canonically() {
    let p = project_with_character();
    let json = ir::canonical_json(&p).unwrap();
    let parsed: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(
        ir::content_hash(&p).unwrap(),
        ir::content_hash(&parsed).unwrap()
    );
    let mut shuffled = p.clone();
    shuffled.characters.characters.reverse();
    shuffled.prefabs.reverse();
    assert_eq!(
        ir::canonical_json(&p).unwrap(),
        ir::canonical_json(&shuffled).unwrap()
    );
}

proptest! {
    #[test]
    fn random_character_proportions_always_validate(
        height in 0.8f64..2.4,
        shoulder in 0.2f64..0.8,
        head in 0.6f64..1.5,
        expr in prop::sample::select(EXPRESSION_KINDS.to_vec()),
        outfit in prop::sample::select(OUTFIT_STYLES.to_vec()),
    ) {
        let mut p = project_with_character();
        let def = &mut p.characters.characters[0];
        def.proportions.height_m = height;
        def.proportions.shoulder_width_m = shoulder;
        def.proportions.head_scale = head;
        def.expression = expr.into();
        def.outfit_style = outfit.into();
        def.outfit_prefab_id = format!("outfit-{outfit}");
        refit_procedural(def);
        let issues = validate_characters(&p);
        prop_assert!(issues.iter().all(|i| i.severity != ir::IssueSeverity::Error), "{issues:#?}");
    }
}
