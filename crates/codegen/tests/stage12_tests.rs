use codegen::generate_project;
use ir::materials::*;
use ir::types::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s12-test-{tag}-{}-{}",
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

fn material_project(dir: &Path) -> Project {
    let mut p = ir::blank_project("proj-mat-cg", "متریال", "Material codegen");
    fs::create_dir_all(dir.join("assets")).unwrap();
    let slots = [
        ("tex-albedo", "a.png"),
        ("tex-normal", "n.png"),
        ("tex-rough", "r.png"),
        ("tex-metal", "m.png"),
        ("tex-ao", "o.png"),
        ("tex-height", "h.png"),
    ];
    for (id, file) in slots {
        let rel = format!("assets/{file}");
        fs::write(
            dir.join(&rel),
            include_bytes!("../../asset-pipeline/fixtures/material_set/albedo.png"),
        )
        .unwrap();
        p.assets.push(AssetRef {
            id: id.into(),
            hash: "a".repeat(64),
            kind: AssetKind::Texture,
            path: rel,
            source_url: "https://example.invalid/tex.png".into(),
            licence: "CC0".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            author: "Tester".into(),
            retrieved_at: "2026-12-27".into(),
            original_name: file.into(),
            optimized_variants: vec![],
        });
    }
    let mut params = preset_params("metal").unwrap();
    params.color = "#b0b8c4".into();
    params.roughness = 0.33;
    params.metalness = 0.92;
    params.texture_asset_id = Some("tex-albedo".into());
    params.normal_texture_asset_id = Some("tex-normal".into());
    params.roughness_texture_asset_id = Some("tex-rough".into());
    params.metallic_texture_asset_id = Some("tex-metal".into());
    params.ao_texture_asset_id = Some("tex-ao".into());
    params.height_texture_asset_id = Some("tex-height".into());
    params.parallax_depth = 0.02;
    params.uv_scale = 2.5;
    params.uv_offset = [0.25, 0.5];
    params.triplanar = true;
    params.toon = true;
    params.outline = true;
    params.outline_color = "#112233".into();
    let mut node = Node {
        id: "board".into(),
        parent_id: None,
        name: "Board".into(),
        transform: Transform::at(0.0, 0.5, 0.0),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 0.5 },
            },
            Component::Material {
                color: "#000000".into(),
                roughness: 0.0,
                metalness: 0.0,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec![],
    };
    apply_params_to_node(&mut node, &params, None, None, None).unwrap();
    p.scenes[0].nodes.push(node);
    p.scenes[0].root_node_ids.push("board".into());
    p
}

#[test]
fn pbr_material_codegen_maps_properties_and_is_deterministic() {
    let dir = temp_dir("pbr");
    let proj_dir = dir.join("project");
    let out1 = dir.join("a");
    let out2 = dir.join("b");
    let project = material_project(&proj_dir);
    let r1 = generate_project(&project, Some(&proj_dir), &out1, None).unwrap();
    let r2 = generate_project(&project, Some(&proj_dir), &out2, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&out1), read_tree(&out2));
    let scene = r1
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap();
    let tscn = fs::read_to_string(out1.join(scene)).unwrap();
    for expected in [
        "albedo_color = Color(0.690196, 0.721569, 0.768627, 1)",
        "roughness = 0.33",
        "metallic = 0.92",
        "uv1_scale = Vector3(2.5, 2.5, 1)",
        "uv1_offset = Vector3(0.25, 0.5, 0)",
        "uv1_triplanar = true",
        "diffuse_mode = 3",
        "normal_enabled = true",
        "normal_texture = ExtResource(",
        "roughness_texture = ExtResource(",
        "metallic_texture = ExtResource(",
        "ao_enabled = true",
        "ao_texture = ExtResource(",
        "heightmap_enabled = true",
        "heightmap_scale = 0.02",
        "heightmap_texture = ExtResource(",
        "next_pass = SubResource(",
        "SubResource(\"Outline_",
    ] {
        assert!(
            tscn.contains(expected),
            "missing {expected} in material tscn"
        );
    }
    assert!(
        tscn.contains("Color(0.066667, 0.133333, 0.2, 1)"),
        "outline colour"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn material_scene_imports_and_loads_in_godot_headless() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot binary required for stage 12 material validation");
        }
        return;
    };
    let dir = temp_dir("godot");
    let proj_dir = dir.join("project");
    let out = dir.join("godot");
    let project = material_project(&proj_dir);
    generate_project(&project, Some(&proj_dir), &out, None).unwrap();
    let import = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&import.stdout),
        String::from_utf8_lossy(&import.stderr)
    );
    assert!(import.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("ERROR:"),
        "{text}"
    );
    // Load the material resource via scene instantiation and check exact params.
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("mapping.json")).unwrap()).unwrap();
    let scene_res = mapping["scenes"][0]["file"].as_str().unwrap().to_string();
    let script = out.join("check_material.gd");
    fs::write(&script, format!(r#"extends SceneTree
func _initialize() -> void:
	_run.call_deferred()
func _run() -> void:
	var main: Node = (load("{scene_res}") as PackedScene).instantiate()
	root.add_child(main)
	await process_frame
	var mi: MeshInstance3D = main.get_node("{node_path}")
	var mat: StandardMaterial3D = mi.material_override as StandardMaterial3D
	print("TRIADIA_MATERIAL_CHECK|rough=%.3f|metal=%.3f|tri=%s|next=%s|height=%s" % [mat.roughness, mat.metallic, str(mat.uv1_triplanar), str(mat.next_pass != null), str(mat.heightmap_texture != null)])
	quit(0)
"#, node_path = mapping["entities"]["board"]["nodePath"].as_str().unwrap().trim_start_matches("Main/"))).unwrap();
    let run = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--script")
        .arg(&script)
        .output()
        .unwrap();
    let out_text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!("{out_text}");
    assert!(run.status.success(), "{out_text}");
    assert!(!out_text.contains("SCRIPT ERROR"), "{out_text}");
    assert!(
        out_text.contains(
            "TRIADIA_MATERIAL_CHECK|rough=0.330|metal=0.920|tri=true|next=true|height=true"
        ),
        "{out_text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
