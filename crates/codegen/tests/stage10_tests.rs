use codegen::generate_project;
use ir::terrain::*;
use ir::types::Preset;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s10-test-{tag}-{}-{}",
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

fn read_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().and_then(|n| n.to_str()) == Some(".godot") {
                    continue;
                }
                walk(root, &path, out);
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}

fn dab(x: f64, z: f64, radius: f64, strength: f64) -> TerrainDab {
    TerrainDab {
        center: [x, z],
        radius,
        strength,
        falloff: 0.5,
        mirror_x: false,
    }
}

fn terrain_project(preset: Preset, resolution: u32) -> ir::Project {
    let mut project = ir::slice_project("proj-terrain", "سرزمین", "Terrain land");
    project.settings.preset = preset;
    let mut t = Terrain::flat(resolution, [64.0, 64.0], 6.0, 17);
    apply_sculpt(
        &mut t,
        &TerrainSculptStroke {
            mode: "raise".into(),
            dabs: vec![dab(0.0, 0.0, 12.0, 0.55)],
            flatten_height: None,
            ramp: None,
        },
    )
    .unwrap();
    apply_paint(
        &mut t,
        &TerrainPaintStroke {
            layer: 1,
            dabs: vec![dab(0.0, 0.0, 22.0, 1.0)],
            erase: false,
            opacity: 0.95,
        },
    )
    .unwrap();
    apply_hole_brush(&mut t, &[dab(26.0, 26.0, 3.0, 1.0)], true).unwrap();
    project.scenes[0].terrain = Some(t);
    project
}

#[test]
fn terrain_codegen_is_deterministic_and_maps_presets() {
    let dir = temp_dir("det");
    let out1 = dir.join("a");
    let out2 = dir.join("b");
    let project = terrain_project(Preset::Balanced, 64);
    let r1 = generate_project(&project, None, &out1, None).unwrap();
    let r2 = generate_project(&project, None, &out2, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&out1), read_tree(&out2));
    assert!(r1.files.contains(&"scripts/terrain.gd".to_string()));
    let scene_file = r1
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap()
        .clone();
    let tscn = fs::read_to_string(out1.join(scene_file)).unwrap();
    assert!(tscn.contains("name=\"TerrainGround\" type=\"StaticBody3D\""));
    assert!(tscn.contains("heights_b64 = "));
    assert!(tscn.contains("layer_colors = PackedColorArray("));
    assert!(!tscn.contains("heights_b64 = \"\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out1.join("mapping.json")).unwrap()).unwrap();
    let terrain = &mapping["scenes"][0]["terrain"];
    assert_eq!(terrain["authoredResolution"], 64);
    assert_eq!(terrain["effectiveResolution"], 64);
    assert_eq!(terrain["nodePath"], "Main/TerrainGround");
    let triangles = terrain["triangles"].as_u64().unwrap();
    assert!(
        triangles > 0 && triangles < 2 * 63 * 63,
        "hole removed triangles: {triangles}"
    );
    assert_eq!(terrain["layers"], 3);

    // Weak preset caps a 128 grid to 32.
    let weak = terrain_project(Preset::Weak, 128);
    let out_w = dir.join("weak");
    generate_project(&weak, None, &out_w, None).unwrap();
    let wm: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_w.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(wm["scenes"][0]["terrain"]["authoredResolution"], 128);
    assert_eq!(wm["scenes"][0]["terrain"]["effectiveResolution"], 32);
    let wt = wm["scenes"][0]["terrain"]["triangles"].as_u64().unwrap();
    assert!(wt <= 1922);

    // Ultra keeps 128.
    let ultra = terrain_project(Preset::Ultra, 128);
    let out_u = dir.join("ultra");
    generate_project(&ultra, None, &out_u, None).unwrap();
    let um: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out_u.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(um["scenes"][0]["terrain"]["effectiveResolution"], 128);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn generated_terrain_runs_in_godot_headless_with_mesh_collision_nav_and_scatter() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot binary required for stage 10 terrain validation but not found");
        }
        eprintln!("skipping terrain Godot test: binary not found");
        return;
    };
    let dir = temp_dir("godot");
    let project = terrain_project(Preset::Balanced, 64);
    let out = dir.join("godot");
    let report = generate_project(&project, None, &out, None).unwrap();
    let import = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    let import_out = format!(
        "{}{}",
        String::from_utf8_lossy(&import.stdout),
        String::from_utf8_lossy(&import.stderr)
    );
    assert!(import.status.success(), "import failed: {import_out}");
    assert!(
        !import_out.contains("SCRIPT ERROR") && !import_out.contains("ERROR:"),
        "import errors: {import_out}"
    );
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("mapping.json")).unwrap()).unwrap();
    let scene_res = mapping["scenes"][0]["file"].as_str().unwrap().to_string();
    let expected_tris = mapping["scenes"][0]["terrain"]["triangles"]
        .as_u64()
        .unwrap();
    let script_path = out.join("check_terrain.gd");
    let script = format!(
        r#"extends SceneTree
func _initialize() -> void:
	_run.call_deferred()

func _run() -> void:
	var packed: PackedScene = load("{scene_res}")
	var main: Node = packed.instantiate()
	root.add_child(main)
	await process_frame
	var t: Node = main.get_node("TerrainGround")
	var mesh_node: MeshInstance3D = t.get_node("TerrainMesh")
	var col_node: CollisionShape3D = t.get_node("TerrainCollision")
	var nav_node: NavigationRegion3D = t.get_node("TerrainNavigation")
	var faces: PackedVector3Array = t.built_mesh.get_faces()
	var col_faces: PackedVector3Array = col_node.shape.get_faces()
	var h_center: float = t.height_at(0.0, 0.0)
	var h_far: float = t.height_at(28.0, 28.0)
	var summary: Dictionary = t.scatter_summary()
	var rock_pts: PackedVector3Array = t.scatter_points("rock", 32)
	var nav_ok: bool = nav_node.navigation_mesh.get_polygon_count() > 0
	print("TRIADIA_TERRAIN_CHECK|tris=%d|faces=%d|colfaces=%d|navpolys=%d|navok=%s|hcenter=%.3f|hfar=%.3f|grass=%d|rock=%d|pts=%d|mesh=%s" % [t.mesh_triangle_count, faces.size() / 3, col_faces.size() / 3, t.nav_polygon_count, str(nav_ok), h_center, h_far, summary["grass"], summary["rock"], rock_pts.size(), str(mesh_node.mesh != null)])
	quit(0)
"#
    );
    fs::write(&script_path, script).unwrap();
    let run = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--script")
        .arg(&script_path)
        .output()
        .unwrap();
    let run_out = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!("--- terrain godot run ---\n{run_out}");
    assert!(run.status.success(), "godot terrain run failed: {run_out}");
    assert!(
        !run_out.contains("SCRIPT ERROR") && !run_out.contains("ERROR:"),
        "godot terrain run errors: {run_out}"
    );
    let line = run_out
        .lines()
        .find(|l| l.starts_with("TRIADIA_TERRAIN_CHECK|"))
        .unwrap_or_else(|| panic!("missing check line: {run_out}"));
    let tri = |key: &str| -> u64 {
        line.split('|')
            .find_map(|p| p.strip_prefix(&format!("{key}=")))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    let faces = tri("faces");
    let colfaces = tri("colfaces");
    assert_eq!(
        faces, expected_tris,
        "mesh triangle count matches mapping: {line}"
    );
    assert_eq!(
        colfaces, faces,
        "collision faces must match visual mesh exactly: {line}"
    );
    assert!(tri("navpolys") > 0, "navigation polygons generated: {line}");
    assert!(line.contains("|navok=true|"), "{line}");
    let hcenter: f64 = line
        .split('|')
        .find_map(|p| p.strip_prefix("hcenter="))
        .and_then(|v| v.parse().ok())
        .unwrap();
    let hfar: f64 = line
        .split('|')
        .find_map(|p| p.strip_prefix("hfar="))
        .and_then(|v| v.parse().ok())
        .unwrap();
    let expected_center = project.scenes[0]
        .terrain
        .as_ref()
        .unwrap()
        .height_at(0.0, 0.0);
    assert!(
        (hcenter - expected_center).abs() < 0.05,
        "Godot height matches IR: {hcenter} vs {expected_center}"
    );
    assert!(
        hcenter > 1.0 && hfar.abs() < 0.2,
        "sculpted centre, flat far: {line}"
    );
    assert!(tri("rock") > 0, "painted rock drives scatter hook: {line}");
    assert!(tri("pts") > 0, "{line}");
    assert!(line.contains("|mesh=true"), "{line}");
    assert_eq!(report.main_scene, scene_res);
    let _ = fs::remove_dir_all(&dir);
}
