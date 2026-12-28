use codegen::generate_project;
use ir::adventure::AdventureConfig;
use ir::ai::AiConfig;
use ir::anim::AnimConfig;
use ir::audio::*;
use ir::characters::CharacterConfig;
use ir::combat::CombatConfig;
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
        "triadia-s27-test-{tag}-{}-{}",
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

fn audio_project() -> Project {
    let mut p = ir::slice_project("proj-s27-codegen", "صدا", "Audio codegen");
    p.settings.preset = Preset::Weak;
    let build = build_audio_template(&p.scenes[0].id, &p.id, "showcase", 27);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.audio = build.audio;
    p.behaviors.clear();
    p.combat = CombatConfig::default();
    p.ai = AiConfig::default();
    p.anim = AnimConfig::default();
    p.characters = CharacterConfig::default();
    p.fps = FpsConfig::default();
    p.racing = RacingConfig::default();
    p.adventure = AdventureConfig::default();
    p.platformer = PlatformerConfig::default();
    p.vfx = VfxConfig::default();
    p.template_origin = "audio-showcase-v1".into();
    p
}

#[test]
fn audio_codegen_is_deterministic_and_emits_runtime_mapping() {
    let dir = temp_dir("det");
    let project = audio_project();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/audio_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("AudioRuntime=\"*res://scripts/audio_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["audio"]["templateId"], "audio-showcase-v1");
    assert_eq!(mapping["audio"]["buses"].as_array().unwrap().len(), 5);
    assert_eq!(mapping["audio"]["clips"].as_array().unwrap().len(), 23);
    assert_eq!(mapping["audio"]["emitters"].as_array().unwrap().len(), 4);
    assert_eq!(
        mapping["audio"]["music"]["states"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(mapping["audio"]["loudness"]["valid"], true);
    assert_eq!(mapping["audio"]["loudness"]["clipping"], false);
    assert_eq!(mapping["audio"]["stats"]["withinBudget"], true);
    let rt = fs::read_to_string(a.join("scripts/audio_runtime.gd")).unwrap();
    assert!(rt.contains("AudioServer.set_bus_volume_db"));
    assert!(rt.contains("AudioStreamPlayer3D"));
    assert!(rt.contains("TRIADIA_AUDIO_TEST_DUCK"));
    assert!(rt.contains("TRIADIA_AUDIO_METER"));
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

fn run_audio_selftest(tag: &str, lang: &str) -> String {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 27");
        }
        return String::new();
    };
    let dir = temp_dir(tag);
    let project = audio_project();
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
            "--audio-test=1",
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
fn headless_godot_audio_fa_mixer_spatial_music_duck_footsteps_selftest() {
    let text = run_audio_selftest("fa", "fa");
    if text.is_empty() {
        return;
    }
    eprintln!("{text}");
    assert!(text.contains("TRIADIA_AUDIO_READY:template=audio-showcase-v1:version=1:preset=weak:buses=5:clips=23:emitters=4:musicStates=4:footsteps=6:hooks=12:reverb=2:locale=fa:rtl=true"), "{text}");
    assert!(
        text.contains("TRIADIA_AUDIO_BUSES:master=0.0:music=-4.0:sfx=-2.0:voice=0.0:ambient=-8.0"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_AUDIO_BUDGET:preset=weak:requested=4:active=4:maxVoices=12:maxSpatial=4:musicLayers=1:maxMusicLayers=4:reverb=2:within=true:priorityStealing=true:clips=23:streams=23:emitters=4"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_BUS:master=0.0:music=-4.0:sfx=-2.0:voice=0.0:ambient=-8.0:routed=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_PLAYERS:emitters=4:spatial=2:nonSpatial=2:clips=23:streams=23:looped=4:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_SPATIAL:emitters=2:maxDistance=18.0/26.0:attenuation=inverse/linear:dopplerStub=true:occlusionStub=true:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_MUSIC:events=combat_start,combat_end,win,pause,resume:states=combat,explore,win,pause,explore:crossfades=1.2:ok=true"), "{text}");
    assert!(
        text.contains(
            "TRIADIA_AUDIO_TEST_DUCK:voiceActive=true:musicDuckedDb=-6.0:restoredDb=-4.0:ok=true"
        ),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_AUDIO_TEST_FOOTSTEPS:surfaces=6:resolved=6:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_AUDIO_TEST_HOOKS:hooks=12:played=12:subtitles=true:indicators=true:subtitleText=صدای آزمایشی زیرنویس:ok=true"), "{text}");
    assert!(
        text.contains("TRIADIA_AUDIO_TEST_LOUDNESS:")
            && text.contains(":clipping=false:monoCompatible=true:ok=true"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_AUDIO_TEST_BUDGET:preset=weak:maxVoices=12:maxSpatial=4:maxMusicLayers=4:maxReverb=2:active=4:priorityStealing=true:within=true"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_EXPORT:desktopKbps=160:mobileKbps=112:webKbps=96:monoForMobile=true:compress=true"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_DONE"), "{text}");
}

#[test]
fn headless_godot_audio_en_locale_ltr_and_selftest() {
    let text = run_audio_selftest("en", "en");
    if text.is_empty() {
        return;
    }
    assert!(text.contains(":locale=en:rtl=false"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_HOOKS:hooks=12:played=12:subtitles=true:indicators=true:subtitleText=Subtitle test cue:ok=true"), "{text}");
    assert!(text.contains("TRIADIA_AUDIO_TEST_DONE"), "{text}");
}
