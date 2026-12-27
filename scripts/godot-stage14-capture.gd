extends SceneTree
# Stage 14 real Godot Play capture + fps measurement.
# Run: xvfb-run ... Godot --path <generated> --rendering-driver opengl3 --audio-driver Dummy
#      --resolution 1280x720 --language fa --script scripts/godot-stage14-capture.gd -- <out.png> [move_frames]

func _initialize() -> void:
	_run()

func _run() -> void:
	await process_frame
	var args: PackedStringArray = OS.get_cmdline_user_args()
	var out_path: String = "user://capture.png"
	var move_frames: int = 0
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
	# Some test runners run with --script so autoloads may not be in tree; make
	# sure the generated settings menu exists exactly as in the real game.
	var menu: Node = root.get_node_or_null("SettingsMenu")
	if menu == null:
		var menu_script: Script = load("res://scripts/settings_menu.gd") as Script
		if menu_script != null:
			menu = menu_script.new()
			menu.name = "SettingsMenu"
			root.add_child(menu)
	await process_frame
	if move_frames > 0:
		Input.action_press("move_forward")
		for _i in range(move_frames):
			await physics_frame
		Input.action_release("move_forward")
	else:
		for _i in range(8):
			await process_frame
	# Measure real frame time over 24 frames on whatever GPU/software floor
	# this host has. Honest number, never fabricated.
	for _i in range(4):
		await process_frame
	var t0: int = Time.get_ticks_usec()
	var frames: int = 24
	for _i in range(frames):
		await process_frame
	var elapsed_us: int = maxi(Time.get_ticks_usec() - t0, 1)
	var avg_ms: float = float(elapsed_us) / 1000.0 / float(frames)
	var fps: float = 1000.0 / maxf(avg_ms, 0.001)
	var draw_calls: int = int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
	var mem_mb: float = Performance.get_monitor(Performance.MEMORY_STATIC) / 1048576.0
	var vp: Viewport = root.get_viewport()
	var render_scale: float = vp.scaling_3d_scale if vp != null else 0.0
	print("TRIADIA_STAGE14_PERF:frames=%d:elapsed_ms=%.1f:avg_frame_ms=%.1f:fps=%.1f:draw_calls=%d:mem_mb=%.1f:render_scale=%.2f" % [frames, float(elapsed_us) / 1000.0, avg_ms, fps, draw_calls, mem_mb, render_scale])
	for _i in range(4):
		await process_frame
	var image: Image = root.get_texture().get_image()
	var err: int = image.save_png(out_path)
	print("TRIADIA_CAPTURE:%s:%dx%d:err=%d" % [out_path, image.get_width(), image.get_height(), err])
	quit(0 if err == OK else 1)
