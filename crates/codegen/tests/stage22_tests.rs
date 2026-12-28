use codegen::generate_project;
use ir::fps::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s22-test-{tag}-{}-{}",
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

fn fps_project(variant: &str) -> Project {
    let mut p = ir::slice_project("proj-s22-codegen", "اول‌شخص", "FPS codegen");
    p.settings.preset = Preset::Weak;
    let build = build_fps_template(&p.scenes[0].id, &p.id, variant);
    p.scenes[0] = build.scene;
    p.combat = build.combat;
    p.ai = build.ai;
    p.state_ui = build.state_ui;
    p.anim = build.anim;
    p.fps = build.fps;
    p.behaviors.clear();
    p.template_origin = format!("fps-{variant}-v{FPS_TEMPLATE_VERSION}");
    p
}

#[test]
fn fps_codegen_is_deterministic_and_emits_runtime_and_mapping() {
    for variant in FPS_VARIANTS {
        let dir = temp_dir(variant);
        let project = fps_project(variant);
        assert!(!ir::has_errors(&ir::validate_project(&project)));
        let a = dir.join("a");
        let b = dir.join("b");
        let r1 = generate_project(&project, None, &a, None).unwrap();
        let r2 = generate_project(&project, None, &b, None).unwrap();
        assert_eq!(r1.generated_hash, r2.generated_hash);
        assert!(r1.files.contains(&"scripts/fps_runtime.gd".to_string()));
        let pg = fs::read_to_string(a.join("project.godot")).unwrap();
        assert!(pg.contains("FpsRuntime=\"*res://scripts/fps_runtime.gd\""));
        let rt = fs::read_to_string(a.join("scripts/fps_runtime.gd")).unwrap();
        assert!(rt.contains("TRIADIA_FPS_READY"));
        assert!(rt.contains("TRIADIA_FPS_TEST_DONE"));
        assert!(rt.contains("TRIADIA_FPS_FOOTSTEP"));
        assert!(rt.contains("TRIADIA_FPS_MUZZLE"));
        assert!(rt.contains("TRIADIA_FPS_RELOAD"));
        assert!(rt.contains("TRIADIA_FPS_CROSSHAIR"));
        assert!(
            rt.contains("const VARIANT: String = \""),
            "variant constant"
        );
        let mapping: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
        assert_eq!(mapping["fps"]["variant"], variant);
        assert_eq!(mapping["fps"]["templateVersion"], 1);
        assert_eq!(mapping["fps"]["tutorialCards"].as_array().unwrap().len(), 6);
        assert!(mapping["fps"]["playerNodePath"].as_str().unwrap().len() > 3);
        assert_eq!(
            fs::read(a.join("mapping.json")).unwrap(),
            fs::read(b.join("mapping.json")).unwrap()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn headless_godot_fps_runtime_selftest() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 22");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = fps_project("waves");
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
        .args(["--", "--fps-test=1"])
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
        text.contains("TRIADIA_FPS_READY:template=fps-template-v1:version=1:variant=waves"),
        "{text}"
    );
    assert!(
        text.contains(
            "TRIADIA_FPS_VIEWMODEL:sway=0.35:ads=true:adsFov=52.0:muzzle=true:reload=true"
        ),
        "{text}"
    );
    assert!(text.contains("TRIADIA_FPS_CROSSHAIR:style=cross"), "{text}");
    assert!(
        text.contains("TRIADIA_FPS_MODE:mode=waves:waves=true:waveSize=4:totalWaves=3"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_FPS_TUTORIAL:cards=6"), "{text}");
    assert!(
        text.contains("TRIADIA_FPS_TEST_LOOK:yawChanged=true:pitchChanged=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_FPS_TEST_ADS:active=true"), "{text}");
    assert!(
        text.contains("TRIADIA_FPS_TEST_MUZZLE:visible=true:flash=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_FPS_TEST_RELOAD:active=true:hooks=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_FPS_TEST_CROUCH:standing=1.90:crouching=0.95"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_FPS_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
