use codegen::generate_project;
use ir::graphics::advanced_for_preset;
use ir::types::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s14-test-{tag}-{}-{}",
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
#[allow(dead_code)]
fn read_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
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

#[test]
fn presets_emit_distinct_project_settings_and_bilingual_menu_codegen() {
    let dir = temp_dir("presets");
    let mut raws = Vec::new();
    for (preset, method, scale, msaa, fxaa, shadow_size, max_fps) in [
        (
            Preset::Weak,
            "gl_compatibility",
            "0.85",
            "0",
            "0",
            "1024",
            "30",
        ),
        (Preset::Balanced, "mobile", "1", "0", "1", "2048", "60"),
        (Preset::Ultra, "forward_plus", "1", "2", "0", "4096", "60"),
    ] {
        let mut p = ir::slice_project("proj-s14", "گرافیک", "Graphics codegen");
        p.settings.preset = preset;
        p.settings.advanced = advanced_for_preset(preset);
        let out = dir.join(format!("{:?}", preset));
        let r1 = generate_project(&p, None, &out, None).unwrap();
        let r2 = generate_project(&p, None, &dir.join(format!("{:?}-b", preset)), None).unwrap();
        assert_eq!(r1.generated_hash, r2.generated_hash);
        let pg = fs::read_to_string(out.join("project.godot")).unwrap();
        assert!(pg.contains(&format!("renderer/rendering_method=\"{method}\"")));
        assert!(pg.contains(&format!("scaling_3d/scale={scale}")));
        assert!(pg.contains(&format!("anti_aliasing/quality/msaa_3d={msaa}")));
        assert!(pg.contains(&format!("anti_aliasing/quality/screen_space_aa={fxaa}")));
        assert!(pg.contains(&format!(
            "lights_and_shadows/directional_shadow/size={shadow_size}"
        )));
        assert!(pg.contains(&format!("run/max_fps={max_fps}")));
        assert!(pg.contains("common/physics_ticks_per_second=60"));
        assert!(pg.contains("SettingsMenu=\"*res://scripts/settings_menu.gd\""));
        let menu = fs::read_to_string(out.join("scripts/settings_menu.gd")).unwrap();
        assert!(menu.contains("func _apply_preset"));
        assert!(menu.contains("TRIADIA_SETTINGS:preset="));
        assert!(menu.contains("TRIADIA_DYN_RES"));
        assert!(menu.contains("settings.title"));
        assert!(menu.contains("تنظیمات بازی"));
        assert!(menu.contains("Game settings"));
        assert!(menu.contains(&format!(
            "const DEFAULT_PRESET: String = \"{}\"",
            ir::graphics::preset_key(preset)
        )));
        assert!(menu.contains("\"weak\":"));
        assert!(menu.contains("\"balanced\":"));
        assert!(menu.contains("\"ultra\":"));
        raws.push(pg);
    }
    assert_ne!(raws[0], raws[1]);
    assert_ne!(raws[1], raws[2]);

    // Custom advanced knobs change emitted settings but never scene files.
    let mut p = ir::slice_project("proj-s14", "گرافیک", "Graphics codegen");
    p.settings.preset = Preset::Weak;
    p.settings.advanced = advanced_for_preset(Preset::Weak);
    p.settings.advanced.render_scale = 0.72;
    p.settings.advanced.physics_tick_hz = 45;
    p.settings.advanced.dynamic_resolution = false;
    let out = dir.join("custom");
    generate_project(&p, None, &out, None).unwrap();
    let pg = fs::read_to_string(out.join("project.godot")).unwrap();
    assert!(pg.contains("scaling_3d/scale=0.72"));
    assert!(pg.contains("common/physics_ticks_per_second=45"));
    let menu = fs::read_to_string(out.join("scripts/settings_menu.gd")).unwrap();
    assert!(menu.contains("\"renderScale\": 0.72"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn generated_settings_menu_loads_and_opens_in_godot_headless_fa_en() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 14");
        }
        return;
    };
    let dir = temp_dir("godot");
    let mut p = ir::slice_project("proj-s14-godot", "گرافیک", "Graphics Godot");
    p.settings.preset = Preset::Weak;
    p.settings.advanced = advanced_for_preset(Preset::Weak);
    let out = dir.join("godot");
    generate_project(&p, None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    let imp_text = format!(
        "{}{}",
        String::from_utf8_lossy(&imp.stdout),
        String::from_utf8_lossy(&imp.stderr)
    );
    assert!(imp.status.success(), "{imp_text}");
    for lang in ["fa", "en"] {
        let run = Command::new(&godot)
            .env("XDG_DATA_HOME", dir.join(format!("userdata-{lang}")))
            .args(["--headless", "--path"])
            .arg(&out)
            .args([
                "--language",
                lang,
                "--quit-after",
                "4",
                "--",
                "--open-settings",
            ])
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(run.status.success(), "{lang}: {text}");
        assert!(!text.contains("SCRIPT ERROR"), "{lang}: {text}");
        assert!(text.contains("TRIADIA_SETTINGS_READY:"), "{lang}: {text}");
        assert!(
            text.contains(&format!("TRIADIA_SETTINGS_OPEN:{lang}:weak")),
            "{lang}: {text}"
        );
        assert!(
            text.contains(&format!("TRIADIA_SETTINGS_READY:{lang}:weak")),
            "{lang}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
