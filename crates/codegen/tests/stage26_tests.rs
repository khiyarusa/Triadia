use codegen::generate_project;
use ir::adventure::AdventureConfig;
use ir::ai::AiConfig;
use ir::anim::AnimConfig;
use ir::characters::CharacterConfig;
use ir::combat::CombatConfig;
use ir::fps::FpsConfig;
use ir::platformer::PlatformerConfig;
use ir::racing::RacingConfig;
use ir::types::*;
use ir::vfx::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s26-test-{tag}-{}-{}",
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

fn vfx_project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s26-codegen", "جلوه‌ها", "VFX codegen");
    p.settings.preset = preset;
    let build = build_vfx_template(&p.scenes[0].id, &p.id, "board", 26);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.vfx = build.vfx;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.racing = RacingConfig::default();
    p.adventure = AdventureConfig::default();
    p.platformer = PlatformerConfig::default();
    p.template_origin = "vfx-board-v1".into();
    p
}

#[test]
fn vfx_codegen_is_deterministic_and_emits_runtime_mapping() {
    let dir = temp_dir("det");
    let project = vfx_project(Preset::Weak);
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/vfx_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("VfxRuntime=\"*res://scripts/vfx_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["vfx"]["templateId"], "vfx-board-v1");
    assert_eq!(mapping["vfx"]["emitters"].as_array().unwrap().len(), 10);
    assert_eq!(mapping["vfx"]["stats"]["preset"], "weak");
    assert_eq!(mapping["vfx"]["stats"]["withinBudget"], true);
    assert_eq!(mapping["vfx"]["budget"]["maxParticles"], 260);
    assert_eq!(mapping["vfx"]["weather"]["kind"], "rain");
    assert_eq!(mapping["vfx"]["environment"]["timeOfDay"], 21.0);
    let rt = fs::read_to_string(a.join("scripts/vfx_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_VFX_READY"));
    assert!(rt.contains("GPUParticles3D"));
    assert!(rt.contains("GPUParticlesCollisionBox3D"));
    assert!(rt.contains("TRIADIA_VFX_TEST_FLASH"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

fn run_vfx_selftest(tag: &str, preset: Preset, lang: &str) -> String {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 26");
        }
        return String::new();
    };
    let dir = temp_dir(tag);
    let project = vfx_project(preset);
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
            "--vfx-test=1",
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
fn headless_godot_vfx_weak_fa_budget_weather_flash_selftest() {
    let text = run_vfx_selftest("weak", Preset::Weak, "fa");
    if text.is_empty() {
        return;
    }
    eprintln!("{text}");
    assert!(text.contains("TRIADIA_VFX_READY:template=vfx-board-v1:version=1:preset=weak:emitters=10:particles=256:weather=rain:weatherParticles=180"), "{text}");
    assert!(text.contains(":locale=fa:rtl=true"), "{text}");
    assert!(
        text.contains("TRIADIA_VFX_BUDGET:preset=weak:requested=640:capped=256:maxParticles=260"),
        "{text}"
    );
    assert!(text.contains(":within=true"), "{text}");
    assert!(
        text.contains("TRIADIA_VFX_TEST_COUNTS:emitters=10:particles=256:requested=640:budget=260"),
        "{text}"
    );
    assert!(text.contains(":within=true:ok=true"), "{text}");
    assert!(
        text.contains("TRIADIA_VFX_TEST_PRESETS:presets=10:unique=10:compiled=true:ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_VFX_TEST_COLLISION:emitters=2:cost=2:enabled=true:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_VFX_TEST_WEATHER:kind=rain:weatherParticles=180:splash=true:fog=0.030:hour=21.0:combined=true:hooks=wet_ground,rain_splash,visibility_fog:ok=true"), "{text}");
    assert!(
        text.contains("TRIADIA_VFX_TEST_TRAILS:trails=1:ribbon=true:decals=1:stub=true:ok=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_VFX_TEST_FLASH:enabled=true:cap=0.35:applied=0.350"),
        "{text}"
    );
    assert!(text.contains(":ok=true"), "{text}");
    assert!(text.contains("TRIADIA_VFX_TEST_DONE"), "{text}");
}

#[test]
fn headless_godot_vfx_ultra_en_full_counts_and_budget() {
    let text = run_vfx_selftest("ultra", Preset::Ultra, "en");
    if text.is_empty() {
        return;
    }
    assert!(text.contains("TRIADIA_VFX_READY:template=vfx-board-v1:version=1:preset=ultra:emitters=10:particles=640:weather=rain:weatherParticles=210"), "{text}");
    assert!(text.contains(":locale=en:rtl=false"), "{text}");
    assert!(
        text.contains("TRIADIA_VFX_BUDGET:preset=ultra:requested=640:capped=640:maxParticles=3000"),
        "{text}"
    );
    assert!(
        text.contains(
            "TRIADIA_VFX_TEST_COUNTS:emitters=10:particles=640:requested=640:budget=3000"
        ),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_VFX_TEST_WEATHER:kind=rain:weatherParticles=210"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_VFX_TEST_DONE"), "{text}");
}
