use codegen::generate_project;
use ir::adventure::*;
use ir::ai::AiConfig;
use ir::anim::AnimConfig;
use ir::characters::CharacterConfig;
use ir::combat::CombatConfig;
use ir::fps::FpsConfig;
use ir::racing::RacingConfig;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s24-test-{tag}-{}-{}",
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

fn adventure_project() -> Project {
    let mut p = ir::slice_project("proj-s24-codegen", "دهکده", "Adventure codegen");
    p.settings.preset = Preset::Weak;
    let build = build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.adventure = build.adventure;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.racing = RacingConfig::default();
    p.template_origin = "adventure-village-v1".into();
    p
}

#[test]
fn adventure_codegen_is_deterministic_and_emits_runtime_mapping() {
    let dir = temp_dir("det");
    let project = adventure_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1
        .files
        .contains(&"scripts/adventure_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("AdventureRuntime=\"*res://scripts/adventure_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["adventure"]["templateId"], "adventure-template-v1");
    assert_eq!(
        mapping["adventure"]["dialogues"].as_array().unwrap().len(),
        3
    );
    assert_eq!(mapping["adventure"]["quests"].as_array().unwrap().len(), 1);
    assert_eq!(mapping["adventure"]["items"].as_array().unwrap().len(), 4);
    assert_eq!(mapping["adventure"]["npcs"].as_array().unwrap().len(), 3);
    let rt = fs::read_to_string(a.join("scripts/adventure_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_ADVENTURE_READY"));
    assert!(rt.contains("TRIADIA_ADVENTURE_TEST_SAVE"));
    assert!(rt.contains("TRIADIA_ADVENTURE_SOFTLOCK_GUARD"));
    assert!(rt.contains("layout_direction = Control.LAYOUT_DIRECTION_RTL"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_adventure_dialogue_quest_inventory_save_and_rtl() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 24");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = adventure_project();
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
        .args(["--language", "fa", "--", "--adventure-test=1"])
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
    assert!(text.contains("TRIADIA_ADVENTURE_READY:template=adventure-template-v1:version=1:variant=village:dialogues=3:quests=1:items=4:npcs=3"), "{text}");
    assert!(
        text.contains("TRIADIA_ADVENTURE_INVENTORY_UI:layout=grid:columns=4:rtl=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_ADVENTURE_TEST_DIALOGUE:tree=elder_dialogue:accepted=true:reachedTurnIn=true:closed=true:softlock=false"), "{text}");
    assert!(text.contains("TRIADIA_ADVENTURE_TEST_QUEST:quest=lost_lantern:stages=talk,fetch,return:completed=true"), "{text}");
    assert!(
        text.contains("TRIADIA_ADVENTURE_TEST_INVENTORY:breadUsed=true:health=50.0->70.0"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ADVENTURE_TEST_SAVE:ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_ADVENTURE_TEST_TEXT:speed=42.0:skippable=true:fastForward=true"),
        "{text}"
    );
    assert!(text.contains(":guard=true"), "{text}");
    assert!(text.contains("TRIADIA_ADVENTURE_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_adventure_english_locale_rtl_false_and_markers() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 24");
        }
        return;
    };
    let dir = temp_dir("godot-en");
    let mut project = adventure_project();
    project.adventure.accessibility.text_speed_preset = "instant".into();
    project.adventure.accessibility.text_speed_chars_per_sec = 200.0;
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
            "--adventure-test=1",
        ])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(text.contains("locale=en:rtl=false"), "{text}");
    assert!(
        text.contains("TRIADIA_ADVENTURE_TEST_SAVE:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_ADVENTURE_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
