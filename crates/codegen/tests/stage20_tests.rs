use codegen::generate_project;
use ir::anim::*;
use ir::types::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s20-test-{tag}-{}-{}",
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

fn anim_project() -> Project {
    let mut p = ir::slice_project("proj-s20", "انیمیشن", "Animation codegen");
    p.settings.preset = Preset::Weak;
    p.anim = starter_anim(&p);
    // Give the walk state a 1D blend tree idle/walk/run on speed.
    if let Some(g) = p.anim.graphs.first_mut() {
        if let Some(w) = g.states.iter_mut().find(|s| s.id == "walk") {
            w.blend_tree = Some(BlendTree {
                kind: "1d".into(),
                parameter: "speed".into(),
                parameter2: String::new(),
                clips: vec![
                    BlendClip {
                        clip_id: "idle".into(),
                        threshold: 0.0,
                        threshold2: 0.0,
                    },
                    BlendClip {
                        clip_id: "walk".into(),
                        threshold: 2.0,
                        threshold2: 0.0,
                    },
                    BlendClip {
                        clip_id: "run".into(),
                        threshold: 5.0,
                        threshold2: 0.0,
                    },
                ],
            });
        }
        g.foot_ik = true;
        g.look_at_ik = true;
    }
    p
}

#[test]
fn anim_codegen_is_deterministic_and_emits_state_machine_runtime() {
    let dir = temp_dir("det");
    let project = anim_project();
    let issues = ir::validate_project(&project);
    assert!(!ir::has_errors(&issues), "{issues:#?}");
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/anim_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("AnimRuntime=\"*res://scripts/anim_runtime.gd\""));
    let rt = fs::read_to_string(a.join("scripts/anim_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_ANIM_READY"));
    assert!(rt.contains("TRIADIA_ANIM_STATE"));
    assert!(rt.contains("TRIADIA_ANIM_EVENT"));
    assert!(rt.contains("TRIADIA_ANIM_BLEND"));
    assert!(rt.contains("TRIADIA_ANIM_TREE"));
    assert!(rt.contains("ANIM_FPS: int = 15"));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["anim"]["fps"], 15);
    assert!(
        mapping["anim"]["graphs"][0]["transitions"]
            .as_array()
            .unwrap()
            .len()
            >= 8
    );
    assert_eq!(
        mapping["anim"]["retargetProfiles"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_anim_selftest_transitions_events_and_retarget() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 20");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = anim_project();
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
        .args(["--", "--anim-test=1"])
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
    assert!(
        text.contains("TRIADIA_ANIM_READY:graph=graph-player:initial=idle"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_STATE:graph=graph-player:idle->attack"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_STATE:graph=graph-player:attack->idle"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_STATE:graph=graph-player:idle->hit"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_STATE:graph=graph-player:idle->death"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_TEST_STATE:graph=graph-player:final=death"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_ANIM_EVENT:"), "{text}");
    assert!(text.contains("TRIADIA_ANIM_TREE:"), "{text}");
    assert!(
        text.contains("TRIADIA_ANIM_IK:graph=graph-player:foot=true:lookAt=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_RETARGET:profile=mixamo_to_godot:ok=true:mapped=18:missing=0"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_RETARGET:profile=godot_humanoid:ok=true:mapped=18:missing=0"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ANIM_RETARGET_MISMATCH:ok=false:missing=unknown:Bone"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_ANIM_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn retro_target_pose_maps_both_rigs_and_reports_missing() {
    let profiles = builtin_profiles();
    let mix = profiles.iter().find(|p| p.id == "mixamo_to_godot").unwrap();
    let pose = BTreeMap::from([
        ("mixamorig:Hips".to_string(), 1.5),
        ("mixamorig:Head".to_string(), 2.0),
    ]);
    let mapped = retarget_pose(mix, &pose, &[]).unwrap();
    assert_eq!(mapped.get("Hips"), Some(&1.5));
    assert_eq!(mapped.get("Head"), Some(&2.0));
    let bad = retarget_pose(mix, &BTreeMap::from([("unknown".into(), 1.0)]), &[]).unwrap_err();
    assert_eq!(bad, vec!["unknown".to_string()]);
}
