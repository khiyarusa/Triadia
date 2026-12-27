extends SceneTree
# Stage 08 parity capture: render the generated Godot scene from the same
# camera bookmark as the Three.js editor clean capture, with HUD hidden and
# the scene paused so static IR is compared.
# Usage: godot --path <gen> --resolution WxH --script godot-parity-capture.gd -- out.png tx ty tz yawDeg pitchDeg distance fov

func _initialize() -> void:
	_run()

func _run() -> void:
	await process_frame
	var args: PackedStringArray = OS.get_cmdline_user_args()
	if args.size() < 8:
		print("TRIADIA_PARITY_FAIL:args")
		quit(1)
		return
	var out_path: String = args[0]
	var target := Vector3(float(args[1]), float(args[2]), float(args[3]))
	var yaw: float = deg_to_rad(float(args[4]))
	var pitch: float = deg_to_rad(float(args[5]))
	var dist: float = float(args[6])
	var fov: float = float(args[7])
	var main_scene: String = str(ProjectSettings.get_setting("application/run/main_scene", ""))
	var packed: PackedScene = load(main_scene) as PackedScene
	if packed == null:
		print("TRIADIA_PARITY_FAIL:main_scene")
		quit(1)
		return
	var scene: Node = packed.instantiate()
	root.add_child(scene)
	await process_frame
	paused = true
	for hud in get_nodes_in_group("hud"):
		if hud is CanvasLayer:
			(hud as CanvasLayer).visible = false
	var horiz: float = cos(pitch) * dist
	var pos: Vector3 = target + Vector3(sin(yaw) * horiz, sin(pitch) * dist, cos(yaw) * horiz)
	var cam: Camera3D = Camera3D.new()
	cam.name = "ParityCamera"
	cam.fov = fov
	cam.near = 0.1
	cam.far = 2000.0
	cam.process_mode = Node.PROCESS_MODE_ALWAYS
	root.add_child(cam)
	cam.global_position = pos
	cam.look_at(target, Vector3.UP)
	cam.current = true
	for _i in range(5):
		await process_frame
	var image: Image = root.get_texture().get_image()
	var err: int = image.save_png(out_path)
	print("TRIADIA_PARITY_CAPTURE:%dx%d:err=%d" % [image.get_width(), image.get_height(), err])
	quit(0 if err == OK else 1)
