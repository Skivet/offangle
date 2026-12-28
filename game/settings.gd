extends Node
## Everything the player can configure. Saved to user://settings.cfg.

signal changed

const PATH := "user://settings.cfg"

const DEFAULTS := {
	"sensitivity": 1.5,
	"sights_sensitivity": 1.0,
	"fov": 90.0,
	"volume": 0.8,
	"city_volume": 0.5,
	"fullscreen": true,
	"max_fps": 400,
	"vsync": false,
	"antialiasing": 2,
	"portal_quality": 1.0,
	"render_scale": 1.0,
	"shadows": 2,
	"shading": 1,
	"reflections": 2,
	"detail": 1,
	"glow": true,
	"show_stats": true,
	"view_bob": 1.0,
	"gun_skin": 0,
	"crosshair_size": 7.0,
	"crosshair_gap": 3.0,
	"crosshair_thickness": 2.0,
	"crosshair_dot": false,
	"crosshair_dot_size": 2.0,
	"crosshair_top": true,
	"crosshair_circle": 0.0,
	"crosshair_sights_dot": 2.0,
	"crosshair_outline": true,
	"crosshair_color": Color(0.2, 1.0, 0.4),
	"bots": 5,
	"difficulty": 1,
	"minutes": 5,
	"team_size": 5,
	"first_to": 7,
	"competitive": true,
	"name": "",
	"address": "",
	"password": "",
	"host_password": "",
	"host_mode": 0,
}

## What each quality level sets, from Low to Ultra. Antialiasing of -1 smooths
## the finished picture, which costs next to nothing.
const QUALITY := [
	{"antialiasing": -1, "portal_quality": 0.5, "shadows": 0, "shading": 0, "reflections": 0, "detail": 0, "glow": false},
	{"antialiasing": 1, "portal_quality": 0.75, "shadows": 1, "shading": 0, "reflections": 1, "detail": 1, "glow": true},
	{"antialiasing": 2, "portal_quality": 1.0, "shadows": 2, "shading": 1, "reflections": 2, "detail": 1, "glow": true},
	{"antialiasing": 2, "portal_quality": 1.0, "shadows": 3, "shading": 2, "reflections": 2, "detail": 1, "glow": true},
]

## Action, what the menu calls it, and its default keys or mouse buttons.
const ACTIONS := [
	["forward", "Forward", [KEY_W]],
	["back", "Back", [KEY_S]],
	["left", "Left", [KEY_A]],
	["right", "Right", [KEY_D]],
	["jump", "Jump", [KEY_SPACE]],
	["duck", "Duck", [KEY_CTRL]],
	["sprint", "Sprint", [KEY_SHIFT]],
	["walk", "Walk silently", [KEY_C]],
	["fire", "Fire", [-MOUSE_BUTTON_LEFT]],
	["alt_fire", "Sights / other use", [-MOUSE_BUTTON_RIGHT]],
	["reload", "Reload", [KEY_R]],
	["slot_1", "Main gun", [KEY_1]],
	["slot_8", "Pistol", [KEY_2]],
	["slot_7", "Knife", [KEY_3]],
	["slot_2", "Portal gun", [KEY_4]],
	["slot_3", "Smoke", [KEY_5]],
	["slot_4", "Flash", [KEY_6]],
	["slot_5", "Blast", [KEY_7]],
	["slot_6", "Portal pair", [KEY_8]],
	["buy", "Buy / pick a gun", [KEY_B]],
	["use", "Plant / defuse", [KEY_E]],
	["drop_bomb", "Drop bomb", [KEY_G]],
	["call_a", "Tell team: go to A", [KEY_Z]],
	["call_b", "Tell team: go to B", [KEY_X]],
	["mark", "Mark for your team", [-MOUSE_BUTTON_MIDDLE]],
	["chat", "Chat with everyone", [KEY_Y]],
	["chat_team", "Chat with your team", [KEY_U, KEY_ENTER]],
	["next_weapon", "Next weapon", [-MOUSE_BUTTON_WHEEL_DOWN]],
	["previous_weapon", "Previous weapon", [-MOUSE_BUTTON_WHEEL_UP]],
	["last_weapon", "Last weapon", [KEY_Q]],
	["portal_a", "Quick blue portal", [-MOUSE_BUTTON_XBUTTON1]],
	["portal_b", "Quick orange portal", [-MOUSE_BUTTON_XBUTTON2]],
	["scoreboard", "Scoreboard", [KEY_TAB]],
	["return_to_spawn", "Back to start (practice)", [KEY_T]],
	["clear_holes", "Clear bullet holes", [KEY_V]],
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
	if not loaded and RenderingServer.get_video_adapter_type() != RenderingDevice.DEVICE_TYPE_DISCRETE_GPU:
		# Graphics built into the processor.
		values.merge(QUALITY[0], true)
	for action: Array in ACTIONS:
		InputMap.add_action(action[0])
		binds[action[0]] = file.get_value("binds", action[0], action[2]) if loaded else action[2]
		_apply_bind(action[0])
	if loaded and not file.has_section_key("binds", "buy"):
		_make_room(file)
	elif loaded:
		_yield_new_binds(file)
	apply()


## Actions that are newer than the settings file don't take keys away that are
## already in use.
func _yield_new_binds(file: ConfigFile) -> void:
	for action: String in binds:
		if file.has_section_key("binds", action):
			continue
		binds[action] = binds[action].filter(func(code: int) -> bool:
			return not binds.keys().any(func(other: String) -> bool: return other != action and code in binds[other]))
		_apply_bind(action)


## Settings from before there was sprinting and scrolling through weapons: Shift
## was for walking, and scrolling down jumped.
func _make_room(file: ConfigFile) -> void:
	# The number keys moved when there came more guns. Whoever never changed
	# them gets the new order.
	var old := {"slot_2": KEY_2, "slot_3": KEY_3, "slot_4": KEY_4, "slot_5": KEY_5, "slot_6": KEY_6, "slot_7": KEY_F}
	var untouched := func(action: String) -> bool:
		return file.get_value("binds", action, [old[action]]) in [[old[action]], []]
	if not file.has_section_key("binds", "slot_8") and old.keys().all(untouched):
		for action: Array in ACTIONS:
			if action[0].begins_with("slot_") and action[0] != "slot_1":
				binds[action[0]] = action[2]
				file.set_value("binds", action[0], action[2])
	for action: Array in ACTIONS:
		if file.has_section_key("binds", action[0]):
			continue
		# A new action gets its key, unless that leaves an old one without.
		var code: int = action[2][0]
		for other: Array in ACTIONS:
			if other[0] == action[0] or not code in binds[other[0]]:
				continue
			var rest: Array = binds[other[0]].filter(func(c: int) -> bool: return c != code)
			if rest:
				binds[other[0]] = rest
			elif other[0] == "walk":
				binds.walk = [KEY_C]
			else:
				binds[action[0]] = []
	if binds.walk == binds.clear_holes:
		binds.clear_holes = [KEY_V]
	for action: Array in ACTIONS:
		_apply_bind(action[0])


func put(key: String, value: Variant) -> void:
	values[key] = value
	apply()
	save()


func use_quality(level: int) -> void:
	values.merge(QUALITY[level], true)
	apply()
	save()


## The level that all settings match, or -1.
func quality() -> int:
	for level in QUALITY.size():
		if QUALITY[level].keys().all(func(key: String) -> bool: return values[key] == QUALITY[level][key]):
			return level
	return -1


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
	var view := get_viewport()
	view.msaa_3d = maxi(values.antialiasing, 0) as Viewport.MSAA
	view.screen_space_aa = Viewport.SCREEN_SPACE_AA_SMAA if values.antialiasing < 0 else Viewport.SCREEN_SPACE_AA_DISABLED
	view.scaling_3d_mode = Viewport.SCALING_3D_MODE_FSR if values.render_scale < 1.0 else Viewport.SCALING_3D_MODE_BILINEAR
	view.scaling_3d_scale = values.render_scale
	view.use_debanding = true
	AudioServer.set_bus_volume_db(0, linear_to_db(maxf(values.volume, 0.0001)))
	changed.emit()


## Counter-Strike quotes the horizontal field of view of a 4:3 screen.
func vertical_fov() -> float:
	return rad_to_deg(2.0 * atan(tan(deg_to_rad(values.fov) / 2.0) * 3.0 / 4.0))


## The field of view with sights that zoom this much raised that far, from 0
## to 1.
func zoomed_fov(sights: float, zoom: float) -> float:
	zoom = lerpf(1.0, zoom, sights)
	return rad_to_deg(2.0 * atan(tan(deg_to_rad(vertical_fov()) / 2.0) / zoom))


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
