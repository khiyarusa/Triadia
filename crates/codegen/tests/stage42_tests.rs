use codegen::generate_project;
use ir::graph::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s42-test-{tag}-{}-{}",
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
fn graph_project() -> Project {
    let mut p = ir::slice_project("proj-s42-codegen", "گراف", "Graph codegen");
    p.settings.preset = Preset::Weak;
    let demo = graph_template("behaviour-demo").unwrap();
    p.graph = GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: demo.id.clone(),
        graphs: vec![demo],
        layout_rtl: false,
    };
    p
}

#[test]
fn stage42_codegen_deterministic_graph_mapping_and_runtime_script() {
    let dir = temp_dir("det");
    let project = graph_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/graph_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("GraphRuntime=\"*res://scripts/graph_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["graph"]["activeGraphId"], "behaviour-demo");
    assert_eq!(mapping["graph"]["frameBudget"], 24);
    assert_eq!(mapping["graph"]["graphs"].as_array().unwrap().len(), 1);
    assert_eq!(
        mapping["graph"]["graphs"][0]["sentencesFa"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    // Inactive graph does not emit runtime autoload or script.
    let mut plain = ir::slice_project("proj-s42-plain", "ساده", "Plain");
    plain.graph = GraphConfig::default();
    let c = dir.join("c");
    let r3 = generate_project(&plain, None, &c, None).unwrap();
    assert!(!r3.files.contains(&"scripts/graph_runtime.gd".to_string()));
    let pg2 = fs::read_to_string(c.join("project.godot")).unwrap();
    assert!(!pg2.contains("GraphRuntime="));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage42_headless_godot_graph_selftest_matches_rust_simulation() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 42");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = graph_project();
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
                "--",
                "--skip-menu=1",
                "--graph-test=1",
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
        assert!(
            text.contains("TRIADIA_GRAPH_READY:active=behaviour-demo:graphs=1:variables=2:timers=1:nodes=12:edges=9:budget=24"),
            "{text}"
        );
        assert!(
            text.contains("TRIADIA_GRAPH_READY:") && text.contains(&format!("locale={lang}")),
            "{text}"
        );
        assert!(
            text.contains("TRIADIA_GRAPH_STATE:score=24.0:coins=2:won=true:sounds=2:spawned=1:messages=1:budgetExceeded=false:maxNodesInFrame=6"),
            "{text}"
        );
        assert!(text.contains("TRIADIA_GRAPH_TEST_DONE"), "{text}");
    }
    // Rust simulation agrees with Godot headless markers.
    let demo = graph_template("behaviour-demo").unwrap();
    let state = ir::graph_sim::simulate_demo(&demo, 24);
    assert_eq!(state.score, 24.0);
    assert_eq!(state.vars.get("coins").and_then(|v| v.as_f64()), Some(2.0));
    assert!(state.won);
    assert_eq!(state.sounds.len(), 2);
    assert_eq!(state.spawned.len(), 1);
    assert_eq!(state.messages.len(), 1);
    assert!(!state.budget_exceeded);
    let _ = fs::remove_dir_all(&dir);
}
