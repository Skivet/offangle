extends Node
## Everything the player can configure. Saved to user://settings.cfg.

signal changed

const PATH := "user://settings.cfg"

const DEFAULTS := {
	"sensitivity": 1.5,
	"fov": 90.0,
	"volume": 0.8,
	"fullscreen": true,
	"max_fps": 400,
	"vsync": false,
	"antialiasing": 2,
	"portal_quality": 1.0,
	"show_stats": true,
	"view_bob": 1.0,
	"crosshair_size": 7.0,
	"crosshair_gap": 3.0,
	"crosshair_thickness": 2.0,
	"crosshair_dot": false,
	"crosshair_outline": true,
	"crosshair_color": Color(0.2, 1.0, 0.4),
	"bots": 5,
	"difficulty": 1,
	"minutes": 5,
	"team_size": 5,
	"first_to": 7,
	"name": "",
	"address": "",
	"password": "",
	"host_password": "",
	"host_mode": 0,
}

## Action, what the menu calls it, and its default keys or mouse buttons.
const ACTIONS := [
	["forward", "Forward", [KEY_W]],
	["back", "Back", [KEY_S]],
	["left", "Left", [KEY_A]],
	["right", "Right", [KEY_D]],
	["jump", "Jump", [KEY_SPACE, -MOUSE_BUTTON_WHEEL_DOWN]],
	["duck", "Duck", [KEY_CTRL]],
	["walk", "Walk", [KEY_SHIFT]],
	["fire", "Fire", [-MOUSE_BUTTON_LEFT]],
	["alt_fire", "Other portal / soft throw", [-MOUSE_BUTTON_RIGHT]],
	["reload", "Reload", [KEY_R]],
	["slot_1", "Rifle", [KEY_1]],
	["slot_2", "Portal gun", [KEY_2]],
	["slot_3", "Smoke", [KEY_3]],
	["slot_4", "Flash", [KEY_4]],
	["slot_5", "Blast", [KEY_5]],
	["slot_6", "Portal grenade", [KEY_6]],
	["use", "Plant / defuse", [KEY_E]],
	["drop_bomb", "Drop bomb", [KEY_G]],
	["call_a", "Tell team: go to A", [KEY_Z]],
	["call_b", "Tell team: go to B", [KEY_X]],
	["last_weapon", "Last weapon", [KEY_Q]],
	["portal_a", "Quick blue portal", [-MOUSE_BUTTON_XBUTTON1]],
	["portal_b", "Quick orange portal", [-MOUSE_BUTTON_XBUTTON2]],
	["scoreboard", "Scoreboard", [KEY_TAB]],
	["return_to_spawn", "Back to start (practice)", [KEY_T]],
	["clear_holes", "Clear bullet holes", [KEY_C]],
	["tuning", "Tuning panel", [KEY_F1]],
]

var values := DEFAULTS.duplicate()
## Keys are positive, mouse buttons negative.
var binds := {}


func _ready() -> void:
	var file := ConfigFile.new()
	var loaded := file.load(PATH) == OK
	for key: String in DEFAULTS:
		if loaded:
			values[key] = file.get_value("settings", key, DEFAULTS[key])
	for action: Array in ACTIONS:
		InputMap.add_action(action[0])
		binds[action[0]] = file.get_value("binds", action[0], action[2]) if loaded else action[2]
		_apply_bind(action[0])
	apply()


func put(key: String, value: Variant) -> void:
	values[key] = value
	apply()
	save()


func bind(action: String, code: int) -> void:
	# A key can only do one thing.
	for other: String in binds:
		if code in binds[other]:
			binds[other] = binds[other].filter(func(c: int) -> bool: return c != code)
			_apply_bind(other)
	binds[action] = [code]
	_apply_bind(action)
	save()


func reset() -> void:
	values = DEFAULTS.duplicate()
	for action: Array in ACTIONS:
		binds[action[0]] = action[2]
		_apply_bind(action[0])
	apply()
	save()


func save() -> void:
	# Tests must not overwrite someone's real settings.
	if OS.has_feature("movie") or "--no-save" in OS.get_cmdline_user_args():
		return
	var file := ConfigFile.new()
	for key: String in values:
		file.set_value("settings", key, values[key])
	for action: String in binds:
		file.set_value("binds", action, binds[action])
	file.save(PATH)


func apply() -> void:
	Engine.max_fps = values.max_fps
	DisplayServer.window_set_vsync_mode(
			DisplayServer.VSYNC_ENABLED if values.vsync else DisplayServer.VSYNC_DISABLED)
	var mode := DisplayServer.WINDOW_MODE_FULLSCREEN if values.fullscreen else DisplayServer.WINDOW_MODE_WINDOWED
	if DisplayServer.window_get_mode() != mode:
		DisplayServer.window_set_mode(mode)
	get_viewport().msaa_3d = values.antialiasing
	AudioServer.set_bus_volume_db(0, linear_to_db(maxf(values.volume, 0.0001)))
	changed.emit()


## Counter-Strike quotes the horizontal field of view of a 4:3 screen.
func vertical_fov() -> float:
	return rad_to_deg(2.0 * atan(tan(deg_to_rad(values.fov) / 2.0) * 3.0 / 4.0))


func bind_name(action: String) -> String:
	var names := PackedStringArray()
	for code: int in binds[action]:
		names.append(code_name(code))
	return " / ".join(names) if names else "not set"


func code_name(code: int) -> String:
	if code >= 0:
		return OS.get_keycode_string(DisplayServer.keyboard_get_label_from_physical(code) if code < KEY_SPECIAL else code)
	return {
		MOUSE_BUTTON_LEFT: "Left mouse",
		MOUSE_BUTTON_RIGHT: "Right mouse",
		MOUSE_BUTTON_MIDDLE: "Middle mouse",
		MOUSE_BUTTON_WHEEL_UP: "Wheel up",
		MOUSE_BUTTON_XBUTTON1: "Mouse back",
		MOUSE_BUTTON_XBUTTON2: "Mouse forward",
		MOUSE_BUTTON_WHEEL_DOWN: "Wheel down",
	}.get(-code, "Mouse %d" % -code)


func _apply_bind(action: String) -> void:
	InputMap.action_erase_events(action)
	for code: int in binds[action]:
		if code < 0:
			var button := InputEventMouseButton.new()
			button.button_index = -code as MouseButton
			InputMap.action_add_event(action, button)
		else:
			var key := InputEventKey.new()
			key.physical_keycode = code as Key
			InputMap.action_add_event(action, key)
