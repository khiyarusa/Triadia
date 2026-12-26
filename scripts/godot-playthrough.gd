extends SceneTree
# Stage 07 automated playthrough / input replay driver.
# Run with: godot --headless --path <generated-project> --script <abs path to this file>
# It drives the real generated slice through real input actions, measures
# controller speed/jump height, tests collectible + counter, pushable crate,
# moving platform, checkpoint + fall respawn, and reaches the goal trigger.

var _scene: Node
var _player: CharacterBody3D
var _hud: Node
var _camera: Node3D
var _frames: int = 0
var _failed: bool = false

func _fail(reason: String) -> void:
	if _failed:
		return
	_failed = true
	print("TRIADIA_PLAYTEST_FAIL:%s" % reason)
	quit(1)

func _initialize() -> void:
	_run()

func _wait_physics(count: int) -> void:
	for _i in range(count):
		await physics_frame
		_frames += 1

func _release_all() -> void:
	for action in ["move_forward", "move_back", "move_left", "move_right", "jump", "run"]:
		if Input.is_action_pressed(action):
			Input.action_release(action)

func _drive_to(target_x: float, target_z: float, max_frames: int) -> bool:
	_release_all()
	var frames: int = 0
	while frames < max_frames:
		var pos: Vector3 = _player.global_position
		var dx: float = target_x - pos.x
		var dz: float = target_z - pos.z
		if absf(dx) < 0.22 and absf(dz) < 0.22:
			break
		if dx > 0.18:
			Input.action_press("move_right")
		elif dx < -0.18:
			Input.action_press("move_left")
		else:
			if Input.is_action_pressed("move_right"):
				Input.action_release("move_right")
			if Input.is_action_pressed("move_left"):
				Input.action_release("move_left")
		if dz < -0.18:
			Input.action_press("move_forward")
		elif dz > 0.18:
			Input.action_press("move_back")
		else:
			if Input.is_action_pressed("move_forward"):
				Input.action_release("move_forward")
			if Input.is_action_pressed("move_back"):
				Input.action_release("move_back")
		await physics_frame
		_frames += 1
		frames += 1
	_release_all()
	var end_pos: Vector3 = _player.global_position
	var ok: bool = absf(end_pos.x - target_x) < 0.9 and absf(end_pos.z - target_z) < 0.9
	return ok

func _find_rigid_body(node: Node) -> RigidBody3D:
	if node is RigidBody3D:
		return node as RigidBody3D
	for child in node.get_children():
		var found: RigidBody3D = _find_rigid_body(child)
		if found != null:
			return found
	return null

func _run() -> void:
	await process_frame
	var main_scene: String = str(ProjectSettings.get_setting("application/run/main_scene", ""))
	if main_scene.is_empty():
		_fail("no main scene configured")
		return
	var packed: PackedScene = load(main_scene) as PackedScene
	if packed == null:
		_fail("could not load main scene")
		return
	_scene = packed.instantiate()
	root.add_child(_scene)
	await process_frame
	await _wait_physics(30)
	_player = get_first_node_in_group("player") as CharacterBody3D
	_hud = get_first_node_in_group("hud")
	_camera = get_first_node_in_group("camera") as Node3D
	if _player == null:
		_fail("player node not in group player")
		return
	if _hud == null:
		_fail("hud node not in group hud")
		return
	print("TRIADIA_PLAYTEST_START:player=%s camera=%s" % [_player.global_position, _camera != null])

	# Moving platform moves on its own between its two points.
	var platform: Node3D = get_first_node_in_group("moving_platform") as Node3D
	if platform == null:
		_fail("moving platform group missing")
		return
	var platform_start: Vector3 = platform.global_position
	await _wait_physics(70)
	var platform_moved: float = platform.global_position.distance_to(platform_start)
	print("TRIADIA_PLAYTEST_PLATFORM:%.3f" % platform_moved)
	if platform_moved < 0.2:
		_fail("moving platform did not move")
		return

	# Jump height measurement (target 1.6 m from IR jump_height).
	_release_all()
	await _wait_physics(20)
	var ground_y: float = _player.global_position.y
	Input.action_press("jump")
	await _wait_physics(2)
	Input.action_release("jump")
	var max_y: float = ground_y
	for i in range(120):
		await physics_frame
		_frames += 1
		max_y = maxf(max_y, _player.global_position.y)
		if i > 12 and _player.is_on_floor():
			break
	var jump_height: float = max_y - ground_y
	print("TRIADIA_PLAYTEST_JUMP_HEIGHT:%.3f" % jump_height)
	if jump_height < 1.35 or jump_height > 1.85:
		_fail("jump height %.3f out of expected range" % jump_height)
		return
	await _wait_physics(15)

	# Run speed measurement: 60 physics frames at 60 Hz = 1 second.
	_release_all()
	await _wait_physics(10)
	Input.action_press("move_forward")
	await _wait_physics(30)
	var z0: float = _player.global_position.z
	var f0: int = _frames
	await _wait_physics(60)
	var z1: float = _player.global_position.z
	var elapsed: float = float(_frames - f0) / float(Engine.physics_ticks_per_second)
	var measured_speed: float = absf(z1 - z0) / maxf(elapsed, 0.001)
	_release_all()
	print("TRIADIA_PLAYTEST_SPEED:%.2f" % measured_speed)
	if measured_speed < 3.8 or measured_speed > 5.2:
		_fail("walk speed %.2f out of expected range" % measured_speed)
		return

	# Collectible + HUD counter (lowest star is on the ground path).
	var star: Node3D = null
	for candidate in get_nodes_in_group("collectible"):
		var c3: Node3D = candidate as Node3D
		if c3 == null:
			continue
		if star == null or c3.global_position.y < star.global_position.y:
			star = c3
	if star != null:
		var star_target: Vector3 = star.global_position
		print("TRIADIA_PLAYTEST_STAR_POS:%s player=%s" % [star_target, _player.global_position])
		var reached_star: bool = await _drive_to(star_target.x, star_target.z, 300)
		await _wait_physics(8)
		var score_after_star: int = int(_hud.get_score())
		print("TRIADIA_PLAYTEST_SCORE:%d star_reached=%s player=%s" % [score_after_star, reached_star, _player.global_position])
		if score_after_star < 1:
			_fail("collectible did not raise the HUD score")
			return
	else:
		_fail("no collectible in scene")
		return

	# Pushable crate: drive into the nearest dynamic crate and check it moved.
	var crate: RigidBody3D = _find_rigid_body(_scene)
	if crate == null:
		_fail("no dynamic RigidBody3D crate found")
		return
	await _wait_physics(10)
	_player.global_position = crate.global_position + Vector3(0.0, 0.35, 1.25)
	_player.velocity = Vector3.ZERO
	await _wait_physics(8)
	var crate_start: Vector3 = crate.global_position
	Input.action_press("move_forward")
	await _wait_physics(70)
	_release_all()
	var crate_moved: float = crate_start.distance_to(crate.global_position)
	print("TRIADIA_PLAYTEST_PUSH:%.3f" % crate_moved)
	if crate_moved < 0.08:
		_fail("crate did not move when pushed")
		return

	# Checkpoint trigger updates respawn point.
	_player.global_position = Vector3(0.0, 1.0, 2.0)
	_player.velocity = Vector3.ZERO
	await _wait_physics(12)
	var reached_checkpoint: bool = await _drive_to(0.0, -8.2, 420)
	await _wait_physics(8)
	var spawn_after_checkpoint: Vector3 = _player.get("_spawn_position") as Vector3
	print("TRIADIA_PLAYTEST_CHECKPOINT:reached=%s spawn_z=%.2f" % [reached_checkpoint, spawn_after_checkpoint.z])
	if spawn_after_checkpoint.z > -7.0:
		_fail("checkpoint did not update respawn point")
		return

	# Fall respawn: teleport below death plane and verify respawn to checkpoint.
	_player.global_position = Vector3(0.0, -20.0, -10.0)
	await _wait_physics(30)
	print("TRIADIA_PLAYTEST_RESPAWN:y=%.2f z=%.2f" % [_player.global_position.y, _player.global_position.z])
	if _player.global_position.y < -4.0 or _player.global_position.z > -6.0:
		_fail("respawn did not restore the player to the checkpoint")
		return

	# Reach the goal trigger.
	_release_all()
	await _wait_physics(10)
	var goal_reached: bool = await _drive_to(0.0, -16.0, 720)
	await _wait_physics(15)
	var won: bool = bool(_hud.call("has_won"))
	var final_score: int = int(_hud.get_score())
	var anim_state: String = str(_player.call("get_anim_state"))
	print("TRIADIA_PLAYTEST_GOAL:reached=%s won=%s score=%d anim=%s frame=%d" % [goal_reached, won, final_score, anim_state, _frames])
	if not won:
		_fail("goal trigger did not win the level")
		return
	print("TRIADIA_PLAYTEST_WIN:frames=%d seconds=%.2f" % [_frames, float(_frames) / float(Engine.physics_ticks_per_second)])
	quit(0)
