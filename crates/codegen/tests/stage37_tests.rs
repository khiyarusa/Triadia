use codegen::generate_project;
use ir::profiler::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s37-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn stage37_instancing_fix_tags_compile_to_multimesh_mapping() {
    let dir = temp_dir("inst");
    let mut p = ir::slice_project("proj-s37-codegen", "پروفایلر", "Profiler codegen");
    for i in 0..3 {
        p.scenes[0].root_node_ids.push(format!("rep-{i}"));
        p.scenes[0].nodes.push(Node {
            id: format!("rep-{i}"),
            parent_id: None,
            name: format!("Repeat {i}"),
            transform: Transform {
                position: [i as f64, 0.5, 0.0],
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
                    color: "#4dd4c6".into(),
                    roughness: 0.7,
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
        });
    }
    let report = analyze_profiler(&p, None, None, None).unwrap();
    let inst = report
        .fixes
        .iter()
        .find(|f| f.kind == "instancing")
        .expect("instancing fix");
    let tag = inst.commands[0]["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .find(|t| t.starts_with("instanced:"))
        .unwrap();
    for n in &mut p.scenes[0].nodes {
        if inst.node_ids.contains(&n.id) {
            n.tags.push(tag.clone());
        }
    }
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&p, None, &a, None).unwrap();
    let r2 = generate_project(&p, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/procgen_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("ProcGenRuntime=\"*res://scripts/procgen_runtime.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    let groups = mapping["procgen"]["groups"].as_array().unwrap();
    assert!(groups.iter().any(
        |g| g["id"].as_str().unwrap() == tag && g["transforms"].as_array().unwrap().len() == 3
    ));
    let scene_file = r1.files.iter().find(|f| f.ends_with(".tscn")).unwrap();
    let scene = fs::read_to_string(a.join(scene_file)).unwrap();
    assert!(scene.contains("visible = false"));
    let _ = fs::remove_dir_all(&dir);
}
