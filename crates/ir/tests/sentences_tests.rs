use ir::cards::build_recipe_behavior;
use ir::sentences::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn fixture_project() -> Project {
    let mut p = full_fixture_project();
    // full_fixture has an audio asset "asset-audio" and nodes n-player/n-ground.
    p.settings.preset = Preset::Balanced;
    p
}

fn valid_slots(project: &Project, template: &SentenceTemplateDef) -> BTreeMap<String, Value> {
    let first_node = project.scenes[0].nodes[0].id.clone();
    let audio = project
        .assets
        .iter()
        .find(|a| a.kind == AssetKind::Audio)
        .map(|a| a.id.clone())
        .unwrap_or_default();
    let mut slots = BTreeMap::new();
    for def in &template.slots {
        let v = match def.kind.as_str() {
            "entity_ref" => json!(first_node),
            "sound" => json!(audio),
            "animation" => json!("walk"),
            "variable" => json!("coins"),
            "text" => def.default.clone(),
            _ => def.default.clone(),
        };
        slots.insert(def.id.clone(), v);
    }
    slots
}

#[test]
fn templates_cover_recipes_slots_and_roles_with_human_fa_en() {
    let templates = sentence_templates();
    assert!(templates.len() >= 13);
    let ids: std::collections::BTreeSet<&str> = templates.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), templates.len());
    let recipes = ir::cards::starter_recipes();
    for r in &recipes {
        let t = templates
            .iter()
            .find(|t| t.recipe_id.as_deref() == Some(r.id.as_str()))
            .unwrap_or_else(|| panic!("no sentence template mirrors recipe {}", r.id));
        assert_eq!(t.id, r.id);
    }
    let kinds: std::collections::BTreeSet<&str> = templates
        .iter()
        .flat_map(|t| t.slots.iter().map(|s| s.kind.as_str()))
        .collect();
    for k in [
        "entity_ref",
        "number",
        "text",
        "sound",
        "animation",
        "variable",
    ] {
        assert!(kinds.contains(k), "missing slot kind {k}");
    }
    for t in &templates {
        assert!(!t.name_fa.trim().is_empty() && !t.name_en.trim().is_empty());
        assert!(!t.pattern_fa.trim().is_empty() && !t.pattern_en.trim().is_empty());
        assert!(!t.description_fa.trim().is_empty() && !t.description_en.trim().is_empty());
        assert!(t.slots.iter().any(|s| s.id == t.target_slot));
        // Every placeholder in patterns/cards resolves to a declared slot.
        let slot_ids: std::collections::BTreeSet<&str> =
            t.slots.iter().map(|s| s.id.as_str()).collect();
        for pattern in [&t.pattern_fa, &t.pattern_en] {
            let mut rest = pattern.as_str();
            while let Some(start) = rest.find('{') {
                let after = &rest[start + 1..];
                let end = after.find('}').expect("unclosed placeholder");
                let key = &after[..end];
                assert!(
                    slot_ids.contains(key),
                    "template {} unknown slot {key}",
                    t.id
                );
                rest = &after[end + 1..];
            }
        }
        for c in &t.cards {
            assert!(
                ir::cards::card_def(&c.card_type).is_some(),
                "unknown card {}",
                c.card_type
            );
            for (k, v) in &c.params {
                if let Some(s) = v.as_str() {
                    if s.starts_with('{') && s.ends_with('}') && s.len() > 2 {
                        assert!(
                            slot_ids.contains(&s[1..s.len() - 1]),
                            "template {} card {}.{} references missing slot {s}",
                            t.id,
                            c.card_type,
                            k
                        );
                    }
                }
            }
        }
        // Persian patterns use Persian text.
        assert!(t
            .pattern_fa
            .chars()
            .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)));
        assert!(!t.pattern_fa.contains("  "));
    }
}

#[test]
fn every_template_roundtrips_sentence_cards_sentence_identically() {
    let project = fixture_project();
    for t in sentence_templates() {
        let slots = valid_slots(&project, &t);
        let behavior = build_sentence_behavior(&project, &t.id, &slots, "seed-1").unwrap();
        assert!(!behavior.cards.is_empty());
        assert!(!behavior.sentence_fa.trim().is_empty());
        assert!(!behavior.sentence_en.trim().is_empty());
        let proj = {
            let mut p = project.clone();
            p.behaviors.push(behavior.clone());
            p
        };
        let extraction = extract_sentence(&proj, &behavior)
            .unwrap_or_else(|| panic!("no projection for {}", t.id));
        assert_eq!(extraction.template_id, t.id);
        assert_eq!(extraction.sentence_fa, behavior.sentence_fa);
        assert_eq!(extraction.sentence_en, behavior.sentence_en);
        // Rebuild from extracted slots with the same seed -> byte-identical behavior.
        let rebuilt = build_sentence_behavior(
            &project,
            &extraction.template_id,
            &extraction.slots,
            "seed-1",
        )
        .unwrap();
        assert_eq!(rebuilt, behavior, "roundtrip mismatch for {}", t.id);
        // Render directly matches stored sentence.
        assert_eq!(
            render_sentence(&t, &slots, "fa", Some(&project), true),
            behavior.sentence_fa
        );
        assert_eq!(
            render_sentence(&t, &slots, "en", Some(&project), false),
            behavior.sentence_en
        );
        // Canonical save/load/save with the sentence behavior.
        let canonical = canonical_json(&proj).unwrap();
        let reparsed = parse_project_bytes(canonical.as_bytes()).unwrap();
        assert_eq!(canonical_json(&reparsed).unwrap(), canonical);
        // Behavioral validation passes (including card loop guards).
        let issues = validate_project(&proj);
        assert!(
            !has_errors(&issues),
            "template {} produced invalid project: {issues:#?}",
            t.id
        );
    }
}

#[test]
fn template_default_cards_mirror_starter_recipes() {
    let project = fixture_project();
    for t in sentence_templates() {
        let Some(rid) = &t.recipe_id else { continue };
        let slots = valid_slots(&project, &t);
        let built = build_sentence_behavior(&project, &t.id, &slots, "x").unwrap();
        let recipe = build_recipe_behavior(rid, &built.target_node_id, "x").unwrap();
        assert_eq!(built.cards.len(), recipe.cards.len(), "{}", t.id);
        for (a, b) in built.cards.iter().zip(recipe.cards.iter()) {
            assert_eq!(a.card_type, b.card_type, "{}", t.id);
            let keys_a: std::collections::BTreeSet<&str> =
                a.params.keys().map(|s| s.as_str()).collect();
            let keys_b: std::collections::BTreeSet<&str> =
                b.params.keys().map(|s| s.as_str()).collect();
            assert_eq!(keys_a, keys_b, "{} {}", t.id, a.card_type);
            for (k, va) in &a.params {
                let vb = &b.params[k];
                let same = match (va.as_f64(), vb.as_f64()) {
                    (Some(x), Some(y)) => (x - y).abs() < 1e-9,
                    _ => va == vb,
                };
                assert!(same, "{} {}.{}: {va} vs {vb}", t.id, a.card_type, k);
            }
        }
    }
}

#[test]
fn slot_types_ranges_and_entities_are_enforced_with_bilingual_errors() {
    let project = fixture_project();
    for (template_id, mutate, expected_code) in [
        ("collect_coin", "bad_entity", "SLOT_ENTITY_NOT_FOUND"),
        ("collect_coin", "empty_entity", "SLOT_MISSING"),
        ("collect_coin", "bad_number", "SLOT_RANGE"),
        ("collect_coin", "wrong_type", "SLOT_TYPE"),
        ("collect_with_sound", "empty_sound", "SLOT_SOUND_REQUIRED"),
        ("collect_with_sound", "bad_sound", "SLOT_SOUND_NOT_FOUND"),
        ("play_animation_on_start", "empty_anim", "SLOT_MISSING"),
        ("variable_timer", "bad_var", "SLOT_VARIABLE"),
        ("dialogue_intro", "empty_text", "SLOT_MISSING"),
    ] {
        let t = sentence_template(template_id).unwrap();
        let mut slots = valid_slots(&project, &t);
        match mutate {
            "bad_entity" | "empty_entity" => {
                slots.insert(
                    "who".into(),
                    json!(if mutate == "bad_entity" {
                        "missing-node"
                    } else {
                        ""
                    }),
                );
            }
            "bad_number" => {
                slots.insert("amount".into(), json!(99999.0));
            }
            "wrong_type" => {
                slots.insert("amount".into(), json!("ten"));
            }
            "empty_sound" => {
                slots.insert("sound".into(), json!(""));
            }
            "bad_sound" => {
                slots.insert("sound".into(), json!("asset-tex"));
            }
            "empty_anim" => {
                slots.insert("animation".into(), json!("  "));
            }
            "bad_var" => {
                slots.insert("variable".into(), json!("1 bad"));
            }
            "empty_text" => {
                slots.insert("message_fa".into(), json!(""));
            }
            _ => {}
        }
        let err = build_sentence_behavior(&project, template_id, &slots, "s").unwrap_err();
        assert_eq!(
            err.code, expected_code,
            "{template_id}/{mutate}: {}",
            err.message_en
        );
        assert!(!err.message_fa.trim().is_empty());
        assert!(!err.message_en.trim().is_empty());
        assert!(err
            .message_fa
            .chars()
            .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)));
    }
    let err = build_sentence_behavior(&project, "no-such", &BTreeMap::new(), "s").unwrap_err();
    assert_eq!(err.code, "SENTENCE_TEMPLATE_UNKNOWN");
}

#[test]
fn rendering_localizes_numbers_units_and_fa_digits() {
    let project = fixture_project();
    let t = sentence_template("damage_hazard").unwrap();
    let mut slots = valid_slots(&project, &t);
    slots.insert("amount".into(), json!(25));
    let fa_digits = render_sentence(&t, &slots, "fa", Some(&project), true);
    let fa_latin = render_sentence(&t, &slots, "fa", Some(&project), false);
    let en = render_sentence(&t, &slots, "en", Some(&project), false);
    assert!(fa_digits.contains('۲') && fa_digits.contains('۵'));
    assert!(fa_latin.contains("25") && !fa_latin.contains('۲'));
    assert!(en.contains("25"));
    assert!(en.contains("damage"));
    assert!(fa_digits.contains("جان"));
    // Unit words come from localized patterns.
    let t2 = sentence_template("timer_door").unwrap();
    let slots2 = valid_slots(&project, &t2);
    assert!(render_sentence(&t2, &slots2, "fa", Some(&project), true).contains("ثانیه"));
    assert!(render_sentence(&t2, &slots2, "en", Some(&project), false).contains("seconds"));
}

#[test]
fn fuzzy_persian_search_is_zwnj_insensitive_and_ranked() {
    assert_eq!(
        search_sentence_templates("").len(),
        sentence_templates().len()
    );
    let coin = search_sentence_templates("سکه");
    assert_eq!(coin[0].id, "collect_coin");
    assert!(search_sentence_templates("ســکه")
        .iter()
        .any(|t| t.id == "collect_coin"));
    let collect = search_sentence_templates("جمعکردن");
    assert!(collect.iter().any(|t| t.id == "collect_coin"));
    let collect_sp = search_sentence_templates("جمع کردن");
    assert!(collect_sp.iter().any(|t| t.id == "collect_coin"));
    let sound = search_sentence_templates("صدا");
    assert_eq!(sound[0].id, "collect_with_sound");
    let anim = search_sentence_templates("انیمیشن");
    assert_eq!(anim[0].id, "play_animation_on_start");
    let door = search_sentence_templates("در");
    assert!(door.iter().any(|t| t.id == "timer_door"));
    // Arabic yeh/kaf variants normalize to Persian.
    assert!(search_sentence_templates("سكه")
        .iter()
        .any(|t| t.id == "collect_coin"));
    assert!(search_sentence_templates("xyzzy-no-match").is_empty());
    // Score keywords find the expected template first.
    let score = search_sentence_templates("امتیاز");
    assert!(!score.is_empty());
    assert_eq!(score[0].id, "collect_coin");
}

proptest! {
    #[test]
    fn random_slot_values_never_panic(
        template_i in 0usize..13,
        amount in -2000.0f64..2000.0,
        text in "[A-Za-z0-9 _-]{0,20}",
        query in "[\\p{Arabic}A-Za-z0-9 ]{0,12}",
    ) {
        let project = fixture_project();
        let templates = sentence_templates();
        let t = &templates[template_i % templates.len()];
        let mut slots = valid_slots(&project, t);
        if let Some(def) = t.slots.iter().find(|s| s.kind == "number") {
            slots.insert(def.id.clone(), json!(amount));
        }
        // Build may accept or reject, but never panics and messages are fa/en.
        match build_sentence_behavior(&project, &t.id, &slots, "p") {
            Ok(b) => {
                prop_assert!(!b.sentence_fa.is_empty());
                prop_assert!(extract_sentence(&project, &b).is_some());
            }
            Err(e) => {
                prop_assert!(!e.message_fa.is_empty());
                prop_assert!(!e.message_en.is_empty());
            }
        }
        if let Some(def) = t.slots.iter().find(|s| s.kind == "text") {
            slots.insert(def.id.clone(), json!(text));
            let _ = build_sentence_behavior(&project, &t.id, &slots, "p");
        }
        let _ = search_sentence_templates(&query);
    }
}
