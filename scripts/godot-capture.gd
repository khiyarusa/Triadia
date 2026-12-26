extends SceneTree
# Stage 07/08: capture the real Godot-rendered game viewport to a PNG.
# Usage: xvfb-run -a godot --path <generated-project> --rendering-driver opengl3 \
#   --resolution 1280x720 --language fa --script scripts/godot-capture.gd -- <out.png> [move_frames]

func _initialize() -> void:
	_run()

func _run() -> void:
	await process_frame
	var args: PackedStringArray = OS.get_cmdline_user_args()
	var out_path: String = "user://capture.png"
	var move_frames: int = 30
	if args.size() > 0:
		out_path = args[0]
	if args.size() > 1:
		move_frames = int(args[1])
	var main_scene: String = str(ProjectSettings.get_setting("application/run/main_scene", ""))
	var packed: PackedScene = load(main_scene) as PackedScene
	if packed == null:
		print("TRIADIA_CAPTURE_FAIL:no_main_scene")
		quit(1)
		return
	var scene: Node = packed.instantiate()
	root.add_child(scene)
	await process_frame
	if move_frames > 0:
		Input.action_press("move_forward")
		for _i in range(move_frames):
			await physics_frame
		Input.action_release("move_forward")
	else:
		for _i in range(20):
			await process_frame
	for _i in range(5):
		await process_frame
	var image: Image = root.get_texture().get_image()
	var err: int = image.save_png(out_path)
	print("TRIADIA_CAPTURE:%s:%dx%d:err=%d" % [out_path, image.get_width(), image.get_height(), err])
	quit(0 if err == OK else 1)
