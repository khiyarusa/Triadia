use codegen::generate_project;
use ir::combat::*;
use ir::types::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s19-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}
fn godot_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("TRIADIA_GODOT_BIN") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let home = std::env::var("HOME").ok()?;
    let p = PathBuf::from(home)
        .join(".cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}
fn read_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().and_then(|n| n.to_str()) == Some(".godot") {
                    continue;
                }
                walk(root, &p, out);
            } else if p.is_file() {
                out.insert(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    fs::read(&p).unwrap(),
                );
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}

fn pickup_node(id: &str, x: f64, z: f64, color: &str) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: format!("Pickup {id}"),
        transform: Transform::at(x, 0.8, z),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 0.35 },
            },
            Component::Material {
                color: color.into(),
                roughness: 0.45,
                metalness: 0.1,
                emissive: color.into(),
                emissive_strength: 0.6,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["pickup".into()],
    }
}

fn combat_project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s19", "رزم", "Combat test");
    p.settings.preset = preset;
    let player_id = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Character)
        .unwrap()
        .id
        .clone();
    p.scenes[0].nodes.push(Node {
        id: "enemy-1".into(),
        parent_id: None,
        name: "Arena enemy".into(),
        transform: Transform::at(0.0, 0.85, -2.0),
        kind: NodeKind::Enemy,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.4,
                    height: 1.7,
                },
            },
            Component::Material {
                color: "#ff5d6c".into(),
                roughness: 0.55,
                metalness: 0.1,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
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
    let mut e = ir::ai::archetype_agent("chaser");
    e.id = "enemy-1".into();
    e.node_id = "enemy-1".into();
    e.max_health = 120.0;
    e.armor = 10.0;
    e.difficulty.damage_type = "physical".into();
    e.difficulty.telegraph_secs = 0.25;
    p.ai.enemies.push(e);

    p.scenes[0]
        .nodes
        .push(pickup_node("pickup-health", 3.0, 3.0, "#4cc38a"));
    p.scenes[0]
        .nodes
        .push(pickup_node("pickup-ammo", 5.0, 3.0, "#4fb8ea"));
    p.scenes[0]
        .nodes
        .push(pickup_node("pickup-bow", 7.0, 3.0, "#ffd166"));
    p.scenes[0].root_node_ids.extend([
        "pickup-health".into(),
        "pickup-ammo".into(),
        "pickup-bow".into(),
    ]);

    let mut cfg = starter_combat();
    cfg.health.max_hp = 100.0;
    cfg.health.armor = 25.0;
    cfg.health.regen_per_sec = 5.0;
    cfg.health.regen_delay_secs = 2.0;
    cfg.health.respawn_secs = 0.4;
    cfg.health.invulnerability_secs = 0.2;
    cfg.resistances.push(ResistanceDef {
        id: "res-armored".into(),
        target_tag: "armored".into(),
        damage_type: "physical".into(),
        multiplier: 0.5,
    });
    cfg.weapons.push(WeaponDef {
        id: "plasma".into(),
        preset: "custom".into(),
        name_fa: "پلاسما".into(),
        name_en: "Plasma".into(),
        kind: "projectile".into(),
        damage_type: "energy".into(),
        damage: 22.0,
        crit_chance: 0.1,
        crit_multiplier: 1.5,
        fire_rate: 2.0,
        range: 35.0,
        spread_deg: 0.0,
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
    cfg.feedback.intensity = "family".into();
    cfg.feedback.shake_enabled = true;
    cfg.feedback.flash_enabled = true;
    cfg.feedback.damage_numbers = true;
    cfg.death.ragdoll_stub = true;
    cfg.death.death_anim_secs = 0.4;
    cfg.death.loot_drops.push(LootDropDef {
        id: "loot-health".into(),
        target_tag: "enemy".into(),
        pickup_kind: "health".into(),
        amount: 12.0,
        weapon_id: String::new(),
        chance: 1.0,
    });
    cfg.pickups = vec![
        PickupDef {
            id: "pk-health".into(),
            node_id: "pickup-health".into(),
            kind: "health".into(),
            amount: 30.0,
            weapon_id: String::new(),
            respawn_secs: 3.0,
        },
        PickupDef {
            id: "pk-ammo".into(),
            node_id: "pickup-ammo".into(),
            kind: "ammo".into(),
            amount: 20.0,
            weapon_id: String::new(),
            respawn_secs: 0.0,
        },
        PickupDef {
            id: "pk-bow".into(),
            node_id: "pickup-bow".into(),
            kind: "weapon".into(),
            amount: 0.0,
            weapon_id: "bow".into(),
            respawn_secs: 0.0,
        },
    ];
    p.combat = cfg;
    // Card interception stack on the player: mitigate 4 flat and 10%.
    p.behaviors.push(BehaviorDef {
        id: "b-shield".into(),
        target_node_id: player_id,
        card_kind: "card_stack".into(),
        params: BTreeMap::new(),
        sentence_fa: "وقتی بازیکن آسیب دید ۴ تا و ۱۰ درصد کم شود".into(),
        sentence_en: "When the player is damaged, mitigate 4 flat and 10 percent".into(),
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
                    ("amount".into(), json!(4.0)),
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
    });
    p
}

#[test]
fn combat_codegen_is_deterministic_and_emits_runtime_state_cards_and_props() {
    let dir = temp_dir("det");
    let project = combat_project(Preset::Balanced);
    let issues = ir::validate_project(&project);
    assert!(!ir::has_errors(&issues), "{issues:#?}");
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&a), read_tree(&b));
    assert!(r1.files.contains(&"scripts/combat_runtime.gd".to_string()));
    assert!(r1.files.contains(&"scripts/card_stacks.gd".to_string()));
    assert!(r1.files.contains(&"scripts/game_state.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("Combat=\"*res://scripts/combat_runtime.gd\""));
    let gs = fs::read_to_string(a.join("scripts/game_state.gd")).unwrap();
    for var in [
        "player_health",
        "player_armor",
        "player_ammo",
        "player_reserve",
        "player_weapon",
        "player_dead",
    ] {
        assert!(gs.contains(&format!("\"{var}\"")), "missing {var}");
    }
    let runtime = fs::read_to_string(a.join("scripts/combat_runtime.gd")).unwrap();
    assert!(runtime.contains("TRIADIA_COMBAT_READY"));
    assert!(runtime.contains("FEEDBACK_SCALE: float = 0.75"));
    assert!(runtime.contains("func compute_damage"));
    assert!(runtime.contains("func _run_self_test"));
    assert!(runtime.contains("RELOAD_START"));
    assert!(
        runtime.contains("TRIADIA_COMBAT_PLAYER_DEAD") || runtime.contains("TRIADIA_COMBAT_DEATH")
    );
    let cards = fs::read_to_string(a.join("scripts/card_stacks.gd")).unwrap();
    assert!(cards.contains("notify_damaged"));
    assert!(cards.contains("_card_mitigate_damage(4, 10)"));
    assert!(cards.contains("_dispatch_damaged"));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["combat"]["defaultWeaponId"], "pistol");
    assert_eq!(mapping["combat"]["weapons"].as_array().unwrap().len(), 5);
    let tscn_file = fs::read_dir(a.join("scenes"))
        .unwrap()
        .flatten()
        .find(|e| e.path().extension().and_then(|x| x.to_str()) == Some("tscn"))
        .unwrap()
        .path();
    let tscn = fs::read_to_string(tscn_file).unwrap();
    assert!(tscn.contains("max_health = 120"));
    assert!(tscn.contains("armor = 10"));
    assert!(tscn.contains("damage_type = \"physical\""));
    assert!(tscn.contains("telegraph_secs = 0.25"));
    // Weak/ultra preset feedback scaling and accessibility off.
    let mut weak = project.clone();
    weak.settings.preset = Preset::Weak;
    weak.combat.feedback.intensity = "off".into();
    weak.combat.feedback.shake_enabled = false;
    weak.combat.feedback.flash_enabled = false;
    let outw = dir.join("weak");
    generate_project(&weak, None, &outw, None).unwrap();
    let rw = fs::read_to_string(outw.join("scripts/combat_runtime.gd")).unwrap();
    assert!(rw.contains("FEEDBACK_SCALE: float = 0.5"));
    assert!(rw.contains("FEEDBACK_INTENSITY: String = \"off\""));
    assert!(rw.contains("SHAKE_ENABLED: bool = false"));
    assert!(rw.contains("FLASH_ENABLED: bool = false"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn balance_sheet_matches_combat_pipeline_formula() {
    let project = combat_project(Preset::Balanced);
    let sheet = balance_sheet(&project);
    assert!(!sheet.rows.is_empty());
    let pistol_std = sheet
        .rows
        .iter()
        .find(|r| r.weapon_id == "pistol" && r.target_id == "standard")
        .unwrap();
    // 16 * (1 + 0.15 * 0.75) = 17.8; standard hp 100 -> 6 hits; rate 3 -> 1.6667s.
    assert!((pistol_std.expected_hit_damage - 17.8).abs() < 1e-9);
    assert_eq!(pistol_std.hits_to_kill, 6);
    assert!((pistol_std.ttk_secs - 5.0 / 3.0).abs() < 1e-9);
    assert!((pistol_std.burst_dps - 53.4).abs() < 1e-9);
    let expected_sustained = 17.8 * 12.0 / (12.0 / 3.0 + 1.1);
    assert!((pistol_std.sustained_dps - expected_sustained).abs() < 1e-9);
    // Armored enemy resists physical 0.5x and has 120 hp + 10 armor.
    let pistol_armored = sheet
        .rows
        .iter()
        .find(|r| r.weapon_id == "pistol" && r.target_id == "enemy-1")
        .unwrap();
    assert!((pistol_armored.resistance_multiplier - 0.5).abs() < 1e-9);
    assert!((pistol_armored.expected_hit_damage - 8.9).abs() < 1e-9);
    assert_eq!(pistol_armored.hits_to_kill, 15); // ceil(130 / 8.9)
    let sword = sheet
        .rows
        .iter()
        .find(|r| r.weapon_id == "sword" && r.target_id == "standard")
        .unwrap();
    assert_eq!(sword.kind, "melee");
    assert_eq!(sword.sustained_dps, sword.burst_dps);
    let bow = sheet
        .rows
        .iter()
        .find(|r| r.weapon_id == "bow" && r.target_id == "standard")
        .unwrap();
    assert_eq!(bow.kind, "bow");
    let plasma = sheet
        .rows
        .iter()
        .find(|r| r.weapon_id == "plasma" && r.target_id == "standard")
        .unwrap();
    assert_eq!(plasma.damage_type, "energy");
    // Pipeline math directly matches expected hit for no-crit.
    let res = compute_damage(DamageMathInput {
        base: 16.0,
        crit: false,
        crit_multiplier: 1.75,
        resistance_multiplier: 1.0,
        armor: 0.0,
    });
    assert!((res.health_damage - 16.0).abs() < 1e-9);
    let armored = compute_damage(DamageMathInput {
        base: 16.0,
        crit: false,
        crit_multiplier: 1.75,
        resistance_multiplier: 0.5,
        armor: 10.0,
    });
    assert!((armored.after_resistance - 8.0).abs() < 1e-9);
    assert!((armored.armor_absorbed - 8.0).abs() < 1e-9);
    assert_eq!(armored.health_damage, 0.0);
}

#[test]
fn headless_godot_combat_runtime_selftest_matches_rust_math_and_controls() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 19");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = combat_project(Preset::Balanced);
    let out = dir.join("godot");
    generate_project(&project, None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-import"))
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(imp.status.success());
    let run = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-run"))
        .args(["--headless", "--path"])
        .arg(&out)
        .args(["--", "--combat-test=1"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!("{text}");
    assert!(run.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("Parse Error"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_READY:weapons=5"), "{text}");
    assert!(
        text.contains(
            "TRIADIA_COMBAT_CONTROLS:fire=true:reload=true:weapon_next=true:mouse=true:touch=true"
        ),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_TEST_PIPELINE:afterCrit=20.00:afterResist=10.00:armorAbsorbed=5.00:healthDamage=5.00"), "{text}");
    assert!(text.contains("TRIADIA_COMBAT_BALANCE:weapon=pistol:target=standard:expectedHit=17.8000:burst=53.4000:sustained=41.8824:hits=6:ttk=1.6667"), "{text}");
    for weapon in ["pistol", "rifle", "sword", "bow", "plasma"] {
        assert!(
            text.contains(&format!("TRIADIA_COMBAT_SHOT:weapon={weapon}:")),
            "missing shot {weapon}: {text}"
        );
    }
    assert!(
        text.contains("TRIADIA_COMBAT_MELEE:weapon=sword:hits=1"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_PROJECTILE:weapon=bow:"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_PROJECTILE_HIT:weapon=bow:"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_PROJECTILE_HIT:weapon=plasma:"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_DAMAGE:"), "{text}");
    assert!(text.contains("TRIADIA_COMBAT_HIT:"), "{text}");
    assert!(text.contains("TRIADIA_COMBAT_FEEDBACK:"), "{text}");
    assert!(text.contains("TRIADIA_COMBAT_HITSTOP:"), "{text}");
    assert!(
        text.contains("TRIADIA_COMBAT_SOUND:weapon=pistol:event=fire"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_RELOAD_START:"), "{text}");
    assert!(
        text.contains("TRIADIA_COMBAT_RELOAD:weapon=pistol:"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_TEST_RELOAD:ammo=12:reserve=8"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_PICKUP:id=pk-health:kind=health"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_INPUT:mouse:fire"), "{text}");
    assert!(
        text.contains("TRIADIA_COMBAT_INPUT:keyboard:fire"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_INPUT:gamepad:fire"), "{text}");
    assert!(text.contains("TRIADIA_COMBAT_INPUT:touch:fire"), "{text}");
    assert!(
        text.contains("TRIADIA_COMBAT_INTERCEPT:target=player:mitigated="),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_DEATH:target=player:"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_COMBAT_RESPAWN:target=player:health=100.00:armor=25.00"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COMBAT_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_combat_bench_reports_weak_budget_and_accessibility_off() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 19 bench");
        }
        return;
    };
    let dir = temp_dir("bench");
    let mut project = combat_project(Preset::Weak);
    project.combat.feedback.shake_enabled = false;
    project.combat.feedback.flash_enabled = false;
    project.combat.feedback.damage_numbers = false;
    project.combat.feedback.intensity = "off".into();
    let out = dir.join("godot");
    generate_project(&project, None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-import"))
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(imp.status.success());
    let run = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-run"))
        .args(["--headless", "--path"])
        .arg(&out)
        .args(["--", "--combat-bench=1.0"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(!text.contains("SCRIPT ERROR"), "{text}");
    let bench = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_COMBAT_BENCH:"))
        .unwrap_or_else(|| panic!("no bench marker: {text}"));
    assert!(bench.contains("preset=weak"), "{bench}");
    assert!(bench.contains("weapons=5"), "{bench}");
    assert!(bench.contains("fps="), "{bench}");
    assert!(bench.contains("avgFrameMs="), "{bench}");
    assert!(text.contains("TRIADIA_COMBAT_FEEDBACK:"), "{text}");
    // Accessibility off => shake/flash/numbers zero/false in feedback marker.
    let fb = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_COMBAT_FEEDBACK:"))
        .unwrap();
    assert!(fb.contains("shake=0.000"), "{fb}");
    assert!(fb.contains("flash=0.000"), "{fb}");
    assert!(fb.contains("numbers=false"), "{fb}");
    assert!(fb.contains("intensity=off"), "{fb}");
    let _ = fs::remove_dir_all(&dir);
}
