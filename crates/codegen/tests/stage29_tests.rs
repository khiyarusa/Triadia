use codegen::generate_project;
use ir::coop::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s29-test-{tag}-{}-{}",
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

fn coop_project(variant: &str) -> Project {
    let mut p = ir::slice_project("proj-s29-codegen", "دونفره", "Co-op codegen");
    p.settings.preset = Preset::Weak;
    let build = build_coop_template(&p.scenes[0].id, &p.id, variant, 29);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.coop = build.coop;
    p.behaviors.clear();
    p.combat = Default::default();
    p.ai = Default::default();
    p.anim = Default::default();
    p.characters = Default::default();
    p.fps = Default::default();
    p.racing = Default::default();
    p.adventure = Default::default();
    p.platformer = Default::default();
    p.vfx = Default::default();
    p.audio = Default::default();
    p.cutscene = Default::default();
    p.template_origin = format!("coop-{variant}-v1");
    p
}

#[test]
fn coop_codegen_is_deterministic_and_emits_runtime_mapping() {
    let dir = temp_dir("det");
    let project = coop_project("platformer");
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/coop_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("CoopRuntime=\"*res://scripts/coop_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["coop"]["templateId"], "coop-showcase-v1");
    assert_eq!(mapping["coop"]["variant"], "platformer");
    assert_eq!(mapping["coop"]["mode"], "shared");
    assert_eq!(mapping["coop"]["slots"].as_array().unwrap().len(), 2);
    assert_eq!(mapping["coop"]["slots"][1]["device"], "gamepad");
    assert_eq!(mapping["coop"]["slots"][1]["gamepadId"], 1);
    assert!(mapping["coop"]["slots"][1]["nodePath"].as_str().is_some());
    assert_eq!(mapping["coop"]["stats"]["withinBudget"], true);
    assert_eq!(mapping["coop"]["dropoutPreservesRemaining"], true);
    assert_eq!(mapping["coop"]["onlineMultiplayer"], false);
    let rt = fs::read_to_string(a.join("scripts/coop_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_COOP_TEST_GAMEPADS"));
    assert!(rt.contains("TRIADIA_COOP_TEST_DROPOUT"));
    assert!(rt.contains("SubViewportContainer"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

fn run_coop_selftest(tag: &str, variant: &str, lang: &str) -> String {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 29");
        }
        return String::new();
    };
    let dir = temp_dir(tag);
    let project = coop_project(variant);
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
            lang,
            "--",
            "--skip-menu=1",
            "--coop-test=1",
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
    let _ = fs::remove_dir_all(&dir);
    text
}

#[test]
fn headless_godot_coop_fa_shared_rules_dropout_gamepads_and_save() {
    let text = run_coop_selftest("fa-shared", "platformer", "fa");
    if text.is_empty() {
        return;
    }
    eprintln!("{text}");
    assert!(text.contains("TRIADIA_COOP_READY:template=coop-showcase-v1:version=1:preset=weak:variant=platformer:mode=shared:slots=2:devices=keyboard/gamepad:p1Anchor=top_left:p2Anchor=top_right:locale=fa:rtl=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_BUDGET:preset=weak:maxPlayers=2:slots=2:maxSplitViewports=2:splitCost=2.0:sharedRecommended=true:mode=shared:within=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_SLOTS:p1Color=#4dd4c6:p1Shape=circle:p2Color=#ffb703:p2Shape=triangle:hudPerPlayer=true:hudMarkers=2:colorblindMarkers=true:independentShake=true:listener=shared_mix"), "{text}");
    assert!(
        text.contains(
            "TRIADIA_COOP_TEST_CAMERA:mode=shared:target=0.00,2.00,0.00:separation=6.00:distance="
        ),
        "{text}"
    );
    assert!(text.contains(":noPlayerDrag=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_SPLIT:mode=shared:viewports=0:cameras=0:orientation=horizontal:frameCost=1.0:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_GAMEPADS:p1Device=0:p2Device=1:p1X=1.00:p2X=-1.00:p1Jump=true:p2Jump=false:p1Run=false:p2Run=true:axesIndependent=true:buttonsIndependent=true:ok=true"), "{text}");
    assert!(
        text.contains("TRIADIA_COOP_TEST_KEYBOARD:p1Keys="),
        "{text}"
    );
    assert!(text.contains(":overlap=0:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_RULES:friendlyFireOff=0.0:friendlyFireOn=100.0:downed=true:reviveByTeammate=true:reviveTimer=true:sharedInventory=true:sharedScore=true:individualScore=true:ok=true"), "{text}");
    assert!(
        text.contains("TRIADIA_COOP_TEST_DROPOUT:remainingHash="),
        "{text}"
    );
    assert!(text.contains(":preserved=true:p1Unchanged=true:cameraMode=shared:hudHidden=true:rejoinFresh=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_EDGE:disconnect=drop_to_single:unpluggedP2=left:pauseOwner=host:p2Pause=false:p1Pause=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_SAVE:format=triadia-coop-save-v1:channel=coop-29:roundtrip=true:corruptRejected=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_ACCESS:markers=p1:circle:#4dd4c6,p2:triangle:#ffb703:independentShake=true:p2ShakeDisabled=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_DONE"), "{text}");
}

#[test]
fn headless_godot_coop_en_split_viewports_selftest() {
    let text = run_coop_selftest("en-split", "third_person", "en");
    if text.is_empty() {
        return;
    }
    assert!(
        text.contains(":variant=third_person:mode=split:slots=2"),
        "{text}"
    );
    assert!(text.contains(":locale=en:rtl=false"), "{text}");
    assert!(
        text.contains("TRIADIA_COOP_TEST_CAMERA:mode=split:"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_COOP_TEST_SPLIT:mode=split:viewports=2:cameras=2:orientation=horizontal:frameCost=2.0:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_DROPOUT:"), "{text}");
    assert!(text.contains("TRIADIA_COOP_TEST_DONE"), "{text}");
}
