extends Node
## Plays with a controller. Its buttons trigger the same actions as keys do, so
## the rest of the game doesn't need to know. The sticks go to the player
## directly, and in the menu they move from one thing to the next.

const Choice := preload("res://choice.gd")
const DIRECTIONS := {
	JOY_BUTTON_DPAD_UP: Vector2i.UP,
	JOY_BUTTON_DPAD_DOWN: Vector2i.DOWN,
	JOY_BUTTON_DPAD_LEFT: Vector2i.LEFT,
	JOY_BUTTON_DPAD_RIGHT: Vector2i.RIGHT,
}
## How far a trigger must be pulled to count, and let go to count again.
const PULLED := 0.25
const LET_GO := 0.15
## Tilting the left stick less than this walks silently.
const WALK_TILT := 0.5
## Sticks rarely reach their very edge in every direction.
const EDGE := 0.95
## Looking up and down is slower than turning.
const VERTICAL := 0.7

var player: Player
var menu: ScaledLayer
## Whether the controller was used last, rather than mouse and keyboard.
var active := false
## Controllers to accept besides the ones Godot knows. Some keyboards claim to
## be controllers too, and their made-up sticks must not steer anyone.
var trusted: Array[int] = []
## The pressed buttons, each with the action it started.
var down := {}
var left := Vector2.ZERO
var right := Vector2.ZERO
var sprinting := false
var ducking := false
var focused := true
var was_paused := true
## Mouse movement until then is not the user's.
var quiet_until := 0
var outline := Panel.new()
var last_page := ""
var last_index := 0
## Where the directional buttons point, and where the menu is going.
var held := Vector2i.ZERO
var moving := Vector2i.ZERO
var repeat_in := 0.0


func _ready() -> void:
	# Menus are steered here, so one press never counts twice.
	for action in InputMap.get_actions():
		if action.begins_with("ui_"):
			for event in InputMap.action_get_events(action):
				if event is InputEventJoypadButton or event is InputEventJoypadMotion:
					InputMap.action_erase_event(action, event)
	Input.joy_connection_changed.connect(func(_device: int, connected: bool) -> void:
		if not connected:
			release_all())
	Settings.changed.connect(_steer)
	var style := ScaledLayer.box(Color.TRANSPARENT, 0, 9)
	style.draw_center = false
	style.set_border_width_all(3)
	style.border_color = ScaledLayer.ACCENT
	outline.add_theme_stylebox_override("panel", style)
	outline.mouse_filter = Control.MOUSE_FILTER_IGNORE
	outline.hide()


func setup(for_player: Player, for_menu: ScaledLayer) -> void:
	player = for_player
	menu = for_menu
	menu.root.add_child(outline)


func _notification(what: int) -> void:
	# Controllers are also heard while another window is in front.
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT:
		focused = false
		release_all()
	elif what == NOTIFICATION_APPLICATION_FOCUS_IN:
		focused = true


func release_all() -> void:
	for code: int in down.keys():
		_release(code)
	_stop_sprinting()
	_stop_ducking()
	left = Vector2.ZERO
	right = Vector2.ZERO
	held = Vector2i.ZERO
	_steer()


func _input(event: InputEvent) -> void:
	if not player:
		return
	if event is InputEventMouseMotion:
		if event.screen_relative.length() > 3.0 and Time.get_ticks_msec() > quiet_until:
			_use(false)
	elif event is InputEventKey or event is InputEventMouseButton:
		_use(false)
	elif event is InputEventJoypadButton or event is InputEventJoypadMotion:
		if not focused or not (Input.is_joy_known(event.device) or event.device in trusted):
			return
		if event is InputEventJoypadButton:
			if event.pressed:
				_press(event.button_index)
			else:
				_release(event.button_index)
		else:
			_move_axis(event.axis, event.axis_value)


func _move_axis(axis: JoyAxis, value: float) -> void:
	match axis:
		JOY_AXIS_LEFT_X: left.x = value
		JOY_AXIS_LEFT_Y: left.y = value
		JOY_AXIS_RIGHT_X: right.x = value
		JOY_AXIS_RIGHT_Y: right.y = value
		JOY_AXIS_TRIGGER_LEFT, JOY_AXIS_TRIGGER_RIGHT:
			# Every bit of movement is reported, but one pull is one press.
			var code := 100 + axis
			if value > PULLED and not code in down:
				_press(code)
			elif value < LET_GO:
				_release(code)
			return
	_steer()
	if maxf(_tilt(left), _tilt(right)) > 0.2:
		_use(true)


## How far a stick is tilted, from 0 at the dead zone to 1.
func _tilt(stick: Vector2) -> float:
	var dead: float = Settings.values.pad_dead_zone
	return clampf((stick.length() - dead) / (EDGE - dead), 0.0, 1.0)


func _steer() -> void:
	if not player:
		return
	var tilt := _tilt(left)
	var way := left.normalized() if tilt > 0.0 else Vector2.ZERO
	player.pad_move = Vector2(way.x, -way.y)
	player.pad_walk = tilt < WALK_TILT
	if sprinting and not _can_sprint():
		_stop_sprinting()
	# Small tilts turn slowly for aiming, full ones quickly for looking around.
	var turn: Vector2 = right.normalized() * pow(_tilt(right), Settings.values.pad_curve) * Settings.values.pad_speed
	turn.y *= VERTICAL * (1.0 if Settings.values.pad_invert else -1.0)
	player.pad_turn = turn


func _can_sprint() -> bool:
	return player.pad_move.y > 0.5 and not player.pad_walk


func _use(controller: bool) -> void:
	if active == controller:
		return
	active = controller
	outline.hide()
	if not active:
		if Input.mouse_mode == Input.MOUSE_MODE_HIDDEN:
			Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
		_let_focus(false)


func _press(code: int) -> void:
	var first := not active
	_use(true)
	if menu.root.visible:
		# The first press only shows where you are.
		if not first or code == JOY_BUTTON_START:
			_press_in_menu(code)
		return
	if code == JOY_BUTTON_START:
		menu.open()
		return
	if player.paused:
		var chat := get_tree().get_first_node_in_group("chat")
		if code == JOY_BUTTON_B and chat.typing:
			chat.close()
		return
	var shop := get_tree().get_first_node_in_group("shop")
	if shop.visible and shop.take_pad(code):
		return
	var actions: Array = Settings.pad_binds.keys().filter(func(a: String) -> bool: return Settings.pad_binds[a] == code)
	if actions.size() > 1:
		# One button reloads, and plants, defuses or takes a gun where that is
		# possible.
		var useful := player.get_work().y > 0.0 or player.get_takeable() >= 0
		actions = actions.filter(func(a: String) -> bool: return (a == "use") == useful)
	if actions.is_empty():
		return
	var action: String = actions[0]
	if action == "sprint":
		if sprinting:
			_stop_sprinting()
		elif _can_sprint():
			_stop_ducking()
			sprinting = true
			_send("sprint", true)
		return
	if action == "duck" and Settings.values.pad_duck_toggle:
		if ducking:
			_stop_ducking()
		else:
			ducking = true
			_send("duck", true)
		return
	if action == "jump":
		_stop_ducking()
	down[code] = action
	_send(action, true)


func _release(code: int) -> void:
	if code in DIRECTIONS and DIRECTIONS[code] == held:
		held = Vector2i.ZERO
	if code in down:
		var action: String = down[code]
		down.erase(code)
		_send(action, false)


func _stop_sprinting() -> void:
	if sprinting:
		sprinting = false
		_send("sprint", false)


func _stop_ducking() -> void:
	if ducking:
		ducking = false
		_send("duck", false)


func _send(action: String, pressed: bool) -> void:
	var event := InputEventAction.new()
	event.action = action
	event.pressed = pressed
	# Windows and macOS drop what parse_input_event sends while another event is
	# being handled, as is the case here.
	if pressed:
		Input.action_press(action)
	else:
		Input.action_release(action)
	get_viewport().push_input(event)


# The menu.

func _process(delta: float) -> void:
	if not player:
		return
	if player.paused and not was_paused:
		for code: int in down.keys():
			_release(code)
		_stop_sprinting()
		_stop_ducking()
	was_paused = player.paused
	outline.visible = false
	if not active or not menu.root.visible:
		return
	if Input.mouse_mode == Input.MOUSE_MODE_VISIBLE:
		quiet_until = Time.get_ticks_msec() + 200
		Input.mouse_mode = Input.MOUSE_MODE_HIDDEN
	var focus := _focus()
	if not focus:
		return
	var way := Vector2i.ZERO
	if _tilt(left) > 0.6:
		way = Vector2i(int(signf(left.x)), 0) if absf(left.x) > absf(left.y) else Vector2i(0, int(signf(left.y)))
	if held:
		way = held
	if way != moving:
		moving = way
		repeat_in = 0.4
		if way:
			_go(way)
	elif way:
		repeat_in -= delta
		if repeat_in <= 0.0:
			repeat_in = 0.09
			_go(way)
	focus = _focus()
	var area: Rect2 = menu.root.get_global_transform().affine_inverse() * focus.get_global_rect()
	outline.position = area.position - Vector2(5, 5)
	outline.size = area.size + Vector2(10, 10)
	outline.visible = true


func _press_in_menu(code: int) -> void:
	var focus := _focus()
	match code:
		JOY_BUTTON_START:
			menu.leave_menu()
		JOY_BUTTON_B:
			menu.back()
		JOY_BUTTON_LEFT_SHOULDER, JOY_BUTTON_RIGHT_SHOULDER:
			menu.turn_tab(1 if code == JOY_BUTTON_RIGHT_SHOULDER else -1)
		JOY_BUTTON_A:
			if focus is BaseButton:
				if focus.toggle_mode:
					focus.button_pressed = not focus.button_pressed
				focus.pressed.emit()
		_:
			if code in DIRECTIONS:
				held = DIRECTIONS[code]
				moving = held
				repeat_in = 0.4
				_go(held)


## What is marked now. Finds a new place if the old one is gone.
func _focus() -> Control:
	var focus := get_viewport().gui_get_focus_owner()
	var page: Control = menu.page
	if focus and focus.is_visible_in_tree() and focus.focus_mode == Control.FOCUS_ALL and menu.root.is_ancestor_of(focus):
		if page.visible == page.is_ancestor_of(focus) or last_page == menu.current:
			return focus
	_let_focus(true)
	var places := _places(page if page.visible else menu.side)
	var index := 0
	if page.visible:
		index = last_index if last_page == menu.current else 0
	else:
		# Back to the entry whose page was open.
		index = maxi(places.find_custom(func(place: Control) -> bool: return place is Button and place.text == last_page), 0)
	last_page = menu.current
	if places.is_empty():
		return null
	focus = places[mini(index, places.size() - 1)]
	focus.grab_focus()
	last_index = index
	return focus


func _places(area: Control) -> Array:
	return area.find_children("*", "Control", true, false).filter(func(place: Control) -> bool:
		return place.focus_mode == Control.FOCUS_ALL and place.is_visible_in_tree())


## Buttons and sliders can only be marked while the controller is in use, so
## that the space bar never presses one by accident.
func _let_focus(allowed: bool) -> void:
	for kind: String in ["BaseButton", "Slider"]:
		for place: Control in menu.root.find_children("*", kind, true, false):
			if not place is ColorPickerButton:
				place.focus_mode = Control.FOCUS_ALL if allowed else Control.FOCUS_NONE


## The nearest place in the next row, up or down. In a row of options that is
## the chosen one.
func _next_row(from: Control, way: int) -> Control:
	var middle := from.get_global_rect().get_center()
	var area: Control = menu.page if menu.page.is_ancestor_of(from) else menu.side
	var row := INF
	var best: Control
	for place: Control in _places(area):
		var away := place.get_global_rect().get_center() - middle
		var down_by := away.y * way
		if down_by < 12.0 or down_by > row + 12.0:
			continue
		if not best or down_by < row - 12.0 or absf(away.x) < absf(best.get_global_rect().get_center().x - middle.x):
			best = place
		row = minf(row, down_by)
	if best and best.get_parent().get_parent() is Choice:
		var options: Choice = best.get_parent().get_parent()
		if options.selected >= 0:
			return best.get_parent().get_child(options.selected)
	return best


func _go(way: Vector2i) -> void:
	_let_focus(true)
	var focus := _focus()
	if focus is Slider and way.x != 0:
		var wide: float = maxf(focus.step, snappedf((focus.max_value - focus.min_value) / 50.0, focus.step))
		focus.value += way.x * wide
		return
	if not focus:
		return
	var next := _next_row(focus, way.y) if way.y else focus.find_valid_focus_neighbor(SIDE_LEFT if way.x < 0 else SIDE_RIGHT)
	if next and menu.root.is_ancestor_of(next):
		next.grab_focus()
		if menu.page.is_ancestor_of(next):
			last_index = _places(menu.page).find(next)
