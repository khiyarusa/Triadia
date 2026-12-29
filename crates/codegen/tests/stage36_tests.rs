use codegen::generate_project;
use ir::touch::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s36-test-{tag}-{}-{}",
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
fn touch_project(preset: &str, left: bool) -> Project {
    let mut p = ir::slice_project("proj-s36-codegen", "لمسی", "Touch codegen");
    p.settings.preset = Preset::Weak;
    p.touch = build_touch_preset(&p, preset, "auto", left);
    p.touch.haptics = true;
    p.touch.pause_on_interruption = true;
    p
}

#[test]
fn stage36_codegen_deterministic_touch_mapping_and_runtime_script() {
    let dir = temp_dir("det");
    let project = touch_project("joystick_buttons", false);
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/touch_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("TouchRuntime=\"*res://scripts/touch_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["touch"]["preset"], "joystick_buttons");
    assert!(mapping["touch"]["controls"].as_array().unwrap().len() >= 3);
    assert_eq!(mapping["touch"]["uncovered"].as_array().unwrap().len(), 0);
    assert_eq!(mapping["touch"]["matrix"].as_array().unwrap().len(), 5);
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage36_headless_godot_touch_multitouch_release_interrupt_and_safe_area() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 36");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = touch_project("twin_stick", false);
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
            "--language",
            "fa",
            "--",
            "--skip-menu=1",
            "--touch-test=1",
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
    for marker in [
        "TRIADIA_TOUCH_READY:preset=twin_stick",
        "TRIADIA_TOUCH_TEST_MAP:",
        ":ok=true",
        "TRIADIA_TOUCH_TEST_MULTI:",
        "TRIADIA_TOUCH_TEST_RELEASE:",
        "TRIADIA_TOUCH_TEST_INTERRUPT:paused=true:resumed=true:idle=true",
        "TRIADIA_TOUCH_TEST_SAFE:ok=true",
        "TRIADIA_TOUCH_TEST_HAPTICS:enabled=true",
        "TRIADIA_TOUCH_TEST_DONE",
    ] {
        assert!(text.contains(marker), "missing {marker} in {text}");
    }
    let _ = fs::remove_dir_all(&dir);
}
