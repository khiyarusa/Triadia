use codegen::generate_project;
use ir::characters::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s21-test-{tag}-{}-{}",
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

fn characters_project(dir: &Path) -> Project {
    let mut p = ir::slice_project("proj-s21-codegen", "شخصیت‌ها", "Character codegen");
    p.settings.preset = Preset::Weak;
    ensure_outfit_prefabs(&mut p);
    let mut hero = default_character("char-hero", "node-hero", "قهرمان", "Hero", "hero");
    hero.outfit_style = "guard".into();
    hero.outfit_prefab_id = "outfit-guard".into();
    hero.expression = "happy".into();
    refit_procedural(&mut hero);
    p.scenes[0]
        .nodes
        .push(character_scene_node(&hero, [2.0, 0.95, 5.0]));
    p.scenes[0].root_node_ids.push(hero.node_id.clone());
    p.scenes[0].nodes.push(outfit_instance_node(&hero));
    p.characters.characters.push(hero);

    fs::create_dir_all(dir.join("assets")).unwrap();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../asset-pipeline/fixtures/rigged_anim.gltf");
    fs::copy(&fixture, dir.join("assets/rig.gltf")).unwrap();
    p.assets.push(AssetRef {
        id: "asset-rig".into(),
        hash: "a".repeat(64),
        kind: AssetKind::Model,
        path: "assets/rig.gltf".into(),
        source_url: "https://example.invalid/fixtures/rigged_anim.gltf".into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        author: "Triadia test corpus".into(),
        retrieved_at: "2026-12-26".into(),
        original_name: "rigged_anim.gltf".into(),
        optimized_variants: Vec::new(),
    });
    let mut imported = default_character("char-imp", "node-imp", "واردشده", "Imported", "hero");
    imported.kind = "imported".into();
    imported.source_asset_id = Some("asset-rig".into());
    imported.outfit_style = String::new();
    imported.outfit_prefab_id = String::new();
    imported.capsule = fit_capsule(1.0, 0.42);
    imported.measurements = CharacterMeasurements {
        height_m: 1.0,
        triangles: 1,
        bones: 2,
        weights_normalized: true,
        facing_deg: 180.0,
        scale_factor: 1.0,
        test_animation: true,
        weighted_vertices: 3,
    };
    let tpl = builtin_rig_templates().into_iter().next().unwrap();
    p.characters.rig_profiles.push(tpl);
    imported.rig_profile_id = "mixamo_to_godot".into();
    p.scenes[0]
        .nodes
        .push(character_scene_node(&imported, [5.0, 0.5, 5.0]));
    p.scenes[0].root_node_ids.push(imported.node_id.clone());
    p.characters.characters.push(imported);
    p
}

#[test]
fn character_codegen_is_deterministic_and_instances_imported_model() {
    let dir = temp_dir("det");
    let project = characters_project(&dir);
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, Some(&dir), &a, None).unwrap();
    let r2 = generate_project(&project, Some(&dir), &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1
        .files
        .contains(&"scripts/character_runtime.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("CharacterRuntime=\"*res://scripts/character_runtime.gd\""));
    let tscn = fs::read_to_string(
        a.join("scenes").join(
            r1.main_scene
                .trim_start_matches("res://scenes/")
                .trim_end_matches(".tscn")
                .to_string()
                + ".tscn",
        ),
    )
    .unwrap();
    // Imported model is instanced as PackedScene child and its proxy mesh is skipped.
    assert!(tscn.contains("instance=ExtResource("));
    assert!(tscn.contains("name=\"Model\""));
    assert!(tscn.contains("name=\"Outfit_"));
    // Deterministic bytes across runs.
    assert_eq!(
        fs::read(a.join("mapping.json")).unwrap(),
        fs::read(b.join("mapping.json")).unwrap()
    );
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(
        mapping["characters"]["characters"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(mapping["characters"]["maxBones"], 32);
    assert_eq!(mapping["characters"]["maxTriangles"], 6000);
    let rt = fs::read_to_string(a.join("scripts/character_runtime.gd")).unwrap();
    assert!(rt.contains("TRIADIA_CHARACTER:"));
    assert!(rt.contains("TRIADIA_CHARACTER_EXPRESSION:"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_character_runtime_markers_and_expression_stub() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 21");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = characters_project(&dir);
    let out = dir.join("godot");
    generate_project(&project, Some(&dir), &out, None).unwrap();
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
        .args(["--headless", "--path"])
        .arg(&out)
        .args(["--", "--character-test=1"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!("{text}");
    assert!(run.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("Parse Error"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_CHARACTER:node=node-hero:kind=procedural:preset=hero:outfit=guard:expression=happy"), "{text}");
    assert!(
        text.contains("TRIADIA_CHARACTER:node=node-imp:kind=imported"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_CHARACTER_BUDGET:preset=weak:node=node-hero"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_CHARACTER_EXPRESSION:node=node-hero:expression=surprised:stub=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_CHARACTER_TEST_BEGIN:characters=2"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_CHARACTER_TEST_DONE"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
