use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::combat::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn proj() -> Project {
    let mut p = slice_project("proj-s19-bus", "رزم", "Combat bus");
    p.combat = starter_combat();
    p
}

#[test]
fn set_combat_config_inverts_exactly_and_validates() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let mut next = p.combat.clone();
    next.health.max_hp = 150.0;
    next.health.armor = 30.0;
    next.health.regen_per_sec = 4.0;
    next.feedback.intensity = "reduced".into();
    next.feedback.shake_enabled = false;
    next.weapons[0].damage = 21.0;
    next.weapons[0].crit_chance = 0.25;
    next.weapons[2].swing_arc_deg = 120.0;
    next.resistances.push(ResistanceDef {
        id: "res-fire".into(),
        target_tag: "enemy".into(),
        damage_type: "fire".into(),
        multiplier: 0.5,
    });
    next.death.loot_drops.push(LootDropDef {
        id: "loot-ammo".into(),
        target_tag: "enemy".into(),
        pickup_kind: "ammo".into(),
        amount: 15.0,
        weapon_id: String::new(),
        chance: 0.5,
    });
    next.pickups.push(PickupDef {
        id: "pk-1".into(),
        node_id: p.scenes[0].nodes[0].id.clone(),
        kind: "health".into(),
        amount: 25.0,
        weapon_id: String::new(),
        respawn_secs: 5.0,
    });
    let inv = apply_command(
        &mut p,
        &Command::SetCombatConfig {
            combat: next.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.combat, next);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);
    // Empty/default combat config clears combat exactly and inverts.
    let inv = apply_command(
        &mut p,
        &Command::SetCombatConfig {
            combat: CombatConfig::default(),
        },
    )
    .unwrap();
    assert!(p.combat.is_default());
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);
}

#[test]
fn invalid_combat_commands_rejected_atomically_bilingual() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let mut bad = bus.project().combat.clone();
    bad.health.max_hp = 0.0;
    let err = bus
        .apply(
            Actor::user(),
            Command::SetCombatConfig {
                combat: bad.clone(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    let mut bad2 = bus.project().combat.clone();
    bad2.weapons[0].damage_type = "laser".into();
    let err = bus
        .apply(
            Actor::user(),
            Command::SetCombatConfig { combat: bad2 },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn agent_combat_actions_confirm_audit_undo_and_cancel_restores_hash() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let mut cfg1 = bus.project().combat.clone();
    cfg1.weapons[0].damage = 20.0;
    let cfg2 = bus.project().combat.clone();
    let mut cfg3 = bus.project().combat.clone();
    cfg3.health.max_hp = 140.0;
    cfg3.feedback.shake_enabled = false;
    let actions: Vec<(Command, &str, u64)> = vec![
        (
            Command::SetCombatConfig {
                combat: cfg1.clone(),
            },
            "combat_tune_weapon",
            8,
        ),
        (
            Command::SetCombatConfig { combat: cfg2 },
            "combat_equip_preset",
            10,
        ),
        (
            Command::SetCombatConfig { combat: cfg3 },
            "combat_configure_health_feedback",
            8,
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
        assert!(out.diff.summary_fa.contains("رزم"));
        assert!(out.diff.summary_en.contains("Combat"));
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

    // Cancel in-flight broad combat transaction restores exact hash.
    let pre = bus.project_hash();
    let mut txn = bus.begin(Actor::agent("combat_tune_weapon", 8));
    txn.stage_batch([Command::SetCombatConfig { combat: cfg1 }])
        .unwrap();
    let cancelled = txn.cancel();
    assert!(cancelled.cancelled);
    assert_eq!(cancelled.hash, pre);
    assert_eq!(bus.project_hash(), pre);
}

#[test]
fn on_damaged_card_stack_validates_and_undoes_exact() {
    let target = proj();
    let node_id = target.scenes[0].nodes[0].id.clone();
    let behavior = BehaviorDef {
        id: "b-shield".into(),
        target_node_id: node_id,
        card_kind: "card_stack".into(),
        params: BTreeMap::new(),
        sentence_fa: "وقتی آسیب دید ۵ تا کم شود".into(),
        sentence_en: "When damaged reduce 5".into(),
        cards: vec![
            CardDef {
                id: "c1".into(),
                card_type: "on_damaged".into(),
                params: BTreeMap::from([
                    ("damage_type".into(), json!("")),
                    ("min_amount".into(), json!(0.0)),
                ]),
                enabled: true,
                breakpoint: false,
            },
            CardDef {
                id: "c2".into(),
                card_type: "mitigate_damage".into(),
                params: BTreeMap::from([
                    ("amount".into(), json!(5.0)),
                    ("percent".into(), json!(10.0)),
                ]),
                enabled: true,
                breakpoint: false,
            },
        ],
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    };
    let mut bus = CommandBus::new(target);
    let before = bus.project_hash();
    bus.apply(Actor::user(), Command::AddBehaviorCard { behavior }, true)
        .unwrap();
    let after = bus.project_hash();
    assert_ne!(before, after);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_combat_config_ops_undo_redo_exact(
        max_hp in 1.0f64..500.0,
        armor in 0.0f64..200.0,
        damage in 1.0f64..500.0,
        crit in 0.0f64..1.0,
        rate in 0.1f64..20.0,
        intensity_i in 0usize..3,
        shake in any::<bool>(),
    ) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let flex = ["family", "reduced", "off"][intensity_i];
        let mut cfg = bus.project().combat.clone();
        cfg.health.max_hp = max_hp;
        cfg.health.armor = armor;
        cfg.weapons[0].damage = damage;
        cfg.weapons[0].crit_chance = crit;
        cfg.weapons[0].fire_rate = rate;
        cfg.feedback.intensity = flex.into();
        cfg.feedback.shake_enabled = shake;
        let mut cfg2 = cfg.clone();
        cfg2.health.regen_per_sec = 3.0;
        cfg2.weapons[1].ammo_capacity = 20;
        let cmds = vec![
            Command::SetCombatConfig { combat: cfg },
            Command::SetCombatConfig { combat: cfg2 },
            Command::SetCombatConfig { combat: CombatConfig::default() },
        ];
        let mut hashes = vec![initial.clone()];
        for cmd in cmds {
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = bus.project_hash();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
