use ir::cards::*;
use ir::types::*;
use ir::*;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn c(id: &str, card_type: &str, params: &[(&str, serde_json::Value)]) -> CardDef {
    let mut merged = card_default_params(card_type);
    for (k, v) in params {
        merged.insert((*k).to_string(), v.clone());
    }
    CardDef {
        id: id.into(),
        card_type: card_type.into(),
        params: merged,
        enabled: true,
        breakpoint: false,
    }
}

fn stack(id: &str, target: &str, cards: Vec<CardDef>) -> BehaviorDef {
    BehaviorDef {
        id: id.into(),
        target_node_id: target.into(),
        card_kind: "card_stack".into(),
        params: BTreeMap::new(),
        sentence_fa: "دفتر کارت آزمون".into(),
        sentence_en: "Test card stack".into(),
        cards,
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    }
}

fn rebuilt_slice() -> Project {
    let mut p = slice_project("proj-cards", "کارت‌ها", "Cards");
    for b in p.behaviors.iter_mut() {
        if b.card_kind == "collectible" {
            b.cards = vec![
                c("t", "on_area_enter", &[("filter", json!("player"))]),
                c("a", "collect_self", &[("value", json!(1))]),
            ];
            b.once = true;
        } else if b.card_kind == "goal_win" {
            b.cards = vec![
                c("t", "on_area_enter", &[("filter", json!("player"))]),
                c("a", "win_game", &[]),
            ];
            b.once = true;
        }
    }
    p
}

#[test]
fn library_and_recipes_cover_required_actions_roles_and_types() {
    let lib = card_library();
    let roles: BTreeSet<&str> = lib.iter().map(|c| c.role.as_str()).collect();
    assert!(roles.contains("trigger") && roles.contains("condition") && roles.contains("action"));
    let types: BTreeSet<&str> = lib.iter().map(|c| c.card_type.as_str()).collect();
    for required in [
        "on_start",
        "on_tick",
        "on_timer",
        "on_area_enter",
        "on_input",
        "on_signal",
        "always",
        "var_cmp",
        "score_gte",
        "entity_tag",
        "distance_less",
        "health_below",
        "is_grounded",
        "switch_on",
        "add_score",
        "collect_self",
        "damage_player",
        "heal_player",
        "launch_player",
        "spawn_entity",
        "start_timer",
        "open_door",
        "close_door",
        "toggle_switch",
        "set_switch",
        "show_dialogue",
        "win_game",
        "lose_game",
        "set_var",
        "play_sound",
    ] {
        assert!(types.contains(required), "missing card type {required}");
    }
    for def in &lib {
        assert!(!def.name_fa.trim().is_empty() && !def.name_en.trim().is_empty());
        assert!(!def.params.iter().any(|p| p.name.is_empty()));
    }
    let recipes = starter_recipes();
    assert_eq!(recipes.len(), 10);
    let rids: BTreeSet<&str> = recipes.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(rids.len(), 10);
    for r in &recipes {
        assert!(!r.cards.is_empty());
        assert!(!r.name_fa.trim().is_empty() && !r.name_en.trim().is_empty());
    }
    // Build the same recipe twice -> deterministic ids; different seed -> new ids.
    let a = build_recipe_behavior("collect_coin", "node-1", "s1").unwrap();
    let b = build_recipe_behavior("collect_coin", "node-1", "s1").unwrap();
    let d = build_recipe_behavior("collect_coin", "node-1", "s2").unwrap();
    assert_eq!(a, b);
    assert_ne!(a.id, d.id);
    assert!(build_recipe_behavior("nope", "node-1", "s1").is_none());
}

#[test]
fn rebuilt_slice_cards_validate_and_legacy_hash_shape_is_preserved() {
    let p = rebuilt_slice();
    let issues = validate_cards(&p);
    assert!(
        !issues.iter().any(|i| i.severity == IssueSeverity::Error),
        "{issues:#?}"
    );
    let all = validate_project(&p);
    assert!(!has_errors(&all), "{all:#?}");
    // Canonical save -> load -> save byte identical with cards.
    let canonical = canonical_json(&p).unwrap();
    let reparsed = parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(canonical_json(&reparsed).unwrap(), canonical);
    assert_eq!(
        reparsed
            .behaviors
            .iter()
            .filter(|b| !b.cards.is_empty())
            .count(),
        4
    );
    // Legacy project omits all new fields from canonical JSON.
    let legacy = slice_project("proj-legacy", "قدیمی", "Legacy");
    let legacy_json = canonical_json(&legacy).unwrap();
    assert!(!legacy_json.contains("\"cards\":["));
    assert!(!legacy_json.contains("\"once\":"));
    assert!(!legacy_json.contains("\"cooldownSecs\":"));
}

#[test]
fn card_validation_reports_typed_human_errors_and_loop_guards() {
    let mut p = rebuilt_slice();
    let target = p.scenes[0].nodes[0].id.clone();
    p.behaviors.push(stack(
        "bad-unknown",
        &target,
        vec![c("t", "on_start", &[]), c("a", "teleport_to_moon", &[])],
    ));
    let mut missing_card = c("m", "show_dialogue", &[]);
    missing_card.params.clear();
    p.behaviors.push(stack(
        "bad-missing",
        &target,
        vec![c("t", "on_start", &[]), missing_card],
    ));
    p.behaviors.push(stack(
        "bad-order",
        &target,
        vec![
            c("c", "always", &[]),
            c("t", "on_start", &[]),
            c("a", "add_score", &[("value", json!(1))]),
        ],
    ));
    p.behaviors.push(stack(
        "bad-param",
        &target,
        vec![
            c("t", "on_start", &[]),
            c(
                "c",
                "var_cmp",
                &[
                    ("variable", json!("1 bad")),
                    ("op", json!("gte")),
                    ("value", json!("oops")),
                ],
            ),
            c("a", "add_score", &[("value", json!("two"))]),
        ],
    ));
    p.behaviors.push(stack(
        "bad-entity",
        &target,
        vec![
            c("t", "on_start", &[]),
            c("a", "spawn_entity", &[("entity", json!("missing-node"))]),
        ],
    ));
    p.behaviors.push(stack(
        "bad-loop-self",
        &target,
        vec![
            c("t", "on_tick", &[("interval", json!(0.0))]),
            c("a", "spawn_entity", &[("entity", json!(target.clone()))]),
        ],
    ));
    // Disabled stack with broken cards is bypassed (no errors from it).
    let mut disabled = stack(
        "disabled-broken",
        &target,
        vec![c("t", "on_start", &[]), c("a", "not_a_real_card", &[])],
    );
    disabled.enabled = false;
    p.behaviors.push(disabled);
    let issues = validate_cards(&p);
    for code in [
        "CARD_UNKNOWN_TYPE",
        "CARD_ORDER",
        "CARD_MISSING_TRIGGER",
        "CARD_PARAM_TYPE",
        "CARD_PARAM_MISSING",
        "CARD_ENTITY_MISSING",
        "CARD_LOOP_RISK",
        "CARD_PER_FRAME_WARNING",
    ] {
        assert!(
            issues.iter().any(|i| i.code == code),
            "missing {code}: {issues:#?}"
        );
    }
    for issue in &issues {
        assert!(!issue.message_fa.trim().is_empty());
        assert!(!issue.message_en.trim().is_empty());
        assert!(issue.message_fa.contains(' ') && issue.message_en.contains(' '));
    }
    // Disabled card with invalid type is skipped too.
    let mut p2 = slice_project("proj-disabled-card", "x", "x");
    let target2 = p2.scenes[0].nodes[0].id.clone();
    p2.behaviors.push(stack(
        "disabled-card",
        &target2,
        vec![
            c("t", "on_start", &[]),
            CardDef {
                id: "off".into(),
                card_type: "weird_type".into(),
                params: BTreeMap::new(),
                enabled: false,
                breakpoint: false,
            },
            c("a", "add_score", &[("value", json!(1))]),
        ],
    ));
    let issues2 = validate_cards(&p2);
    assert!(
        !issues2.iter().any(|i| i.code == "CARD_UNKNOWN_TYPE"),
        "{issues2:#?}"
    );
}

#[test]
fn card_count_budget_warns_and_recipe_errors_are_bilingual() {
    let mut p = slice_project("proj-many-cards", "زیاد", "Many");
    let target = p.scenes[0].nodes[0].id.clone();
    for b in 0..10 {
        let mut cards = vec![c("t", "on_start", &[])];
        for i in 0..20 {
            cards.push(c(&format!("c{i}"), "always", &[]));
        }
        cards.push(c("a", "add_score", &[("value", json!(1))]));
        p.behaviors
            .push(stack(&format!("stack-{b}"), &target, cards));
    }
    let issues = validate_cards(&p);
    let warn = issues
        .iter()
        .find(|i| i.code == "CARD_COUNT_BUDGET")
        .expect("budget warning");
    assert_eq!(warn.severity, IssueSeverity::Warning);
    assert!(warn.message_fa.contains("220"));
    assert!(warn.message_en.contains("220"));
}
