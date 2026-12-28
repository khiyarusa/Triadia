use codegen::generate_project;
use ir::ai::AiConfig;
use ir::anim::AnimConfig;
use ir::characters::CharacterConfig;
use ir::combat::CombatConfig;
use ir::fps::FpsConfig;
use ir::racing::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s23-test-{tag}-{}-{}",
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

fn racing_project() -> Project {
    let mut p = ir::slice_project("proj-s23-codegen", "مسابقه", "Racing codegen");
    p.settings.preset = Preset::Weak;
    let build = build_racing_template(&p.scenes[0].id, &p.id, "circuit", 23);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.racing = build.racing;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.template_origin = "racing-circuit-v1".into();
    p
}

#[test]
fn racing_codegen_is_deterministic_and_emits_vehicle_runtime_mapping() {
    let dir = temp_dir("det");
    let project = racing_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/race_vehicle.gd".to_string()));
    assert!(r1.files.contains(&"scripts/race_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("RaceRuntime=\"*res://scripts/race_runtime.gd\""));
    let tscn = fs::read_to_string(
        a.join("scenes").join(
            r1.main_scene
                .trim_start_matches("res://scenes/")
                .trim_end_matches(".tscn")
                .to_string()
                + ".tscn",
        ),
    )
    .unwrap();
    assert!(tscn.contains("res://scripts/race_vehicle.gd"));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["racing"]["templateId"], "racing-template-v1");
    assert_eq!(mapping["racing"]["seed"], 23);
    assert_eq!(
        mapping["racing"]["checkpoints"].as_array().unwrap().len(),
        6
    );
    assert_eq!(mapping["racing"]["aiRacers"].as_array().unwrap().len(), 3);
    assert_eq!(mapping["racing"]["laps"], 3);
    let rt = fs::read_to_string(a.join("scripts/race_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_RACE_READY"));
    assert!(rt.contains("TRIADIA_RACE_TEST_DONE"));
    assert!(rt.contains("TRIADIA_RACE_WRONG_WAY"));
    assert!(rt.contains("TRIADIA_RACE_RESET"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_racing_selftest_laps_wrong_way_reset_ai() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 23");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = racing_project();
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
        .args(["--", "--race-test=1"])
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
        text.contains("TRIADIA_RACE_VEHICLE:preset=arcade:kind=car:maxSpeed=34.0"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_RACE_READY:template=racing-template-v1:version=1:seed=23:samples=24:laps=3:checkpoints=6:ai=3"), "{text}");
    assert!(
        text.contains("TRIADIA_RACE_LAP:lap=1:time=7.500:checkpoints=6:valid=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_RACE_LAP:lap=3:time=7.500:checkpoints=6:valid=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_RACE_FINISH:laps=3:total=22.500:position=1"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_RACE_TEST_LAPS:laps=3:finished=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_RACE_TEST_WRONG_WAY:events="),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_RACE_TEST_RESET:onTrack=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_RACE_TEST_AI:racers=3:moved=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_RACE_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
