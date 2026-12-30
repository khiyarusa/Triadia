use codegen::generate_project;
use ir::physics_fun::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s46-test-{tag}-{}-{}",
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
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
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
fn read_tree(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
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
fn phys_project(preset: Preset, which: [&str; 3]) -> Project {
    let mut p = ir::slice_project("proj-s46-cg", "فیزیک", "Physics codegen");
    p.settings.preset = preset;
    let mut cfg = PhysicsFunConfig::default();
    for id in which {
        if let Some(c) = physics_preset_for(&p, id) {
            cfg.destructibles.extend(c.destructibles);
            cfg.joints.extend(c.joints);
            cfg.ragdolls.extend(c.ragdolls);
        }
    }
    p.physics_fun = cfg;
    p
}

#[test]
fn stage46_codegen_deterministic_physics_runtime_and_mapping() {
    let dir = temp_dir("det");
    let project = phys_project(
        Preset::Balanced,
        ["breakable_crate_wall", "rope_bridge", "ragdoll_fall"],
    );
    let proj_issues = ir::validate_project(&project);
    assert!(!ir::has_errors(&proj_issues), "{:?}", proj_issues);
    let (a, b) = (dir.join("a"), dir.join("b"));
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&a), read_tree(&b));
    assert!(r1.files.contains(&"scripts/physics_runtime.gd".to_string()));
    let script = fs::read_to_string(a.join("scripts/physics_runtime.gd")).unwrap();
    assert!(script.contains("break_destructible"));
    assert!(script.contains("HingeJoint3D"));
    assert!(script.contains("SliderJoint3D"));
    assert!(script.contains("PinJoint3D"));
    assert!(script.contains("set_ragdoll_active"));
    assert!(script.contains("TRIADIA_PHYSICS_READY"));
    let proj_godot = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(proj_godot.contains("PhysicsRuntime=\"*res://scripts/physics_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(
        mapping["physicsFun"]["config"]["destructibles"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        mapping["physicsFun"]["config"]["joints"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        mapping["physicsFun"]["config"]["ragdolls"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(mapping["physicsFun"]["budget"]["maxDebris"], 96);
    // Over-budget warning on weak preset.
    let mut weak = project.clone();
    weak.settings.preset = Preset::Weak;
    for k in 1..7 {
        let mut j = weak.physics_fun.joints[0].clone();
        j.id = format!("rope-extra-{k}");
        weak.physics_fun.joints.push(j);
    }
    let c = dir.join("c");
    let r3 = generate_project(&weak, None, &c, None).unwrap();
    assert!(r3
        .warnings
        .iter()
        .any(|w| w.code == "PHYSICS_OVER_BUDGET" || w.code == "PHYS_OVER_BUDGET"));
    let plain = ir::slice_project("proj-s46-plain", "ساده", "Plain");
    let d = dir.join("d");
    let r4 = generate_project(&plain, None, &d, None).unwrap();
    assert!(!r4.files.contains(&"scripts/physics_runtime.gd".to_string()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage46_headless_godot_physics_selftest() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 46");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = phys_project(
        Preset::Balanced,
        ["breakable_crate_wall", "rope_bridge", "ragdoll_fall"],
    );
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
    for lang in ["fa", "en"] {
        let run = Command::new(&godot)
            .env("XDG_DATA_HOME", dir.join(format!("xdg-run-{lang}")))
            .args([
                "--headless",
                "--path",
                out.to_str().unwrap(),
                "--language",
                lang,
                "--quit-after",
                "40",
                "--",
                "--skip-menu=1",
                "--physics-test=1",
            ])
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(
            !text.contains("SCRIPT ERROR") && !text.contains("Parse Error"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_PHYSICS_READY:preset=balanced:destructibles=4:joints="),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_PHYSICS_BUDGET:") && text.contains("within=true"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_PHYSICS_TEST:")
                && text.contains("debris=true")
                && text.contains("cleanup=true")
                && text.contains("joints=true")
                && text.contains("ragdoll=true")
                && text.contains("blendStart=0.00")
                && text.contains("ok=true"),
            "{lang}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
