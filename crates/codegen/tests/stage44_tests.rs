use codegen::generate_project;
use ir::shader_graph::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s44-test-{tag}-{}-{}",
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
fn assigned_project(preset_id: &str, preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s44-codegen", "متریال", "Material codegen");
    p.settings.preset = preset;
    let node = p.scenes[0]
        .nodes
        .iter()
        .find(|n| {
            n.components
                .iter()
                .any(|c| matches!(c, Component::Mesh { .. }))
        })
        .unwrap()
        .id
        .clone();
    let mut g = material_graph_template(preset_id).unwrap();
    g.id = preset_id.into();
    p.material_graph = MaterialGraphConfig {
        schema_version: SHADER_SCHEMA_VERSION,
        active_graph_id: g.id.clone(),
        graphs: vec![g],
        assignments: vec![MaterialAssignment {
            node_id: node,
            graph_id: preset_id.into(),
        }],
    };
    p
}

#[test]
fn stage44_codegen_deterministic_shader_material_and_mapping() {
    let dir = temp_dir("det");
    let project = assigned_project("lava", Preset::Balanced);
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    let shader = fs::read_to_string(a.join("shaders/mat-lava.gdshader")).unwrap();
    assert!(shader.contains("shader_type spatial;"));
    assert!(shader.contains("uniform float noise_strength"));
    let main_scene =
        fs::read_to_string(a.join(r1.main_scene.trim_start_matches("res://"))).unwrap();
    assert!(main_scene.contains("type=\"ShaderMaterial\""));
    assert!(main_scene.contains("res://shaders/mat-lava.gdshader"));
    assert!(main_scene.contains("shader_parameter/emission_strength"));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["materialGraphs"]["renderer"], "mobile");
    assert_eq!(mapping["materialGraphs"]["graphs"][0]["id"], "lava");
    assert_eq!(
        mapping["materialGraphs"]["graphs"][0]["cost"]["withinBudget"],
        true
    );
    assert_eq!(
        mapping["materialGraphs"]["graphs"][0]["sentencesFa"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    // Weak glass yields Compatibility fallback shader + warning.
    let glass = assigned_project("glass", Preset::Weak);
    let c = dir.join("c");
    let r3 = generate_project(&glass, None, &c, None).unwrap();
    let shader3 = fs::read_to_string(c.join("shaders/mat-glass.gdshader")).unwrap();
    assert!(!shader3.contains("hint_screen_texture"));
    assert!(shader3.contains("surface_alpha"));
    assert!(r3
        .warnings
        .iter()
        .any(|w| w.code == "MATERIAL_COMPAT_FALLBACK"));
    // Unassigned project emits no material graph mapping/shader.
    let plain = ir::slice_project("proj-s44-plain", "ساده", "Plain");
    let d = dir.join("d");
    let r4 = generate_project(&plain, None, &d, None).unwrap();
    assert!(!r4.files.iter().any(|f| f.starts_with("shaders/")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage44_headless_godot_loads_shader_material_without_shader_errors() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 44");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = assigned_project("lava", Preset::Balanced);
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
            "--quit-after",
            "5",
            "--",
            "--skip-menu=1",
        ])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        !text.contains("SHADER ERROR")
            && !text.contains("shader error")
            && !text.contains("Parse Error"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_SETTINGS_READY:fa") || text.contains("TRIADIA_LOCALE"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
