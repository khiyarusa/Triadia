use codegen::generate_project;
use ir::lighting::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s13-test-{tag}-{}-{}",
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

fn lighting_project() -> Project {
    let mut p = ir::slice_project("proj-light-cg", "نور", "Lighting codegen");
    p.settings.preset = Preset::Weak;
    p.scenes[0].environment = mood_environment("sunset").unwrap();
    p.scenes[0].environment.day_night = Some(DayNightCycle {
        duration_secs: 80.0,
        start_hour: 17.0,
        ..DayNightCycle::default()
    });
    p.scenes[0].environment.fog_volumetric = true;
    p.scenes[0].environment.lightmap_mode = "voxelgi".into();
    p.scenes[0].environment.probes.push(LightProbe {
        id: "hall-probe".into(),
        kind: "omni".into(),
        position: [1.0, 2.5, -1.0],
        range: 9.0,
    });
    p.behaviors.push(BehaviorDef {
        id: "b-dawn".into(),
        target_node_id: p.scenes[0].nodes[0].id.clone(),
        card_kind: "day_night_hook".into(),
        params: std::collections::BTreeMap::from([("event".into(), serde_json::json!("dawn"))]),
        sentence_fa: "وقتی صبح شد".into(),
        sentence_en: "At dawn".into(),

        cards: Vec::new(),
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    });
    // Add LightExt to the Sun light node (first light node).
    if let Some(sun) = p.scenes[0]
        .nodes
        .iter_mut()
        .find(|n| n.kind == NodeKind::Light)
    {
        sun.components.push(Component::LightExt {
            cookie_asset_id: None,
            light_layer: 3,
            shadow_quality: "soft".into(),
            bake_mode: "dynamic".into(),
        });
    }
    p
}

#[test]
fn lighting_codegen_is_deterministic_and_maps_environment() {
    let dir = temp_dir("det");
    let project = lighting_project();
    let (o1, o2) = (dir.join("a"), dir.join("b"));
    let r1 = generate_project(&project, None, &o1, None).unwrap();
    let r2 = generate_project(&project, None, &o2, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&o1), read_tree(&o2));
    assert!(r1.files.contains(&"scripts/sky_cycle.gd".to_string()));
    let sf = r1
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap();
    let tscn = fs::read_to_string(o1.join(sf)).unwrap();
    for expected in [
        "script_sky_cycle",
        "tonemap_exposure = 1.05",
        "glow_enabled = true",
        "glow_intensity = 0.8",
        "fog_enabled = true",
        "volumetric_fog_enabled = true",
        "sdfgi_enabled = true",
        "cycle_enabled = true",
        "cycle_duration = 80",
        "hook_dawn = true",
        "stars = false",
        "LightProbe_hall_probe_0",
        "light_cull_mask = 4",
        "shadow_enabled = false",
        "BlobShadow",
        "name=\"VoxelGI\"",
    ] {
        assert!(tscn.contains(expected), "missing {expected}");
    }
    let sky = fs::read_to_string(o1.join("scripts/sky_cycle.gd")).unwrap();
    assert!(sky.contains("func sun_angles_at"));
    assert!(sky.contains("signal dawn"));
    assert!(sky.contains("TRIADIA_EVENT:dawn"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn lighting_script_matches_rust_sun_math_in_godot_headless() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 13");
        }
        return;
    };
    let dir = temp_dir("godot");
    let mut project = lighting_project();
    project.scenes[0].environment = mood_environment("night").unwrap();
    project.scenes[0].environment.day_night = None;
    let out = dir.join("godot");
    let report = generate_project(&project, None, &out, None).unwrap();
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
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("mapping.json")).unwrap()).unwrap();
    let scene_res = mapping["scenes"][0]["file"].as_str().unwrap().to_string();
    let hours = [0.0f64, 6.5, 12.0, 18.0, 22.0];
    let script = out.join("check_light.gd");
    let hours_gd = hours
        .iter()
        .map(|h| format!("{h}"))
        .collect::<Vec<_>>()
        .join(", ");
    fs::write(&script, format!(r#"extends SceneTree
func _initialize() -> void:
	_run.call_deferred()
func _run() -> void:
	var main: Node = (load("{scene_res}") as PackedScene).instantiate()
	root.add_child(main)
	await process_frame
	var we: WorldEnvironment = main.get_node("WorldEnvironment")
	var sun: DirectionalLight3D = we._sun
	var out: PackedStringArray = PackedStringArray()
	for h in [{hours_gd}]:
		var r: Vector3 = we.sun_angles_at(h)
		var e: float = we.energy_scale_at(h)
		var a: float = we.ambient_scale_at(h)
		out.append("%.3f,%.3f,%.3f,%.4f,%.4f" % [r.x, r.y, r.z, e, a])
	print("TRIADIA_LIGHT_CHECK|" + "|".join(out))
	print("TRIADIA_LIGHT_LIVE|%.3f,%.3f,%.3f|%.4f|%.4f" % [sun.rotation_degrees.x, sun.rotation_degrees.y, sun.rotation_degrees.z, sun.light_energy, we.environment.ambient_light_energy])
	quit(0)
"#)).unwrap();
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
    assert!(run.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("ERROR:"),
        "{text}"
    );
    let line = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_LIGHT_CHECK|"))
        .expect("check line");
    let parts: Vec<&str> = line
        .trim_start_matches("TRIADIA_LIGHT_CHECK|")
        .split('|')
        .collect();
    assert_eq!(parts.len(), hours.len());
    for (h, part) in hours.iter().zip(parts) {
        let vals: Vec<f64> = part.split(',').map(|v| v.parse().unwrap()).collect();
        let a = sun_angles(*h);
        assert!((vals[0] - a.rotation_deg[0]).abs() < 0.01);
        assert!((vals[1] - a.rotation_deg[1]).abs() < 0.01);
        assert!((vals[2] - a.rotation_deg[2]).abs() < 0.01);
        assert!((vals[3] - energy_scale(*h)).abs() < 0.01);
        assert!((vals[4] - ambient_scale(*h)).abs() < 0.01);
    }
    let live = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_LIGHT_LIVE|"))
        .expect("live line");
    let live_parts: Vec<&str> = live
        .trim_start_matches("TRIADIA_LIGHT_LIVE|")
        .split('|')
        .collect();
    let rot: Vec<f64> = live_parts[0]
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    let env = &project.scenes[0].environment;
    let exp = sun_angles(env.time_of_day).rotation_deg;
    assert!((rot[0] - exp[0]).abs() < 0.05);
    assert!((rot[1] - exp[1]).abs() < 0.05);
    let live_energy: f64 = live_parts[1].parse().unwrap();
    let live_ambient: f64 = live_parts[2].parse().unwrap();
    assert!(
        (live_energy - effective_sun_energy(env)).abs() < 0.05,
        "energy {live_energy} vs {}",
        effective_sun_energy(env)
    );
    assert!(
        (live_ambient - effective_ambient_energy(env)).abs() < 0.05,
        "ambient {live_ambient} vs {}",
        effective_ambient_energy(env)
    );
    assert!(
        live_ambient >= 0.3,
        "night weak ambient readable: {live_ambient}"
    );
    assert_eq!(report.main_scene, scene_res);
    let _ = fs::remove_dir_all(&dir);
}
