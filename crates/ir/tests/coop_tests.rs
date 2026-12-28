use ir::coop::*;
use ir::types::*;
use ir::{parse_project_bytes, save_canonical, validate_project, IssueSeverity};
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn coop_project(variant: &str, preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s29-ir", "دونفره", "Co-op");
    p.settings.preset = preset;
    let build = build_coop_template(&p.scenes[0].id, &p.id, variant, 29);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.coop = build.coop;
    p.behaviors.clear();
    p.combat = Default::default();
    p.ai = Default::default();
    p.anim = Default::default();
    p.characters = Default::default();
    p.fps = Default::default();
    p.racing = Default::default();
    p.adventure = Default::default();
    p.platformer = Default::default();
    p.vfx = Default::default();
    p.audio = Default::default();
    p.cutscene = Default::default();
    p.template_origin = format!("coop-{variant}-v1");
    p
}

fn errors(p: &Project) -> Vec<String> {
    validate_project(p)
        .into_iter()
        .filter(|i| i.severity == IssueSeverity::Error)
        .map(|i| format!("{} {} {} {}", i.code, i.path, i.message_fa, i.message_en))
        .collect()
}

#[test]
fn template_deterministic_valid_slots_devices_hud_and_budget() {
    let a = coop_project("platformer", Preset::Weak);
    let b = coop_project("platformer", Preset::Weak);
    assert_eq!(ir::content_hash(&a).unwrap(), ir::content_hash(&b).unwrap());
    let errs = errors(&a);
    assert!(errs.is_empty(), "{errs:?}");
    let c = &a.coop;
    assert_eq!(c.template_id, COOP_TEMPLATE_ID);
    assert_eq!(c.slots.len(), 2);
    assert_eq!(c.mode, "shared");
    assert_eq!(c.slots[0].input.device, "keyboard");
    assert_eq!(c.slots[1].input.device, "gamepad");
    assert_ne!(c.slots[0].input.gamepad_id, c.slots[1].input.gamepad_id);
    // P1/P2 default bindings never overlap (no cross-control on keyboard).
    let k1: Vec<&String> = c.slots[0].input.keyboard_bindings.values().collect();
    let k2: Vec<&String> = c.slots[1].input.keyboard_bindings.values().collect();
    for key in &k1 {
        assert!(!k2.contains(key), "shared key {key}");
    }
    assert_ne!(c.slots[0].color, c.slots[1].color);
    assert_ne!(c.slots[0].marker_shape, c.slots[1].marker_shape);
    assert_ne!(c.hud.p1_anchor, c.hud.p2_anchor);
    let stats = coop_stats(&a);
    assert_eq!(stats.preset, "weak");
    assert!(stats.within_budget, "{stats:?}");
    assert_eq!(stats.players, 2);
    assert_eq!(stats.hud_markers, 2);
    assert!(stats.weak_guidance_en.contains("shared camera"));
    // Third-person variant is split and warns under weak, still valid with no errors.
    let tp = coop_project("third_person", Preset::Weak);
    assert_eq!(tp.coop.mode, "split");
    assert_eq!(tp.coop.camera.mode, "split_follow");
    assert!(errors(&tp).is_empty(), "{:?}", errors(&tp));
    let codes: Vec<String> = validate_project(&tp).into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"COOP_SPLIT_WEAK_WARNING".into()));
    // Budget over -> specific warning; online -> bilingual error.
    let mut over = a.clone();
    for i in 0..3 {
        let mut s = a.coop.slots[0].clone();
        s.id = format!("extra-{i}");
        s.player_index = 2;
        s.input.device = "touch_left".into();
        over.coop.slots.push(s);
    }
    let codes: Vec<String> = validate_project(&over)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"COOP_BUDGET".into()));
    assert!(codes.contains(&"COOP_DEVICE_CONFLICT".into()) || codes.contains(&"COOP_SLOT".into()));
    let mut online = a.clone();
    online.coop.online_multiplayer = true;
    let issues = validate_project(&online);
    let oi = issues
        .iter()
        .find(|i| i.code == "COOP_ONLINE_OUT_OF_SCOPE")
        .unwrap();
    assert!(oi.message_fa.contains("آنلاین") && oi.message_en.contains("Online"));
    // save -> load -> save canonical round-trip.
    let bytes = save_canonical(&a).unwrap();
    let parsed = parse_project_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(save_canonical(&parsed).unwrap(), bytes);
    assert_eq!(
        ir::content_hash(&parsed).unwrap(),
        ir::content_hash(&a).unwrap()
    );
}

#[test]
fn validation_flags_device_conflict_spawn_actor_leash_hud_accessibility_rules() {
    let p = coop_project("platformer", Preset::Weak);
    let mut bad = p.clone();
    bad.coop.slots[1].input.device = "keyboard".into();
    let codes: Vec<String> = validate_project(&bad).into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"COOP_DEVICE_CONFLICT".into()), "{codes:?}");
    let mut spawn = p.clone();
    spawn.coop.slots[1].spawn_node_id = "missing-spawn".into();
    assert!(validate_project(&spawn)
        .iter()
        .any(|i| i.code == "COOP_SPAWN"));
    let mut actor = p.clone();
    actor.coop.slots[0].node_id = "missing-actor".into();
    assert!(validate_project(&actor)
        .iter()
        .any(|i| i.code == "COOP_ACTOR"));
    let mut leash = p.clone();
    leash.coop.camera.shared_leash_radius = 2.5;
    leash.coop.camera.shared_min_distance = 2.0;
    let issues = validate_project(&leash);
    let l = issues.iter().find(|i| i.code == "COOP_LEASH").unwrap();
    assert!(l.message_fa.contains("بند دوربین") && l.message_en.contains("leash"));
    let mut hud = p.clone();
    hud.coop.hud.p2_anchor = hud.coop.hud.p1_anchor.clone();
    assert!(validate_project(&hud).iter().any(|i| i.code == "COOP_HUD"));
    let mut acc = p.clone();
    acc.coop.slots[1].color = acc.coop.slots[0].color.clone();
    assert!(validate_project(&acc)
        .iter()
        .any(|i| i.code == "COOP_ACCESSIBILITY"));
    let mut rules = p.clone();
    rules.coop.rules.score_mode = "competitive".into();
    assert!(validate_project(&rules)
        .iter()
        .any(|i| i.code == "COOP_RULES"));
    let mut inp = p.clone();
    inp.coop.input.disconnect_behavior = "explode".into();
    assert!(validate_project(&inp)
        .iter()
        .any(|i| i.code == "COOP_INPUT"));
    // Corrupt save rejected bilingually.
    let err = load_coop_save(&json!({"format": "wrong"})).unwrap_err();
    assert!(!err.0.is_empty() && !err.1.is_empty());
    let err2 = load_coop_save(&json!({"format": COOP_SAVE_FORMAT, "version": 99})).unwrap_err();
    assert!(err2.1.contains("version"));
}

#[test]
fn session_rules_dropout_revive_inventory_score_and_save_roundtrip() {
    let p = coop_project("platformer", Preset::Weak);
    let mut s = CoopSession::new(&p);
    assert_eq!(s.players.len(), 2);
    let p1_before = s.players_subset_hash(Some("p2"));
    assert!(s.leave_player("p2"));
    let p1_after = s.players_subset_hash(Some("p2"));
    assert_eq!(p1_before, p1_after, "remaining player hash must not change");
    assert!(!s.players.contains_key("p2"));
    // Rejoin restores fresh player without touching P1.
    s.add_score("p1", 10.0);
    let p1_score = s.players["p1"].score;
    s.join_player(&p, "p2").unwrap();
    assert_eq!(s.players["p1"].score, p1_score);
    assert_eq!(s.players["p2"].score, 0.0);
    assert!(s.players["p2"].joined);

    // Friendly fire off blocks teammate damage; toggle allows it.
    let dmg = s.damage_player("p2", 20.0, Some("p1"));
    assert_eq!(dmg, 0.0);
    s.friendly_fire = true;
    let dmg = s.damage_player("p2", 120.0, Some("p1"));
    assert!(dmg > 0.0);
    assert!(s.players["p2"].downed && !s.players["p2"].alive);
    // Teammate revive requires proximity; move P1 next to P2 and revive.
    let p2_pos = s.players["p2"].position;
    s.players.get_mut("p1").unwrap().position = p2_pos;
    assert!(s.revive_by("p2", "p1"));
    assert_eq!(s.players["p2"].health, p.coop.rules.revive_health);
    assert!(s.players["p2"].alive);
    // Timer revive mode works with tick.
    let mut t = s.clone();
    t.revive_mode = "timer".into();
    t.friendly_fire = true;
    t.damage_player("p2", 500.0, Some("p1"));
    assert!(t.players["p2"].downed);
    t.tick(3.1);
    assert!(t.players["p2"].alive);
    // Shared inventory vs individual.
    s.give_item("p1", "coin", 2);
    assert_eq!(s.shared_items.get("coin"), Some(&2));
    s.shared_inventory = false;
    s.give_item("p2", "key", 1);
    assert_eq!(s.players["p2"].inventory.get("key"), Some(&1));
    // Score modes.
    let mut shared = s.clone();
    shared.score_mode = "shared".into();
    shared.team_score = 0.0;
    shared.add_score("p1", 5.0);
    assert_eq!(shared.players["p1"].score, shared.players["p2"].score);
    assert_eq!(shared.team_score, 5.0);
    let mut indiv = s.clone();
    indiv.score_mode = "individual".into();
    let p2s = indiv.players["p2"].score;
    indiv.add_score("p1", 5.0);
    assert_eq!(indiv.players["p2"].score, p2s);
    assert_ne!(indiv.players["p1"].score, p2s);
    // Save snapshot round-trip deterministic.
    let snap = coop_save_snapshot(&p, &s);
    let loaded = load_coop_save(&snap).unwrap();
    assert_eq!(loaded.players, s.players);
    assert_eq!(loaded.shared_items, s.shared_items);
    assert_eq!(loaded.team_score, s.team_score);
    let snap2 = coop_save_snapshot(&p, &loaded);
    assert_eq!(
        serde_json::to_string(&snap).unwrap(),
        serde_json::to_string(&snap2).unwrap()
    );
    assert_eq!(snap["format"], COOP_SAVE_FORMAT);
    assert_eq!(snap["slots"].as_array().unwrap().len(), 2);
    let report = coop_validation_report(&p);
    assert_eq!(report["valid"], true);
    assert_eq!(report["dropoutPreservesRemaining"], true);
}

#[test]
fn convert_scene_to_coop_adds_second_player_and_validates_bilingual_errors() {
    let slice = ir::slice_project("proj-s29-convert", "برش", "Slice");
    let conv = convert_scene_to_coop(&slice, "shared").unwrap();
    let mut p = slice.clone();
    p.scenes[0] = conv.scene;
    p.coop = conv.config;
    let chars: Vec<&Node> = p.scenes[0]
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Character)
        .collect();
    assert_eq!(chars.len(), 2);
    assert!(p
        .coop
        .slots
        .iter()
        .any(|s| s.id == "p2" && s.node_id == chars[1].id));
    assert!(p.scenes[0].spawn_points.len() >= 2);
    // New player must not duplicate behavior components.
    assert!(chars[1]
        .components
        .iter()
        .all(|c| !matches!(c, Component::Behavior { .. })));
    let bad_mode = convert_scene_to_coop(&slice, "online").unwrap_err();
    assert!(bad_mode.0.contains("online") && !bad_mode.1.is_empty());
    let blank = ir::blank_project("proj-empty", "خالی", "Blank");
    let no_player = convert_scene_to_coop(&blank, "shared").unwrap_err();
    assert!(no_player.1.contains("No player Character"));
    assert!(!no_player.0.is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn property_dropout_preserves_remaining_and_save_roundtrips(seed in 0u64..10_000, score in 0i32..100, leave in prop::bool::ANY) {
        let p = coop_project("platformer", Preset::Weak);
        let mut s = CoopSession::new(&p);
        s.score_mode = "individual".into();
        s.add_score("p1", score as f64);
        let before = s.players_subset_hash(Some("p2"));
        if leave {
            s.leave_player("p2");
        } else {
            s.add_score("p2", (seed % 7) as f64);
        }
        prop_assert_eq!(s.players_subset_hash(Some("p2")), before);
        let snap = coop_save_snapshot(&p, &s);
        let loaded = load_coop_save(&snap).unwrap();
        prop_assert_eq!(&loaded.players, &s.players);
        prop_assert_eq!(coop_save_snapshot(&p, &loaded), snap);
        let mut map: BTreeMap<String, f64> = BTreeMap::new();
        map.insert("x".into(), score as f64);
        prop_assert!(map.contains_key("x"));
    }
}
