use codegen::generate_project;
use ir::playtest_bots::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s49-test-{tag}-{}-{}",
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
fn bot_project() -> Project {
    let mut p = ir::slice_project("proj-s49-cg", "ربات", "Bots codegen");
    p.settings.preset = Preset::Weak;
    p.bot = bot_presets()[0].5.clone();
    p
}

#[test]
fn stage49_codegen_deterministic_bot_runtime_and_mapping() {
    let dir = temp_dir("det");
    let project = bot_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let (a, b) = (dir.join("a"), dir.join("b"));
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&a), read_tree(&b));
    assert!(r1.files.contains(&"scripts/bot_runtime.gd".to_string()));
    let script = fs::read_to_string(a.join("scripts/bot_runtime.gd")).unwrap();
    assert!(script.contains("Input.action_press"));
    assert!(script.contains("TRIADIA_BOT_READY"));
    assert!(script.contains("TRIADIA_BOT_REPORT"));
    assert!(script.contains("readOnly=true"));
    let proj_godot = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(proj_godot.contains("BotRuntime=\"*res://scripts/bot_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(
        mapping["bots"]["config"]["runs"].as_array().unwrap().len(),
        2
    );
    assert_eq!(mapping["bots"]["readOnly"], true);
    assert_eq!(mapping["bots"]["ciSuite"].as_array().unwrap().len(), 2);
    let plain = ir::slice_project("proj-s49-plain", "ساده", "Plain");
    let d = dir.join("d");
    let r4 = generate_project(&plain, None, &d, None).unwrap();
    assert!(!r4.files.contains(&"scripts/bot_runtime.gd".to_string()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage49_headless_godot_bot_drives_inputs_and_reports() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 49");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = bot_project();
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
                "1500",
                "--",
                "--skip-menu=1",
                "--bot-test=1",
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
            text.contains("TRIADIA_BOT_READY:runs=2:ci=true:preset=weak:player=true:readOnly=true"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_BOT_REPORT:run=quick-goal:kind=goal_seek:seed=3:"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_BOT_REPORT:run=quick-fuzz:kind=fuzzer:seed=9:"),
            "{lang}: {text}"
        );
        assert!(text.contains("readOnly=true"), "{lang}: {text}");
        assert!(
            text.contains(
                "TRIADIA_BOT_TEST:runs=2:expected=2:readOnly=true:projectUnchanged=true:ok=true"
            ),
            "{lang}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
