use ir::migrate::*;
use ir::*;
use proptest::prelude::*;

const V0_RAW: &str = include_str!("../fixtures/v0_legacy.json");
const V0_CANONICAL: &str = include_str!("../fixtures/v0_legacy.migrated.json");
const V0_HASH: &str = include_str!("../fixtures/v0_legacy.hash");

#[test]
fn stage40_migration_chain_golden_versions_and_idempotence() {
    let chain = migration_chain();
    assert!(!chain.is_empty());
    assert_eq!(chain[0].from, 0);
    assert_eq!(chain[0].to, IR_SCHEMA_VERSION);
    let value: serde_json::Value = serde_json::from_str(V0_RAW).unwrap();
    let (migrated, notes) = migrate_value(value.clone()).unwrap();
    assert_eq!(notes.len(), chain.len());
    let direct: Project = migrate_and_parse_value(value.clone()).unwrap();
    let after_chain: Project = migrate_and_parse_value(migrated.clone()).unwrap();
    assert_eq!(
        canonical_json(&direct).unwrap(),
        canonical_json(&after_chain).unwrap()
    );
    assert_eq!(canonical_json(&direct).unwrap().trim(), V0_CANONICAL.trim());
    assert_eq!(content_hash(&direct).unwrap().trim(), V0_HASH.trim());
    // Already current: second migration is no-op and keeps bytes identical.
    let (same, no_notes) = migrate_value(migrated).unwrap();
    assert!(no_notes.is_empty());
    assert_eq!(
        canonical_json(&migrate_and_parse_value(same).unwrap()).unwrap(),
        canonical_json(&direct).unwrap()
    );
    // Newer format rejected clearly in fa/en without modifying.
    let err =
        parse_project_bytes(br#"{"irVersion":99,"id":"x","nameFa":"x","nameEn":"x"}"#).unwrap_err();
    assert!(err.message_fa().contains("نسخه") && err.message_en().contains("newer"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage40_fuzz_legacy_migration_and_save_load_identity(
        objects in proptest::collection::vec((any::<u16>(), -1000.0f64..1000.0, -1000.0f64..1000.0, -1000.0f64..1000.0, 0u8..3), 0..8),
    ) {
        let objs: Vec<serde_json::Value> = objects.iter().enumerate().map(|(i, (n, x, y, z, k))| {
            let ty = match k { 1 => "sphere", 2 => "cylinder", _ => "box" };
            serde_json::json!({"id": format!("n{i}"), "name": format!("Obj {}", n % 100), "type": ty, "position": [x, y, z]})
        }).collect();
        let raw = serde_json::json!({"version": 0, "id": "proj-fuzz", "name": "Fuzz", "objects": objs});
        let (direct, notes) = migrate_value(raw.clone()).unwrap();
        let parsed: Project = migrate_and_parse_value(raw).unwrap();
        prop_assert_eq!(notes.len(), migration_chain().len());
        let canonical = save_canonical(&parsed).unwrap();
        let again = parse_project_bytes(canonical.as_bytes()).unwrap();
        prop_assert_eq!(content_hash(&parsed).unwrap(), content_hash(&again).unwrap());
        prop_assert_eq!(canonical, save_canonical(&again).unwrap());
        // Composed chain result equals direct parse of migrated value.
        prop_assert_eq!(direct["irVersion"].as_u64(), Some(IR_SCHEMA_VERSION as u64));
        prop_assert_eq!(parsed.scenes[0].nodes.len(), objects.len());
        let issues = validate_project(&again);
        prop_assert!(issues.iter().all(|i| i.severity != IssueSeverity::Error));
    }
}
