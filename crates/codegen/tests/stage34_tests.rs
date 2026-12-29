use codegen::generate_project;
use ir::procedural::ProcParams;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s34-test-{tag}-{}-{}",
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
fn proc_project() -> Project {
    let mut p = ir::slice_project("proj-s34-codegen", "رویه‌ای", "Procedural codegen");
    p.settings.preset = Preset::Balanced;
    for (gen, seed) in [("forest", 9u64), ("room", 4u64)] {
        let out = ir::procedural::generate_proc(&p, gen, seed, &ProcParams::default(), 0).unwrap();
        p.scenes[0]
            .root_node_ids
            .push(out.batch.root_node_id.clone());
        p.scenes[0].nodes.extend(out.nodes);
        p.procedural.batches.push(out.batch);
    }
    p
}

#[test]
fn stage34_codegen_deterministic_multimesh_mapping_and_hidden_instance_nodes() {
    let dir = temp_dir("det");
    let project = proc_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/procgen_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("ProcGenRuntime=\"*res://scripts/procgen_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["procgen"]["batchCount"], 2);
    let groups = mapping["procgen"]["groups"].as_array().unwrap();
    assert!(!groups.is_empty());
    assert!(groups
        .iter()
        .all(|g| !g["transforms"].as_array().unwrap().is_empty()));
    // Generated instance nodes stay in IR but are hidden in the Godot scene.
    let scene_rel = r1
        .files
        .iter()
        .find(|f| f.ends_with(".tscn"))
        .unwrap()
        .clone();
    let scene = fs::read_to_string(a.join(scene_rel)).unwrap();
    assert!(scene.contains("visible = false"));
    assert!(
        scene.contains("proc_instance")
            || scene.contains("Tree_1")
            || scene.contains("Forest_path")
    );
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage34_headless_godot_procgen_builds_multimesh_instances() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 34");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = proc_project();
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
        .args([
            "--headless",
            "--path",
            out.to_str().unwrap(),
            "--",
            "--skip-menu=1",
            "--procgen-test=1",
        ])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("Parse Error"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_PROC_READY"), "{text}");
    assert!(text.contains("batches=2"), "{text}");
    assert!(text.contains("TRIADIA_PROC_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
