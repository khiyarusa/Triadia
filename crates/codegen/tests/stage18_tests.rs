use codegen::generate_project;
use ir::ai::*;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

static GODOT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s18-test-{tag}-{}-{}",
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

fn ai_project() -> Project {
    let mut p = ir::slice_project("proj-s18", "هوش", "AI codegen");
    p.settings.preset = Preset::Weak;
    p.ai.nav.baked_signature = ir::ai::navmesh_signature(&p, &p.scenes[0], &p.ai.nav);
    p.scenes[0].nodes.push(Node {
        id: "enemy-1".into(),
        parent_id: None,
        name: "Patrol enemy".into(),
        transform: Transform::at(0.0, 1.0, -2.0),
        kind: NodeKind::Enemy,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.4,
                    height: 1.7,
                },
            },
            Component::Collider {
                shape: "capsule".into(),
                size: [0.8, 1.7, 0.8],
                radius: 0.4,
                height: 1.7,
                trigger: false,
                layer: "Enemy".into(),
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["enemy".into()],
    });
    p.scenes[0].root_node_ids.push("enemy-1".into());
    let mut e = archetype_agent("chaser");
    e.id = "enemy-1".into();
    e.node_id = "enemy-1".into();
    e.senses.sight_radius = 20.0;
    e.senses.sight_cone_deg = 180.0;
    e.senses.hearing_radius = 12.0;
    e.patrol_points = vec![[-3.0, 0.0, -2.0], [3.0, 0.0, -2.0]];
    p.ai.enemies.push(e);
    p
}

#[test]
fn ai_codegen_is_deterministic_and_emits_nav_and_enemy_scripts() {
    let dir = temp_dir("det");
    let project = ai_project();
    let (a, b) = (dir.join("a"), dir.join("b"));
    let g = ir::ai::bake_walk_grid(&project, &project.scenes[0], &project.ai.nav);
    eprintln!(
        "grid {}x{} cell={} min=({},{}) walk={} start_cell={:?} target_cell={:?} reach={} p0_on={}",
        g.width,
        g.height,
        g.cell,
        g.min_x,
        g.min_z,
        g.walkable_cells(),
        g.cell_of([0.0, 1.0, -2.0]),
        g.cell_of([-3.0, 0.0, -2.0]),
        g.reachable([0.0, 1.0, -2.0], [-3.0, 0.0, -2.0]),
        g.point_on_navmesh([-3.0, 0.0, -2.0])
    );
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/enemy_ai.gd".to_string()));
    assert!(r1.files.contains(&"scripts/nav_baker.gd".to_string()));
    let pg = fs::read_to_string(a.join("project.godot")).unwrap();
    assert!(pg.contains("NavBaker=\"*res://scripts/nav_baker.gd\""));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["ai"]["enemies"][0]["id"], "enemy-1");
    assert_eq!(
        mapping["ai"]["bakedSignature"],
        mapping["ai"]["navSignature"]
    );
    let nav = fs::read_to_string(a.join("scripts/nav_baker.gd")).unwrap();
    assert!(nav.contains("NavigationServer3D.bake_from_source_geometry_data"));
    assert!(nav.contains("TRIADIA_NAV_BAKED"));
    let enemy = fs::read_to_string(a.join("scripts/enemy_ai.gd")).unwrap();
    assert!(enemy.contains("TRIADIA_AI_STATE"));
    assert!(enemy.contains("TRIADIA_AI_STUCK_RECOVERED"));
    assert!(enemy.contains("map_get_path"));
    assert!(enemy.contains("--ai-debug"));
    let sf = r1
        .files
        .iter()
        .find(|f| f.starts_with("scenes/") && f.ends_with(".tscn"))
        .unwrap();
    let tscn = fs::read_to_string(a.join(sf)).unwrap();
    assert!(tscn.contains("script_enemy_ai"));
    assert!(tscn.contains("sight_cone_deg = 180"));
    assert!(tscn.contains("patrol_points = [Vector3(-3, 0, -2), Vector3(3, 0, -2)]"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_godot_bakes_navmesh_paths_and_enemy_state_cycle() {
    let _godot_guard = GODOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 18");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = ai_project();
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
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("mapping.json")).unwrap()).unwrap();
    let scene_res = mapping["scenes"][0]["file"].as_str().unwrap().to_string();
    let enemy_path = mapping["entities"]["enemy-1"]["nodePath"]
        .as_str()
        .unwrap()
        .trim_start_matches("Main/")
        .to_string();
    let check = out.join("check_ai.gd");
    fs::write(
        &check,
        format!(
            r#"extends SceneTree
func _initialize() -> void:
	_run.call_deferred()
func _run() -> void:
	var packed: PackedScene = load("{scene_res}") as PackedScene
	var main: Node = packed.instantiate()
	root.add_child(main)
	var nb_script: Script = load("res://scripts/nav_baker.gd") as Script
	var nb: Node = nb_script.new()
	nb.name = "NavBaker"
	root.add_child(nb)
	for i in range(40):
		await physics_frame
	var polys: int = int(nb.get("baked_polygons"))
	var map: RID = main.get_world_3d().navigation_map
	var path: PackedVector3Array = NavigationServer3D.map_get_path(map, Vector3(-3.0, 0.0, -2.0), Vector3(3.0, 0.0, -2.0), true)
	print("TRIADIA_TEST_NAV:polys=%d:path=%d" % [polys, path.size()])
	var enemy: Node = main.get_node_or_null("{enemy_path}")
	var player: Node3D = get_first_node_in_group("player") as Node3D
	var states: Array = []
	if player != null and enemy != null:
		player.global_position = enemy.global_position + Vector3(0.0, 0.0, -2.0)
	for i in range(120):
		await physics_frame
		if enemy != null and enemy.has_method("get_alert_state"):
			var s: String = str(enemy.call("get_alert_state"))
			if states.is_empty() or states[states.size() - 1] != s:
				states.append(s)
	if player != null:
		player.global_position = Vector3(20.0, 1.0, 20.0)
	for i in range(700):
		await physics_frame
		if enemy != null and enemy.has_method("get_alert_state"):
			var s2: String = str(enemy.call("get_alert_state"))
			if states.is_empty() or states[states.size() - 1] != s2:
				states.append(s2)
	print("TRIADIA_TEST_AI:states=%s:enemy=%s" % [",".join(states), str(enemy != null)])
	quit(0)
"#
        ),
    )
    .unwrap();
    let run = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-run"))
        .args(["--headless", "--path"])
        .arg(&out)
        .args(["--script"])
        .arg(&check)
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
    assert!(text.contains("TRIADIA_NAV_BAKED:polygons="), "{text}");
    let nav_line = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_TEST_NAV:"))
        .expect("nav line");
    let polys: usize = nav_line
        .split("polys=")
        .nth(1)
        .and_then(|s| s.split(':').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let path_len: usize = nav_line
        .rsplit("path=")
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    assert!(polys > 0, "navmesh baked no polygons: {text}");
    assert!(
        path_len >= 2,
        "no navmesh path between patrol points: {text}"
    );
    let ai_line = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_TEST_AI:"))
        .expect("ai line");
    assert!(
        ai_line.contains("combat"),
        "state did not reach combat: {ai_line}"
    );
    assert!(
        ai_line.contains("returning") || ai_line.contains("idle"),
        "enemy did not lose player: {ai_line}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ai_difficulty_vars_and_sentence_cards_tune_scene_props() {
    let dir = temp_dir("tune");
    let mut p = ai_project();
    p.settings.preset = Preset::Balanced;
    p.ai.difficulty.reaction_secs = 0.9;
    p.ai.difficulty.accuracy = 0.55;
    p.ai.difficulty.damage_multiplier = 1.75;
    let mut slots = std::collections::BTreeMap::new();
    slots.insert("who".into(), serde_json::json!("enemy-1"));
    slots.insert("sight".into(), serde_json::json!(27.0));
    slots.insert("speed".into(), serde_json::json!(1.3));
    slots.insert("chase_speed".into(), serde_json::json!(6.4));
    let behavior =
        ir::sentences::build_sentence_behavior(&p, "enemy_chaser", &slots, "s18").unwrap();
    p.behaviors.push(behavior);
    let out = dir.join("godot");
    generate_project(&p, None, &out, None).unwrap();
    let gs = fs::read_to_string(out.join("scripts/game_state.gd")).unwrap();
    assert!(gs.contains("\"ai_reaction_time\": 0.9"), "{gs}");
    assert!(gs.contains("\"ai_accuracy\": 0.55"), "{gs}");
    assert!(gs.contains("\"ai_damage\": 1.75"), "{gs}");
    let enemy = fs::read_to_string(out.join("scripts/enemy_ai.gd")).unwrap();
    assert!(
        enemy.contains("ai_reaction_time")
            && enemy.contains("ai_accuracy")
            && enemy.contains("ai_damage")
    );
    assert!(enemy.contains("func apply_tuning"));
    let tscn_file = fs::read_dir(out.join("scenes"))
        .unwrap()
        .flatten()
        .find(|e| e.path().extension().and_then(|x| x.to_str()) == Some("tscn"))
        .unwrap()
        .path();
    let tscn = fs::read_to_string(tscn_file).unwrap();
    assert!(tscn.contains("archetype = \"chaser\""), "{tscn}");
    assert!(tscn.contains("sight_radius = 27"), "{tscn}");
    assert!(tscn.contains("move_speed = 1.3"), "{tscn}");
    assert!(tscn.contains("chase_speed = 6.4"), "{tscn}");
    // Determinism across repeated generation.
    let out2 = dir.join("godot2");
    let r1 = generate_project(&p, None, &out2, None).unwrap();
    let r2 = generate_project(&p, None, &dir.join("godot3"), None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    let _ = fs::remove_dir_all(&dir);
}

fn soak_project() -> Project {
    let mut p = ir::slice_project("proj-s18-soak", "پایداری", "AI soak");
    p.settings.preset = Preset::Balanced;
    for i in 0..20 {
        let idx = i as f64;
        let x = -12.0 + (idx % 5.0) * 6.0;
        let z = -8.0 + (idx / 5.0).floor() * 4.0;
        let id = format!("soak-enemy-{i:02}");
        p.scenes[0].nodes.push(Node {
            id: id.clone(),
            parent_id: None,
            name: format!("Soak enemy {i}"),
            transform: Transform::at(x, 0.05, z),
            kind: NodeKind::Enemy,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Capsule {
                        radius: 0.4,
                        height: 1.7,
                    },
                },
                Component::Collider {
                    shape: "capsule".into(),
                    size: [0.8, 1.7, 0.8],
                    radius: 0.4,
                    height: 1.7,
                    trigger: false,
                    layer: "Enemy".into(),
                },
            ],
            visible: true,
            locked: false,
            tags: vec!["enemy".into()],
        });
        p.scenes[0].root_node_ids.push(id.clone());
        let mut e = archetype_agent(if i % 4 == 0 { "guard" } else { "patroller" });
        e.id = id.clone();
        e.node_id = id;
        e.patrol_points = vec![[x - 2.0, 0.0, z], [x + 2.0, 0.0, z]];
        p.ai.enemies.push(e);
    }
    p.ai.nav.baked_signature = ir::ai::navmesh_signature(&p, &p.scenes[0], &p.ai.nav);
    p
}

#[test]
fn headless_godot_twenty_enemy_soak_and_demo_sequence() {
    let _godot_guard = GODOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 18 soak");
        }
        return;
    };
    let dir = temp_dir("soak");
    let project = soak_project();
    let issues = ir::validate_project(&project);
    assert!(!ir::has_errors(&issues), "{issues:#?}");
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
        .env("XDG_DATA_HOME", dir.join("xdg-soak"))
        .args(["--headless", "--path"])
        .arg(&out)
        .args(["--", "--ai-soak=12", "--ai-soak-speed=12", "--ai-debug=1"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("ERROR:"),
        "{text}"
    );
    let soak_line = text
        .lines()
        .find(|l| l.starts_with("TRIADIA_AI_SOAK:"))
        .unwrap_or_else(|| panic!("no soak line: {text}"));
    assert!(soak_line.contains("enemies=20"), "{soak_line}");
    assert!(soak_line.contains("stuck=0"), "{soak_line}");
    assert!(soak_line.contains("seconds=12."), "{soak_line}");
    assert!(text.contains("TRIADIA_AI_SOAK_OK:true"), "{text}");
    assert!(text.contains("TRIADIA_NAV_BAKED:polygons="), "{text}");
    // Demo sequence with accelerated time still shows patrol->suspicious->combat->lose.
    let demo = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-demo"))
        .args(["--headless", "--path"])
        .arg(&out)
        .args(["--", "--ai-demo=sequence", "--ai-demo-speed=8"])
        .output()
        .unwrap();
    let dtext = format!(
        "{}{}",
        String::from_utf8_lossy(&demo.stdout),
        String::from_utf8_lossy(&demo.stderr)
    );
    assert!(demo.status.success(), "{dtext}");
    assert!(!dtext.contains("SCRIPT ERROR"), "{dtext}");
    assert!(dtext.contains("TRIADIA_AI_STATE:"), "{dtext}");
    assert!(dtext.contains("->combat"), "{dtext}");
    assert!(dtext.contains("combat->returning"), "{dtext}");
    let _ = fs::remove_dir_all(&dir);
}
