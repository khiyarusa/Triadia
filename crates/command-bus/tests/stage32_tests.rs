use command_bus::audit::{compute_entry_hash, verify_chain, AuditEntry};
use command_bus::{Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;

fn proj() -> Project {
    slice_project("proj-s32-bus", "ایمنی", "Safety bus")
}

fn entry(bus: &CommandBus, label: &str) -> AuditEntry {
    AuditEntry {
        id: format!("e-{label}"),
        transaction_id: format!("t-{label}"),
        timestamp_ms: 1000,
        actor_kind: "agent".into(),
        tool: Some("place_box".into()),
        label_fa: label.into(),
        label_en: label.into(),
        command_kinds: vec!["createNode".into()],
        token_cost: Some(4),
        reversible: true,
        before_hash: bus.project().id.clone(),
        after_hash: format!("after-{label}"),
        parent_transaction_id: None,
        prev_hash: String::new(),
        entry_hash: String::new(),
        licence_summary: Vec::new(),
        source: String::new(),
        licence: String::new(),
        asset_hash: String::new(),
        tier: "edit".into(),
    }
}

#[test]
fn audit_chain_verifies_and_detects_tampering() {
    let bus = CommandBus::new(proj());
    let a = entry(&bus, "a");
    let b = entry(&bus, "b");
    let c = entry(&bus, "c");
    let mut chain = Vec::new();
    let mut prev = "genesis".to_string();
    for mut e in [a, b, c] {
        e.prev_hash = prev.clone();
        e.entry_hash = compute_entry_hash(&e, &prev);
        prev = e.entry_hash.clone();
        chain.push(e);
    }
    assert!(verify_chain(&chain));
    // Tamper label, cost, hash or order -> verification fails.
    let mut bad = chain.clone();
    bad[1].label_en = "tampered".into();
    assert!(!verify_chain(&bad));
    let mut bad2 = chain.clone();
    bad2[0].token_cost = Some(1);
    assert!(!verify_chain(&bad2));
    let mut bad3 = chain.clone();
    bad3.swap(1, 2);
    assert!(!verify_chain(&bad3));
    let mut bad4 = chain.clone();
    bad4[2].entry_hash = "f".repeat(64);
    assert!(!verify_chain(&bad4));
    // Real Command Bus commit writes chained entries with diff hash + tier.
    let mut bus = CommandBus::new(proj());
    for name in ["Box A", "Box B"] {
        let vals = ir::agent_tools::build_scene_tool_commands(
            bus.project(),
            "place_box",
            &json!({"name": name, "position": [0, 1, 0], "size": [1, 1, 1]}),
        )
        .unwrap();
        let cmds: Vec<Command> = vals
            .into_iter()
            .map(|v| serde_json::from_value(v).unwrap())
            .collect();
        bus.apply_batch(Actor::agent("place_box", 4), cmds, true, None)
            .unwrap();
    }
    let entries: Vec<AuditEntry> = bus.audit_entries().to_vec();
    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .all(|e| !e.entry_hash.is_empty() && !e.prev_hash.is_empty()));
    assert_eq!(entries[0].prev_hash, "genesis");
    assert_eq!(entries[1].prev_hash, entries[0].entry_hash);
    assert_eq!(entries[0].tier, "edit");
    assert!(verify_chain(&entries));
    let mut tampered = entries.clone();
    tampered[0].label_en = "changed".into();
    assert!(!verify_chain(&tampered));
}

fn build_scene_tool_commands_for_test(project: &Project) -> Vec<Command> {
    let vals = ir::agent_tools::build_scene_tool_commands(
        project,
        "place_box",
        &json!({"name": "Box", "position": [0, 1, 0], "size": [1, 1, 1]}),
    )
    .unwrap();
    vals.into_iter()
        .map(|v| serde_json::from_value(v).unwrap())
        .collect()
}

#[test]
fn tool_tier_classification_and_safety_validation() {
    assert_eq!(ir::agent_tools::tool_tier("place_box"), "edit");
    assert_eq!(
        ir::agent_tools::tool_tier("generate_terrain"),
        "destructive"
    );
    assert_eq!(ir::agent_tools::tool_tier("vision_capture"), "read");
    assert_eq!(ir::agent_tools::tool_tier("vision_loop"), "spend");
    assert_eq!(
        ir::agent_tools::tool_tier("download_install_asset"),
        "download_install"
    );
    assert_eq!(ir::agent_tools::tool_tier("delete_objects"), "destructive");
    assert_eq!(ir::agent_tools::tool_tier("agent_validate_plan"), "read");
    assert_eq!(ir::agent_tools::tool_tier("agent_plan_request"), "spend");
    let perms = ir::agent::AgentPermissions::default();
    assert!(
        perms.read && perms.edit && !perms.download_install && perms.destructive && perms.spend
    );
    assert!(!perms.allows("download_install"));
    assert!(perms.allows("edit"));
    let k = ir::agent_tools::commands_tier(&["createNode".into()]);
    assert_eq!(k, "edit");
    assert_eq!(
        ir::agent_tools::commands_tier(&["installAsset".into()]),
        "download_install"
    );
    assert_eq!(
        ir::agent_tools::commands_tier(&["deleteNodes".into()]),
        "destructive"
    );
    // Safety config validation.
    let mut p = proj();
    p.agent.safety.permissions.download_install = true;
    p.agent.safety.budgets.project_tokens = 10;
    p.agent.safety.budgets.session_tokens = 50;
    let issues = validate_project(&p);
    assert!(issues
        .iter()
        .any(|i| i.code == "AGENT_SAFETY" && i.severity == ir::IssueSeverity::Warning));
    p.agent.safety.budgets.session_secs = 0.0;
    assert!(validate_project(&p)
        .iter()
        .any(|i| i.code == "AGENT_SAFETY" && i.severity == ir::IssueSeverity::Error));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn property_audit_chain_any_tamper_detected_and_agent_commands_undo_exact(labels in prop::collection::vec("[a-z]{1,6}", 1..6), idx in 0usize..5) {
        let bus = CommandBus::new(proj());
        let mut chain = Vec::new();
        let mut prev = "genesis".to_string();
        for (i, l) in labels.iter().enumerate() {
            let mut e = entry(&bus, &format!("e{i}{l}"));
            e.prev_hash = prev.clone();
            e.entry_hash = compute_entry_hash(&e, &prev);
            prev = e.entry_hash.clone();
            chain.push(e);
        }
        prop_assert!(verify_chain(&chain));
        let pivot = idx % chain.len();
        chain[pivot].label_en.push('!');
        prop_assert!(!verify_chain(&chain));
        // Random agent commands undo exact.
        let mut bus2 = CommandBus::new(proj());
        let h0 = bus2.project_hash();
        for c in build_scene_tool_commands_for_test(bus2.project()) {
            bus2.apply_batch(Actor::agent("place_box", 4), vec![c], true, None).unwrap();
        }
        bus2.apply(Actor::user(), Command::SetProjectName { name_fa: "س".into(), name_en: "S".into() }, true).unwrap();
        while bus2.undo().is_ok() {}
        prop_assert_eq!(bus2.project_hash(), h0);
    }
}
