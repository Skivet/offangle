extends SceneTree
## Plays the game with synthetic input, checks the result, and saves pictures.
##
##   godot --path game -s tools/smoke_test.gd -- <output folder>

const VIEWS := {
	"spawn": [Vector3(0, 1, 900), 0.0, 0.0],
	"stairs": [Vector3(560, 1, 900), -45.0, 5.0],
	"surf": [Vector3(-1300, 385, 1000), 0.0, -20.0],
	"overview": [Vector3(1500, 600, 1500), 45.0, -25.0],
}

var player: Player
var failures := 0


func _initialize() -> void:
	_run()


func _run() -> void:
	root.add_child(load("res://main.tscn").instantiate())
	await process_frame
	player = root.get_node("Main/Player")

	await _seconds(0.3)
	_check("spawns on the ground", player.is_on_ground())
	_key(KEY_W, true)
	await _seconds(1.0)
	_check("W reaches 250 u/s (%.1f)" % player.get_speed(), absf(player.get_speed() - 250.0) < 0.5)
	_key(KEY_W, false)
	_key(KEY_S, true)
	await _seconds(0.12)
	_key(KEY_S, false)
	await _seconds(0.5)
	_check("counter-strafe is timed (%.0f ms)" % player.get_last_stop_ms(),
			player.get_last_stop_ms() > 50.0 and player.get_last_stop_ms() < 110.0)
	_key(KEY_SPACE, true)
	await _seconds(0.2)
	_check("space jumps", not player.is_on_ground())
	_key(KEY_SPACE, false)

	var frames := Engine.get_process_frames()
	await _seconds(2.0)
	print("average fps: %.0f" % ((Engine.get_process_frames() - frames) / 2.0))

	var out := OS.get_cmdline_user_args()
	if not out.is_empty():
		for view: String in VIEWS:
			player.teleport(VIEWS[view][0], VIEWS[view][1], VIEWS[view][2])
			await _save(out[0].path_join(view + ".png"))
		_key(KEY_F1, true)
		await _save(out[0].path_join("tuning.png"))
	quit(1 if failures else 0)


func _save(path: String) -> void:
	for i in 3:
		await process_frame
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(path)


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
