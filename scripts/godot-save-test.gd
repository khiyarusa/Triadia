extends SceneTree
# Stage 17 real generated-game save/settings/menu/HUD verification.
# Run: godot --headless --path <generated> --script scripts/godot-save-test.gd

func _initialize() -> void:
	_run()

func _run() -> void:
	await process_frame
	var main_res: String = str(ProjectSettings.get_setting("application/run/main_scene", ""))
	var packed: PackedScene = load(main_res) as PackedScene
	if packed == null:
		print("TRIADIA_SAVE_TEST_FAIL:no_main_scene")
		quit(1)
		return
	root.add_child(packed.instantiate())
	await process_frame
	await physics_frame
	await process_frame
	var gs: Node = root.get_node_or_null("GameState")
	var ss: Node = root.get_node_or_null("SaveSystem")
	var ms: Node = root.get_node_or_null("MenuSystem")
	var sm: Node = root.get_node_or_null("SettingsMenu")
	print("TRIADIA_SAVE_TEST_NODES:gs=%s:ss=%s:ms=%s:sm=%s" % [str(gs != null), str(ss != null), str(ms != null), str(sm != null)])
	if gs == null or ss == null:
		print("TRIADIA_SAVE_TEST_FAIL:missing_autoload")
		quit(1)
		return
	# Clean any previous test saves/settings.
	ss.delete_all_saves()
	if FileAccess.file_exists(ss.settings_path()):
		DirAccess.remove_absolute(ss.settings_path())
	# Set variables and move a saveable entity.
	gs.set_variable("coins", 7)
	gs.set_variable("player_name", "Amin")
	gs.set_variable("mastered", true)
	var player: Node3D = get_first_node_in_group("player") as Node3D
	if player == null:
		print("TRIADIA_SAVE_TEST_FAIL:no_player")
		quit(1)
		return
	player.global_position = Vector3(3.5, 1.25, -2.0)
	var before_text: String = ss.serialize_state(ss.collect_state("1"))
	var save_res: Dictionary = ss.save_slot("1")
	gs.set_variable("coins", 0)
	gs.set_variable("player_name", "changed")
	gs.set_variable("mastered", false)
	player.global_position = Vector3(9.0, 9.0, 9.0)
	var load_res: Dictionary = ss.load_slot("1")
	var after_text: String = ss.serialize_state(ss.collect_state("1"))
	print("TRIADIA_SAVE_ROUNDTRIP:ok=%s:exact=%s:coins=%s:name=%s:bool=%s:pos=%s" % [
		str(save_res.get("ok")) + "/" + str(load_res.get("ok")),
		str(before_text == after_text),
		str(gs.get_variable("coins")),
		str(gs.get_variable("player_name")),
		str(gs.get_variable("mastered")),
		str(player.global_position),
	])
	# Corrupt save recovery.
	ss.write_save_text("2", "{broken json")
	var corrupt: Dictionary = ss.load_slot("2")
	print("TRIADIA_SAVE_CORRUPT:ok=%s:code=%s:fa=%s:en=%s" % [
		str(corrupt.get("ok")),
		str(corrupt.get("errorCode")),
		str(corrupt.get("messageFa")),
		str(corrupt.get("messageEn")),
	])
	# Newer format version fails with explanation.
	ss.write_save_text("3", JSON.stringify({"format": "triadia-save-v1", "version": 999, "variables": {}, "entities": []}))
	var newer: Dictionary = ss.load_slot("3")
	print("TRIADIA_SAVE_NEWER:ok=%s:code=%s:fa=%s" % [
		str(newer.get("ok")),
		str(newer.get("errorCode")),
		str(newer.get("messageFa")),
	])
	# Legacy v0-style save migrates.
	ss.write_save_text("1", JSON.stringify({"variables": {"coins": 4, "player_name": "Legacy", "mastered": false}, "entities": []}))
	var migrated: Dictionary = ss.load_slot("1")
	print("TRIADIA_SAVE_MIGRATE:ok=%s:coins=%s" % [str(migrated.get("ok")), str(gs.get_variable("coins"))])
	# Settings menu persists separate file, survives save deletion.
	if sm != null:
		sm.call("set_keybind", "jump", "Space")
		if sm.has_method("_save_settings"):
			sm.call("_save_settings")
	var settings_path: String = str(ss.call("settings_path"))
	ss.delete_all_saves()
	var settings_text: String = ""
	if FileAccess.file_exists(settings_path):
		var f: FileAccess = FileAccess.open(settings_path, FileAccess.READ)
		if f != null:
			settings_text = f.get_as_text()
			f.close()
	print("TRIADIA_SETTINGS_PERSIST:exists=%s:hasLanguage=%s:hasKeybinds=%s:survivesSaveDelete=%s" % [
		str(FileAccess.file_exists(settings_path)),
		str(settings_text.contains("\"language\"")),
		str(settings_text.contains("\"keybinds\"")),
		str(FileAccess.file_exists(settings_path) and not FileAccess.file_exists(ss.call("_slot_path", "1"))),
	])
	# HUD custom widgets.
	var hud: Node = get_first_node_in_group("hud")
	var widget_count: int = 0
	if hud != null and hud.get("_custom_widgets") != null:
		widget_count = (hud.get("_custom_widgets") as Array).size()
	print("TRIADIA_HUD_WIDGETS:%d" % widget_count)
	# Menu screens exist; pause pauses tree; resume unpauses.
	var menu_ok: bool = false
	if ms != null and ms.has_method("show_screen"):
		menu_ok = bool(ms.call("show_screen", "pause"))
		var is_paused: bool = root.get_tree().paused
		print("TRIADIA_MENU_PAUSE:shown=%s:treePaused=%s" % [str(menu_ok), str(is_paused)])
		if ms.has_method("close_menu"):
			ms.call("close_menu")
		is_paused = root.get_tree().paused
		print("TRIADIA_MENU_RESUME:treePaused=%s" % str(is_paused))
	print("TRIADIA_SAVE_TEST_DONE")
	quit(0)
