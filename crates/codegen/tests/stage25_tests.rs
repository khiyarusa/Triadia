use codegen::generate_project;
use ir::adventure::AdventureConfig;
use ir::ai::AiConfig;
use ir::anim::AnimConfig;
use ir::characters::CharacterConfig;
use ir::combat::CombatConfig;
use ir::fps::FpsConfig;
use ir::platformer::*;
use ir::racing::RacingConfig;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s25-test-{tag}-{}-{}",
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

fn platformer_project() -> Project {
    let mut p = ir::slice_project("proj-s25-codegen", "پلتفرمر", "Platformer codegen");
    p.settings.preset = Preset::Weak;
    let build = build_platformer_template(&p.scenes[0].id, &p.id, "level-pack", 25);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.platformer = build.platformer;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.racing = RacingConfig::default();
    p.adventure = AdventureConfig::default();
    p.template_origin = "platformer-level-pack-v1".into();
    p
}

#[test]
fn platformer_codegen_is_deterministic_and_emits_runtime_mapping() {
    let dir = temp_dir("det");
    let project = platformer_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1
        .files
        .contains(&"scripts/platformer_runtime.gd".to_string()));
    assert!(r1
        .files
        .contains(&"scripts/platformer_player.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("PlatformerRuntime=\"*res://scripts/platformer_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(
        mapping["platformer"]["templateId"],
        "platformer-template-v1"
    );
    assert_eq!(mapping["platformer"]["levels"].as_array().unwrap().len(), 3);
    assert_eq!(mapping["platformer"]["reachability"]["valid"], true);
    assert_eq!(mapping["platformer"]["movement"]["preset"], "tight");
    let rt = fs::read_to_string(a.join("scripts/platformer_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_PF_READY"));
    assert!(rt.contains("TRIADIA_PF_TEST_SAVE"));
    assert!(rt.contains("TRIADIA_PF_TEST_CARRY"));
    assert!(rt.contains("TRIADIA_PF_TEST_TOUCH"));
    let pl = fs::read_to_string(a.join("scripts/platformer_player.gd")).unwrap();
    assert!(pl.contains("func simulate_jump_arc"));
    assert!(pl.contains("COYOTE_TIME"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_platformer_selftest_speedrun_carry_touch_save() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 25");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = platformer_project();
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
            "--pf-force-touch=1",
            "--pf-test=1",
        ])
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
        text.contains(
            "TRIADIA_PF_READY:template=platformer-template-v1:version=1:levels=3:feel=tight"
        ),
        "{text}"
    );
    assert!(
        text.contains(":reachable=true:speedrun=true:ghostStub=true:ghostReuseRacing=true"),
        "{text}"
    );
    assert!(text.contains(":locale=fa:rtl=true"), "{text}");
    assert!(
        text.contains("TRIADIA_PF_TEST_JUMP:") && text.contains(":within=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_CARRY:") && text.contains(":ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_REACH:gaps=9:valid=true"),
        "{text}"
    );
    assert!(
        text.contains(":hazardLives=3->2:respawnedAtCheckpoint=true:ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_ECONOMY:coins=3:stars=1:") && text.contains(":ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_FLOW:") && text.contains(":ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_PLATFORMS:kinds=5") && text.contains(":ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_CAMERA:") && text.contains(":ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_PF_TEST_TOUCH:left=true:right=true:jump=true:dash=true:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_PF_TEST_SAVE:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_PF_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_platformer_english_locale_rtl_false_and_markers() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 25");
        }
        return;
    };
    let dir = temp_dir("godot-en");
    let mut project = platformer_project();
    project.platformer.movement = movement_preset("floaty");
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
            "en",
            "--",
            "--skip-menu=1",
            "--pf-test=1",
        ])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(text.contains("feel=floaty"), "{text}");
    assert!(text.contains(":locale=en:rtl=false"), "{text}");
    assert!(
        text.contains("TRIADIA_PF_TEST_JUMP:") && text.contains(":within=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_PF_TEST_SAVE:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_PF_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
