use command_bus::{apply_command, Actor, BusError, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::time::Instant;

fn hash(p: &Project) -> String {
    content_hash(p).unwrap()
}

fn rename(id: &str, name: &str) -> Command {
    Command::RenameNode {
        node_id: id.to_string(),
        name: name.to_string(),
    }
}

fn move_node(id: &str, x: f64) -> Command {
    Command::SetTransform {
        node_id: id.to_string(),
        transform: Transform::at(x, 1.0, 0.0),
    }
}

#[test]
fn rename_apply_inverse_restores_exact_hash() {
    let mut p = full_fixture_project();
    let before = hash(&p);
    let inverse = apply_command(&mut p, &rename("n-player", "Hero")).unwrap();
    assert_ne!(hash(&p), before);
    for inv in inverse {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(hash(&p), before);
}

#[test]
fn delete_nodes_inverse_restores_exact_hash() {
    let mut p = full_fixture_project();
    let before = hash(&p);
    let target = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Character)
        .map(|n| n.id.clone())
        .unwrap();
    let scene_id = p.scenes[0].id.clone();
    let inverse = apply_command(
        &mut p,
        &Command::DeleteNodes {
            scene_id: Some(scene_id),
            node_ids: vec![target],
        },
    )
    .unwrap();
    assert_ne!(hash(&p), before);
    for inv in inverse {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(hash(&p), before);
}

#[test]
fn components_and_fields_apply_inverse_exact_hash() {
    let mut p = full_fixture_project();
    let before = hash(&p);
    let node = "n-player";
    let cmds = vec![
        Command::AddComponent {
            node_id: node.into(),
            component: Component::Particle {
                amount: 8,
                lifetime: 0.5,
                color: [1.0, 0.5, 0.2],
                emitting: true,
            },
            index: Some(0),
        },
        Command::SetComponentField {
            node_id: node.into(),
            component_type: "material".into(),
            field: "roughness".into(),
            value: serde_json::json!(0.11),
        },
        Command::SetTags {
            node_id: node.into(),
            tags: vec!["hero".into(), "player".into()],
        },
        Command::SetPreset {
            preset: Preset::Weak,
        },
        Command::SetProjectName {
            name_fa: "نام تازه".into(),
            name_en: "New name".into(),
        },
    ];
    let mut inverses = Vec::new();
    for cmd in cmds {
        inverses.extend(apply_command(&mut p, &cmd).unwrap());
    }
    assert_ne!(hash(&p), before);
    for inv in inverses.into_iter().rev() {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(hash(&p), before);
}

#[test]
fn duplicate_reparent_behavior_asset_apply_inverse_exact_hash() {
    let mut p = full_fixture_project();
    let before = hash(&p);
    let node = p.scenes[0].nodes[0].id.clone();
    let scene_id = p.scenes[0].id.clone();
    let cmds = vec![
        Command::DuplicateNodes {
            scene_id: Some(scene_id),
            node_ids: vec![node],
            id_namespace: "dup-test".into(),
        },
        Command::ReparentNode {
            node_id: "n-player".into(),
            new_parent_id: Some("n-ground".into()),
        },
        Command::InstallAsset {
            asset: AssetRef {
                id: "asset-new".into(),
                hash: "d".repeat(64),
                kind: AssetKind::Texture,
                path: "assets/dddd.png".into(),
                source_url: "https://example.invalid/tex.png".into(),
                licence: "CC0".into(),
                licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
                author: "Tester".into(),
                retrieved_at: "2026-12-26".into(),
                original_name: "tex.png".into(),
                optimized_variants: vec![],
            },
        },
        Command::SetTexture {
            node_id: "n-player".into(),
            texture_asset_id: Some("asset-new".into()),
        },
    ];
    let mut inverses = Vec::new();
    for cmd in cmds {
        inverses.extend(apply_command(&mut p, &cmd).unwrap());
    }
    assert_ne!(hash(&p), before);
    for inv in inverses.into_iter().rev() {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(hash(&p), before);
}

#[test]
fn transaction_cancel_leaves_hash_untouched() {
    let bus = CommandBus::new(full_fixture_project());
    let before = bus.project_hash();
    let mut txn = bus.begin(Actor::user());
    txn.stage(rename("n-player", "Changed")).unwrap();
    assert_ne!(txn.preview().after_hash, before);
    let cancelled = txn.cancel();
    assert!(cancelled.cancelled);
    assert_eq!(cancelled.hash, before);
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn broad_delete_requires_confirmation_and_undo_restores_hash() {
    let mut bus = CommandBus::new(full_fixture_project());
    let before = bus.project_hash();
    let ids: Vec<String> = bus.project().scenes[0]
        .nodes
        .iter()
        .take(3)
        .map(|n| n.id.clone())
        .collect();
    let cmd = Command::DeleteNodes {
        scene_id: Some(bus.project().scenes[0].id.clone()),
        node_ids: ids,
    };
    let err: BusError = bus.apply(Actor::user(), cmd.clone(), false).unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);

    let outcome = bus.apply(Actor::user(), cmd, true).unwrap();
    assert!(outcome.diff.changed);
    assert_ne!(bus.project_hash(), before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), outcome.hash);
}

#[test]
fn stale_transaction_is_rejected() {
    let mut bus = CommandBus::new(full_fixture_project());
    let mut t1 = bus.begin(Actor::user());
    t1.stage(rename("n-player", "One")).unwrap();
    bus.apply(Actor::user(), rename("n-ground", "Ground2"), true)
        .unwrap();
    let err = t1.commit(&mut bus, true).unwrap_err();
    assert_eq!(err.code, "STALE_TRANSACTION");
}

#[test]
fn continuous_gesture_coalesces_to_one_undo_step() {
    let mut bus = CommandBus::new(full_fixture_project());
    let before = bus.project_hash();
    for i in 0..5 {
        let mut txn = bus.begin(Actor::user());
        txn.set_coalesce_key(Some("drag:n-player".into()));
        txn.stage(move_node("n-player", i as f64)).unwrap();
        txn.commit(&mut bus, true).unwrap();
    }
    assert_eq!(bus.undo_depth(), 1);
    let after = bus.project_hash();
    assert_ne!(after, before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);
}

#[test]
fn agent_audit_record_persists_with_cost_and_tool() {
    let dir = std::env::temp_dir().join(format!("triadia-audit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let audit_path = dir.join("audit.jsonl");
    let mut bus = CommandBus::with_audit_path(full_fixture_project(), audit_path.clone()).unwrap();
    let before = bus.project_hash();
    let res = bus
        .apply(
            Actor::agent("rename_entity", 420),
            rename("n-player", "Agent Hero"),
            true,
        )
        .unwrap();
    assert_eq!(res.audit.actor_kind, "agent");
    assert_eq!(res.audit.tool.as_deref(), Some("rename_entity"));
    assert_eq!(res.audit.token_cost, Some(420));
    assert_eq!(res.audit.before_hash, before);
    assert_eq!(res.audit.after_hash, res.hash);
    assert!(res.audit.reversible);
    let raw = std::fs::read_to_string(&audit_path).unwrap();
    let line: serde_json::Value = serde_json::from_str(raw.lines().next().unwrap()).unwrap();
    assert_eq!(line["tool"], "rename_entity");
    assert_eq!(line["tokenCost"], 420);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ten_thousand_commands_apply_and_undo_hash() {
    let mut p = blank_project("proj-bench", "آزمون سبک", "Weak bench");
    let node = Node {
        id: "n-box".into(),
        parent_id: None,
        name: "Box".into(),
        transform: Transform::default(),
        kind: NodeKind::Mesh,
        components: vec![Component::Mesh {
            shape: MeshShape::Box {
                size: [1.0, 1.0, 1.0],
            },
        }],
        visible: true,
        locked: false,
        tags: vec![],
    };
    apply_command(
        &mut p,
        &Command::CreateNode {
            scene_id: None,
            node,
        },
    )
    .unwrap();
    let mut bus = CommandBus::new(p);
    let before = bus.project_hash();
    let start = Instant::now();
    let batch: Vec<Command> = (0..10_000u32)
        .map(|i| move_node("n-box", (i % 1000) as f64 / 10.0))
        .collect();
    bus.apply_batch(Actor::user(), batch, true, None).unwrap();
    let after = bus.project_hash();
    assert_ne!(after, before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    let elapsed = start.elapsed();
    eprintln!(
        "weak-profile bench: 10000 apply+commit+undo in {:.3}s",
        elapsed.as_secs_f64()
    );
    assert!(elapsed.as_secs_f64() < 20.0, "too slow: {elapsed:?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn random_command_sequences_undo_and_redo_exact(
        ops in proptest::collection::vec(
            (
                prop_oneof![Just("n-ground"), Just("n-player")],
                0.0f64..50.0,
                any::<bool>(),
                "[a-z]{1,8}",
            ),
            1..8
        )
    ) {
        let mut bus = CommandBus::new(full_fixture_project());
        let before = bus.project_hash();
        let mut hashes = Vec::new();
        for (node, x, vis, name) in &ops {
            let mut txn = bus.begin(Actor::user());
            txn.stage(Command::SetTransform {
                node_id: node.to_string(),
                transform: Transform::at(*x, 0.0, 0.0),
            }).unwrap();
            txn.stage(Command::SetVisible {
                node_id: node.to_string(),
                visible: *vis,
            }).unwrap();
            txn.stage(rename(node, name)).unwrap();
            txn.commit(&mut bus, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() {
            bus.undo().unwrap();
        }
        prop_assert_eq!(bus.project_hash(), before);
        while bus.can_redo() {
            bus.redo().unwrap();
        }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
