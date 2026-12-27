//! Stage 18 generated GDScript for enemy AI and deterministic navmesh baking.

use crate::gdscript::{escape_gd, GdScript};
use ir::types::{Component, NodeKind, Project, Scene, Transform};

fn fmt(v: f64) -> String {
    crate::godot::fmt_num(v)
}

fn xform_point(t: &Transform, p: [f64; 3]) -> [f64; 3] {
    let s = [p[0] * t.scale[0], p[1] * t.scale[1], p[2] * t.scale[2]];
    let m = ir::level::rotation_matrix(t.rotation_euler_deg);
    let r = [
        m[0][0] * s[0] + m[0][1] * s[1] + m[0][2] * s[2],
        m[1][0] * s[0] + m[1][1] * s[1] + m[1][2] * s[2],
        m[2][0] * s[0] + m[2][1] * s[1] + m[2][2] * s[2],
    ];
    [
        r[0] + t.position[0],
        r[1] + t.position[1],
        r[2] + t.position[2],
    ]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Static box collider triangles in world space (all six faces) so Godot's
/// Recast bake carves obstacles and follows rotated ramps/stairs. Dynamic and
/// kinematic props, characters, enemies, triggers and pickups are excluded.
fn static_nav_triangles(project: &Project, scene: &Scene) -> Vec<[[f64; 3]; 3]> {
    let expanded =
        ir::level::expand_scene_nodes(project, scene).unwrap_or_else(|_| scene.nodes.clone());
    let mut nodes: Vec<&ir::types::Node> = expanded.iter().collect();
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    let mut tris: Vec<[[f64; 3]; 3]> = Vec::new();
    for node in nodes {
        if !node.visible
            || matches!(
                node.kind,
                NodeKind::Trigger
                    | NodeKind::Character
                    | NodeKind::Enemy
                    | NodeKind::Collectible
                    | NodeKind::Spawn
                    | NodeKind::Checkpoint
            )
        {
            continue;
        }
        if let Some(Component::RigidBody { body_type, .. }) = node
            .components
            .iter()
            .find(|c| matches!(c, Component::RigidBody { .. }))
        {
            if body_type != "static" {
                continue;
            }
        }
        let Some((shape, size, radius, height)) = node.components.iter().find_map(|c| match c {
            Component::Collider {
                shape,
                size,
                radius,
                height,
                trigger: false,
                ..
            } => Some((shape.clone(), *size, *radius, *height)),
            _ => None,
        }) else {
            continue;
        };
        let local_size = match shape.as_str() {
            "capsule" | "cylinder" => [radius.abs() * 2.0, height.abs(), radius.abs() * 2.0],
            "sphere" => {
                let d = radius.abs() * 2.0;
                [d, d, d]
            }
            _ => [size[0].abs(), size[1].abs(), size[2].abs()],
        };
        if local_size.iter().any(|v| *v <= 0.001) {
            continue;
        }
        let world = ir::level::world_transform_of(&expanded, &node.id);
        let h = [
            local_size[0] * 0.5,
            local_size[1] * 0.5,
            local_size[2] * 0.5,
        ];
        let mut corners = [[0.0f64; 3]; 8];
        for (i, corner) in corners.iter_mut().enumerate() {
            let lx = if i & 1 == 0 { -h[0] } else { h[0] };
            let ly = if i & 2 == 0 { -h[1] } else { h[1] };
            let lz = if i & 4 == 0 { -h[2] } else { h[2] };
            *corner = xform_point(&world, [lx, ly, lz]);
        }
        let center = xform_point(&world, [0.0, 0.0, 0.0]);
        let faces: [[usize; 4]; 6] = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
        ];
        for idx in faces {
            let mut quad = [
                corners[idx[0]],
                corners[idx[1]],
                corners[idx[2]],
                corners[idx[3]],
            ];
            let face_center = [
                (quad[0][0] + quad[1][0] + quad[2][0] + quad[3][0]) * 0.25,
                (quad[0][1] + quad[1][1] + quad[2][1] + quad[3][1]) * 0.25,
                (quad[0][2] + quad[1][2] + quad[2][2] + quad[3][2]) * 0.25,
            ];
            let normal = cross(sub(quad[1], quad[0]), sub(quad[2], quad[0]));
            if dot(normal, sub(face_center, center)) < 0.0 {
                quad.swap(1, 3);
            }
            tris.push([quad[0], quad[1], quad[2]]);
            tris.push([quad[0], quad[2], quad[3]]);
        }
    }
    tris
}

pub fn nav_baker_script(project: &Project) -> String {
    let scene = project.scenes.first();
    let nav = project.ai.nav.clone();
    let mut g = GdScript::new();
    g.line("extends Node");
    g.blank();
    g.line(format!(
        "const NAV_SIGNATURE: String = \"{}\"",
        escape_gd(
            &scene
                .map(|s| ir::ai::navmesh_signature(project, s, &nav))
                .unwrap_or_default()
        )
    ));
    g.line(format!(
        "const ENEMY_BUDGET: int = {}",
        ir::ai::enemy_budget(project.settings.preset)
    ));
    g.line("const NAV_TRIS: Array = [");
    g.indent += 1;
    if let Some(scene) = scene {
        for tri in static_nav_triangles(project, scene) {
            g.line(format!(
                "[Vector3({}, {}, {}), Vector3({}, {}, {}), Vector3({}, {}, {})],",
                fmt(tri[0][0]),
                fmt(tri[0][1]),
                fmt(tri[0][2]),
                fmt(tri[1][0]),
                fmt(tri[1][1]),
                fmt(tri[1][2]),
                fmt(tri[2][0]),
                fmt(tri[2][1]),
                fmt(tri[2][2])
            ));
        }
    }
    g.indent -= 1;
    g.line("]");
    g.line(format!(
        "const AGENT_RADIUS: float = {}",
        fmt(nav.agent_radius)
    ));
    g.line(format!(
        "const AGENT_HEIGHT: float = {}",
        fmt(nav.agent_height)
    ));
    g.line(format!("const CELL_SIZE: float = {}", fmt(nav.cell_size)));
    g.line(format!(
        "const CELL_HEIGHT: float = {}",
        fmt(nav.cell_height)
    ));
    g.line(format!("const MAX_CLIMB: float = {}", fmt(nav.max_climb)));
    g.line(format!("const BAKE_ON_START: bool = {}", nav.bake_on_start));
    g.line("const OFFMESH_LINKS: Array = [");
    g.indent += 1;
    for link in &nav.off_mesh_links {
        g.line(format!(
            "[\"{}\", Vector3({}, {}, {}), Vector3({}, {}, {}), {}],",
            escape_gd(&link.id),
            fmt(link.from[0]),
            fmt(link.from[1]),
            fmt(link.from[2]),
            fmt(link.to[0]),
            fmt(link.to[1]),
            fmt(link.to[2]),
            link.bidirectional
        ));
    }
    g.indent -= 1;
    g.line("]");
    let mut out = g.finish();
    out.push_str(NAV_BAKER_BODY);
    out
}

const NAV_BAKER_BODY: &str = r#"var region: NavigationRegion3D
var nav_mesh: NavigationMesh
var baked_polygons: int = 0
var debug_enabled: bool = false
var _debug_label: Label = null
var _debug_accum: float = 0.0
var _soak_seconds: float = 0.0
var _soak_speed: float = 1.0
var _soak_elapsed: float = 0.0
var _soak_wall_start: int = 0
var _demo: bool = false
var _demo_quit: bool = false
var _demo_inited: bool = false
var _demo_time: float = 0.0
var _demo_phase: int = 0
var _demo_speed: float = 1.0

func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	add_to_group("nav_baker")
	for arg in OS.get_cmdline_user_args():
		if arg == "--ai-debug" or arg == "--ai-debug=1":
			debug_enabled = true
		elif arg.begins_with("--ai-soak="):
			_soak_seconds = maxf(0.0, float(arg.substr("--ai-soak=".length())))
		elif arg.begins_with("--ai-soak-speed="):
			_soak_speed = maxf(1.0, float(arg.substr("--ai-soak-speed=".length())))
		elif arg.begins_with("--ai-demo="):
			var dv: String = arg.substr("--ai-demo=".length())
			_demo = dv == "1" or dv == "sequence"
			_demo_quit = dv == "sequence"
		elif arg.begins_with("--ai-demo-speed="):
			_demo_speed = maxf(1.0, float(arg.substr("--ai-demo-speed=".length())))
	_soak_wall_start = Time.get_ticks_msec()
	if _soak_seconds > 0.0 and _soak_speed > 1.0:
		Engine.time_scale = _soak_speed
	elif _demo and _demo_speed > 1.0:
		Engine.time_scale = _demo_speed
	if BAKE_ON_START:
		call_deferred("_bake")

func _bake() -> void:
	var main: Node = get_tree().current_scene
	if main == null:
		main = get_tree().root
	nav_mesh = NavigationMesh.new()
	nav_mesh.agent_radius = AGENT_RADIUS
	nav_mesh.agent_height = AGENT_HEIGHT
	nav_mesh.cell_size = CELL_SIZE
	nav_mesh.cell_height = CELL_HEIGHT
	nav_mesh.agent_max_climb = MAX_CLIMB
	var src: NavigationMeshSourceGeometryData3D = NavigationMeshSourceGeometryData3D.new()
	var verts: PackedVector3Array = PackedVector3Array()
	for tri in NAV_TRIS:
		verts.append(tri[0])
		verts.append(tri[1])
		verts.append(tri[2])
	src.add_faces(verts, Transform3D.IDENTITY)
	NavigationServer3D.bake_from_source_geometry_data(nav_mesh, src)
	region = NavigationRegion3D.new()
	region.name = "TriadiaNav"
	region.navigation_mesh = nav_mesh
	main.add_child(region)
	baked_polygons = nav_mesh.get_polygon_count()
	for link in OFFMESH_LINKS:
		var m: NavigationLink3D = NavigationLink3D.new()
		m.name = "OffMeshLink_" + str(link[0])
		m.start_position = link[1]
		m.end_position = link[2]
		m.bidirectional = bool(link[3])
		m.enabled = true
		main.add_child(m)
	var enemy_count: int = get_tree().get_nodes_in_group("enemy_ai").size()
	if _soak_seconds > 0.0:
		var player: Node3D = get_tree().get_first_node_in_group("player") as Node3D
		if player != null:
			player.set_physics_process(false)
			player.global_position = Vector3(0.0, 80.0, 0.0)
	print("TRIADIA_NAV_BAKED:polygons=%d:signature=%s:links=%d:enemies=%d:budget=%d" % [baked_polygons, NAV_SIGNATURE, OFFMESH_LINKS.size(), enemy_count, ENEMY_BUDGET])
	if debug_enabled:
		_setup_debug_overlay(main)

func _setup_debug_overlay(main: Node) -> void:
	var im: ImmediateMesh = ImmediateMesh.new()
	var mat: StandardMaterial3D = StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.albedo_color = Color(0.2, 0.9, 0.45, 0.75)
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	var mv: PackedVector3Array = nav_mesh.get_vertices()
	im.surface_begin(Mesh.PRIMITIVE_LINES, mat)
	for pi in range(nav_mesh.get_polygon_count()):
		var poly: PackedInt32Array = nav_mesh.get_polygon(pi)
		for i in range(poly.size()):
			var a: Vector3 = mv[poly[i]] + Vector3(0.0, 0.07, 0.0)
			var b: Vector3 = mv[poly[(i + 1) % poly.size()]] + Vector3(0.0, 0.07, 0.0)
			im.surface_add_vertex(a)
			im.surface_add_vertex(b)
	im.surface_end()
	var mi: MeshInstance3D = MeshInstance3D.new()
	mi.name = "TriadiaNavDebug"
	mi.mesh = im
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	main.add_child(mi)
	var layer: CanvasLayer = CanvasLayer.new()
	layer.layer = 90
	add_child(layer)
	_debug_label = Label.new()
	_debug_label.position = Vector2(14, 10)
	_debug_label.add_theme_font_size_override("font_size", 16)
	_debug_label.add_theme_color_override("font_color", Color(1, 1, 1, 1))
	_debug_label.add_theme_color_override("font_outline_color", Color(0, 0, 0, 1))
	_debug_label.add_theme_constant_override("outline_size", 5)
	if ResourceLoader.exists("res://fonts/Vazirmatn-Regular.ttf"):
		var f: Font = load("res://fonts/Vazirmatn-Regular.ttf") as Font
		if f != null:
			_debug_label.add_theme_font_override("font", f)
	layer.add_child(_debug_label)
	_refresh_debug_label()

func _refresh_debug_label() -> void:
	if _debug_label == null:
		return
	var counts: Dictionary = {"idle": 0, "suspicious": 0, "combat": 0, "returning": 0}
	for e in get_tree().get_nodes_in_group("enemy_ai"):
		if e.has_method("get_alert_state"):
			var s: String = str(e.call("get_alert_state"))
			counts[s] = int(counts.get(s, 0)) + 1
	var fa: bool = TranslationServer.get_locale().to_lower().begins_with("fa")
	if fa:
		_debug_label.text = "دیباگ هوش مصنوعی — نقشهٔ مسیر: %d چندضلعی | گشت: %d | مشکوک: %d | نبرد: %d | برگشت: %d" % [baked_polygons, counts.get("idle", 0), counts.get("suspicious", 0), counts.get("combat", 0), counts.get("returning", 0)]
	else:
		_debug_label.text = "AI Debug — navmesh: %d polys | idle: %d | suspicious: %d | combat: %d | returning: %d" % [baked_polygons, counts.get("idle", 0), counts.get("suspicious", 0), counts.get("combat", 0), counts.get("returning", 0)]

func _physics_process(delta: float) -> void:
	if _soak_seconds > 0.0:
		_soak_elapsed += delta
		if _soak_elapsed >= _soak_seconds:
			_finish_soak()
			return
	if _demo:
		_run_demo(delta)
	if debug_enabled and _debug_label != null:
		_debug_accum += delta
		if _debug_accum >= 0.2:
			_debug_accum = 0.0
			_refresh_debug_label()

func _demo_first_enemy() -> Node3D:
	var best: Node3D = null
	var best_id: String = ""
	for e in get_tree().get_nodes_in_group("enemy_ai"):
		if e is Node3D:
			var eid: String = str(e.get("enemy_id")) if e.get("enemy_id") != null else str(e.name)
			if best == null or eid < best_id:
				best = e as Node3D
				best_id = eid
	return best

func _run_demo(delta: float) -> void:
	if not _demo_inited:
		var player: Node3D = get_tree().get_first_node_in_group("player") as Node3D
		var enemy: Node3D = _demo_first_enemy()
		if player == null or enemy == null or baked_polygons <= 0:
			return
		player.global_position = Vector3(18.0, 1.2, 18.0)
		_demo_inited = true
		_demo_time = 0.0
		_demo_phase = 0
		return
	_demo_time += delta
	if _demo_phase == 0 and _demo_time >= 1.0:
		_demo_phase = 1
		var e: Node3D = _demo_first_enemy()
		var p: Node3D = get_tree().get_first_node_in_group("player") as Node3D
		if e != null and p != null:
			var fwd: Vector3 = -e.global_transform.basis.z
			fwd.y = 0.0
			if fwd.length() < 0.01:
				fwd = Vector3(0, 0, -1)
			var spot: Vector3 = e.global_position + fwd.normalized() * 4.5
			p.global_position = Vector3(spot.x, 1.2, spot.z)
			print("TRIADIA_AI_DEMO:player_visible:%.2f" % _demo_time)
	elif _demo_phase == 1 and _demo_time >= 4.5:
		_demo_phase = 2
		var p2: Node3D = get_tree().get_first_node_in_group("player") as Node3D
		if p2 != null:
			p2.global_position = Vector3(18.0, 1.2, 18.0)
		print("TRIADIA_AI_DEMO:player_hidden:%.2f" % _demo_time)
	elif _demo_phase == 2 and _demo_time >= 12.5:
		_demo_phase = 3
		print("TRIADIA_AI_DEMO_END:true:%.2f" % _demo_time)
		if _demo_quit:
			get_tree().quit()

func _finish_soak() -> void:
	Engine.time_scale = 1.0
	var enemies: Array = get_tree().get_nodes_in_group("enemy_ai")
	var stuck: int = 0
	var recoveries: int = 0
	var moved: float = 0.0
	var states: Dictionary = {"idle": 0, "suspicious": 0, "combat": 0, "returning": 0}
	for e in enemies:
		if e.has_method("get_stuck_stats"):
			var st: Dictionary = e.call("get_stuck_stats")
			recoveries += int(st.get("recoveries", 0))
			if bool(st.get("permanentlyStuck", false)):
				stuck += 1
			moved += float(st.get("moved", 0.0))
		elif e.has_method("get_stuck_recoveries"):
			recoveries += int(e.call("get_stuck_recoveries"))
		var s: String = str(e.call("get_alert_state")) if e.has_method("get_alert_state") else "idle"
		states[s] = int(states.get(s, 0)) + 1
	var wall_ms: int = Time.get_ticks_msec() - _soak_wall_start
	print("TRIADIA_AI_SOAK:enemies=%d:seconds=%.1f:recoveries=%d:stuck=%d:moved=%.1f:wallMs=%d:budget=%d:states=%s" % [enemies.size(), _soak_elapsed, recoveries, stuck, moved, wall_ms, ENEMY_BUDGET, JSON.stringify(states)])
	print("TRIADIA_AI_SOAK_OK:%s" % ("true" if stuck == 0 and enemies.size() > 0 and enemies.size() <= ENEMY_BUDGET else "false"))
	get_tree().quit()
"#;

pub fn enemy_ai_script() -> String {
    let mut g = GdScript::new();
    g.line("extends Node3D");
    g.blank();
    g.line("@export var enemy_id: String = \"\"");
    g.line("@export var archetype: String = \"patroller\"");
    g.line("@export var move_speed: float = 2.0");
    g.line("@export var chase_speed: float = 3.6");
    g.line("@export var patrol_points: Array = []");
    g.line("@export var patrol_loop: bool = true");
    g.line("@export var patrol_wait_secs: float = 1.0");
    g.line("@export var sight_radius: float = 12.0");
    g.line("@export var sight_cone_deg: float = 70.0");
    g.line("@export var hearing_radius: float = 6.0");
    g.line("@export var memory_secs: float = 4.0");
    g.line("@export var reaction_secs: float = 0.45");
    g.line("@export var attack_range: float = 1.7");
    g.line("@export var attack_cooldown: float = 1.4");
    g.line("@export var damage: float = 10.0");
    g.line("@export var accuracy: float = 0.8");
    g.line("@export var lod_distance: float = 35.0");
    g.line("@export var separation_radius: float = 1.4");
    g.line("@export var path_update_secs: float = 0.35");
    g.line("@export var max_health: float = 100.0");
    g.line("@export var armor: float = 0.0");
    g.line("@export var damage_type: String = \"physical\"");
    g.line("@export var telegraph_secs: float = 0.35");
    g.line("@export var brain_csv: String = \"\"");
    g.blank();
    g.line("var alert_state: String = \"idle\"");
    g.line("var _start_pos: Vector3 = Vector3.ZERO");
    g.line("var _patrol_index: int = 0");
    g.line("var _patrol_dir: int = 1");
    g.line("var _wait_timer: float = 0.0");
    g.line("var _reaction_left: float = 0.0");
    g.line("var _memory_left: float = 0.0");
    g.line("var _attack_timer: float = 0.0");
    g.line("var _attack_flash: float = 0.0");
    g.line("var _attack_count: int = 0");
    g.line("var _telegraph_left: float = 0.0");
    g.line("var _telegraph_pending: bool = false");
    g.line("var _path: PackedVector3Array = PackedVector3Array()");
    g.line("var _path_i: int = 0");
    g.line("var _path_timer: float = 0.0");
    g.line("var _path_target: Vector3 = Vector3.ZERO");
    g.line("var _has_path_target: bool = false");
    g.line("var _last_seen: Vector3 = Vector3.ZERO");
    g.line("var _lod_acc: float = 0.0");
    g.line("var _stuck_timer: float = 0.0");
    g.line("var _stuck_recoveries: int = 0");
    g.line("var _consecutive_recoveries: int = 0");
    g.line("var _permanently_stuck: bool = false");
    g.line("var _moved_total: float = 0.0");
    g.line("var _moved_this_tick: bool = false");
    g.line("var _anim_state: String = \"idle\"");
    g.line("var _dbg_mesh: MeshInstance3D");
    g.line("var _dbg_label: Label3D");
    g.line("var _dbg_timer: float = 0.0");
    g.line("var _debug: bool = false");
    g.line("var _nav_avoid: NavigationAgent3D = null");
    g.line("var _safe_velocity: Vector3 = Vector3.ZERO");
    g.line("var _safe_age: int = 99");
    g.blank();
    g.line("func _ready() -> void:");
    g.indent += 1;
    g.line("add_to_group(\"enemy_ai\")");
    g.line("_start_pos = global_position");
    g.line("alert_state = \"idle\"");
    g.line("_reaction_left = _effective_reaction()");
    g.line("_setup_avoidance()");
    g.line("for arg in OS.get_cmdline_user_args():");
    g.line("\tif arg == \"--ai-debug\" or arg == \"--ai-debug=1\":");
    g.line("\t\t_debug = true");
    g.line("if _debug:");
    g.line("\t_setup_debug()");
    g.line("print(\"TRIADIA_AI_READY:%s:%s:%s\" % [enemy_id, archetype, alert_state])");
    g.indent -= 1;
    g.blank();
    g.line("func _setup_avoidance() -> void:");
    g.indent += 1;
    g.line("_nav_avoid = NavigationAgent3D.new()");
    g.line("_nav_avoid.name = \"EnemyAvoidance\"");
    g.line("_nav_avoid.avoidance_enabled = true");
    g.line("_nav_avoid.radius = 0.42");
    g.line("_nav_avoid.height = 1.7");
    g.line("_nav_avoid.max_speed = maxf(move_speed, chase_speed)");
    g.line("_nav_avoid.neighbor_distance = maxf(4.0, separation_radius * 3.0)");
    g.line("_nav_avoid.max_neighbors = 8");
    g.line("_nav_avoid.time_horizon_agents = 0.8");
    g.line("_nav_avoid.time_horizon_obstacles = 0.4");
    g.line("add_child(_nav_avoid)");
    g.line("_nav_avoid.velocity_computed.connect(_on_velocity_computed)");
    g.indent -= 1;
    g.blank();
    g.line("func _on_velocity_computed(safe_velocity: Vector3) -> void:");
    g.line("\t_safe_velocity = safe_velocity");
    g.line("\t_safe_age = 0");
    g.blank();
    g.line("func _difficulty(var_name: String, fallback: float) -> float:");
    g.indent += 1;
    g.line("var gs: Node = get_node_or_null(\"/root/GameState\")");
    g.line("if gs != null and gs.has_method(\"get_number\"):");
    g.line("\treturn float(gs.call(\"get_number\", var_name, fallback))");
    g.line("return fallback");
    g.indent -= 1;
    g.blank();
    g.line("func _effective_reaction() -> float:");
    g.indent += 1;
    g.line("return maxf(0.05, reaction_secs * (_difficulty(\"ai_reaction_time\", 0.45) / 0.45))");
    g.indent -= 1;
    g.blank();
    g.line("func _effective_accuracy() -> float:");
    g.indent += 1;
    g.line("var base: float = _difficulty(\"ai_accuracy\", 0.8)");
    g.line("if base <= 0.0001:");
    g.line("\treturn 0.0");
    g.line("return clampf(accuracy * (base / 0.8), 0.0, 1.0)");
    g.indent -= 1;
    g.blank();
    g.line("func _effective_damage() -> float:");
    g.line("\treturn maxf(0.0, damage * _difficulty(\"ai_damage\", 1.0))");
    g.blank();
    g.line("func apply_tuning(params: Dictionary) -> void:");
    g.indent += 1;
    g.line("if params.has(\"archetype\"):");
    g.line("\tvar a: String = str(params[\"archetype\"])");
    g.line("\tif a in [\"patroller\", \"chaser\", \"guard\", \"ranged\"]:");
    g.line("\t\tarchetype = a");
    g.line("if params.has(\"speed\"): move_speed = float(params[\"speed\"])");
    g.line("if params.has(\"chase_speed\"): chase_speed = float(params[\"chase_speed\"])");
    g.line("if params.has(\"patrol_wait_secs\"): patrol_wait_secs = float(params[\"patrol_wait_secs\"])");
    g.line("if params.has(\"sight_radius\"): sight_radius = float(params[\"sight_radius\"])");
    g.line("if params.has(\"sight_cone_deg\"): sight_cone_deg = float(params[\"sight_cone_deg\"])");
    g.line("if params.has(\"hearing_radius\"): hearing_radius = float(params[\"hearing_radius\"])");
    g.line("if params.has(\"memory_secs\"): memory_secs = float(params[\"memory_secs\"])");
    g.line("if params.has(\"reaction_secs\"): reaction_secs = float(params[\"reaction_secs\"])");
    g.line("if params.has(\"accuracy\"): accuracy = float(params[\"accuracy\"])");
    g.line("if params.has(\"damage\"): damage = float(params[\"damage\"])");
    g.line("if params.has(\"attack_range\"): attack_range = float(params[\"attack_range\"])");
    g.line(
        "if params.has(\"attack_cooldown\"): attack_cooldown = float(params[\"attack_cooldown\"])",
    );
    g.line("if params.has(\"lod_distance\"): lod_distance = float(params[\"lod_distance\"])");
    g.line("if params.has(\"separation_radius\"): separation_radius = float(params[\"separation_radius\"])");
    g.line("if params.has(\"patrol_loop\"): patrol_loop = bool(params[\"patrol_loop\"])");
    g.line("if _nav_avoid != null:");
    g.line("\t_nav_avoid.max_speed = maxf(move_speed, chase_speed)");
    g.line("print(\"TRIADIA_AI_TUNED:%s:%s\" % [enemy_id, archetype])");
    g.indent -= 1;
    g.blank();
    g.line("func get_alert_state() -> String:");
    g.line("\treturn alert_state");
    g.blank();
    g.line("func get_stuck_recoveries() -> int:");
    g.line("\treturn _stuck_recoveries");
    g.blank();
    g.line("func get_anim_state() -> String:");
    g.line("\treturn _anim_state");
    g.blank();
    g.line("func get_stuck_stats() -> Dictionary:");
    g.indent += 1;
    g.line("return {");
    g.line("\t\"id\": enemy_id,");
    g.line("\t\"recoveries\": _stuck_recoveries,");
    g.line("\t\"permanentlyStuck\": _permanently_stuck,");
    g.line("\t\"moved\": _moved_total,");
    g.line("\t\"state\": alert_state,");
    g.line("}");
    g.indent -= 1;
    g.blank();
    g.line("func _set_state(next_state: String) -> void:");
    g.indent += 1;
    g.line("if next_state == alert_state:");
    g.line("\treturn");
    g.line("var old: String = alert_state");
    g.line("alert_state = next_state");
    g.line("print(\"TRIADIA_AI_STATE:%s:%s->%s\" % [enemy_id, old, next_state])");
    g.indent -= 1;
    g.blank();
    g.line("func _player_noisy(player: Node3D) -> bool:");
    g.indent += 1;
    g.line("if player is CharacterBody3D:");
    g.line("\tvar b: CharacterBody3D = player as CharacterBody3D");
    g.line("\treturn Vector3(b.velocity.x, 0.0, b.velocity.z).length() > 0.5");
    g.line("return false");
    g.indent -= 1;
    g.blank();
    g.line("func _physics_process(delta: float) -> void:");
    g.indent += 1;
    g.line("_moved_this_tick = false");
    g.line("_safe_age += 1");
    g.line("var player: Node3D = get_tree().get_first_node_in_group(\"player\") as Node3D");
    g.line("if player == null:");
    g.line("\treturn");
    g.line("var dist: float = global_position.distance_to(player.global_position)");
    g.line("if dist > lod_distance and alert_state != \"combat\":");
    g.line("\t_lod_acc += delta");
    g.line("\tif _lod_acc < 0.25:");
    g.line("\t\t_update_anim(delta)");
    g.line("\t\treturn");
    g.line("\tdelta = _lod_acc");
    g.line("\t_lod_acc = 0.0");
    g.line("_attack_timer = maxf(0.0, _attack_timer - delta)");
    g.line("_attack_flash = maxf(0.0, _attack_flash - delta)");
    g.line("if _telegraph_pending:");
    g.line("\t_telegraph_left -= delta");
    g.line("\tif _telegraph_left <= 0.0:");
    g.line("\t\t_telegraph_pending = false");
    g.line("\t\t_resolve_telegraph(player, dist)");
    g.line("var seen: bool = _can_see(player)");
    g.line("var heard: bool = dist <= hearing_radius and _player_noisy(player)");
    g.line("if seen:");
    g.line("\t_last_seen = player.global_position");
    g.line("if alert_state == \"idle\":");
    g.line("\t_do_idle(delta, player)");
    g.line("\tif seen or heard:");
    g.line("\t\t_set_state(\"suspicious\")");
    g.line("\t\t_reaction_left = _effective_reaction()");
    g.line("\t\t_memory_left = memory_secs");
    g.line("elif alert_state == \"suspicious\":");
    g.line("\t_face(player.global_position, delta)");
    g.line("\tif seen:");
    g.line("\t\t_reaction_left -= delta");
    g.line("\t\t_memory_left = memory_secs");
    g.line("\t\tif _reaction_left <= 0.0 or archetype == \"guard\":");
    g.line("\t\t\t_set_state(\"combat\")");
    g.line("\telif memory_secs > 0.0:");
    g.line("\t\t_move_toward_target(_last_seen, move_speed * 0.5, delta)");
    g.line("\tif not seen:");
    g.line("\t\t_memory_left -= delta");
    g.line("\t\tif _memory_left <= 0.0:");
    g.line("\t\t\t_set_state(\"returning\")");
    g.line("elif alert_state == \"combat\":");
    g.line("\tif seen:");
    g.line("\t\t_memory_left = memory_secs");
    g.line("\tif not seen:");
    g.line("\t\t_memory_left -= delta");
    g.line("\t\tif _memory_left <= 0.0:");
    g.line("\t\t\t_path = PackedVector3Array()");
    g.line("\t\t\t_set_state(\"returning\")");
    g.line("\t\t\t_update_anim(delta)");
    g.line("\t\t\treturn");
    g.line("\tvar target_pos: Vector3 = player.global_position if seen else _last_seen");
    g.line("\tif dist <= attack_range:");
    g.line("\t\t_try_attack(player, dist)");
    g.line("\telif archetype == \"ranged\" and dist < attack_range * 0.45:");
    g.line("\t\tvar away: Vector3 = (global_position - player.global_position)");
    g.line("\t\taway.y = 0.0");
    g.line("\t\t_move_toward_target(global_position + away.normalized() * 2.0, move_speed, delta)");
    g.line("\telse:");
    g.line("\t\t_move_toward_target(target_pos, chase_speed, delta)");
    g.line("elif alert_state == \"returning\":");
    g.line("\tif seen:");
    g.line("\t\t_set_state(\"suspicious\")");
    g.line("\t\t_reaction_left = _effective_reaction() * 0.5");
    g.line("\t\t_memory_left = memory_secs");
    g.line("\t\t_update_anim(delta)");
    g.line("\t\treturn");
    g.line("\tvar home: Vector3 = _patrol_target()");
    g.line("\tif global_position.distance_to(home) < 0.35:");
    g.line("\t\t_set_state(\"idle\")");
    g.line("\telse:");
    g.line("\t\t_move_toward_target(home, move_speed, delta)");
    g.line("_update_anim(delta)");
    g.line("if _debug:");
    g.line("\t_dbg_timer -= delta");
    g.line("\tif _dbg_timer <= 0.0:");
    g.line("\t\t_dbg_timer = 0.15");
    g.line("\t\t_update_debug()");
    g.indent -= 1;
    g.blank();
    g.line("func _update_anim(delta: float) -> void:");
    g.indent += 1;
    g.line("_attack_flash = maxf(0.0, _attack_flash - delta)");
    g.line("var want: String = \"idle\"");
    g.line("if _attack_flash > 0.0:");
    g.line("\twant = \"attack\"");
    g.line("elif alert_state == \"combat\":");
    g.line("\twant = \"run\" if _moved_this_tick else \"alert\"");
    g.line("elif alert_state == \"suspicious\":");
    g.line("\twant = \"alert\"");
    g.line("elif _moved_this_tick:");
    g.line("\twant = \"walk\"");
    g.line("if want != _anim_state:");
    g.line("\t_anim_state = want");
    g.line("\tprint(\"TRIADIA_AI_ANIM:%s:%s\" % [enemy_id, _anim_state])");
    g.indent -= 1;
    g.blank();
    g.line("func _patrol_target() -> Vector3:");
    g.indent += 1;
    g.line("if patrol_points.is_empty() or archetype == \"guard\":");
    g.line("\treturn _start_pos");
    g.line("var idx: int = clampi(_patrol_index, 0, patrol_points.size() - 1)");
    g.line("var p: Variant = patrol_points[idx]");
    g.line("if p is Vector3:");
    g.line("\treturn p");
    g.line("return _start_pos");
    g.indent -= 1;
    g.blank();
    g.line("func _do_idle(delta: float, player: Node3D) -> void:");
    g.indent += 1;
    g.line("if archetype == \"guard\":");
    g.line("\t_scan(delta)");
    g.line("\treturn");
    g.line("if patrol_points.is_empty():");
    g.line("\treturn");
    g.line("if _wait_timer > 0.0:");
    g.line("\t_wait_timer -= delta");
    g.line("\treturn");
    g.line("var target: Vector3 = _patrol_target()");
    g.line("if global_position.distance_to(target) <= 0.28:");
    g.line("\t_wait_timer = patrol_wait_secs");
    g.line("\tif patrol_points.size() > 1:");
    g.line("\t\tif patrol_loop:");
    g.line("\t\t\t_patrol_index = (_patrol_index + 1) % patrol_points.size()");
    g.line("\t\telse:");
    g.line("\t\t\t_patrol_index += _patrol_dir");
    g.line("\t\t\tif _patrol_index >= patrol_points.size() - 1:");
    g.line("\t\t\t\t_patrol_index = patrol_points.size() - 1");
    g.line("\t\t\t\t_patrol_dir = -1");
    g.line("\t\t\telif _patrol_index <= 0:");
    g.line("\t\t\t\t_patrol_index = 0");
    g.line("\t\t\t\t_patrol_dir = 1");
    g.line("\treturn");
    g.line("_move_toward_target(target, move_speed, delta)");
    g.line("var _unused: Node3D = player");
    g.indent -= 1;
    g.blank();
    g.line("func _scan(delta: float) -> void:");
    g.line("\trotation.y += delta * 0.35");
    g.blank();
    g.line("func _face(target: Vector3, delta: float) -> void:");
    g.indent += 1;
    g.line("var dir: Vector3 = target - global_position");
    g.line("dir.y = 0.0");
    g.line("if dir.length() < 0.05:");
    g.line("\treturn");
    g.line("var want: float = atan2(-dir.x, -dir.z)");
    g.line("rotation.y = lerp_angle(rotation.y, want, clampf(delta * 6.0, 0.0, 1.0))");
    g.indent -= 1;
    g.blank();
    g.line("func _can_see(player: Node3D) -> bool:");
    g.indent += 1;
    g.line("var eye: Vector3 = global_position + Vector3(0.0, 1.1, 0.0)");
    g.line("var target: Vector3 = player.global_position + Vector3(0.0, 0.9, 0.0)");
    g.line("var to_player: Vector3 = target - eye");
    g.line("var dist: float = to_player.length()");
    g.line("if dist > sight_radius or dist < 0.05:");
    g.line("\treturn false");
    g.line("var forward: Vector3 = -global_transform.basis.z");
    g.line("forward.y = 0.0");
    g.line("var flat: Vector3 = to_player");
    g.line("flat.y = 0.0");
    g.line("if forward.length() < 0.01 or flat.length() < 0.01:");
    g.line("\treturn true");
    g.line("var angle: float = rad_to_deg(acos(clampf(forward.normalized().dot(flat.normalized()), -1.0, 1.0)))");
    g.line("if angle > sight_cone_deg * 0.5:");
    g.line("\treturn false");
    g.line("var world: World3D = get_world_3d()");
    g.line("if world == null:");
    g.line("\treturn true");
    g.line("var space: PhysicsDirectSpaceState3D = world.direct_space_state");
    g.line("if space == null:");
    g.line("\treturn true");
    g.line(
        "var q: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(eye, target, 3)",
    );
    g.line("var hit: Dictionary = space.intersect_ray(q)");
    g.line("if hit.is_empty():");
    g.line("\treturn true");
    g.line("var collider: Object = hit.get(\"collider\")");
    g.line("return collider == player or (collider is Node and (collider as Node).is_in_group(\"player\"))");
    g.indent -= 1;
    g.blank();
    g.line("func _move_toward_target(target: Vector3, speed: float, delta: float) -> void:");
    g.indent += 1;
    g.line("var flat_target: Vector3 = target");
    g.line("flat_target.y = global_position.y");
    g.line("if global_position.distance_to(flat_target) < 0.05:");
    g.line("\treturn");
    g.line("_path_timer -= delta");
    g.line("var world: World3D = get_world_3d()");
    g.line("var map_ready: bool = false");
    g.line("var nav_map: RID = RID()");
    g.line("if world != null:");
    g.line("\tnav_map = world.navigation_map");
    g.line("\tmap_ready = NavigationServer3D.map_get_iteration_id(nav_map) > 0");
    g.line(
        "if _path_timer <= 0.0 or not _has_path_target or _path_target.distance_to(target) > 0.4:",
    );
    g.line("\t_path_timer = maxf(0.05, path_update_secs)");
    g.line("\t_path_target = target");
    g.line("\t_has_path_target = true");
    g.line("\t_path = PackedVector3Array()");
    g.line("\tif map_ready:");
    g.line(
        "\t\t_path = NavigationServer3D.map_get_path(nav_map, global_position, flat_target, true)",
    );
    g.line("\t\t_path_i = 1");
    g.line("var next_pos: Vector3 = flat_target");
    g.line("if _path.size() >= 2 and _path_i < _path.size():");
    g.line("\tnext_pos = _path[_path_i]");
    g.line("\tif global_position.distance_to(next_pos) < 0.25:");
    g.line("\t\t_path_i += 1");
    g.line("\t\tif _path_i < _path.size():");
    g.line("\t\t\tnext_pos = _path[_path_i]");
    g.line("elif not map_ready:");
    g.line("\treturn");
    g.line("var dir: Vector3 = next_pos - global_position");
    g.line("dir.y = 0.0");
    g.line("if dir.length() < 0.01:");
    g.line("\treturn");
    g.line("dir = dir.normalized()");
    g.line("var sep: Vector3 = _separation()");
    g.line("if sep.length() > 0.01:");
    g.line("\tdir = (dir + sep.normalized() * 0.8).normalized()");
    g.line("var desired_vel: Vector3 = dir * speed");
    g.line("if _nav_avoid != null:");
    g.line("\t_nav_avoid.max_speed = maxf(maxf(move_speed, chase_speed), speed)");
    g.line("\t_nav_avoid.set_velocity(desired_vel)");
    g.line("var move_vel: Vector3 = desired_vel");
    g.line(
        "if _safe_age <= 2 and Vector3(_safe_velocity.x, 0.0, _safe_velocity.z).length() > 0.05:",
    );
    g.line("\tmove_vel = Vector3(_safe_velocity.x, 0.0, _safe_velocity.z)");
    g.line("var before: Vector3 = global_position");
    g.line("global_position += move_vel * delta");
    g.line("var want_rot: float = atan2(-dir.x, -dir.z)");
    g.line("rotation.y = lerp_angle(rotation.y, want_rot, clampf(delta * 8.0, 0.0, 1.0))");
    g.line("var moved: float = global_position.distance_to(before)");
    g.line("_moved_total += moved");
    g.line("if moved > 0.0005:");
    g.line("\t_moved_this_tick = true");
    g.line("if moved < speed * delta * 0.2:");
    g.line("\t_stuck_timer += delta");
    g.line("\tif _stuck_timer > 1.5:");
    g.line("\t\t_recover_stuck()");
    g.line("\telif _stuck_timer > 12.0:");
    g.line("\t\t_permanently_stuck = true");
    g.line("else:");
    g.line("\t_stuck_timer = maxf(0.0, _stuck_timer - delta * 0.5)");
    g.line("\tif _stuck_timer <= 0.0:");
    g.line("\t\t_consecutive_recoveries = 0");
    g.indent -= 1;
    g.blank();
    g.line("func _separation() -> Vector3:");
    g.indent += 1;
    g.line("var push: Vector3 = Vector3.ZERO");
    g.line("for other in get_tree().get_nodes_in_group(\"enemy_ai\"):");
    g.line("\tif other == self or not (other is Node3D):");
    g.line("\t\tcontinue");
    g.line("\tvar o: Node3D = other as Node3D");
    g.line("\tvar d: Vector3 = global_position - o.global_position");
    g.line("\td.y = 0.0");
    g.line("\tvar len: float = d.length()");
    g.line("\tif len > 0.01 and len < separation_radius:");
    g.line("\t\tpush += d.normalized() * (1.0 - len / maxf(separation_radius, 0.01))");
    g.line("return push");
    g.indent -= 1;
    g.blank();
    g.line("func _recover_stuck() -> void:");
    g.indent += 1;
    g.line("_stuck_timer = 0.0");
    g.line("_stuck_recoveries += 1");
    g.line("_consecutive_recoveries += 1");
    g.line("_path = PackedVector3Array()");
    g.line("_has_path_target = false");
    g.line("_path_timer = 0.0");
    g.line("var home: Vector3 = _patrol_target()");
    g.line("var dir: Vector3 = home - global_position");
    g.line("dir.y = 0.0");
    g.line("var side: Vector3 = Vector3(-dir.z, 0.0, dir.x).normalized() if dir.length() > 0.1 else Vector3(1.0, 0.0, 0.0)");
    g.line("var sign: float = 1.0 if (_stuck_recoveries % 2) == 1 else -1.0");
    g.line("var proposed: Vector3 = global_position + side * sign * 1.2");
    g.line("var world: World3D = get_world_3d()");
    g.line(
        "if world != null and NavigationServer3D.map_get_iteration_id(world.navigation_map) > 0:",
    );
    g.line("\tvar cp: Vector3 = NavigationServer3D.map_get_closest_point(world.navigation_map, proposed)");
    g.line("\tif cp.length() > 0.001:");
    g.line("\t\tglobal_position = Vector3(cp.x, global_position.y, cp.z)");
    g.line("\tif _consecutive_recoveries >= 3:");
    g.line("\t\tvar safe: Vector3 = NavigationServer3D.map_get_closest_point(world.navigation_map, _start_pos)");
    g.line("\t\tif safe.length() > 0.001:");
    g.line("\t\t\tglobal_position = Vector3(safe.x, global_position.y, safe.z)");
    g.line("\t\t_consecutive_recoveries = 0");
    g.line("\t\tprint(\"TRIADIA_AI_REPOSITION:%s:%d\" % [enemy_id, _stuck_recoveries])");
    g.line("else:");
    g.line("\tglobal_position = proposed");
    g.line("print(\"TRIADIA_AI_STUCK_RECOVERED:%s:%d\" % [enemy_id, _stuck_recoveries])");
    g.indent -= 1;
    g.blank();
    g.line("func _try_attack(player: Node3D, dist: float) -> void:");
    g.indent += 1;
    g.line("if _attack_timer > 0.0 or _telegraph_pending:");
    g.line("\treturn");
    g.line("_attack_timer = attack_cooldown");
    g.line("_attack_flash = maxf(telegraph_secs, 0.05) + 0.15");
    g.line("_telegraph_left = maxf(telegraph_secs, 0.0)");
    g.line("_telegraph_pending = true");
    g.line("print(\"TRIADIA_AI_TELEGRAPH:%s:%s:%.2f\" % [enemy_id, archetype, telegraph_secs])");
    g.line("if telegraph_secs <= 0.001:");
    g.line("\t_telegraph_pending = false");
    g.line("\t_resolve_telegraph(player, dist)");
    g.line("var _p: Node3D = player");
    g.indent -= 1;
    g.blank();
    g.line("func _resolve_telegraph(player: Node3D, dist: float) -> void:");
    g.indent += 1;
    g.line("_attack_count += 1");
    g.line("var roll: int = (absi(enemy_id.hash()) + _attack_count * 17) % 100");
    g.line("var hit: bool = roll < int(round(_effective_accuracy() * 100.0))");
    g.line("var dmg: float = _effective_damage()");
    g.line("print(\"TRIADIA_AI_ATTACK:%s:%s:dist=%.2f:hit=%s:damage=%.1f\" % [enemy_id, archetype, dist, str(hit), dmg])");
    g.line("if hit:");
    g.line("\tprint(\"TRIADIA_AI_DAMAGE:%s:%.1f\" % [enemy_id, dmg])");
    g.line("\tvar combat: Node = get_node_or_null(\"/root/Combat\")");
    g.line("\tif combat != null and combat.has_method(\"apply_damage_to_player\"):");
    g.line("\t\tcombat.call(\"apply_damage_to_player\", dmg, damage_type, enemy_id, false)");
    g.line("\telse:");
    g.line("\t\tvar gs: Node = get_node_or_null(\"/root/GameState\")");
    g.line("\t\tif gs != null and gs.has_method(\"has_variable\") and gs.has_method(\"set_variable\"):");
    g.line("\t\t\tif gs.call(\"has_variable\", \"player_health\"):");
    g.line("\t\t\t\tvar hp_v: Variant = gs.call(\"get_variable\", \"player_health\")");
    g.line("\t\t\t\tvar hp: float = float(hp_v) if hp_v != null else 100.0");
    g.line("\t\t\t\tgs.call(\"set_variable\", \"player_health\", hp - dmg)");
    g.line("if player != null and is_instance_valid(player):");
    g.line("\tvar _p2: Node3D = player");
    g.indent -= 1;
    g.blank();
    g.line("func _setup_debug() -> void:");
    g.indent += 1;
    g.line("_dbg_mesh = MeshInstance3D.new()");
    g.line("_dbg_mesh.name = \"AiDebugLines\"");
    g.line("_dbg_mesh.top_level = true");
    g.line("var mat: StandardMaterial3D = StandardMaterial3D.new()");
    g.line("mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED");
    g.line("mat.albedo_color = Color(1.0, 0.55, 0.2, 1.0)");
    g.line("mat.vertex_color_use_as_albedo = true");
    g.line("var im: ImmediateMesh = ImmediateMesh.new()");
    g.line("_dbg_mesh.mesh = im");
    g.line("add_child(_dbg_mesh)");
    g.line("_dbg_label = Label3D.new()");
    g.line("_dbg_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED");
    g.line("_dbg_label.position = Vector3(0.0, 2.2, 0.0)");
    g.line("_dbg_label.font_size = 32");
    g.line("_dbg_label.outline_size = 8");
    g.line("_dbg_label.no_depth_test = true");
    g.line("if ResourceLoader.exists(\"res://fonts/Vazirmatn-Regular.ttf\"):");
    g.line("\tvar lf: Font = load(\"res://fonts/Vazirmatn-Regular.ttf\") as Font");
    g.line("\tif lf != null:");
    g.line("\t\t_dbg_label.font = lf");
    g.line("add_child(_dbg_label)");
    g.indent -= 1;
    g.blank();
    g.line("func _update_debug() -> void:");
    g.indent += 1;
    g.line("if _dbg_mesh == null or _dbg_label == null:");
    g.line("\treturn");
    g.line("_dbg_label.text = \"%s · %s\" % [enemy_id, alert_state]");
    g.line("var im: ImmediateMesh = _dbg_mesh.mesh as ImmediateMesh");
    g.line("if im == null:");
    g.line("\treturn");
    g.line("var mat: StandardMaterial3D = StandardMaterial3D.new()");
    g.line("mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED");
    g.line("var col: Color = Color(1.0, 0.3, 0.3, 1.0) if alert_state == \"combat\" else (Color(1.0, 0.8, 0.2, 1.0) if alert_state == \"suspicious\" else (Color(0.7, 0.7, 0.7, 1.0) if alert_state == \"returning\" else Color(0.3, 0.85, 1.0, 1.0)))");
    g.line("mat.albedo_color = col");
    g.line("im.clear_surfaces()");
    g.line("im.surface_begin(Mesh.PRIMITIVE_LINES, mat)");
    g.line("var eye: Vector3 = global_position + Vector3(0.0, 1.1, 0.0)");
    g.line("var forward: Vector3 = -global_transform.basis.z");
    g.line("forward.y = 0.0");
    g.line("if forward.length() < 0.01:");
    g.line("\tforward = Vector3(0.0, 0.0, -1.0)");
    g.line("forward = forward.normalized()");
    g.line("var half: float = deg_to_rad(sight_cone_deg * 0.5)");
    g.line("var base_angle: float = atan2(forward.x, forward.z)");
    g.line("var segs: int = 14");
    g.line("var prev: Vector3 = eye + Vector3(sin(base_angle - half), 0.0, cos(base_angle - half)) * sight_radius");
    g.line("im.surface_add_vertex(eye)");
    g.line("im.surface_add_vertex(prev)");
    g.line("for i in range(1, segs + 1):");
    g.line("\tvar a: float = base_angle - half + (2.0 * half) * float(i) / float(segs)");
    g.line("\tvar p: Vector3 = eye + Vector3(sin(a), 0.0, cos(a)) * sight_radius");
    g.line("\tim.surface_add_vertex(prev)");
    g.line("\tim.surface_add_vertex(p)");
    g.line("\tprev = p");
    g.line("if _path.size() >= 2:");
    g.line("\tfor i in range(0, _path.size() - 1):");
    g.line("\t\tim.surface_add_vertex(_path[i] + Vector3(0.0, 0.12, 0.0))");
    g.line("\t\tim.surface_add_vertex(_path[i + 1] + Vector3(0.0, 0.12, 0.0))");
    g.line("im.surface_end()");
    g.indent -= 1;
    g.finish()
}
