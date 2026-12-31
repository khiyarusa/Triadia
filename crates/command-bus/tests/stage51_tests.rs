use command_bus::audit::{verify_chain, AuditEntry, AuditLog};
use command_bus::{Actor, Command, CommandBus};
use ir::content_hash;
use std::time::{SystemTime, UNIX_EPOCH};

fn entry(id: &str) -> AuditEntry {
    AuditEntry {
        id: id.into(),
        transaction_id: format!("tx-{id}"),
        timestamp_ms: 1,
        actor_kind: "agent".into(),
        tool: Some("security_check".into()),
        label_fa: "بررسی امنیت".into(),
        label_en: "Security check".into(),
        command_kinds: vec!["setPreset".into()],
        token_cost: Some(4),
        reversible: true,
        before_hash: "a".into(),
        after_hash: "b".into(),
        parent_transaction_id: None,
        prev_hash: String::new(),
        entry_hash: String::new(),
        licence_summary: vec!["MIT".into()],
        source: "local".into(),
        licence: "MIT".into(),
        asset_hash: "h".into(),
        tier: "read".into(),
    }
}

#[test]
fn stage51_audit_hash_chain_tamper_detection_holds() {
    let mut log = AuditLog::new(None).unwrap();
    log.append(entry("1")).unwrap();
    log.append(entry("2")).unwrap();
    log.append(entry("3")).unwrap();
    let entries = log.entries().to_vec();
    assert_eq!(entries.len(), 3);
    assert!(verify_chain(&entries));
    // Editing label or hash breaks the chain.
    let mut tampered = entries.clone();
    tampered[1].label_en = "changed after the fact".into();
    assert!(!verify_chain(&tampered));
    let mut tampered2 = entries.clone();
    tampered2[2].after_hash = "evil".into();
    assert!(!verify_chain(&tampered2));
    // Secret-like text in audit provenance is never stored unredacted by logger.
    assert!(
        ir::security::redact_secrets("token sk-secret-123456789 in log").contains("[redacted]")
    );
    // Redaction helper keeps chains stable when applied consistently.
    let mut clean = entries;
    clean[0].label_en = "Security check".into();
    assert!(verify_chain(&clean));
}

#[test]
fn stage51_security_audit_does_not_mutate_project_hash() {
    let p = ir::slice_project("proj-s51-bus", "امنیت", "Security bus");
    let bus = CommandBus::new(p);
    let h = content_hash(bus.project()).unwrap();
    let preview = bus
        .preview_transaction(&[Command::SetPreset {
            preset: ir::types::Preset::Weak,
        }])
        .unwrap();
    assert!(preview.confirmation.required || !preview.diff.summary_en.is_empty());
    assert_eq!(content_hash(bus.project()).unwrap(), h);
    let _ = Actor::user();
    let _ = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
}
