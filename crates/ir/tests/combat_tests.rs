use ir::combat::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn combat_project() -> Project {
    let mut p = slice_project("proj-s19-ir", "رزم", "Combat IR");
    p.combat = starter_combat();
    let mut e = ir::ai::archetype_agent("chaser");
    p.scenes[0].nodes.push(Node {
        id: "enemy-1".into(),
        parent_id: None,
        name: "Enemy".into(),
        transform: Transform::at(0.0, 0.85, -2.0),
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
        tags: vec!["enemy".into(), "armored".into()],
    });
    p.scenes[0].root_node_ids.push("enemy-1".into());
    e.id = "enemy-1".into();
    e.node_id = "enemy-1".into();
    e.max_health = 120.0;
    e.armor = 10.0;
    p.ai.enemies.push(e);
    p.combat.resistances.push(ResistanceDef {
        id: "res-armored".into(),
        target_tag: "armored".into(),
        damage_type: "physical".into(),
        multiplier: 0.5,
    });
    p
}

#[test]
fn starter_weapons_and_balance_sheet_are_valid_and_match_pipeline() {
    let p = combat_project();
    assert!(!has_errors(&validate_project(&p)));
    let weapons = preset_weapons();
    assert_eq!(weapons.len(), 4);
    let ids: Vec<&str> = weapons.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, vec!["pistol", "rifle", "sword", "bow"]);
    let kinds: std::collections::BTreeSet<&str> = weapons.iter().map(|w| w.kind.as_str()).collect();
    assert!(kinds.contains("hitscan"));
    assert!(kinds.contains("melee"));
    assert!(kinds.contains("bow"));
    assert_eq!(WEAPON_PRESETS, ["pistol", "rifle", "sword", "bow"]);

    let sheet = balance_sheet(&p);
    assert!(sheet.formula_fa.contains("آسیب"));
    assert!(sheet.formula_en.contains("Hit damage"));
    let target_ids: Vec<&str> = sheet.targets.iter().map(|t| t.id.as_str()).collect();
    assert!(target_ids.contains(&"player"));
    assert!(target_ids.contains(&"standard"));
    assert!(target_ids.contains(&"enemy-1"));
    let player_target = sheet.targets.iter().find(|t| t.id == "player").unwrap();
    assert_eq!(player_target.hp, p.combat.health.max_hp);
    assert_eq!(player_target.armor, p.combat.health.armor);

    for row in &sheet.rows {
        let w = p.combat.weapon(&row.weapon_id).unwrap();
        let target = sheet
            .targets
            .iter()
            .find(|t| t.id == row.target_id)
            .unwrap();
        let crit_mult = 1.0 + w.crit_chance * (w.crit_multiplier - 1.0);
        let res = resistance_multiplier(&p, &target.tags, &w.damage_type);
        let hit = w.damage * crit_mult * res;
        assert!((row.expected_crit_multiplier - crit_mult).abs() < 1e-9);
        assert!((row.resistance_multiplier - res).abs() < 1e-9);
        assert!((row.expected_hit_damage - hit).abs() < 1e-9);
        let expected_hits = ((target.hp + target.armor) / hit).ceil().max(1.0) as u32;
        assert_eq!(
            row.hits_to_kill, expected_hits,
            "{} vs {}",
            row.weapon_id, row.target_id
        );
        let expected_ttk = (expected_hits - 1) as f64 / w.fire_rate;
        assert!((row.ttk_secs - expected_ttk).abs() < 1e-9);
        // Pipeline with expected crit multiplier (no crit, scaled base) matches balance hit after resistance before armor.
        let step = compute_damage(DamageMathInput {
            base: w.damage * crit_mult,
            crit: false,
            crit_multiplier: 1.0,
            resistance_multiplier: res,
            armor: target.armor,
        });
        assert!((step.after_resistance - hit).abs() < 1e-9);
    }
    // Specific armor/health numbers.
    let pistol_armored = sheet
        .rows
        .iter()
        .find(|r| r.weapon_id == "pistol" && r.target_id == "enemy-1")
        .unwrap();
    assert!((pistol_armored.expected_hit_damage - 8.9).abs() < 1e-9);
    assert_eq!(pistol_armored.hits_to_kill, 15);
}

#[test]
fn damage_math_handles_crit_resistance_armor_and_zero() {
    let base = compute_damage(DamageMathInput {
        base: 20.0,
        crit: false,
        crit_multiplier: 2.0,
        resistance_multiplier: 0.5,
        armor: 5.0,
    });
    assert_eq!(base.after_crit, 20.0);
    assert_eq!(base.after_resistance, 10.0);
    assert_eq!(base.armor_absorbed, 5.0);
    assert_eq!(base.health_damage, 5.0);
    let crit = compute_damage(DamageMathInput {
        base: 20.0,
        crit: true,
        crit_multiplier: 2.0,
        resistance_multiplier: 1.0,
        armor: 100.0,
    });
    assert_eq!(crit.after_crit, 40.0);
    assert_eq!(crit.armor_absorbed, 40.0);
    assert_eq!(crit.health_damage, 0.0);
    let immune = compute_damage(DamageMathInput {
        base: 30.0,
        crit: true,
        crit_multiplier: 3.0,
        resistance_multiplier: 0.0,
        armor: 0.0,
    });
    assert_eq!(immune.after_resistance, 0.0);
    assert_eq!(immune.health_damage, 0.0);
    // Internal consistency: components add up to raw after crit.
    let any = compute_damage(DamageMathInput {
        base: 17.5,
        crit: true,
        crit_multiplier: 1.8,
        resistance_multiplier: 1.25,
        armor: 9.0,
    });
    assert!((any.armor_absorbed + any.health_damage - any.after_resistance).abs() < 1e-9);
}

#[test]
fn combat_validation_rejects_bad_inputs_with_bilingual_errors() {
    let mut p = combat_project();
    p.combat.health.max_hp = 0.0;
    p.combat.feedback.intensity = "extreme".into();
    p.combat.weapons[0].damage_type = "laser".into();
    p.combat.weapons[0].crit_chance = 2.0;
    p.combat.weapons[1].ammo_capacity = 0;
    p.combat.resistances.push(ResistanceDef {
        id: "bad-res".into(),
        target_tag: "enemy".into(),
        damage_type: "physical".into(),
        multiplier: 99.0,
    });
    p.combat.pickups.push(PickupDef {
        id: "pk".into(),
        node_id: "missing-node".into(),
        kind: "weapon".into(),
        amount: 0.0,
        weapon_id: "nope".into(),
        respawn_secs: 0.0,
    });
    p.combat.death.loot_drops.push(LootDropDef {
        id: "loot".into(),
        target_tag: "enemy".into(),
        pickup_kind: "weapon".into(),
        amount: 0.0,
        weapon_id: "nope".into(),
        chance: 1.0,
    });
    let issues = validate_project(&p);
    let codes: Vec<String> = issues.iter().map(|i| i.code.clone()).collect();
    for expected in [
        "COMBAT_HEALTH_RANGE",
        "COMBAT_FEEDBACK_INTENSITY",
        "COMBAT_WEAPON_DAMAGE_TYPE",
        "COMBAT_WEAPON_NUMBERS",
        "COMBAT_WEAPON_AMMO",
        "COMBAT_RESISTANCE_RANGE",
        "COMBAT_PICKUP_NODE",
        "COMBAT_PICKUP_WEAPON",
        "COMBAT_LOOT_WEAPON",
    ] {
        assert!(
            codes.contains(&expected.to_string()),
            "missing {expected}: {codes:?}"
        );
    }
    for i in issues.iter().filter(|i| i.code.starts_with("COMBAT_")) {
        assert!(!i.message_fa.trim().is_empty(), "fa empty {}", i.code);
        assert!(!i.message_en.trim().is_empty(), "en empty {}", i.code);
        assert!(!i.path.trim().is_empty());
    }
    // Corrupt project bytes never panic.
    let _ = parse_project_bytes(b"{\"combat\":{\"weapons\":[{\"damage\":\"x\"}]}}");
    let _ = parse_project_bytes(br#"{"irVersion":1,"id":"x","nameFa":"x","nameEn":"x","combat":{"health":{"maxHp":-4},"weapons":[{"id":"w","nameFa":"x","nameEn":"x","kind":"laser"}]}}"#);
}

#[test]
fn combat_roundtrips_canonically_and_legacy_slice_omits_combat() {
    let mut p = combat_project();
    let canonical = canonical_json(&p).unwrap();
    assert!(canonical.contains("\"combat\""));
    let loaded = parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(canonical_json(&loaded).unwrap(), canonical);
    assert_eq!(loaded.combat, p.combat);
    let legacy = slice_project("legacy", "قدیمی", "Legacy");
    assert!(legacy.combat.is_default());
    let legacy_json = canonical_json(&legacy).unwrap();
    assert!(!legacy_json.contains("\"combat\":"));
    // Balance sheet is deterministic across repeated calls.
    assert_eq!(balance_sheet(&p), balance_sheet(&p));
    // Library exposes presets/health/starter.
    let lib = combat_library();
    assert_eq!(lib["weaponPresets"].as_array().unwrap().len(), 4);
    assert_eq!(lib["weaponKinds"].as_array().unwrap().len(), 4);
    assert_eq!(lib["starter"]["weapons"].as_array().unwrap().len(), 4);
    // HUD can bind generated combat variables when combat active.
    p.state_ui.hud.widgets.push(ir::state_ui::HudWidget {
        id: "w-hp".into(),
        kind: "bar".into(),
        variable: "player_health".into(),
        label_fa: "جان".into(),
        label_en: "Health".into(),
        anchor: "top_left".into(),
        x: 10.0,
        y: 10.0,
        width: 200.0,
        height: 30.0,
        color: "#ff5d6c".into(),
        max: 100.0,
        icon: String::new(),
        visible: true,
    });
    assert!(!has_errors(&validate_project(&p)));
}

#[test]
fn combat_slice_golden_contract_matches_committed_fixture() {
    let mut p = combat_project();
    p.settings.preset = Preset::Weak;
    p.combat.health.max_hp = 120.0;
    p.combat.health.armor = 15.0;
    p.combat.health.regen_per_sec = 2.5;
    p.combat.health.respawn_secs = 1.25;
    p.combat.feedback.intensity = "reduced".into();
    p.combat.feedback.shake_enabled = false;
    p.combat.death.respawn_enabled = false;
    p.combat.death.death_anim_secs = 0.75;
    p.combat.friendly_fire = true;
    p.combat.weapons.push(WeaponDef {
        id: "plasma".into(),
        preset: "custom".into(),
        name_fa: "پلاسما".into(),
        name_en: "Plasma".into(),
        kind: "projectile".into(),
        damage_type: "energy".into(),
        damage: 25.0,
        crit_chance: 0.12,
        crit_multiplier: 1.6,
        fire_rate: 2.5,
        range: 40.0,
        spread_deg: 0.5,
        recoil_pitch_deg: 1.0,
        recoil_recovery_deg: 14.0,
        ammo_capacity: 8,
        reserve_ammo: 24,
        reload_secs: 1.0,
        projectile_speed: 28.0,
        projectile_gravity: 0.0,
        swing_arc_deg: 0.0,
        model_asset_id: None,
        sound_asset_id: None,
    });
    let canonical = canonical_json(&p).unwrap();
    let hash = content_hash(&p).unwrap();
    let sheet = balance_sheet(&p);
    let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    if std::env::var("UPDATE_COMBAT_GOLDEN").ok().as_deref() == Some("1") {
        std::fs::write(fixtures.join("combat_slice.canonical.json"), &canonical).unwrap();
        std::fs::write(fixtures.join("combat_slice.hash"), &hash).unwrap();
        std::fs::write(
            fixtures.join("combat_slice.balance.json"),
            format!("{}\n", serde_json::to_string_pretty(&sheet).unwrap()),
        )
        .unwrap();
    }
    assert_eq!(
        canonical.trim(),
        std::fs::read_to_string(fixtures.join("combat_slice.canonical.json"))
            .unwrap()
            .trim()
    );
    assert_eq!(
        hash.trim(),
        std::fs::read_to_string(fixtures.join("combat_slice.hash"))
            .unwrap()
            .trim()
    );
    let want: BalanceSheet = serde_json::from_str(
        &std::fs::read_to_string(fixtures.join("combat_slice.balance.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(sheet, want);
    let _ = BTreeMap::<String, serde_json::Value>::new();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn arbitrary_combat_numbers_never_panic(
        damage in -10.0f64..1000.0,
        crit in -0.5f64..2.0,
        rate in -1.0f64..50.0,
        cap in 0u32..600,
        reload in -1.0f64..20.0,
        mult in -1.0f64..12.0,
        hp in -10.0f64..500.0,
        armor in -5.0f64..500.0,
    ) {
        let mut p = combat_project();
        p.combat.weapons[0].damage = damage;
        p.combat.weapons[0].crit_chance = crit;
        p.combat.weapons[0].fire_rate = rate;
        p.combat.weapons[0].ammo_capacity = cap;
        p.combat.weapons[0].reload_secs = reload;
        p.combat.resistances[0].multiplier = mult;
        p.combat.health.max_hp = hp;
        p.combat.health.armor = armor;
        let issues = validate_project(&p);
        for i in &issues {
            prop_assert!(!i.message_fa.trim().is_empty());
            prop_assert!(!i.message_en.trim().is_empty());
        }
        let _ = canonical_json(&p);
        let sheet = balance_sheet(&p);
        for row in &sheet.rows {
            prop_assert!(row.expected_hit_damage.is_finite() || row.expected_hit_damage == 0.0);
        }
        let step = compute_damage(DamageMathInput {
            base: damage.max(0.0),
            crit: crit > 0.5,
            crit_multiplier: 1.0 + crit.abs(),
            resistance_multiplier: mult.max(0.0),
            armor: armor.max(0.0),
        });
        prop_assert!(step.health_damage >= 0.0);
        let _ = json!(step.health_damage);
    }
}
