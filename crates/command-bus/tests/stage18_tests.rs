use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::ai::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn enemy_node(id: &str, pos: [f64; 3]) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: "Enemy".into(),
        transform: Transform::at(pos[0], pos[1], pos[2]),
        kind: NodeKind::Enemy,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.4,
                    height: 1.7,
                },
            },
            Component::Collider {
                shape: "capsule".into(),
                size: [0.8, 1.7, 0.8],
                radius: 0.4,
                height: 1.7,
                trigger: false,
                layer: "Enemy".into(),
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["enemy".into()],
    }
}

fn proj() -> Project {
    let mut p = slice_project("proj-s18-bus", "هوش", "AI bus");
    p.scenes[0]
        .nodes
        .push(enemy_node("enemy-1", [0.0, 0.05, 0.0]));
    p.scenes[0].root_node_ids.push("enemy-1".into());
    p.scenes[0]
        .nodes
        .push(enemy_node("enemy-2", [4.0, 0.05, 2.0]));
    p.scenes[0].root_node_ids.push("enemy-2".into());
    p
}

fn chaser(id: &str, node_id: &str) -> EnemyAgent {
    let mut e = archetype_agent("chaser");
    e.id = id.into();
    e.node_id = node_id.into();
    e
}

#[test]
fn ai_commands_invert_exactly_and_validate_reachability() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let e = chaser("enemy-1", "enemy-1");
    let inv = apply_command(&mut p, &Command::AddEnemyAgent { enemy: e.clone() }).unwrap();
    assert_eq!(p.ai.enemies.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);

    apply_command(&mut p, &Command::AddEnemyAgent { enemy: e.clone() }).unwrap();
    let with_enemy = content_hash(&p).unwrap();
    let mut tuned = e.clone();
    tuned.senses.sight_radius = 20.0;
    tuned.patrol_points = vec![[-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    let inv = apply_command(
        &mut p,
        &Command::UpdateEnemyAgent {
            enemy: tuned.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.ai.enemies[0].senses.sight_radius, 20.0);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_enemy);

    let old_sig = p.ai.nav.baked_signature.clone();
    let inv = apply_command(&mut p, &Command::RebakeNav { scene_id: None }).unwrap();
    assert_eq!(
        p.ai.nav.baked_signature,
        navmesh_signature(&p, &p.scenes[0], &p.ai.nav)
    );
    assert!(!p.ai.nav.baked_signature.is_empty());
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(p.ai.nav.baked_signature, old_sig);
    assert_eq!(content_hash(&p).unwrap(), with_enemy);

    let mut nav = p.ai.nav.clone();
    nav.agent_radius = 0.6;
    nav.off_mesh_links = vec![OffMeshLink {
        id: "jump-1".into(),
        from: [-2.0, 0.0, 0.0],
        to: [2.0, 0.0, 0.0],
        bidirectional: true,
    }];
    let inv = apply_command(&mut p, &Command::SetNavConfig { nav: nav.clone() }).unwrap();
    assert_eq!(p.ai.nav, nav);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_enemy);

    let diff = AiDifficulty {
        reaction_secs: 0.8,
        accuracy: 0.55,
        damage_multiplier: 1.5,
    };
    let inv = apply_command(
        &mut p,
        &Command::SetAiDifficulty {
            difficulty: diff.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.ai.difficulty, diff);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_enemy);

    let inv = apply_command(
        &mut p,
        &Command::RemoveEnemyAgent {
            enemy_id: "enemy-1".into(),
        },
    )
    .unwrap();
    assert!(p.ai.enemies.is_empty());
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_enemy);
}

#[test]
fn invalid_ai_commands_are_rejected_atomically_with_bilingual_errors() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    // Missing node.
    let mut orphan = chaser("orphan", "ghost-node");
    orphan.node_id = "ghost-node".into();
    let err = bus
        .apply(
            Actor::user(),
            Command::AddEnemyAgent { enemy: orphan },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);

    // Off-navmesh patrol point rejected.
    let mut bad = archetype_agent("patroller");
    bad.id = "bad-patrol".into();
    bad.node_id = "enemy-1".into();
    bad.patrol_points = vec![[-4.0, 0.0, 0.0], [80.0, 0.0, 0.0]];
    let err = bus
        .apply(Actor::user(), Command::AddEnemyAgent { enemy: bad }, true)
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert_eq!(bus.project_hash(), before);

    // Duplicate enemy id.
    bus.apply(
        Actor::user(),
        Command::AddEnemyAgent {
            enemy: chaser("enemy-1", "enemy-1"),
        },
        true,
    )
    .unwrap();
    let h = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::AddEnemyAgent {
                enemy: chaser("enemy-1", "enemy-2"),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "AI_ENEMY_DUPLICATE");
    assert_eq!(bus.project_hash(), h);

    // Removing an enemy always needs confirmation, even for a user.
    let err = bus
        .apply(
            Actor::user(),
            Command::RemoveEnemyAgent {
                enemy_id: "enemy-1".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), h);

    // Out-of-range nav settings rejected.
    let mut nav = bus.project().ai.nav.clone();
    nav.cell_height = 4.0;
    let err = bus
        .apply(Actor::user(), Command::SetNavConfig { nav }, true)
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert_eq!(bus.project_hash(), h);
}

#[test]
fn agent_ai_actions_confirm_audit_undo_and_cancel_restores_hash() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let mut e = chaser("enemy-1", "enemy-1");
    e.patrol_points = vec![[-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    let mut updated = e.clone();
    updated.senses.sight_radius = 18.0;
    let actions: Vec<(Command, &str, u64)> = vec![
        (
            Command::AddEnemyAgent { enemy: e.clone() },
            "ai_place_enemy",
            10,
        ),
        (
            Command::UpdateEnemyAgent {
                enemy: updated.clone(),
            },
            "ai_set_patrol",
            10,
        ),
        (
            Command::UpdateEnemyAgent {
                enemy: updated.clone(),
            },
            "ai_tune_senses",
            8,
        ),
        (
            Command::SetNavConfig {
                nav: NavMeshConfig {
                    cell_size: 0.4,
                    ..bus.project().ai.nav.clone()
                },
            },
            "ai_configure_nav",
            8,
        ),
        (Command::RebakeNav { scene_id: None }, "ai_configure_nav", 8),
        (
            Command::SetAiDifficulty {
                difficulty: AiDifficulty {
                    reaction_secs: 0.6,
                    accuracy: 0.7,
                    damage_multiplier: 1.2,
                },
            },
            "ai_configure_difficulty",
            6,
        ),
    ];
    let mut hashes = vec![before.clone()];
    for (cmd, tool, cost) in actions {
        let err = bus
            .apply(Actor::agent(tool, cost), cmd.clone(), false)
            .unwrap_err();
        assert_eq!(err.code, "CONFIRMATION_REQUIRED", "{tool}");
        assert_eq!(bus.project_hash(), *hashes.last().unwrap());
        let out = bus.apply(Actor::agent(tool, cost), cmd, true).unwrap();
        assert_eq!(out.audit.actor_kind, "agent");
        assert_eq!(out.audit.tool.as_deref(), Some(tool));
        assert_eq!(out.audit.token_cost, Some(cost));
        hashes.push(bus.project_hash());
    }
    let final_hash = bus.project_hash();
    while bus.can_undo() {
        bus.undo().unwrap();
    }
    assert_eq!(bus.project_hash(), before);
    while bus.can_redo() {
        bus.redo().unwrap();
    }
    assert_eq!(bus.project_hash(), final_hash);

    // Cancel an in-flight broad agent transaction: exact pre-transaction hash.
    let pre = bus.project_hash();
    let mut txn = bus.begin(Actor::agent("ai_place_enemy", 10));
    txn.stage_batch([Command::AddEnemyAgent {
        enemy: chaser("enemy-2", "enemy-2"),
    }])
    .unwrap();
    let cancelled = txn.cancel();
    assert!(cancelled.cancelled);
    assert_eq!(cancelled.hash, pre);
    assert_eq!(bus.project_hash(), pre);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_ai_ops_undo_redo_exact(sight in 2.0f64..30.0, speed in 0.2f64..8.0, accuracy in 0.0f64..1.0, reaction in 0.0f64..4.0) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let mut e = chaser("enemy-1", "enemy-1");
        e.senses.sight_radius = sight;
        e.patrol_points = vec![[-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let mut e2 = e.clone();
        e2.speed = speed;
        e2.senses.sight_cone_deg = 45.0 + accuracy * 100.0;
        let nav = NavMeshConfig {
            agent_radius: 0.3 + accuracy * 0.5,
            ..Default::default()
        };
        let cmds = vec![
            Command::AddEnemyAgent { enemy: e },
            Command::UpdateEnemyAgent { enemy: e2 },
            Command::SetNavConfig { nav },
            Command::RebakeNav { scene_id: None },
            Command::SetAiDifficulty { difficulty: AiDifficulty { reaction_secs: reaction, accuracy, damage_multiplier: 1.0 + accuracy } },
        ];
        let mut hashes = vec![initial.clone()];
        for cmd in cmds {
            if let Err(err) = bus.apply(Actor::user(), cmd, true) {
                // Some generated combos are intentionally invalid ranges; atomic rollback holds.
                prop_assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
                prop_assert_eq!(bus.project_hash(), hashes.last().unwrap().clone());
                continue;
            }
            hashes.push(bus.project_hash());
        }
        let final_hash = bus.project_hash();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
