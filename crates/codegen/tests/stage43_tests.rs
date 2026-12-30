use codegen::generate_project;
use ir::code::*;
use ir::graph::*;
use ir::graph_sim::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s43-test-{tag}-{}-{}",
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
fn hybrid_project() -> Project {
    let mut p = ir::slice_project("proj-s43-codegen", "کد ترکیبی", "Code hybrid");
    p.settings.preset = Preset::Weak;
    let g = hybrid_demo_graph();
    p.graph = GraphConfig {
        schema_version: GRAPH_SCHEMA_VERSION,
        active_graph_id: g.id.clone(),
        graphs: vec![g],
        layout_rtl: false,
    };
    p.code = hybrid_demo_code();
    p
}
fn code_only_project() -> Project {
    let mut p = ir::slice_project("proj-s43-codeonly", "کد", "Code only");
    p.code = CodeConfig {
        schema_version: CODE_SCHEMA_VERSION,
        modules: vec![CodeModule {
            id: "score-code".into(),
            name_fa: "امتیاز کد".into(),
            name_en: "Code score".into(),
            language: CODE_LANGUAGE.into(),
            source: "func on_start():\n    api_add_score(5)\n    api_log(\"hello\")\n    api_set_var(\"flag\", true)\n\nfunc bump():\n    api_add_score(7)\n".into(),
            enabled: true,
            history: vec![],
        }],
    };
    p
}

#[test]
fn stage43_codegen_deterministic_code_mapping_source_and_autoload() {
    let dir = temp_dir("det");
    let project = hybrid_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("GraphRuntime=\"*res://scripts/graph_runtime.gd\""));
    let script = fs::read_to_string(a.join("scripts/graph_runtime.gd")).unwrap();
    assert!(script.contains("func award_coin():"));
    assert!(script.contains("func api_add_score(amount)"));
    assert!(script.contains("const CODE_MODULES: int = 1"));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["code"]["language"], "gdscript-safe-subset");
    assert_eq!(mapping["code"]["modules"][0]["id"], "hybrid-demo-code");
    assert_eq!(mapping["code"]["functions"].as_array().unwrap().len(), 2);
    assert_eq!(mapping["code"]["api"].as_array().unwrap().len(), 7);
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    // Code-only project still emits autoload runtime without graph mapping.
    let code_only = code_only_project();
    let c = dir.join("c");
    let r3 = generate_project(&code_only, None, &c, None).unwrap();
    assert!(r3.files.contains(&"scripts/graph_runtime.gd".to_string()));
    let pg3 = fs::read_to_string(c.join("project.godot")).unwrap();
    assert!(pg3.contains("GraphRuntime="));
    let mapping3: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(c.join("mapping.json")).unwrap()).unwrap();
    assert!(mapping3.get("graph").is_none());
    assert_eq!(mapping3["code"]["modules"][0]["id"], "score-code");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage43_headless_godot_hybrid_parity_fa_en_and_code_only() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 43");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = hybrid_project();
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
    let rust = simulate_demo_with_code(&hybrid_demo_graph(), &hybrid_demo_code(), 24);
    assert_eq!(rust.score, 24.0);
    assert!(rust.won);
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
            text.contains("TRIADIA_CODE_READY:modules=1:functions=2:language=gdscript-safe-subset"),
            "{text}"
        );
        assert!(
            text.contains("TRIADIA_GRAPH_READY:active=hybrid-demo:graphs=1:variables=2:timers=1:nodes=10:edges=6"),
            "{text}"
        );
        assert!(
            text.contains("TRIADIA_GRAPH_STATE:score=24.0:coins=2:won=true:sounds=2:spawned=1:messages=1:budgetExceeded=false"),
            "{text}"
        );
        assert!(text.contains("TRIADIA_GRAPH_TEST_DONE"), "{text}");
    }
    // Code-only project runs on_start in Godot with the translated state.
    let code_only = code_only_project();
    let out2 = dir.join("godot-code");
    generate_project(&code_only, None, &out2, None).unwrap();
    let imp2 = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-import2"))
        .args(["--headless", "--path"])
        .arg(&out2)
        .arg("--import")
        .output()
        .unwrap();
    assert!(imp2.status.success());
    let run2 = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-run-code"))
        .args([
            "--headless",
            "--path",
            out2.to_str().unwrap(),
            "--language",
            "fa",
            "--",
            "--skip-menu=1",
            "--graph-test=1",
        ])
        .output()
        .unwrap();
    let text2 = format!(
        "{}{}",
        String::from_utf8_lossy(&run2.stdout),
        String::from_utf8_lossy(&run2.stderr)
    );
    assert!(run2.status.success(), "{text2}");
    assert!(
        !text2.contains("SCRIPT ERROR") && !text2.contains("Parse Error"),
        "{text2}"
    );
    assert!(
        text2.contains("TRIADIA_CODE_READY:modules=1:functions=2"),
        "{text2}"
    );
    assert!(
        text2.contains(
            "TRIADIA_GRAPH_STATE:score=5.0:coins=0:won=false:sounds=0:spawned=0:messages=1"
        ),
        "{text2}"
    );
    let _ = fs::remove_dir_all(&dir);
}
