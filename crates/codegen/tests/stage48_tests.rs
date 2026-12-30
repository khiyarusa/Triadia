use codegen::generate_project;
use ir::accessibility::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s48-test-{tag}-{}-{}",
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
fn a11y_project() -> Project {
    let mut p = ir::slice_project("proj-s48-cg", "دسترس‌پذیری", "Accessibility codegen");
    let mut cfg = accessibility_presets()[2].5.clone();
    cfg.subtitle_cues = default_subtitle_cues();
    for (i, action) in [
        "move_forward",
        "move_back",
        "move_left",
        "move_right",
        "jump",
        "run",
        "restart",
    ]
    .iter()
    .enumerate()
    {
        cfg.keyboard_remaps.insert(
            action.to_string(),
            ["W", "S", "A", "D", "Space", "Shift", "R"][i].to_string(),
        );
    }
    cfg.keyboard_remaps.insert("pause".into(), "Escape".into());
    cfg.touch_alternatives
        .insert("jump".into(), "jump_button".into());
    cfg.subtitle_size = "large".into();
    p.accessibility = cfg;
    p.profile_save = ir::profiles_saves::profile_save_preset("starter_offline").unwrap();
    p
}

#[test]
fn stage48_codegen_deterministic_accessibility_runtime_and_mapping() {
    let dir = temp_dir("det");
    let project = a11y_project();
    let issues = ir::validate_project(&project);
    assert!(!ir::has_errors(&issues), "{issues:?}");
    let (a, b) = (dir.join("a"), dir.join("b"));
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&a), read_tree(&b));
    assert!(r1
        .files
        .contains(&"scripts/accessibility_runtime.gd".to_string()));
    let script = fs::read_to_string(a.join("scripts/accessibility_runtime.gd")).unwrap();
    assert!(script.contains("show_subtitle"));
    assert!(script.contains("set_color_filter"));
    assert!(script.contains("_apply_remaps"));
    assert!(script.contains("flash_rate_cap"));
    assert!(script.contains("TRIADIA_A11Y_READY"));
    let proj_godot = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(proj_godot.contains("AccessibilityRuntime=\"*res://scripts/accessibility_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["accessibility"]["config"]["subtitleSize"], "large");
    assert_eq!(
        mapping["accessibility"]["config"]["keyboardRemaps"]["jump"],
        "Space"
    );
    assert!(mapping["accessibility"]["contrastRatio"].as_f64().unwrap() >= 4.5);
    assert_eq!(mapping["accessibility"]["flashRateCapHz"], 3.0);
    assert_eq!(
        mapping["accessibility"]["checker"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    let plain = ir::slice_project("proj-s48-plain", "ساده", "Plain");
    let d = dir.join("d");
    let r4 = generate_project(&plain, None, &d, None).unwrap();
    assert!(!r4
        .files
        .contains(&"scripts/accessibility_runtime.gd".to_string()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage48_headless_godot_accessibility_selftest() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 48");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = a11y_project();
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
                "--a11y-test=1",
            ])
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(
            !text.contains("SCRIPT ERROR")
                && !text.contains("Parse Error")
                && !text.contains("SHADER ERROR"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_A11Y_READY:subtitles=true:filter=deuteranopia")
                || text.contains("TRIADIA_A11Y_READY:subtitles=true:filter=off"),
            "{lang}: {text}"
        );
        assert!(
            text.contains(
                "TRIADIA_A11Y_TEST:subtitles=true:filter=true:remap=true:flash=true:touch=true"
            ) && text.contains("fontSize=24")
                && text.contains("ok=true"),
            "{lang}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
