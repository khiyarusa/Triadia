use ir::adventure::*;
use ir::localisation::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeSet;

fn village() -> Project {
    let mut p = slice_project("proj-s35-ir", "زبان", "Localisation");
    let build = build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.adventure = build.adventure;
    p.behaviors.clear();
    p.template_origin = "adventure-village-v1".into();
    p.strings
        .get_mut("fa")
        .unwrap()
        .insert("test.quote".into(), "سلام، \"دنیا\"\nخط تازه ۱۲".into());
    p.strings
        .get_mut("en")
        .unwrap()
        .insert("test.quote".into(), "Hello, \"world\"\nnew line 12".into());
    p
}

#[test]
fn stage35_export_import_roundtrip_is_identity_csv_and_json() {
    let p = village();
    let h0 = content_hash(&p).unwrap();
    for format in ["csv", "json"] {
        let content = if format == "csv" {
            export_translations_csv(&p)
        } else {
            export_translations_json(&p)
        };
        let entries = parse_translations(format, &content).unwrap();
        assert!(entries.iter().any(|e| e.key == "strings.test.quote"));
        assert_eq!(
            entries,
            export_translations(&p),
            "{format} entries identity"
        );
        let mut q = p.clone();
        apply_translations(&mut q, &entries).unwrap();
        assert_eq!(content_hash(&q).unwrap(), h0, "{format} import identity");
        // Quoted commas/newlines survive CSV roundtrip.
        let quote = entries
            .iter()
            .find(|e| e.key == "strings.test.quote")
            .unwrap();
        if format == "csv" {
            assert_eq!(quote.fa, p.strings["fa"]["test.quote"]);
            assert_eq!(quote.en, p.strings["en"]["test.quote"]);
        }
    }
    // Unknown key is rejected, not silently dropped.
    let bad = vec![TranslationEntry {
        key: "dialogue.nope.text".into(),
        fa: "x".into(),
        en: "y".into(),
        source: "dialogue".into(),
    }];
    let mut q = p.clone();
    assert!(apply_translations(&mut q, &bad).is_err());
    assert!(parse_translations("csv", "key,fa,en\na,1\n").is_err());
}

#[test]
fn stage35_missing_report_shaping_and_overflow_detection() {
    let mut p = village();
    assert!(missing_translations_report(&p).ok);
    p.adventure.dialogues[0].lines[0].text_en.clear();
    let report = missing_translations_report(&p);
    assert!(!report.ok);
    assert!(report
        .missing
        .iter()
        .any(|m| m.key.contains(&p.adventure.dialogues[0].id) && m.locale == "en"));
    p.strings.get_mut("en").unwrap().remove("test.quote");
    let report2 = missing_translations_report(&p);
    assert!(report2
        .missing
        .iter()
        .any(|m| m.key == "strings.test.quote" && m.locale == "en"));
    assert!(validate_localisation(&p)
        .iter()
        .any(|i| i.code == "LOC_MISSING_TRANSLATION"));

    // RTL shaping checks.
    let good = analyze_shaping("سلام دنیا ۱۲۳، خوبی؟", "fa");
    assert!(good.ok && good.base_direction == "rtl" && good.arabic_chars > 0);
    assert!(good.checks.iter().any(|c| c.code == "SHAPING_OK"));
    let pres = analyze_shaping("سلام \u{FE8D}\u{FE8E}", "fa");
    assert!(!pres.ok);
    assert!(pres
        .checks
        .iter()
        .any(|c| c.code == "SHAPING_PRESENTATION_FORM" && c.severity == "error"));
    let zwnj = analyze_shaping("سلام \u{200C}", "fa");
    assert!(!zwnj.ok && zwnj.checks.iter().any(|c| c.code == "SHAPING_ZWNJ"));
    let digits = analyze_shaping("سلام 123", "fa");
    assert!(
        digits.ok
            && digits
                .checks
                .iter()
                .any(|c| c.code == "SHAPING_FA_DIGITS" && c.severity == "warning")
    );
    let en_digits = analyze_shaping("Hello ۱۲۳", "en");
    assert!(en_digits
        .checks
        .iter()
        .any(|c| c.code == "SHAPING_EN_DIGITS"));
    let mixed = analyze_shaping("سلام Hello", "fa");
    assert!(mixed.checks.iter().any(|c| c.code == "SHAPING_MIXED_RUNS"));
    // Overflow: tiny box catches long text and oversized words.
    let small = BoxSpec {
        width_chars: 14,
        max_lines: 2,
        max_chars: 0,
    };
    let long = check_overflow(
        "این یک متن خیلی طولانی برای کادر کوچک است و باید سرریز تشخیص داده شود",
        &small,
    );
    assert!(long.overflow && long.estimated_lines > 2);
    let fits = check_overflow("سلام دنیا", &small);
    assert!(!fits.overflow);
    let word = check_overflow("supercalifragilisticexpialidocious", &small);
    assert!(word.overflow && word.long_word);
    // Graph view edges for the elder dialogue.
    let tree = &p.adventure.dialogues[0];
    let g = dialogue_graph_view(tree);
    assert_eq!(g.tree_id, tree.id);
    assert_eq!(g.nodes.len(), tree.lines.len());
    assert!(!g.edges.is_empty());
}

fn tree_from_edges(ids: &[String], edges: &[(usize, usize)]) -> DialogueTree {
    let mut lines = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let mut l = DialogueLine {
            id: id.clone(),
            speaker_fa: "راوی".into(),
            speaker_en: "Narrator".into(),
            text_fa: format!("خط {i}"),
            text_en: format!("Line {i}"),
            portrait_asset_id: None,
            voice_asset_id: None,
            voice_stub: true,
            text_speed: None,
            camera_move: None,
            timeline_cue: None,
            conditions: vec![],
            effects: vec![],
            next_line_id: None,
            choices: vec![],
            ending: true,
        };
        let mut choice_idx = 0;
        for (from, to) in edges {
            if *from == i {
                if choice_idx == 0
                    && (i + 1 >= ids.len() || !edges.iter().any(|(f, t)| *f == i && *t != i + 1))
                {
                    // Use next for the first edge.
                }
                if l.next_line_id.is_none() && (i + 1 == *to || choice_idx == 0) {
                    l.next_line_id = Some(ids[*to].clone());
                    l.ending = false;
                    choice_idx = 1;
                } else {
                    l.choices.push(DialogueChoice {
                        id: format!("c{i}_{to}"),
                        text_fa: "برو".into(),
                        text_en: "Go".into(),
                        next_line_id: Some(ids[*to].clone()),
                        conditions: vec![],
                        effects: vec![],
                        once: false,
                    });
                    l.ending = false;
                }
            }
        }
        lines.push(l);
    }
    DialogueTree {
        id: "random-tree".into(),
        name_fa: "آزمون".into(),
        name_en: "Test".into(),
        npc_node_id: String::new(),
        start_line_id: ids[0].clone(),
        lines,
        repeatable: true,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn property_random_dialogue_graphs_unreachable_detected_and_locale_switch_no_state_change(
        n in 2usize..7,
        edge_bits in prop::collection::vec(any::<bool>(), 0..42),
        choices in prop::collection::vec(prop::sample::select(vec!["help", "accept", "return_lantern"]), 0..3),
    ) {
        let ids: Vec<String> = (0..n).map(|i| format!("n{i}")).collect();
        let mut edges = Vec::new();
        let mut bit = 0;
        for i in 0..n {
            for j in 0..n {
                if i != j && bit < edge_bits.len() && edge_bits[bit] {
                    edges.push((i, j));
                }
                bit += 1;
            }
        }
        // Ensure the graph starts with at least one line and compare BFS helper.
        let tree = tree_from_edges(&ids, &edges);
        let expected: BTreeSet<String> = unreachable_lines(&tree).into_iter().collect();
        let mut p = village();
        p.adventure.dialogues.push(tree.clone());
        let reported: BTreeSet<String> = validate_project(&p)
            .into_iter()
            .filter(|i| i.code == "ADVENTURE_DIALOGUE_UNREACHABLE")
            .filter_map(|i| i.path.rsplit('[').next().map(|s| s.trim_end_matches(']').to_string()))
            .collect();
        prop_assert_eq!(reported, expected);
        // Switching language texts must not change gameplay simulation.
        let choices: Vec<String> = choices.into_iter().map(|s| s.to_string()).collect();
        let base = simulate_dialogue(&p.adventure.dialogues[0], &choices);
        let mut q = p.clone();
        for t in &mut q.adventure.dialogues {
            for l in &mut t.lines {
                std::mem::swap(&mut l.text_fa, &mut l.text_en);
                std::mem::swap(&mut l.speaker_fa, &mut l.speaker_en);
            }
        }
        let switched = simulate_dialogue(&q.adventure.dialogues[0], &choices);
        prop_assert_eq!(base.path, switched.path);
        prop_assert_eq!(base.reached_ending, switched.reached_ending);
        prop_assert_eq!(base.softlocked, switched.softlocked);
        prop_assert_eq!(base.effects, switched.effects);
    }
}
