use ir::adventure::AdventureConfig;
use ir::cutscene::*;
use ir::types::*;
use ir::{
    content_hash, has_errors, parse_project_bytes, save_canonical, validate_project, IssueSeverity,
};
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn intro_project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s28-ir", "سینمایی", "Cutscene");
    p.settings.preset = preset;
    let build = build_cutscene_template(&p.scenes[0].id, &p.id, "intro", 28);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.cutscene = build.cutscene;
    p.adventure = AdventureConfig {
        dialogues: vec![build.dialogue_tree],
        ..AdventureConfig::default()
    };
    p.audio = build.audio;
    p.behaviors.clear();
    p.template_origin = "cutscene-intro-v1".into();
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
fn template_deterministic_valid_all_track_kinds_and_skip_safe() {
    let a = intro_project(Preset::Weak);
    let b = intro_project(Preset::Weak);
    assert_eq!(content_hash(&a).unwrap(), content_hash(&b).unwrap());
    let errs = errors(&a);
    assert!(errs.is_empty(), "{errs:?}");
    let cfg = &a.cutscene;
    assert_eq!(cfg.template_id, CUTSCENE_TEMPLATE_ID);
    assert_eq!(cfg.cutscenes.len(), 1);
    let c = &cfg.cutscenes[0];
    assert_eq!(c.shots.len(), 3);
    let kinds: std::collections::BTreeSet<&str> =
        c.tracks.iter().map(|t| t.kind.as_str()).collect();
    for k in TRACK_KINDS {
        assert!(kinds.contains(k), "missing track kind {k}");
    }
    assert_eq!(shot_sequence(c).len(), 3);
    assert_eq!(cutscene_duration(c), 12.0);
    let preload = cutscene_preload_list(&a, c);
    assert!(preload.iter().any(|p| p.kind == "dialogue"));
    assert!(preload.iter().any(|p| p.kind == "clip"));
    assert!(preload.iter().any(|p| p.kind == "animation"));
    let stats = cutscene_stats(&a);
    assert!(stats.within_budget, "{stats:?}");
    assert_eq!(stats.preset, "weak");
    assert_eq!(camera_path_collisions(&a, c).len(), 0);

    // Watch vs skip end state hash is identical (effects applied once).
    let mut start = BTreeMap::new();
    start.insert("var:intro_seen".to_string(), json!(false));
    let watch = cutscene_end_state_hash(&a, &c.id, &start, true).unwrap();
    let skip = cutscene_end_state_hash(&a, &c.id, &start, false).unwrap();
    assert_eq!(watch, skip);
    let mut session = CutscenePlayback::new(&a, &c.id, start.clone()).unwrap();
    session.skip(&a).unwrap();
    let after_skip = session.state_hash();
    session.skip(&a).unwrap();
    session.advance(&a, 100.0);
    assert_eq!(session.state_hash(), after_skip);
    assert_eq!(session.state.get("var:intro_seen"), Some(&json!(true)));

    // Invalid template version flagged in fa/en; save->load->save byte identical.
    let mut bad = a.clone();
    bad.cutscene.template_version = 120;
    let codes: Vec<String> = validate_project(&bad).into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"CUTSCENE_TEMPLATE_VERSION".into()));
    let bytes = save_canonical(&a).unwrap();
    let parsed = parse_project_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(save_canonical(&parsed).unwrap(), bytes);
    assert!(!has_errors(&validate_project(&parsed)));
}

#[test]
fn deterministic_sampling_presets_parity_and_motion_sickness() {
    let p = intro_project(Preset::Weak);
    let cid = p.cutscene.cutscenes[0].id.clone();
    let s1 = sample_cutscene(&p, &cid, 2.0).unwrap();
    let s2 = sample_cutscene(&p, &cid, 2.0).unwrap();
    assert_eq!(s1, s2);
    assert_eq!(s1.camera.shot_id, p.cutscene.cutscenes[0].shots[0].id);
    assert_eq!(s1.shot_sequence.len(), 3);
    assert!(s1.dialogue.is_some());
    assert_eq!(s1.dialogue.as_ref().unwrap().speaker_fa, "راوی");
    assert!(s1.letterbox);
    let orbit = sample_cutscene(&p, &cid, 6.0).unwrap();
    let crane = sample_cutscene(&p, &cid, 10.0).unwrap();
    assert_ne!(orbit.camera.position, crane.camera.position);
    // Orbit starts and ends around the target with same radius.
    let start = sample_cutscene(&p, &cid, 4.8).unwrap();
    let end = sample_cutscene(&p, &cid, 7.8).unwrap();
    let d = |a: [f64; 3], b: [f64; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let r0 = d(start.camera.position, start.camera.target);
    let r1 = d(end.camera.position, end.camera.target);
    assert!((r0 - r1).abs() < 0.35, "{r0} {r1}");
    // Event cues at their exact times.
    let ev = sample_cutscene(&p, &cid, 4.0).unwrap();
    assert!(ev.events.iter().any(|e| e.value == "music_cue"));
    assert!(ev.audio_cues.iter().any(|e| e.value == "music_explore"));
    assert!(ev.animations.iter().any(|a| a.value.starts_with("walk@")));
    // Motion-sickness option changes orbit sampling and fov clamp deterministically.
    let mut ms = p.clone();
    ms.cutscene.accessibility.motion_sickness.enabled = true;
    let ms6a = sample_cutscene(&ms, &cid, 6.0).unwrap();
    let ms6b = sample_cutscene(&ms, &cid, 6.0).unwrap();
    assert_eq!(ms6a, ms6b);
    assert_ne!(ms6a.camera.position, orbit.camera.position);
    assert!(ms6a.camera.fov >= 55.0 && ms6a.camera.fov <= 65.0);
    // Looped cutscene wraps.
    let mut looped = p.clone();
    looped.cutscene.cutscenes[0].looped = true;
    let a = sample_cutscene(&looped, &cid, 1.0).unwrap();
    let b = sample_cutscene(&looped, &cid, 13.0).unwrap();
    assert_eq!(a.camera.position, b.camera.position);
}

#[test]
fn validation_flags_missing_actor_clip_dialogue_collision_effect_and_budget_fa_en() {
    let p = intro_project(Preset::Weak);
    let cid = p.cutscene.cutscenes[0].id.clone();

    // Missing actor (transform target and look-at node).
    let mut missing = p.clone();
    missing.cutscene.cutscenes[0]
        .tracks
        .iter_mut()
        .for_each(|t| {
            if t.kind == "transform" {
                t.target_id = "nope-node".into();
            }
        });
    missing.cutscene.cutscenes[0].shots[2].look_at.node_id = Some("gone-node".into());
    let issues = validate_project(&missing);
    let actor: Vec<_> = issues
        .iter()
        .filter(|i| i.code == "CUTSCENE_ACTOR")
        .collect();
    assert!(actor.len() >= 2, "{actor:?}");
    assert!(actor
        .iter()
        .all(|i| !i.message_fa.is_empty() && !i.message_en.is_empty()));

    // Missing animation clip, audio clip, dialogue line.
    let mut clips = p.clone();
    for t in &mut clips.cutscene.cutscenes[0].tracks {
        if t.kind == "animation" {
            t.keyframes[0].value = json!("not_a_clip");
        }
        if t.kind == "audio" {
            t.keyframes[0].value = json!("not_a_clip");
        }
        if t.kind == "dialogue" {
            t.keyframes[0].value = json!({"dialogueId": "missing-tree", "lineId": "missing-line"});
        }
    }
    let codes: Vec<String> = validate_project(&clips)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(
        codes.iter().filter(|c| *c == "CUTSCENE_CLIP").count() >= 2,
        "{codes:?}"
    );
    assert!(codes.contains(&"CUTSCENE_DIALOGUE".into()));

    // Camera path clipping through geometry: put a solid box on the dolly path.
    let mut blocked = p.clone();
    let wall = colored_box_node("blocker", [0.0, 1.8, 6.0], [2.0, 2.0, 2.0]);
    blocked.scenes[0].nodes.push(wall);
    let issues = validate_project(&blocked);
    let col: Vec<_> = issues
        .iter()
        .filter(|i| i.code == "CUTSCENE_CAMERA_COLLISION")
        .collect();
    assert!(!col.is_empty());
    assert!(col[0].message_fa.contains("برخورد"));
    assert!(col[0].message_en.contains("clips geometry"));

    // Invalid effect target, invalid trigger ref, invalid easing.
    let mut effects = p.clone();
    effects.cutscene.cutscenes[0]
        .effects
        .push(ir::adventure::StoryEffect {
            kind: "giveItem".into(),
            target: "ghost-item".into(),
            value: json!(1.0),
        });
    effects.cutscene.cutscenes[0].triggers[0].ref_id = "no_such_card".into();
    effects.cutscene.cutscenes[0].tracks[1].keyframes[0].easing = "bouncy".into();
    let codes: Vec<String> = validate_project(&effects)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"CUTSCENE_EFFECT".into()));
    assert!(codes.contains(&"CUTSCENE_TRIGGER".into()));
    assert!(codes.contains(&"CUTSCENE_EASING".into()));

    // Budget warning when over weak budget, not a silent pass.
    let mut over = p.clone();
    over.cutscene.cutscenes[0].shots.clear();
    for i in 0..6 {
        let mut s = p.cutscene.cutscenes[0].shots[0].clone();
        s.id = format!("extra-shot-{i}");
        s.start_secs = i as f64 * 5.0;
        s.end_secs = s.start_secs + 4.0;
        over.cutscene.cutscenes[0].shots.push(s);
    }
    let issues = validate_project(&over);
    let budget: Vec<_> = issues
        .iter()
        .filter(|i| i.code == "CUTSCENE_BUDGET")
        .collect();
    assert!(!budget.is_empty());
    assert!(budget[0].message_en.contains("weak-preset budget"));
    assert!(budget[0].message_fa.contains("بودجهٔ صحنهٔ سینمایی"));
    // Corrupt/missing cutscene errors in fa/en, never panics.
    let err = sample_cutscene(&p, "missing-cutscene", 1.0).unwrap_err();
    assert!(!err.0.is_empty() && !err.1.is_empty());
    // Unskippable cutscene refuses skip.
    let mut no_skip = p.clone();
    no_skip.cutscene.cutscenes[0].skippable = false;
    let mut sess = CutscenePlayback::new(&no_skip, &cid, BTreeMap::new()).unwrap();
    assert!(sess.skip(&no_skip).is_err());
}

#[test]
fn description_builder_deterministic_targets_validated_and_bilingual_errors() {
    let p = intro_project(Preset::Weak);
    let focus = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.tags.iter().any(|t| t == "hero"))
        .unwrap()
        .id
        .clone();
    let desc = format!("دوربین نزدیک شود، دور @{focus} بچرخد و بالا برود");
    let a = build_cutscene_from_description(&p, &desc, 28).unwrap();
    let b = build_cutscene_from_description(&p, &desc, 28).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.presets, vec!["dolly", "orbit", "crane"]);
    assert_eq!(a.shot_count, 3);
    assert_eq!(a.target_node_id.as_deref(), Some(focus.as_str()));
    let mut next = p.clone();
    next.cutscene = a.config;
    assert!(errors(&next).is_empty(), "{:?}", errors(&next));
    let bad = build_cutscene_from_description(&p, "orbit around @ghost-node", 1).unwrap_err();
    assert!(bad.0.contains("ghost-node") && !bad.1.is_empty());
    let empty = build_cutscene_from_description(&p, "   ", 1).unwrap_err();
    assert!(!empty.1.is_empty());
}

fn colored_box_node(id: &str, pos: [f64; 3], size: [f64; 3]) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: id.into(),
        transform: Transform::at(pos[0], pos[1], pos[2]),
        kind: NodeKind::Prop,
        components: vec![Component::Mesh {
            shape: MeshShape::Box { size },
        }],
        visible: true,
        locked: false,
        tags: vec![],
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn property_watch_and_skip_apply_effects_once(seed in 0u64..10_000, amount in -50i32..50) {
        let mut p = intro_project(Preset::Weak);
        p.cutscene.cutscenes[0].effects = vec![
            ir::adventure::StoryEffect { kind: "setVar".into(), target: "intro_seen".into(), value: json!(true) },
            ir::adventure::StoryEffect { kind: "addVar".into(), target: "intro_seen".into(), value: json!(amount) },
        ];
        let cid = p.cutscene.cutscenes[0].id.clone();
        let steps = (seed % 140) as f64 * 0.1;
        let mut start = BTreeMap::new();
        start.insert("var:intro_seen".into(), json!(false));
        let mut watched = CutscenePlayback::new(&p, &cid, start.clone()).unwrap();
        let mut t = 0.0;
        while t < steps {
            watched.advance(&p, 0.1);
            t += 0.1;
        }
        // Finish the rest of the cutscene.
        for _ in 0..200 { watched.advance(&p, 0.1); }
        let mut skipped = CutscenePlayback::new(&p, &cid, start.clone()).unwrap();
        skipped.skip(&p).unwrap();
        // setVar(true) then addVar(amount): bool json + f64 -> num defaults 0; both paths identical.
        prop_assert_eq!(watched.state_hash(), skipped.state_hash());
        prop_assert!(watched.finished && skipped.finished);
        prop_assert!(watched.effects_applied && skipped.effects_applied);
        let _ = seed;
    }

    #[test]
    fn property_sampling_is_deterministic_and_bounded(t in 0u64..2000, preset_idx in 0usize..3) {
        let presets = [Preset::Weak, Preset::Balanced, Preset::Ultra];
        let p = intro_project(presets[preset_idx]);
        let cid = p.cutscene.cutscenes[0].id.clone();
        let time = (t as f64) * 0.037;
        let a = sample_cutscene(&p, &cid, time).unwrap();
        let b = sample_cutscene(&p, &cid, time).unwrap();
        prop_assert_eq!(a.clone(), b);
        prop_assert!(a.time <= a.duration + 1e-6);
        prop_assert!(a.camera.position.iter().all(|v| v.is_finite()));
        prop_assert!(a.camera.fov >= 20.0 && a.camera.fov <= 110.0);
    }
}

#[test]
fn card_and_sentence_trigger_surface_exists_for_cutscenes() {
    assert!(ir::cards::card_def("start_cutscene").is_some());
    let tpl =
        ir::sentences::sentence_template("cutscene_intro").expect("cutscene sentence template");
    assert!(tpl.cards.iter().any(|c| c.card_type == "start_cutscene"));
    let p = intro_project(Preset::Weak);
    let cid = p.cutscene.cutscenes[0].id.clone();
    let hero = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.tags.iter().any(|t| t == "hero"))
        .unwrap()
        .id
        .clone();
    let mut slots = BTreeMap::new();
    slots.insert("who".to_string(), json!(hero));
    slots.insert("cutscene".to_string(), json!(cid));
    let built = ir::sentences::build_sentence_behavior(&p, &tpl.id, &slots, "test").unwrap();
    assert!(built.cards.iter().any(|c| c.card_type == "start_cutscene"));
    let fa = ir::sentences::render_sentence(&tpl, &slots, "fa", Some(&p), true);
    let en = ir::sentences::render_sentence(&tpl, &slots, "en", Some(&p), false);
    assert!(!fa.is_empty() && !en.is_empty());
    assert!(!cid.is_empty());
}
