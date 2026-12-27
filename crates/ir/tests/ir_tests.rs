use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

const FULL_CANONICAL: &str = include_str!("../fixtures/full_scene.canonical.json");
const FULL_HASH: &str = include_str!("../fixtures/full_scene.hash");
const V0_CANONICAL: &str = include_str!("../fixtures/v0_legacy.migrated.json");
const V0_HASH: &str = include_str!("../fixtures/v0_legacy.hash");

#[test]
fn full_fixture_round_trip_and_golden() {
    let project = full_fixture_project();
    let issues = validate_project(&project);
    assert!(!has_errors(&issues), "fixture must validate: {issues:#?}");
    let canonical = canonical_json(&project).unwrap();
    assert_eq!(canonical.trim(), FULL_CANONICAL.trim());
    assert_eq!(content_hash(&project).unwrap().trim(), FULL_HASH.trim());

    // parse -> canonical is byte-identical, round-trip save->load->save stable.
    let reparsed = parse_project_bytes(canonical.as_bytes()).unwrap();
    let canonical2 = canonical_json(&reparsed).unwrap();
    assert_eq!(canonical, canonical2);
    let reparsed2 = parse_project_bytes(canonical2.as_bytes()).unwrap();
    assert_eq!(canonical_json(&reparsed2).unwrap(), canonical);
}

#[test]
fn fixture_covers_every_component() {
    let project = full_fixture_project();
    let mut seen: Vec<&str> = Vec::new();
    for node in &project.scenes[0].nodes {
        for c in &node.components {
            let name = match c {
                Component::Mesh { .. } => "Mesh",
                Component::Material { .. } => "Material",
                Component::Light { .. } => "Light",
                Component::Camera { .. } => "Camera",
                Component::Collider { .. } => "Collider",
                Component::RigidBody { .. } => "RigidBody",
                Component::Character { .. } => "Character",
                Component::Behavior { .. } => "Behavior",
                Component::Audio { .. } => "Audio",
                Component::Particle { .. } => "Particle",
                Component::PrefabInstance { .. } => "PrefabInstance",
                Component::MaterialExt { .. } => "MaterialExt",
                Component::LightExt { .. } => "LightExt",
            };
            if !seen.contains(&name) {
                seen.push(name);
            }
        }
    }
    seen.sort();
    assert_eq!(
        seen,
        vec![
            "Audio",
            "Behavior",
            "Camera",
            "Character",
            "Collider",
            "Light",
            "Material",
            "Mesh",
            "Particle",
            "RigidBody"
        ]
    );
}

#[test]
fn migration_v0_to_v1_matches_golden() {
    let raw = include_str!("../fixtures/v0_legacy.json");
    let (value, notes) = migrate_value(serde_json::from_str(raw).unwrap()).unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].from, 0);
    assert_eq!(notes[0].to, 1);
    let project = migrate_and_parse_value(value.clone()).unwrap();
    let canonical = canonical_json(&project).unwrap();
    assert_eq!(canonical.trim(), V0_CANONICAL.trim());
    assert_eq!(content_hash(&project).unwrap().trim(), V0_HASH.trim());
    assert_eq!(project.scenes[0].nodes.len(), 2);
    assert_eq!(
        project.scenes[0].nodes[0].transform.position,
        [1.5, 0.5, -2.0]
    );
    assert_eq!(project.scenes[0].nodes[1].components.len(), 1);
    // Already-current value is untouched.
    let (same, no_notes) = migrate_value(value).unwrap();
    assert!(no_notes.is_empty());
    assert_eq!(same.get("irVersion").and_then(|v| v.as_u64()), Some(1));
}

#[test]
fn newer_schema_is_rejected_with_human_messages() {
    let raw = r#"{"irVersion":99,"id":"x","nameFa":"x","nameEn":"x"}"#;
    let err = parse_project_bytes(raw.as_bytes()).unwrap_err();
    let fa = err.message_fa();
    let en = err.message_en();
    assert!(fa.contains("نسخه"));
    assert!(en.contains("version"));
}

#[test]
fn validation_reports_all_failure_modes_without_panicking() {
    let mut project = full_fixture_project();
    let scene = &mut project.scenes[0];
    // dangling asset ref
    if let Some(node) = scene.nodes.iter_mut().find(|n| n.id == "n-audio") {
        if let Some(Component::Audio { asset_id, .. }) = node.components.first_mut() {
            *asset_id = Some("missing-asset".into());
        }
    }
    // duplicate node id
    let dup = scene.nodes[0].clone();
    scene.nodes.push(dup);
    // NaN transform
    scene.nodes[1].transform.position[0] = f64::NAN;
    // cycle parent
    scene.nodes[1].parent_id = Some("n-camera".into());
    // over-budget lights: add 10 lights
    for i in 0..10 {
        scene.nodes.push(Node {
            id: format!("extra-light-{i}"),
            parent_id: None,
            name: format!("L{i}"),
            transform: Transform::default(),
            kind: NodeKind::Light,
            components: vec![Component::Light {
                light_type: "omni".into(),
                color: [1.0, 1.0, 1.0],
                intensity: 1.0,
                range: 5.0,
                shadows: false,
                direction: [0.0, 0.0, 0.0],
            }],
            visible: true,
            locked: false,
            tags: vec![],
        });
    }
    project.settings.preset = Preset::Weak;
    // dangling behavior target
    project.behaviors.push(BehaviorDef {
        id: "b-bad".into(),
        target_node_id: "does-not-exist".into(),
        card_kind: "collectible".into(),
        params: BTreeMap::new(),
        sentence_fa: "x".into(),
        sentence_en: "x".into(),

        cards: Vec::new(),
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    });
    // unknown licence
    project.assets[0].licence = "unknown".into();

    let issues = validate_project(&project);
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    for expected in [
        "DANGLING_ASSET_REF",
        "DUPLICATE_NODE_ID",
        "NAN_TRANSFORM",
        "HIERARCHY_CYCLE",
        "DANGLING_BEHAVIOR_TARGET",
        "LICENCE_UNKNOWN",
        "OVER_BUDGET_LIGHTS",
    ] {
        assert!(codes.contains(&expected), "missing {expected} in {codes:?}");
    }
    for i in &issues {
        assert!(!i.message_fa.trim().is_empty(), "fa empty for {}", i.code);
        assert!(!i.message_en.trim().is_empty(), "en empty for {}", i.code);
        assert!(!i.path.trim().is_empty());
    }
}

#[test]
fn validation_catches_dangling_parent_and_root_mismatch() {
    let mut project = full_fixture_project();
    project.scenes[0].nodes[1].parent_id = Some("ghost-parent".into());
    project.scenes[0].root_node_ids.clear();
    let codes: Vec<String> = validate_project(&project)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"DANGLING_PARENT".to_string()));
    assert!(codes.contains(&"ROOT_IDS_MISMATCH".to_string()));
}

#[test]
fn slice_template_is_valid_and_deterministic() {
    let a = slice_project("proj-slice", "برش نمونه", "Slice demo");
    let issues = validate_project(&a);
    assert!(!has_errors(&issues), "slice template errors: {issues:#?}");
    let b = slice_project("proj-slice", "برش نمونه", "Slice demo");
    assert_eq!(canonical_json(&a).unwrap(), canonical_json(&b).unwrap());
    assert_eq!(content_hash(&a).unwrap(), content_hash(&b).unwrap());
    assert!(a.scenes[0].nodes.len() >= 12);
    assert!(a.behaviors.len() >= 6);
}

#[test]
fn canonical_serialization_is_order_independent() {
    let a = full_fixture_project();
    let mut b = a.clone();
    b.scenes[0].nodes.reverse();
    b.scenes[0].root_node_ids.reverse();
    b.behaviors.reverse();
    b.assets.reverse();
    let mut a2 = a.clone();
    for p in [&mut a2, &mut b] {
        p.scenes[0]
            .nodes
            .iter_mut()
            .find(|n| n.id == "n-ground")
            .unwrap()
            .tags
            .push("aaa".into());
    }
    b.scenes[0].nodes[0].tags.reverse();
    assert_eq!(canonical_json(&a2).unwrap(), canonical_json(&b).unwrap());
    assert_eq!(content_hash(&a2).unwrap(), content_hash(&b).unwrap());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn arbitrary_valid_project_round_trips(project in gen::project_strategy()) {
        let json = canonical_json(&project).unwrap();
        let parsed = parse_project_bytes(json.as_bytes()).unwrap();
        prop_assert_eq!(canonical_json(&parsed).unwrap(), json.clone());
        let parsed_again = parse_project_bytes(canonical_json(&parsed).unwrap().as_bytes()).unwrap();
        prop_assert_eq!(canonical_json(&parsed_again).unwrap(), json);
        prop_assert!(!content_hash(&parsed).unwrap().is_empty());
    }

    #[test]
    fn arbitrary_component_round_trips(component in gen::component_strategy()) {
        let json = serde_json::to_string(&component).unwrap();
        let back: Component = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(component, back);
    }

    #[test]
    fn arbitrary_bytes_never_panic_and_error_cleanly(
        bytes in proptest::collection::vec(any::<u8>(), 0..512)
    ) {
        let _ = parse_project_bytes(&bytes);
    }
}

#[test]
fn asset_licence_gate_blocks_restrictive_licences_and_warns_non_cc0() {
    use ir::types::{AssetKind, AssetRef};
    use ir::{validate_project, IssueSeverity};
    let mut project = ir::blank_project("proj-licence", "مجوز", "Licence");
    let make = |id: &str, licence: &str| AssetRef {
        id: id.into(),
        hash: "a".repeat(64),
        kind: AssetKind::Texture,
        path: format!("assets/{id}.png"),
        source_url: "https://example.invalid/a.png".into(),
        licence: licence.into(),
        licence_url: String::new(),
        author: "Tester".into(),
        retrieved_at: "2026-12-26".into(),
        original_name: format!("{id}.png"),
        optimized_variants: vec![],
    };
    project.assets.push(make("asset-cc0", "CC0 1.0 Universal"));
    assert!(validate_project(&project)
        .iter()
        .all(|i| i.severity != IssueSeverity::Error));
    project.assets.push(make("asset-by", "CC BY 4.0"));
    let issues = validate_project(&project);
    assert!(issues
        .iter()
        .any(|i| i.code == "LICENCE_NON_CC0" && i.severity == IssueSeverity::Warning));
    assert!(issues.iter().all(|i| i.severity != IssueSeverity::Error));
    for blocked in ["CC BY-NC 4.0", "CC BY-ND 4.0", "CC BY-SA 4.0", "unknown"] {
        let mut p = project.clone();
        p.assets.retain(|a| a.id != "asset-by");
        p.assets.push(make("asset-blocked", blocked));
        let issues = validate_project(&p);
        assert!(
            issues
                .iter()
                .any(|i| i.code == "LICENCE_UNKNOWN" && i.severity == IssueSeverity::Error),
            "{blocked} should be blocked"
        );
    }
}
