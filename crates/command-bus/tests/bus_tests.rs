use command_bus::{apply_command, Actor, BusError, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeMap;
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

fn assert_apply_inverse_roundtrip<F>(build: F)
where
    F: FnOnce(&Project) -> Command,
{
    let mut p = full_fixture_project();
    let before = hash(&p);
    let cmd = build(&p);
    let kind = cmd.kind().to_string();
    let inverse = apply_command(&mut p, &cmd).unwrap();
    for inv in inverse.into_iter().rev() {
        apply_command(&mut p, &inv).unwrap();
    }
    assert_eq!(
        hash(&p),
        before,
        "inverse of {kind} must restore exact hash"
    );
}

#[test]
fn every_public_command_apply_inverse_restores_exact_hash() {
    assert_apply_inverse_roundtrip(|_| rename("n-player", "Hero renamed"));
    assert_apply_inverse_roundtrip(|_| Command::SetTransform {
        node_id: "n-player".into(),
        transform: Transform::at(3.0, 2.0, -1.0),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetVisible {
        node_id: "n-ground".into(),
        visible: false,
    });
    assert_apply_inverse_roundtrip(|_| Command::SetLocked {
        node_id: "n-ground".into(),
        locked: true,
    });
    assert_apply_inverse_roundtrip(|_| Command::SetTags {
        node_id: "n-ground".into(),
        tags: vec!["floor".into(), "start".into()],
    });
    assert_apply_inverse_roundtrip(|p| Command::CreateNode {
        scene_id: Some(p.scenes[0].id.clone()),
        node: Node {
            id: "n-fresh".into(),
            parent_id: None,
            name: "Fresh".into(),
            transform: Transform::default(),
            kind: NodeKind::Prop,
            components: vec![Component::Particle {
                amount: 12,
                lifetime: 0.7,
                color: [1.0, 0.4, 0.1],
                emitting: true,
            }],
            visible: true,
            locked: false,
            tags: vec!["new".into()],
        },
    });
    assert_apply_inverse_roundtrip(|p| Command::DeleteNodes {
        scene_id: Some(p.scenes[0].id.clone()),
        node_ids: vec!["n-player".into()],
    });
    assert_apply_inverse_roundtrip(|p| Command::DuplicateNodes {
        scene_id: Some(p.scenes[0].id.clone()),
        node_ids: vec!["n-ground".into()],
        id_namespace: "contract-dup".into(),
    });
    assert_apply_inverse_roundtrip(|_| Command::ReparentNode {
        node_id: "n-camera".into(),
        new_parent_id: None,
    });
    assert_apply_inverse_roundtrip(|_| Command::ReparentNode {
        node_id: "n-ground".into(),
        new_parent_id: Some("n-player".into()),
    });
    assert_apply_inverse_roundtrip(|_| Command::AddComponent {
        node_id: "n-player".into(),
        component: Component::Audio {
            asset_id: None,
            autoplay: false,
            looped: false,
            volume_db: -6.0,
        },
        index: Some(0),
    });
    assert_apply_inverse_roundtrip(|_| Command::RemoveComponent {
        node_id: "n-player".into(),
        component_type: "particle".into(),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetComponentField {
        node_id: "n-player".into(),
        component_type: "material".into(),
        field: "roughness".into(),
        value: serde_json::json!(0.23),
    });
    assert_apply_inverse_roundtrip(|_| Command::AddBehaviorCard {
        behavior: BehaviorDef {
            id: "b-new".into(),
            target_node_id: "n-player".into(),
            card_kind: "player_move".into(),
            params: BTreeMap::new(),
            sentence_fa: "بازیکن حرکت کنه".into(),
            sentence_en: "The player moves".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
    });
    assert_apply_inverse_roundtrip(|_| Command::SetBehaviorCard {
        behavior: BehaviorDef {
            id: "b-move".into(),
            target_node_id: "n-player".into(),
            card_kind: "player_move".into(),
            params: BTreeMap::from([("speed".into(), serde_json::json!(5.5))]),
            sentence_fa: "بازیکن تندتر حرکت کنه".into(),
            sentence_en: "The player moves faster".into(),

            cards: Vec::new(),
            enabled: true,
            once: false,
            cooldown_secs: 0.0,
            priority: 0,
        },
    });
    assert_apply_inverse_roundtrip(|_| Command::RemoveBehaviorCard {
        behavior_id: "b-goal".into(),
    });
    assert_apply_inverse_roundtrip(|_| Command::InstallAsset {
        asset: AssetRef {
            id: "asset-contract".into(),
            hash: "e".repeat(64),
            kind: AssetKind::Texture,
            path: "assets/eeee.png".into(),
            source_url: "https://example.invalid/contract.png".into(),
            licence: "CC0".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            author: "Tester".into(),
            retrieved_at: "2026-12-26".into(),
            original_name: "contract.png".into(),
            optimized_variants: vec![],
        },
    });
    assert_apply_inverse_roundtrip(|_| Command::RemoveAsset {
        asset_id: "asset-audio".into(),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetTexture {
        node_id: "n-player".into(),
        texture_asset_id: Some("asset-tex".into()),
    });
    assert_apply_inverse_roundtrip(|p| Command::SetEnvironment {
        scene_id: Some(p.scenes[0].id.clone()),
        environment: Environment {
            sky_preset: "noon".into(),
            fog_enabled: true,
            ..Environment::default()
        },
    });
    assert_apply_inverse_roundtrip(|_| Command::SetPreset {
        preset: Preset::Ultra,
    });
    assert_apply_inverse_roundtrip(|_| Command::SetAdvancedGraphics {
        advanced: AdvancedGraphics {
            render_scale: 0.75,
            max_lights: 6,
            ..AdvancedGraphics::default()
        },
    });
    assert_apply_inverse_roundtrip(|_| Command::SetProjectName {
        name_fa: "نام تازه".into(),
        name_en: "Fresh name".into(),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetStrings {
        locale: "fa".into(),
        entries: BTreeMap::from([("hud.score".into(), "امتیاز تازه".into())]),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetStrings {
        locale: "de".into(),
        entries: BTreeMap::from([("hud.score".into(), "Punkte".into())]),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetExportSettings {
        export: ExportSettings {
            windows: ExportPreset {
                name: "Release".into(),
                ..ExportPreset::default()
            },
            ..ExportSettings::default()
        },
    });
    assert_apply_inverse_roundtrip(|p| Command::SetSceneName {
        scene_id: p.scenes[0].id.clone(),
        name_fa: "صحنهٔ تازه".into(),
        name_en: "Fresh scene".into(),
    });
    assert_apply_inverse_roundtrip(|p| Command::SetSpawnPoints {
        scene_id: Some(p.scenes[0].id.clone()),
        spawn_points: vec![SpawnPoint {
            id: "sp-start".into(),
            node_id: "n-ground".into(),
            name: "Start".into(),
        }],
    });
    assert_apply_inverse_roundtrip(|_| Command::SetInputMap {
        input: BTreeMap::from([("jump".into(), vec!["Space".into(), "J".into()])]),
    });
    assert_apply_inverse_roundtrip(|_| Command::SetAudioSettings {
        audio: AudioSettings {
            master_volume: 0.7,
            music_volume: 0.4,
            sfx_volume: 0.9,
        },
    });
    assert_apply_inverse_roundtrip(|p| {
        let mut scene = p.scenes[0].clone();
        scene.name_en = "Replaced scene".into();
        Command::ReplaceScene {
            scene_id: scene.id.clone(),
            scene,
        }
    });
    assert_apply_inverse_roundtrip(|_| Command::BulkRematerial {
        scene_id: None,
        node_ids: vec!["n-ground".into(), "n-player".into()],
        color: Some("#112233".into()),
        roughness: Some(0.3),
        metalness: Some(0.5),
    });
}

#[test]
fn broad_commands_require_confirmation_and_leave_hash_on_reject() {
    let mut bus = CommandBus::new(full_fixture_project());
    let before = bus.project_hash();

    let mut replaced = bus.project().scenes[0].clone();
    replaced.name_en = "Totally replaced".into();
    let replace = Command::ReplaceScene {
        scene_id: replaced.id.clone(),
        scene: replaced,
    };
    let err = bus
        .apply(Actor::user(), replace.clone(), false)
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    bus.apply(Actor::user(), replace, true).unwrap();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);

    let bulk = Command::BulkRematerial {
        scene_id: None,
        node_ids: vec!["n-player".into(), "n-ground".into()],
        color: Some("#445566".into()),
        roughness: None,
        metalness: None,
    };
    let err = bus
        .apply(Actor::agent("recolor_entities", 12), bulk.clone(), false)
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let outcome = bus
        .apply(Actor::agent("recolor_entities", 12), bulk, true)
        .unwrap();
    assert_eq!(outcome.audit.actor_kind, "agent");
    assert_ne!(bus.project_hash(), before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn internal_inverse_commands_are_rejected_from_outside() {
    let mut bus = CommandBus::new(full_fixture_project());
    let before = bus.project_hash();
    let internal = vec![
        Command::RestoreNodes {
            scene_id: None,
            nodes: vec![],
            behaviors: vec![],
            spawn_points: vec![],
            restore_components: vec![],
        },
        Command::RemoveComponentAt {
            node_id: "n-player".into(),
            index: 0,
        },
        Command::RestoreComponents { entries: vec![] },
        Command::SetComponentAtIndex {
            node_id: "n-player".into(),
            index: 0,
            component: Component::Particle {
                amount: 1,
                lifetime: 0.1,
                color: [1.0, 1.0, 1.0],
                emitting: false,
            },
        },
        Command::RemoveLocale {
            locale: "en".into(),
        },
    ];
    for cmd in internal {
        let err = bus
            .apply(Actor::agent("x", 1), cmd.clone(), true)
            .unwrap_err();
        assert_eq!(err.code, "INTERNAL_COMMAND", "{}", cmd.kind());
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
        assert_eq!(bus.project_hash(), before);
    }
}

#[test]
fn failed_stage_rolls_back_atomically_and_keeps_prior_stage() {
    let mut bus = CommandBus::new(full_fixture_project());
    let before = bus.project_hash();
    let mut txn = bus.begin(Actor::user());
    txn.stage(rename("n-player", "Still valid")).unwrap();
    let staged_hash = hash(txn.staged_project());
    let err = txn.stage(move_node("missing-node", 2.0)).unwrap_err();
    assert_eq!(err.code, "NODE_NOT_FOUND");
    assert_eq!(hash(txn.staged_project()), staged_hash);
    let err = txn
        .stage_batch(vec![
            rename("n-ground", "Ground shuffled"),
            Command::SetPreset {
                preset: Preset::Weak,
            },
            move_node("nope", 1.0),
        ])
        .unwrap_err();
    assert_eq!(err.code, "NODE_NOT_FOUND");
    assert_eq!(hash(txn.staged_project()), staged_hash);
    assert_eq!(txn.commands().len(), 1);
    assert_eq!(txn.inverses().len(), 1);
    let preview = txn.preview();
    assert_eq!(preview.before_hash, before);
    assert_ne!(preview.after_hash, before);
    let outcome = txn.commit(&mut bus, true).unwrap();
    assert_eq!(outcome.hash, preview.after_hash);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn audit_write_failure_rejects_commit_without_changing_hash() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("triadia-audit-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let audit_path = dir.join("audit.jsonl");
    let mut bus = CommandBus::with_audit_path(full_fixture_project(), audit_path).unwrap();
    let before = bus.project_hash();
    // Make the audit folder read-only after the bus loaded so the atomic
    // write of the next record fails; the commit must be rejected untouched.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let err = bus
        .apply(Actor::user(), rename("n-player", "Should not stick"), true)
        .unwrap_err();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(err.code, "AUDIT_WRITE_FAILED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    assert!(!bus.can_undo());

    // A directory at the audit target path fails safely at load time too.
    let bad_path = dir.join("is-a-dir");
    std::fs::create_dir_all(&bad_path).unwrap();
    let result = CommandBus::with_audit_path(full_fixture_project(), bad_path);
    assert!(result.is_err());
    let load_err = result.err().unwrap();
    assert_eq!(load_err.code, "AUDIT_READ_FAILED");
    assert!(!load_err.message_fa.is_empty() && !load_err.message_en.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn agent_transaction_cancel_is_instant_stop_and_does_not_persist_audit() {
    let dir = std::env::temp_dir().join(format!("triadia-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let audit_path = dir.join("audit.jsonl");
    let bus = CommandBus::with_audit_path(full_fixture_project(), audit_path.clone()).unwrap();
    let before = bus.project_hash();
    let mut txn = bus.begin(Actor::agent("move_entities", 777));
    txn.stage(move_node("n-player", 9.0)).unwrap();
    txn.stage(rename("n-player", "Agent moved")).unwrap();
    assert_eq!(txn.inverses().len(), 2);
    let cancelled = txn.cancel();
    assert!(cancelled.cancelled);
    assert_eq!(cancelled.hash, before);
    assert_eq!(bus.project_hash(), before);
    assert!(!bus.can_undo());
    assert!(!audit_path.exists() || std::fs::read_to_string(&audit_path).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_command_json_errors_without_panicking() {
    let samples = [
        "not json at all",
        "{}",
        "{\"type\":\"doesNotExist\"}",
        "{\"type\":\"setTransform\",\"nodeId\":\"n-player\"}",
        "{\"type\":\"deleteNodes\",\"nodeIds\":\"oops\"}",
        "{\"type\":\"setPreset\",\"preset\":42}",
    ];
    for sample in samples {
        let parsed: Result<Command, _> = serde_json::from_str(sample);
        assert!(parsed.is_err(), "sample should be rejected: {sample}");
    }
}

#[test]
fn diff_matches_actual_changes_with_fa_en_labels() {
    let bus = CommandBus::new(full_fixture_project());
    let preview = bus
        .preview_transaction(&[
            rename("n-player", "Racer"),
            Command::SetProjectName {
                name_fa: "بازی تازه".into(),
                name_en: "Fresh game".into(),
            },
            Command::SetPreset {
                preset: Preset::Weak,
            },
        ])
        .unwrap();
    assert!(preview.diff.changed);
    let rename_change = preview
        .diff
        .changed_fields
        .iter()
        .find(|c| c.field == "name")
        .unwrap();
    assert_eq!(rename_change.old, serde_json::json!("Player"));
    assert_eq!(rename_change.new, serde_json::json!("Racer"));
    assert!(!rename_change.label_fa.is_empty());
    assert!(!rename_change.label_en.is_empty());
    assert!(preview
        .diff
        .changed_fields
        .iter()
        .any(|c| c.field == "projectName"));
    assert!(preview
        .diff
        .changed_fields
        .iter()
        .any(|c| c.field == "preset"));
    assert!(!preview.diff.summary_fa.is_empty());
    assert!(!preview.diff.summary_en.is_empty());
    assert_eq!(preview.diff.before_hash, bus.project_hash());
    assert_eq!(preview.after_hash, preview.diff.after_hash);
}

#[test]
fn undo_depth_cap_bounds_history_and_redo_clears_on_new_commit() {
    let mut bus = CommandBus::new(full_fixture_project());
    bus.set_depth_cap(3);
    let before = bus.project_hash();
    for i in 0..6 {
        bus.apply(Actor::user(), move_node("n-player", i as f64), true)
            .unwrap();
    }
    assert_eq!(bus.undo_depth(), 3);
    bus.undo().unwrap();
    assert_eq!(bus.redo_depth(), 1);
    bus.apply(Actor::user(), rename("n-ground", "New branch"), true)
        .unwrap();
    assert_eq!(bus.redo_depth(), 0);
    // Undoing the bounded history can not reach the evicted initial state.
    while bus.can_undo() {
        bus.undo().unwrap();
    }
    assert_ne!(bus.project_hash(), before);
}
