use codegen::generate_project;
use ir::types::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s11-test-{tag}-{}-{}",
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

fn box_node(id: &str, pos: [f64; 3], color: &str) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: id.into(),
        transform: Transform {
            position: pos,
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [1.0, 1.0, 1.0],
                },
            },
            Component::Material {
                color: color.into(),
                roughness: 0.6,
                metalness: 0.1,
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
    }
}

fn prefab_project() -> Project {
    let mut p = ir::blank_project("proj-prefab-cg", "پیش‌ساز", "Prefab codegen");
    let scene_id = p.scenes[0].id.clone();
    p.prefabs.push(PrefabDef {
        id: "prefab-post".into(),
        name_fa: "ستون".into(),
        name_en: "Post".into(),
        nodes: vec![
            box_node("post", [0.0, 0.5, 0.0], "#7ec8e3"),
            Node {
                id: "cap".into(),
                parent_id: Some("post".into()),
                name: "Cap".into(),
                transform: Transform::at(0.0, 1.1, 0.0),
                kind: NodeKind::Prop,
                components: vec![
                    Component::Mesh {
                        shape: MeshShape::Sphere { radius: 0.3 },
                    },
                    Component::Material {
                        color: "#ffd166".into(),
                        roughness: 0.4,
                        metalness: 0.2,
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
            },
        ],
    });
    for (i, x) in [0.0f64, 4.0].into_iter().enumerate() {
        let id = format!("inst-{}", i + 1);
        let overrides = if i == 1 {
            vec![PrefabOverride {
                node_id: "post".into(),
                field: "material.color".into(),
                value: serde_json::json!("#ff0000"),
            }]
        } else {
            vec![]
        };
        p.scenes[0].nodes.push(Node {
            id: id.clone(),
            parent_id: None,
            name: format!("Post {i}"),
            transform: Transform {
                position: [x, 0.0, 0.0],
                rotation_euler_deg: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
            },
            kind: NodeKind::Group,
            components: vec![Component::PrefabInstance {
                prefab_id: "prefab-post".into(),
                overrides,
            }],
            visible: true,
            locked: false,
            tags: vec![],
        });
        p.scenes[0].root_node_ids.push(id);
    }
    let _ = scene_id;
    p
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

#[test]
fn prefab_codegen_is_deterministic_and_equals_expanded_entities() {
    let dir = temp_dir("prefab");
    let project = prefab_project();
    let out1 = dir.join("a");
    let out2 = dir.join("b");
    let r1 = generate_project(&project, None, &out1, None).unwrap();
    let r2 = generate_project(&project, None, &out2, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&out1), read_tree(&out2));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out1.join("mapping.json")).unwrap()).unwrap();
    let entities = mapping["entities"].as_object().unwrap();
    for id in [
        "inst-1",
        "inst-1:post",
        "inst-1:cap",
        "inst-2",
        "inst-2:post",
        "inst-2:cap",
    ] {
        assert!(
            entities.contains_key(id),
            "mapping missing expanded entity {id}"
        );
    }
    let tscn = fs::read_to_string(
        out1.join(
            r1.files
                .iter()
                .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
                .unwrap(),
        ),
    )
    .unwrap();
    assert!(
        tscn.contains("Color(0.494118, 0.784314, 0.890196, 1)"),
        "base prefab colour in scene"
    );
    assert!(
        tscn.contains("Color(1, 0, 0, 1)"),
        "override colour in scene"
    );
    assert_eq!(tscn.matches("type=\"MeshInstance3D\"").count(), 4);
    assert_eq!(tscn.matches("BoxMesh").count(), 2, "one per instance");
    assert_eq!(
        tscn.matches("SphereMesh").count(),
        2,
        "one cap per instance"
    );

    // Reference project: expanded nodes as plain entities (no prefab defs).
    let mut reference = project.clone();
    reference.prefabs.clear();
    reference.scenes[0].nodes = ir::level::expand_scene_nodes(&project, &project.scenes[0])
        .unwrap()
        .into_iter()
        .map(|mut n| {
            n.components
                .retain(|c| !matches!(c, Component::PrefabInstance { .. }));
            n
        })
        .collect();
    reference.scenes[0].root_node_ids = reference.scenes[0]
        .nodes
        .iter()
        .filter(|n| n.parent_id.is_none())
        .map(|n| n.id.clone())
        .collect();
    let out_ref = dir.join("ref");
    let r_ref = generate_project(&reference, None, &out_ref, None).unwrap();
    let scene_file = r1
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap();
    let ref_scene = r_ref
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap();
    assert_eq!(
        fs::read(out1.join(scene_file)).unwrap(),
        fs::read(out_ref.join(ref_scene)).unwrap(),
        "prefab instance generates identical scene to expanded entities"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn prefab_scene_instantiates_in_godot_headless() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot binary required for stage 11 prefab validation but not found");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = prefab_project();
    let out = dir.join("godot");
    generate_project(&project, None, &out, None).unwrap();
    let import = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(import.status.success());
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("mapping.json")).unwrap()).unwrap();
    let scene_res = mapping["scenes"][0]["file"].as_str().unwrap().to_string();
    let post_path = mapping["entities"]["inst-2:post"]["nodePath"]
        .as_str()
        .unwrap()
        .trim_start_matches("Main/")
        .to_string();
    let cap_path = mapping["entities"]["inst-2:cap"]["nodePath"]
        .as_str()
        .unwrap()
        .trim_start_matches("Main/")
        .to_string();
    let script = out.join("check_prefab.gd");
    fs::write(
        &script,
        format!(
            r#"extends SceneTree
func _initialize() -> void:
	_run.call_deferred()
func _run() -> void:
	var packed: PackedScene = load("{scene_res}")
	var main: Node = packed.instantiate()
	root.add_child(main)
	await process_frame
	var post2: Node = main.get_node("{post_path}")
	var cap2: Node = main.get_node("{cap_path}")
	print("TRIADIA_PREFAB_CHECK|nodes=%d|post2=%s|cap2=%s" % [main.get_child_count(), str(post2 != null), str(cap2 != null)])
	quit(0)
"#
        ),
    )
    .unwrap();
    let run = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--script")
        .arg(&script)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!("{text}");
    assert!(run.status.success(), "godot prefab run failed: {text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("ERROR:"),
        "godot prefab errors: {text}"
    );
    assert!(text.contains("TRIADIA_PREFAB_CHECK|nodes="), "{text}");
    assert!(text.contains("|post2=true|cap2=true"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
