extends SceneTree
## Plays the game with synthetic input, checks the result, and saves pictures.
##
##   godot --path game -s tools/smoke_test.gd -- <output folder>

const VIEWS := {
	"range": [Vector3(0, 1, 380), 0.0, 0.0],
	"dummy": [Vector3(-10, 1, 20), 14.0, -6.0],
	"overview": [Vector3(1500, 600, 1500), 45.0, -25.0],
}

var player: Player
var camera: Camera3D
var shots: Array[Dictionary] = []
var failures := 0
var out := ""


func _initialize() -> void:
	_run()


func _run() -> void:
	root.add_child(load("res://main.tscn").instantiate())
	if not OS.get_cmdline_user_args().is_empty():
		out = OS.get_cmdline_user_args()[0]
	await process_frame
	player = root.get_node("Main/Player")
	camera = player.get_node("Camera")
	player.shot.connect(func(info: Dictionary) -> void: shots.append(info))

	await _movement()
	await _shooting()

	var frames := Engine.get_process_frames()
	await _seconds(1.0)
	print("average fps: %d" % (Engine.get_process_frames() - frames))
	for view: String in VIEWS:
		player.teleport(VIEWS[view][0], VIEWS[view][1], VIEWS[view][2])
		await _seconds(0.4)
		await _save(view)
	_key(KEY_F1, true)
	await _save("tuning")
	quit(1 if failures else 0)


func _movement() -> void:
	await _seconds(0.3)
	_check("spawns on the ground", player.is_on_ground())
	_key(KEY_W, true)
	await _seconds(0.8)
	_check("W reaches 215 u/s (%.1f)" % player.get_speed(), absf(player.get_speed() - 215.0) < 0.5)
	await _save("running")
	_key(KEY_W, false)
	_key(KEY_S, true)
	await _seconds(0.12)
	_key(KEY_S, false)
	await _seconds(0.4)
	_check("counter-strafe is timed (%.0f ms)" % player.get_last_stop_ms(),
			player.get_last_stop_ms() > 40.0 and player.get_last_stop_ms() < 110.0)
	_key(KEY_SPACE, true)
	await _seconds(0.2)
	_check("space jumps", not player.is_on_ground())
	_key(KEY_SPACE, false)
	await _seconds(0.7)


func _shooting() -> void:
	# Aim at the first dummy's head by moving the mouse, as a player would.
	player.teleport(Vector3(-40, 1, 380), 30.0, 0.0)
	await _seconds(0.2)
	var before := camera.rotation.y
	var motion := InputEventMouseMotion.new()
	motion.relative = Vector2(30.0 / (0.022 * player.sensitivity), 0)
	motion.screen_relative = motion.relative
	Input.parse_input_event(motion)
	await _frames(2)
	var turned := rad_to_deg(angle_difference(before, camera.rotation.y))
	_check("mouse turns by the CS amount (%.2f deg)" % turned, absf(turned + 30.0) < 0.05)

	var frame := Engine.get_process_frames()
	_mouse(true)
	_mouse(false)
	while shots.is_empty() and Engine.get_process_frames() < frame + 20:
		await process_frame
	var waited := Engine.get_process_frames() - frame
	_check("a click fires within a frame (%d)" % waited, shots.size() == 1 and waited <= 2)
	_check("it is a one-shot headshot: %s" % [shots.map(func(s: Dictionary) -> Variant: return s.get("part"))],
			shots.size() == 1 and shots[0].get("part") == "head" and shots[0].get("killed"))
	await _save("headshot")
	await _seconds(0.5)
	_check("one click is one bullet", shots.size() == 1)

	shots.clear()
	player.teleport(Vector3(0, 1, 1000), 180.0, 0.0)
	await _seconds(0.3)
	_mouse(true)
	await _seconds(0.72)
	await _save("spray")
	await _seconds(2.4)
	_mouse(false)
	_check("spray empties the magazine (%d)" % shots.size(), shots.size() == 29)
	_check("then reloads", player.get_reload_progress() >= 0.0)
	await _seconds(0.6)
	await _save("reload")
	await _seconds(2.2)
	_check("reload fills the magazine", player.get_ammo() == 30)


func _mouse(pressed: bool) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = MOUSE_BUTTON_LEFT
	event.pressed = pressed
	Input.parse_input_event(event)


func _frames(count: int) -> void:
	for i in count:
		await process_frame


func _save(picture: String) -> void:
	if out.is_empty():
		return
	await _frames(3)
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(out.path_join(picture + ".png"))


func _seconds(duration: float) -> void:
	await create_timer(duration).timeout


func _key(code: Key, pressed: bool) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = code
	event.keycode = code
	event.pressed = pressed
	Input.parse_input_event(event)


func _check(what: String, ok: bool) -> void:
	print("%s  %s" % ["ok  " if ok else "FAIL", what])
	failures += 0 if ok else 1
