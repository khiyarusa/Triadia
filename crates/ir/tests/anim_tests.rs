use ir::anim::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn project() -> Project {
    let mut p = slice_project("proj-anim", "انیمیشن", "Animation");
    p.anim = starter_anim(&p);
    p
}

#[test]
fn starter_anim_validates_and_covers_all_graph_semantics() {
    let p = project();
    let issues = validate_project(&p);
    assert!(!has_errors(&issues), "{issues:#?}");
    assert!(p.anim.graphs.len() == 1);
    let g = &p.anim.graphs[0];
    assert_eq!(g.initial_state, "idle");
    assert!(g.states.iter().any(|s| s.id == "idle"));
    assert!(g.states.iter().any(|s| s.id == "run"));
    assert!(g.transitions.iter().any(|t| t.condition.kind == "speed_gt"));
    assert!(g.transitions.iter().any(|t| t.condition.kind == "grounded"));
    assert!(g.transitions.iter().any(|t| t.condition.kind == "trigger"));
    assert_eq!(builtin_clips().len(), 7);
    assert_eq!(builtin_profiles().len(), 2);
    assert_eq!(animation_fps_for_preset(Preset::Weak), 15);
    assert_eq!(animation_fps_for_preset(Preset::Ultra), 60);
    assert!(animated_character_budget(Preset::Weak) < animated_character_budget(Preset::Ultra));
}

#[test]
fn validation_flags_missing_clip_bad_retarget_and_budget() {
    let mut p = project();
    p.anim.graphs[0].states[1].clip_id = "missing-clip".into();
    p.anim.retarget_profiles[0]
        .bone_map
        .insert("WrongBone".into(), "Spine".into());
    p.anim.graphs[0].transitions[0].to_state = "ghost".into();
    let node_ids: Vec<String> = p.scenes[0].nodes.iter().map(|n| n.id.clone()).collect();
    for i in 0..8 {
        let mut g = p.anim.graphs[0].clone();
        g.id = format!("g-{}", g.id);
        g.node_id = node_ids[i % node_ids.len()].clone();
        g.look_at_target = Some("no-such-node".into());
        p.anim.graphs.push(g);
    }
    let mut dup = p.anim.graphs[0].clone();
    dup.id = "graph-dup".into();
    p.anim.graphs.push(dup);
    p.settings.preset = Preset::Weak;
    let issues = validate_anim(&p);
    for code in [
        "ANIM_MISSING_CLIP",
        "ANIM_RETARGET_BONE",
        "ANIM_TRANSITION_STATE",
        "ANIM_IK_TARGET",
        "OVER_BUDGET_ANIMATED",
        "ANIM_GRAPH_DUPLICATE_NODE",
    ] {
        assert!(
            issues.iter().any(|i| i.code == code),
            "missing {code}: {issues:#?}"
        );
    }
    assert!(issues
        .iter()
        .any(|i| i.severity == IssueSeverity::Warning && i.code == "OVER_BUDGET_ANIMATED"));
    assert!(issues
        .iter()
        .filter(|i| i.code == "ANIM_RETARGET_BONE")
        .all(|i| !i.message_fa.is_empty() && !i.message_en.is_empty()));
}

#[test]
fn retarget_pose_roundtrips_both_rigs_and_reports_missing_fa_en() {
    let profiles = builtin_profiles();
    let mix = profiles.iter().find(|p| p.id == "mixamo_to_godot").unwrap();
    let godot = profiles.iter().find(|p| p.id == "godot_humanoid").unwrap();
    let pose = BTreeMap::from([
        ("mixamorig:Hips".to_string(), 1.0),
        ("mixamorig:LeftFoot".to_string(), 0.25),
    ]);
    let mapped = retarget_pose(mix, &pose, &[]).unwrap();
    assert_eq!(mapped.get("Hips"), Some(&1.0));
    assert_eq!(mapped.get("LeftFoot"), Some(&0.25));
    let same = retarget_pose(godot, &mapped, &[]).unwrap();
    assert_eq!(same, mapped);
    let err = retarget_pose(mix, &BTreeMap::from([("extra:Bone".into(), 1.0)]), &[]).unwrap_err();
    assert!(err.contains(&"extra:Bone".to_string()));
}

#[test]
fn anim_canonical_roundtrip_preserves_hash_without_changing_legacy_fixture() {
    let mut p = project();
    p.anim.graphs[0].states[2].blend_tree = Some(BlendTree {
        kind: "1d".into(),
        parameter: "speed".into(),
        parameter2: String::new(),
        clips: vec![
            BlendClip {
                clip_id: "walk".into(),
                threshold: 0.0,
                threshold2: 0.0,
            },
            BlendClip {
                clip_id: "run".into(),
                threshold: 5.0,
                threshold2: 0.0,
            },
        ],
    });
    p.anim.graphs[0].additive_layers.push(AdditiveLayer {
        clip_id: "hit".into(),
        weight: 0.5,
    });
    p.anim.clips[1].events.push(ClipEvent {
        time: 0.3,
        event_kind: "footstep".into(),
        trigger: "step".into(),
    });
    let issues = validate_project(&p);
    assert!(!has_errors(&issues), "{issues:#?}");
    let canonical = canonical_json(&p).unwrap();
    let reparsed = parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(canonical_json(&reparsed).unwrap(), canonical);
    let mut legacy = slice_project("proj-anim-legacy", "قدیمی", "Legacy");
    legacy.anim = AnimConfig::default();
    assert!(!canonical_json(&legacy).unwrap().contains("\"anim\""));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_animation_configs_roundtrip_and_never_panic(
        speed in 0.1f64..10.0,
        scales in 0.5f64..2.0,
        events in 0usize..4,
    ) {
        let mut p = project();
        if let Some(g) = p.anim.graphs.first_mut() {
            if let Some(s) = g.states.iter_mut().find(|s| s.id == "walk") {
                s.speed = speed;
                s.looped = true;
            }
        }
        if let Some(pr) = p.anim.retarget_profiles.first_mut() {
            pr.scale_ratio = scales;
        }
        if let Some(c) = p.anim.clips.first_mut() {
            c.events.clear();
            for i in 0..events {
                c.events.push(ClipEvent { time: (i as f64 * 0.1).min(c.duration), event_kind: "custom".into(), trigger: format!("e{i}") });
            }
        }
        let text = canonical_json(&p).unwrap();
        let parsed = parse_project_bytes(text.as_bytes()).unwrap();
        prop_assert_eq!(canonical_json(&parsed).unwrap(), text);
        let _ = validate_project(&p);
    }
}
