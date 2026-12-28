use app_shell::export::{snapshot, start_export_job};
use ir::types::Preset;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let requested = args.get(1).cloned().unwrap_or_else(|| "windows".into());
    let out_dir = PathBuf::from(args.get(2).cloned().unwrap_or_else(|| "dist/export".into()));
    let (target, kind) = match requested.as_str() {
        "fps-windows" => ("windows", "fps"),
        "fps-android" => ("android", "fps"),
        "fps-linux" => ("linux", "fps"),
        "race-windows" => ("windows", "race"),
        "race-android" => ("android", "race"),
        "race-linux" => ("linux", "race"),
        "adventure-windows" => ("windows", "adventure"),
        "adventure-android" => ("android", "adventure"),
        "adventure-linux" => ("linux", "adventure"),
        "platformer-windows" => ("windows", "platformer"),
        "platformer-android" => ("android", "platformer"),
        "platformer-linux" => ("linux", "platformer"),
        "vfx-windows" => ("windows", "vfx"),
        "vfx-android" => ("android", "vfx"),
        "vfx-linux" => ("linux", "vfx"),
        "audio-windows" => ("windows", "audio"),
        "audio-android" => ("android", "audio"),
        "audio-linux" => ("linux", "audio"),
        "cutscene-windows" => ("windows", "cutscene"),
        "cutscene-android" => ("android", "cutscene"),
        "cutscene-linux" => ("linux", "cutscene"),
        "coop-windows" => ("windows", "coop"),
        "coop-android" => ("android", "coop"),
        "coop-linux" => ("linux", "coop"),
        other => (other, "slice"),
    };
    let mut project = match kind {
        "fps" => {
            let mut p = ir::slice_project("proj-ci-fps-export", "میدان تیراندازی", "FPS arena");
            let build = ir::fps::build_fps_template(&p.scenes[0].id, &p.id, "waves");
            p.scenes[0] = build.scene;
            p.combat = build.combat;
            p.ai = build.ai;
            p.state_ui = build.state_ui;
            p.anim = build.anim;
            p.fps = build.fps;
            p.behaviors.clear();
            p.template_origin = format!("fps-waves-v{}", ir::fps::FPS_TEMPLATE_VERSION);
            p
        }
        "race" => {
            let mut p = ir::slice_project("proj-ci-race-export", "پیست مسابقه", "Race circuit");
            let build = ir::racing::build_racing_template(&p.scenes[0].id, &p.id, "circuit", 23);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.racing = build.racing;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.template_origin = format!("racing-circuit-v{}", ir::racing::RACING_TEMPLATE_VERSION);
            p
        }
        "adventure" => {
            let mut p = ir::slice_project(
                "proj-ci-adventure-export",
                "دهکدهٔ داستان",
                "Adventure village",
            );
            let build =
                ir::adventure::build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.adventure = build.adventure;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.racing = ir::racing::RacingConfig::default();
            p.template_origin = format!(
                "adventure-village-v{}",
                ir::adventure::ADVENTURE_TEMPLATE_VERSION
            );
            p
        }
        "platformer" => {
            let mut p =
                ir::slice_project("proj-ci-platformer-export", "پلتفرمر", "Platformer pack");
            let build =
                ir::platformer::build_platformer_template(&p.scenes[0].id, &p.id, "level-pack", 25);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.platformer = build.platformer;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.racing = ir::racing::RacingConfig::default();
            p.adventure = ir::adventure::AdventureConfig::default();
            p.template_origin = format!(
                "platformer-level-pack-v{}",
                ir::platformer::PLATFORMER_TEMPLATE_VERSION
            );
            p
        }
        "vfx" => {
            let mut p = ir::slice_project("proj-ci-vfx-export", "جلوه‌ها", "VFX board");
            let build = ir::vfx::build_vfx_template(&p.scenes[0].id, &p.id, "board", 26);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.vfx = build.vfx;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.racing = ir::racing::RacingConfig::default();
            p.adventure = ir::adventure::AdventureConfig::default();
            p.platformer = ir::platformer::PlatformerConfig::default();
            p.template_origin = format!("vfx-board-v{}", ir::vfx::VFX_TEMPLATE_VERSION);
            p
        }
        "audio" => {
            let mut p = ir::slice_project("proj-ci-audio-export", "میدان صدا", "Audio plaza");
            let build = ir::audio::build_audio_template(&p.scenes[0].id, &p.id, "showcase", 27);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.audio = build.audio;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.racing = ir::racing::RacingConfig::default();
            p.adventure = ir::adventure::AdventureConfig::default();
            p.platformer = ir::platformer::PlatformerConfig::default();
            p.vfx = ir::vfx::VfxConfig::default();
            p.template_origin = format!("audio-showcase-v{}", ir::audio::AUDIO_TEMPLATE_VERSION);
            p
        }
        "cutscene" => {
            let mut p = ir::slice_project(
                "proj-ci-cutscene-export",
                "حیاط سینمایی",
                "Cutscene courtyard",
            );
            let build = ir::cutscene::build_cutscene_template(&p.scenes[0].id, &p.id, "intro", 28);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.cutscene = build.cutscene;
            p.adventure = ir::adventure::AdventureConfig {
                dialogues: vec![build.dialogue_tree],
                ..ir::adventure::AdventureConfig::default()
            };
            p.audio = build.audio;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.racing = ir::racing::RacingConfig::default();
            p.platformer = ir::platformer::PlatformerConfig::default();
            p.vfx = ir::vfx::VfxConfig::default();
            p.template_origin = format!(
                "cutscene-intro-v{}",
                ir::cutscene::CUTSCENE_TEMPLATE_VERSION
            );
            p
        }
        "coop" => {
            let mut p = ir::slice_project("proj-ci-coop-export", "میدان دونفره", "Co-op arena");
            let build = ir::coop::build_coop_template(&p.scenes[0].id, &p.id, "platformer", 29);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.coop = build.coop;
            p.behaviors.clear();
            p.combat = ir::types::Project::default().combat;
            p.ai = ir::ai::AiConfig::default();
            p.anim = ir::anim::AnimConfig::default();
            p.characters = ir::characters::CharacterConfig::default();
            p.fps = ir::fps::FpsConfig::default();
            p.racing = ir::racing::RacingConfig::default();
            p.platformer = ir::platformer::PlatformerConfig::default();
            p.vfx = ir::vfx::VfxConfig::default();
            p.template_origin = format!("coop-platformer-v{}", ir::coop::COOP_TEMPLATE_VERSION);
            p
        }
        _ => ir::slice_project("proj-ci-export", "برش نهایی", "Slice export"),
    };
    project.settings.preset = Preset::Weak;
    let base_name = match kind {
        "fps" => "fps-arena",
        "race" => "race-circuit",
        "adventure" => "adventure-village",
        "platformer" => "platformer-pack",
        "vfx" => "vfx-board",
        "audio" => "audio-plaza",
        "cutscene" => "cutscene-courtyard",
        "coop" => "coop-arena",
        _ => "slice",
    };
    let pkg = match kind {
        "fps" => "com.triadia.fpsarena",
        "race" => "com.triadia.racecircuit",
        "adventure" => "com.triadia.adventurevillage",
        "platformer" => "com.triadia.platformerpack",
        "vfx" => "com.triadia.vfxboard",
        "audio" => "com.triadia.audioplaza",
        "cutscene" => "com.triadia.cutscenecourtyard",
        "coop" => "com.triadia.cooparena",
        _ => "com.triadia.slice",
    };
    project.settings.export.windows.name = base_name.into();
    project.settings.export.windows.version = "0.1.0".into();
    project.settings.export.android.name = base_name.into();
    project.settings.export.android.package_id = pkg.into();
    project.settings.export.android.version = "0.1.0".into();
    let work = std::env::temp_dir().join(format!("triadia-ci-export-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("assets")).unwrap();
    let job = start_export_job(project, work.clone(), target);
    let snap = loop {
        let s = snapshot(&job);
        if s.status != "running" {
            break s;
        }
        thread::sleep(Duration::from_millis(250));
    };
    if snap.status != "done" {
        eprintln!("export failed: {:?}", snap.error);
        std::process::exit(1);
    }
    let result = snap.result.expect("result");
    copy_dir(std::path::Path::new(&result.output_dir), &out_dir).unwrap();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "target": result.target,
            "artifactPath": result.artifact_path,
            "outputDir": result.output_dir,
            "copiedTo": out_dir,
            "totalBytes": result.size_report.total_bytes,
            "licenceReport": result.licence_report_path,
            "files": result.files,
        }))
        .unwrap()
    );
    let _ = fs::remove_dir_all(&work);
}
