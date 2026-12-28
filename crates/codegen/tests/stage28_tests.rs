use codegen::generate_project;
use ir::adventure::AdventureConfig;
use ir::ai::AiConfig;
use ir::anim::AnimConfig;
use ir::characters::CharacterConfig;
use ir::combat::CombatConfig;
use ir::cutscene::*;
use ir::fps::FpsConfig;
use ir::platformer::PlatformerConfig;
use ir::racing::RacingConfig;
use ir::types::*;
use ir::vfx::VfxConfig;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s28-test-{tag}-{}-{}",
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

fn cutscene_project() -> Project {
    let mut p = ir::slice_project("proj-s28-codegen", "سینمایی", "Cutscene codegen");
    p.settings.preset = Preset::Weak;
    let build = build_cutscene_template(&p.scenes[0].id, &p.id, "intro", 28);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.cutscene = build.cutscene;
    p.adventure = AdventureConfig {
        dialogues: vec![build.dialogue_tree],
        ..AdventureConfig::default()
    };
    p.audio = build.audio;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.racing = RacingConfig::default();
    p.platformer = PlatformerConfig::default();
    p.vfx = VfxConfig::default();
    p.template_origin = "cutscene-intro-v1".into();
    p
}

#[test]
fn cutscene_codegen_is_deterministic_and_emits_runtime_mapping() {
    let dir = temp_dir("det");
    let project = cutscene_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1
        .files
        .contains(&"scripts/cutscene_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("CutsceneRuntime=\"*res://scripts/cutscene_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["cutscene"]["templateId"], "cutscene-intro-v1");
    assert_eq!(
        mapping["cutscene"]["cutscenes"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        mapping["cutscene"]["cutscenes"][0]["shots"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(mapping["cutscene"]["cutscenes"][0]["skipHashEqual"], true);
    assert_eq!(mapping["cutscene"]["stats"]["withinBudget"], true);
    assert_eq!(
        mapping["cutscene"]["cutscenes"][0]["collisions"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let rt = fs::read_to_string(a.join("scripts/cutscene_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_CUTSCENE_TEST_SKIP"));
    assert!(rt.contains("TRIADIA_CUTSCENE_POSE"));
    assert!(rt.contains("start_cutscene"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

fn run_cutscene_selftest(tag: &str, lang: &str) -> String {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 28");
        }
        return String::new();
    };
    let dir = temp_dir(tag);
    let project = cutscene_project();
    let out = dir.join("godot");
    generate_project(&project, None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-import"))
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(
        imp.status.success(),
        "{}{}",
        String::from_utf8_lossy(&imp.stdout),
        String::from_utf8_lossy(&imp.stderr)
    );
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
            "--cutscene-test=1",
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
fn headless_godot_cutscene_fa_timeline_skip_effects_and_accessibility() {
    let text = run_cutscene_selftest("fa", "fa");
    if text.is_empty() {
        return;
    }
    eprintln!("{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_READY:template=cutscene-intro-v1:version=1:preset=weak:cutscenes=1:shots=3:tracks=7:keyframes=22:dialogues=2:locale=fa:rtl=true:letterbox=true:subtitleSize=1.00:motionSickness=false"), "{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_BUDGET:preset=weak:maxShots=4:maxTracks=8:maxKeyframes=64:maxDuration=60.0:maxPreload=8:shots=3:tracks=7:keyframes=22:within=true"), "{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_SHOTS:"), "{text}");
    assert!(
        text.contains("TRIADIA_CUTSCENE_PRELOAD:count=8:items="),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_CUTSCENE_POSE:t=0.00:shot="),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_CUTSCENE_TEST_DETERMINISM:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_CUTSCENE_SUBTITLE:line="), "{text}");
    assert!(text.contains(":speakerFa=راوی:textFa=دروازهٔ نور جلوت باز شد؛ این اولین قدم توئه.:speakerEn=Narrator:textEn=The gate of light opens ahead; this is your first step.:visible=true:letterbox=true:ratio=0.12"), "{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_TEST_ACCESSIBILITY:subtitleSize=1.00:letterbox=true:motionSickness=false:motionChanged=true:fovClamped=true:ok=true"), "{text}");
    assert!(
        text.contains("TRIADIA_CUTSCENE_TEST_COLLISION:collisions=0:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_CUTSCENE_TEST_SKIP:"), "{text}");
    assert!(
        text.contains(":equal=true:effectsAppliedOnce=true:state=var:intro_seen=true:ok=true"),
        "{text}"
    );
    assert!(
        text.contains(
            "TRIADIA_CUTSCENE_TEST_EFFECTS:state=var:intro_seen=true:introSeen=true:applied=true"
        ),
        "{text}"
    );
    assert!(text.contains("TRIADIA_CUTSCENE_TEST_TRIGGER:card=start_cutscene:sentence=cutscene_intro:started=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_HANDOFF:in:"), "{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_HANDOFF:out:"), "{text}");
    assert!(text.contains("TRIADIA_CUTSCENE_TEST_DONE"), "{text}");
}

#[test]
fn headless_godot_cutscene_en_locale_ltr_selftest() {
    let text = run_cutscene_selftest("en", "en");
    if text.is_empty() {
        return;
    }
    assert!(text.contains(":locale=en:rtl=false"), "{text}");
    assert!(text.contains(":speakerFa=راوی"), "{text}");
    assert!(
        text.contains(
            ":speakerEn=Narrator:textEn=The gate of light opens ahead; this is your first step."
        ),
        "{text}"
    );
    assert!(text.contains("TRIADIA_CUTSCENE_TEST_DONE"), "{text}");
}

#[test]
fn card_and_sentence_start_cutscene_compiles_to_runtime_call() {
    let dir = temp_dir("cards");
    let mut project = cutscene_project();
    let hero = project.scenes[0]
        .nodes
        .iter()
        .find(|n| n.tags.iter().any(|t| t == "hero"))
        .unwrap()
        .id
        .clone();
    let cid = project.cutscene.cutscenes[0].id.clone();
    let mut params = std::collections::BTreeMap::new();
    params.insert("cutscene_id".to_string(), serde_json::json!(cid));
    let behavior = BehaviorDef {
        id: "b-start-cutscene".into(),
        target_node_id: hero.clone(),
        card_kind: "card_stack".into(),
        params: std::collections::BTreeMap::new(),
        sentence_fa: "وقتی بازیکن رسید صحنهٔ سینمایی شروع شود".into(),
        sentence_en: "When the player arrives, start the cutscene".into(),
        cards: vec![
            CardDef {
                id: "c-trigger".into(),
                card_type: "on_area_enter".into(),
                params: [("filter".to_string(), serde_json::json!("player"))]
                    .into_iter()
                    .collect(),
                enabled: true,
                breakpoint: false,
            },
            CardDef {
                id: "c-start".into(),
                card_type: "start_cutscene".into(),
                params: params.into_iter().collect(),
                enabled: true,
                breakpoint: false,
            },
        ],
        enabled: true,
        once: true,
        cooldown_secs: 0.0,
        priority: 0,
    };
    project.behaviors.push(behavior);
    let out = dir.join("g");
    let res = generate_project(&project, None, &out, None).unwrap();
    assert!(res.files.contains(&"scripts/card_stacks.gd".to_string()));
    let script = fs::read_to_string(out.join("scripts/card_stacks.gd")).unwrap();
    assert!(
        script.contains("get_node_or_null(\"/root/CutsceneRuntime\")"),
        "{script}"
    );
    assert!(
        script.contains(&format!(".start_cutscene(\"{cid}\")")),
        "{script}"
    );
    let _ = fs::remove_dir_all(&dir);
}
