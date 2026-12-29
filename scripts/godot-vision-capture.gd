extends SceneTree
# Stage 31: real Godot Play capture at a fixed IR vision viewpoint.
# Args after out.png: px py pz tx ty tz fov

func _initialize() -> void:
	_run()

func _run() -> void:
	await process_frame
	var args: PackedStringArray = OS.get_cmdline_user_args()
	var out_path: String = "user://vision.png"
	var px: float = 0.0
	var py: float = 6.0
	var pz: float = 10.0
	var tx: float = 0.0
	var ty: float = 1.0
	var tz: float = 0.0
	var fov: float = 55.0
	if args.size() > 0:
		out_path = args[0]
	if args.size() >= 7:
		px = float(args[1]); py = float(args[2]); pz = float(args[3])
		tx = float(args[4]); ty = float(args[5]); tz = float(args[6])
	if args.size() >= 8:
		fov = float(args[7])
	var main_scene: String = str(ProjectSettings.get_setting("application/run/main_scene", ""))
	var packed: PackedScene = load(main_scene) as PackedScene
	if packed == null:
		print("TRIADIA_VISION_CAPTURE_FAIL:no_main_scene")
		quit(1)
		return
	var scene: Node = packed.instantiate()
	root.add_child(scene)
	await process_frame
	for n in scene.find_children("*", "CanvasLayer", true, false):
		if n is CanvasLayer:
			(n as CanvasLayer).visible = false
	for n in root.find_children("*", "CanvasLayer", true, false):
		if n is CanvasLayer and str((n as CanvasLayer).name).begins_with("Coop"):
			(n as CanvasLayer).visible = false
	var cam: Camera3D = Camera3D.new()
	cam.name = "VisionCaptureCamera"
	root.add_child(cam)
	cam.global_position = Vector3(px, py, pz)
	cam.fov = fov
	cam.current = true
	cam.look_at(Vector3(tx, ty, tz), Vector3.UP)
	for _i in range(6):
		await process_frame
	var image: Image = root.get_texture().get_image()
	var err: int = image.save_png(out_path)
	print("TRIADIA_VISION_CAPTURE:%s:%dx%d:err=%d:px=%.3f:py=%.3f:pz=%.3f:fov=%.2f" % [out_path, image.get_width(), image.get_height(), err, px, py, pz, fov])
	quit(0 if err == OK else 1)
