use codegen::generate_project;
use ir::environment::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s45-test-{tag}-{}-{}",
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
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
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
fn read_tree(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().and_then(|n| n.to_str()) == Some(".godot") {
                    continue;
                }
                walk(root, &p, out);
            } else if p.is_file() {
                out.insert(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    fs::read(&p).unwrap(),
                );
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}

fn env_project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s45-cg", "محیط", "Environment codegen");
    p.settings.preset = preset;
    let storm = environment_preset("rain_storm").unwrap();
    let mut d = storm.dynamics;
    d.water = WaterConfig {
        enabled: true,
        preset: "ocean".into(),
        reflection: "screen".into(),
        refraction: true,
        wave_height: 0.4,
        ..WaterConfig::default()
    };
    p.environment_dynamics = d;
    p.vfx.weather = storm.weather;
    p.scenes[0].environment.day_night = Some(DayNightCycle {
        auto_lamps: true,
        moon_enabled: true,
        duration_secs: 90.0,
        start_hour: 18.0,
        ..DayNightCycle::default()
    });
    p
}

#[test]
fn stage45_codegen_deterministic_water_weather_daynight() {
    let dir = temp_dir("det");
    let project = env_project(Preset::Balanced);
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let (a, b) = (dir.join("a"), dir.join("b"));
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&a), read_tree(&b));
    assert!(r1.files.contains(&"shaders/water.gdshader".to_string()));
    assert!(r1
        .files
        .contains(&"scripts/environment_runtime.gd".to_string()));
    let shader = fs::read_to_string(a.join("shaders/water.gdshader")).unwrap();
    assert!(shader.contains("shader_type spatial;"));
    assert!(shader.contains("wave_height"));
    assert!(shader.contains("hint_screen_texture"));
    let runtime = fs::read_to_string(a.join("scripts/environment_runtime.gd")).unwrap();
    assert!(runtime.contains("buoyancy_probe"));
    assert!(runtime.contains("_make_noise_stream"));
    assert!(runtime.contains("TRIADIA_ENVIRONMENT_READY"));
    let proj_godot = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(proj_godot.contains("EnvironmentRuntime=\"*res://scripts/environment_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["environment"]["water"]["preset"], "ocean");
    assert_eq!(mapping["environment"]["schedule"]["lightning"], true);
    assert_eq!(mapping["environment"]["dayNight"]["autoLamps"], true);
    let sf = r1
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap();
    let tscn = fs::read_to_string(a.join(sf)).unwrap();
    for expected in [
        "moon_enabled = true",
        "auto_lamps = true",
        "sky_top_day = \"#4f9be8\"",
        "sky_top_night = \"#071226\"",
    ] {
        assert!(tscn.contains(expected), "missing {expected}");
    }

    // Weak preset: ocean refraction/reflection simplifies, warning emitted, no screen texture.
    let mut weak = env_project(Preset::Weak);
    weak.environment_dynamics.schedule = WeatherSchedule::default();
    weak.vfx.weather = ir::vfx::WeatherConfig::default();
    let c = dir.join("c");
    let r3 = generate_project(&weak, None, &c, None).unwrap();
    let wshader = fs::read_to_string(c.join("shaders/water.gdshader")).unwrap();
    assert!(!wshader.contains("hint_screen_texture"));
    assert!(r3
        .warnings
        .iter()
        .any(|w| w.code == "ENVIRONMENT_COMPAT_FALLBACK"));

    // Plain project emits no environment runtime/shader.
    let plain = ir::slice_project("proj-s45-plain", "ساده", "Plain");
    let d = dir.join("d");
    let r4 = generate_project(&plain, None, &d, None).unwrap();
    assert!(!r4.files.iter().any(|f| f.starts_with("shaders/water")));
    assert!(!r4
        .files
        .contains(&"scripts/environment_runtime.gd".to_string()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage45_headless_godot_environment_runtime_selftest() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 45");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = env_project(Preset::Balanced);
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
    for lang in ["fa", "en"] {
        let run = Command::new(&godot)
            .env("XDG_DATA_HOME", dir.join(format!("xdg-run-{lang}")))
            .args([
                "--headless",
                "--path",
                out.to_str().unwrap(),
                "--language",
                lang,
                "--quit-after",
                "30",
                "--",
                "--skip-menu=1",
                "--environment-test=1",
            ])
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(
            !text.contains("SCRIPT ERROR")
                && !text.contains("Parse Error")
                && !text.contains("SHADER ERROR"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_ENVIRONMENT_READY:water=true"),
            "{lang}: {text}"
        );
        assert!(
            text.contains("TRIADIA_ENVIRONMENT_TEST:")
                && text.contains("water=true")
                && text.contains("buoyancy=true")
                && text.contains("phases=true")
                && text.contains("state=true")
                && text.contains("audio=true")
                && text.contains("ok=true"),
            "{lang}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
