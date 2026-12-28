extends ScaledLayer
## Main menu, pause menu and settings.

const Crosshair := preload("res://crosshair.gd")

@onready var player: Player = $"../Player"
@onready var tuning: ScaledLayer = $"../Tuning"

var shade := TextureRect.new()
var side := VBoxContainer.new()
var page := PanelContainer.new()
var in_game := false
var restart := Callable()
var was_over := false
var connecting := false
var online := false
## The action waiting for a new key, if any.
var binding := ""
var binding_button: Button
## The two teams to pick from: yours first, each with a button and who is in it.
var team_buttons: Array[Button] = []
var team_lists: Array[Label] = []
var team_note: Label
var updates: HTTPRequest = preload("res://updates.gd").new()


func _ready() -> void:
	root.theme = _theme()
	# Dark behind the menu, clear towards the city.
	var fall := Gradient.new()
	fall.colors = PackedColorArray([Color(0.04, 0.05, 0.10, 0.92), Color(0.05, 0.06, 0.12, 0.62), Color(0.05, 0.06, 0.12, 0.30)])
	fall.offsets = PackedFloat32Array([0.0, 0.5, 1.0])
	var image := GradientTexture2D.new()
	image.gradient = fall
	shade.texture = image
	shade.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	shade.set_anchors_preset(Control.PRESET_FULL_RECT)
	root.add_child(shade)
	side.position = Vector2(110, 150)
	side.custom_minimum_size.x = 360
	side.add_theme_constant_override("separation", 10)
	root.add_child(side)
	page.position = Vector2(560, 90)
	page.custom_minimum_size = Vector2(860, 0)
	page.add_theme_stylebox_override("panel", frame(32))
	root.add_child(page)

	add_child(updates)
	updates.found.connect(_fill_side)
	Settings.changed.connect(_apply_settings)
	_apply_settings()
	player.start_practice()
	open()
	if "--start-check" in OS.get_cmdline_user_args():
		_start_check()


## Opens a server, joins it and plays for a moment, to test a finished package.
func _start_check() -> void:
	player.host_address = "127.0.0.1"
	_host()
	var waited := 0.0
	while not online and waited < 5.0:
		await get_tree().create_timer(0.1).timeout
		waited += 0.1
	await get_tree().create_timer(0.5).timeout
	var fine := online and player.get_fighters().size() > 1
	print("start check: %s" % ("ok" if fine else "failed"))
	_leave()
	get_tree().quit(0 if fine else 1)


func open() -> void:
	player.paused = true
	tuning.close()
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	root.show()
	page.hide()
	_fill_side()


func resume() -> void:
	binding = ""
	root.hide()
	player.paused = false
	Input.mouse_mode = Input.MOUSE_MODE_CAPTURED


func play(start: Callable) -> void:
	restart = start
	in_game = true
	was_over = false
	online = false
	connecting = false
	start.call()
	resume()


func _process(_delta: float) -> void:
	if team_note and team_note.is_visible_in_tree():
		_fill_teams()
	if connecting or online:
		_watch_connection()
	elif in_game and player.is_match_over() and not was_over:
		was_over = true
		open()


func _watch_connection() -> void:
	var line := player.get_connection()
	if line.state == "offline":
		# The game behind the menu is gone, so there is nothing to resume.
		connecting = false
		online = false
		in_game = false
		open()
		_show_online(line.trouble)
		# The server may run a version that came out after this game started.
		if OS.has_feature("template"):
			updates.check()
	elif line.state == "playing" and connecting:
		connecting = false
		online = true
		in_game = true
		was_over = false
		if player.get_round().is_empty():
			resume()
		else:
			open()
			_show_teams(true)


func _join(address: String, password: String) -> void:
	connecting = true
	online = false
	in_game = false
	var name: String = Settings.values.name
	player.join(address, name, password)
	_fill_side()
	var rows := _new_page("Connecting…", address)
	rows.add_child(_button("Cancel", _leave))


func _leave() -> void:
	connecting = false
	online = false
	in_game = false
	player.start_practice()
	open()


func _input(event: InputEvent) -> void:
	if binding:
		_take_bind(event)
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_ESCAPE:
		if root.visible and page.visible:
			page.hide()
		elif not root.visible:
			open()
		elif in_game and (online or not was_over):
			resume()
		get_viewport().set_input_as_handled()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("return_to_spawn") and not player.paused and player.get_time_left() < 0.0:
		player.return_to_spawn()


func _fill_side() -> void:
	_clear(side)
	var name := title(66)
	name.text = "OFFANGLE"
	side.add_child(name)
	var line := ColorRect.new()
	line.color = ACCENT
	line.custom_minimum_size = Vector2(0, 2)
	side.add_child(line)
	_space(side, 30)
	if was_over:
		side.add_child(_button("Play again", func() -> void: play(restart), true))
	elif in_game:
		side.add_child(_button("Resume", resume, true))
	if online:
		if not player.get_round().is_empty():
			side.add_child(_button("Change team", _show_teams))
		side.add_child(_button("Leave server", _leave))
	side.add_child(_button("Play online", _show_online))
	side.add_child(_button("Bomb rounds", _show_rounds, not in_game))
	side.add_child(_button("Deathmatch", _show_deathmatch))
	side.add_child(_button("Practice range", func() -> void: play(player.start_practice)))
	side.add_child(_button("Practice throws", func() -> void: play(player.start_throw_practice)))
	side.add_child(_button("Settings", _show_settings))
	_space(side, 26)
	side.add_child(_button("Quit", func() -> void: get_tree().quit()))
	var version := label(16, Color(1, 1, 1, 0.45))
	version.text = "Version %s" % ProjectSettings.get_setting("application/config/version")
	side.add_child(version)
	if updates.newer:
		side.add_child(_button("Get version %s" % updates.newer, updates.open_page, true))


func _show_rounds() -> void:
	var rows := _new_page("Bomb rounds", "Attackers plant the bomb at A or B, defenders stop them. No respawns until\nthe next round, and the teams swap sides at half time.")
	_choice(rows, "Guns", "competitive", ["Cost points you earn", "Free to pick"], [true, false])
	_number(rows, "Players per team", "team_size", 1, 5, 1, "%d")
	_choice(rows, "Difficulty", "difficulty", ["Easy", "Normal", "Hard"], [0, 1, 2])
	_choice(rows, "First to", "first_to", ["4 rounds", "7 rounds", "13 rounds"], [4, 7, 13])
	_space(rows, 16)
	var start := func(watch: bool) -> void:
		play(func() -> void:
			player.set_difficulty(Settings.values.difficulty)
			player.start_rounds(Settings.values.team_size, Settings.values.first_to, Settings.values.competitive, watch))
	rows.add_child(_button("Start", start.bind(false), true))
	rows.add_child(_button("Just watch the bots", start.bind(true)))


func _show_deathmatch() -> void:
	var rows := _new_page("Deathmatch", "Everyone against everyone. Most kills when the time runs out wins.")
	_number(rows, "Bots", "bots", 1, 9, 1, "%d")
	_choice(rows, "Difficulty", "difficulty", ["Easy", "Normal", "Hard"], [0, 1, 2])
	_number(rows, "Minutes", "minutes", 1, 20, 1, "%d")
	_space(rows, 16)
	rows.add_child(_button("Start", func() -> void:
		play(func() -> void:
			player.set_difficulty(Settings.values.difficulty)
			player.start_deathmatch(Settings.values.bots, Settings.values.minutes * 60.0)), true))


## The first pick after joining counts at once.
func _show_teams(first := false) -> void:
	var rows := _new_page("Pick your team", "" if first else "You take a bot's place there, with its points.")
	team_buttons.clear()
	team_lists.clear()
	for change: bool in [false, true]:
		var button := _button("", func() -> void:
			player.change_team(change)
			resume(), not change)
		rows.add_child(button)
		team_buttons.append(button)
		var list := label(19, Color(1, 1, 1, 0.75))
		rows.add_child(list)
		team_lists.append(list)
		_space(rows, 8)
	team_note = label(17, Color(1, 1, 1, 0.65))
	rows.add_child(team_note)
	team_note.set_meta("first", first)
	_fill_teams()


## Keeps up with people who join, leave and change teams.
func _fill_teams() -> void:
	var now := player.get_round()
	if now.is_empty():
		return
	var people: Array[PackedStringArray] = [["You"], []]
	var bots := [0, 0]
	var fighters := player.get_fighters()
	for i in range(1, fighters.size()):
		var team := 0 if fighters[i].friend else 1
		if fighters[i].bot:
			bots[team] += 1
		else:
			people[team].append(fighters[i].name)
	for team in 2:
		var side_name := "Attackers" if now.attacking == (team == 0) else "Defenders"
		team_buttons[team].text = "%s%s" % [side_name, "  (your team)" if team == 0 else ""]
		var names := people[team].duplicate()
		if bots[team]:
			names.append("1 bot" if bots[team] == 1 else "%d bots" % bots[team])
		team_lists[team].text = ", ".join(names)
	var note := "Both teams attack in one half and defend in the other."
	if player.get_connection().get("changing_team", false):
		note = "You change teams as soon as you can. Pick your own team to stay."
	elif bots[1] == 0:
		note = "The other team is full. You get a place when someone leaves or wants to trade."
	elif not team_note.get_meta("first") and now.phase in ["live", "after"]:
		note = "A change happens before the next round."
	team_note.text = note


func _show_online(trouble := "") -> void:
	var rows := _new_page("Play online", "Got an invite? Copy it, then press the button. The game remembers it.")
	if trouble:
		var text := label(21, Color(1.0, 0.45, 0.35))
		text.text = trouble
		rows.add_child(text)
	var known: bool = Settings.values.address != ""
	_text(rows, "Your name", "name", "Player", 16)
	rows.add_child(_button("Paste invite and join", _join_invite, not known))
	_space(rows, 10)
	_text(rows, "Server address", "address", "name or number", 100)
	_text(rows, "Password", "password", "if it has one", 64, true)
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 10)
	buttons.add_child(_button("Join", func() -> void:
		if Settings.values.address:
			player.leave()
			_join(Settings.values.address, Settings.values.password)
		else:
			_show_online("Paste an invite or enter the address of a server first."), known))
	var copy := _button("Copy invite for friends", func() -> void: pass)
	copy.pressed.connect(func() -> void:
		if Settings.values.address:
			DisplayServer.clipboard_set(Invite.write(Settings.values.address, Settings.values.password))
			copy.text = "Copied. Send it to your friends!"
		else:
			copy.text = "Enter the address first")
	buttons.add_child(copy)
	for button: Button in buttons.get_children():
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_child(buttons)
	_space(rows, 18)
	var heading := label(26)
	heading.text = "Or open a server on this computer"
	rows.add_child(heading)
	_choice(rows, "Mode", "host_mode", ["Bomb rounds", "Deathmatch"], [0, 1])
	_choice(rows, "Guns in bomb rounds", "competitive", ["Cost points you earn", "Free to pick"], [true, false])
	_choice(rows, "Bots", "difficulty", ["Easy", "Normal", "Hard"], [0, 1, 2])
	_text(rows, "Password", "host_password", "none: anyone can join", 64, true)
	var note := label(17, Color(1, 1, 1, 0.65))
	note.text = "Uses the sizes set under Bomb rounds and Deathmatch, and closes when you leave.\nFriends on your network join at: %s" % ", ".join(_own_addresses())
	rows.add_child(note)
	rows.add_child(_button("Open and join", _host))


func _join_invite() -> void:
	var invite := Invite.read(DisplayServer.clipboard_get())
	if invite.is_empty():
		_show_online("There is no invite to paste. Copy the whole line your friend sent you, then try again.")
		return
	Settings.put("address", invite.address)
	Settings.put("password", invite.password)
	player.leave()
	_join(invite.address, invite.password)


func _host() -> void:
	var values: Dictionary = Settings.values
	var rounds: bool = values.host_mode == 0
	var trouble: String = player.host(rounds, values.competitive, values.team_size if rounds else values.bots + 1,
			values.first_to if rounds else values.minutes, values.difficulty, values.host_password)
	if trouble:
		_show_online(trouble)
	else:
		_join("127.0.0.1", values.host_password)


## Where others can reach this computer, without its internal addresses.
func _own_addresses() -> PackedStringArray:
	var found := PackedStringArray()
	for address in IP.get_local_addresses():
		if address.count(".") == 3 and not address.begins_with("127.") and not address.begins_with("172."):
			found.append(address)
	return found


func _show_settings(tab := "Mouse") -> void:
	var rows := _new_page("Settings")
	var tabs := HBoxContainer.new()
	tabs.add_theme_constant_override("separation", 10)
	for title: String in ["Mouse", "Keys", "Crosshair", "Video", "Sound"]:
		var button := _button(title, func() -> void: _show_settings(title), title == tab)
		button.custom_minimum_size = Vector2(150, 0)
		button.alignment = HORIZONTAL_ALIGNMENT_CENTER
		tabs.add_child(button)
	rows.add_child(tabs)
	_space(rows, 8)
	match tab:
		"Mouse":
			_number(rows, "Mouse sensitivity (same as CS)", "sensitivity", 0.1, 8.0, 0.01, "%.2f")
			_number(rows, "Sensitivity with sights up", "sights_sensitivity", 0.3, 2.0, 0.01, "%.2f")
		"Keys":
			var keys := GridContainer.new()
			keys.columns = 2
			keys.add_theme_constant_override("h_separation", 24)
			keys.add_theme_constant_override("v_separation", 4)
			for action: Array in Settings.ACTIONS:
				keys.add_child(_bind_row(action[0], action[1]))
			rows.add_child(keys)
		"Crosshair":
			_crosshair_page(rows)
		"Video":
			_number(rows, "Field of view (CS uses 90)", "fov", 70, 120, 1, "%d")
			_toggle(rows, "Fullscreen", "fullscreen")
			_choice(rows, "Frame cap", "max_fps", ["158", "240", "400", "None"], [158, 240, 400, 0])
			_toggle(rows, "Vsync (adds input delay)", "vsync")
			_choice(rows, "Antialiasing", "antialiasing", ["Off", "2x", "4x", "8x"], [0, 1, 2, 3])
			_choice(rows, "Portal picture quality", "portal_quality", ["Low", "Medium", "Full"], [0.5, 0.75, 1.0])
			_choice(rows, "Gun skin", "gun_skin", Style.SKINS.map(func(skin: Dictionary) -> String: return skin.name), [0, 1, 2])
			_number(rows, "Gun movement while running", "view_bob", 0.0, 1.5, 0.05, "%.2f")
			_toggle(rows, "Show speed, spread and fps", "show_stats")
		"Sound":
			_number(rows, "Volume", "volume", 0.0, 1.0, 0.01, "%.2f")
	_space(rows, 12)
	rows.add_child(_button("Reset all settings", func() -> void:
		Settings.reset()
		_show_settings(tab)))


func _crosshair_page(rows: Container) -> void:
	# How it looks in front of a wall, in a dark corner, and on an opponent.
	var previews := HBoxContainer.new()
	previews.add_theme_constant_override("separation", 6)
	for color: Color in [Color(0.62, 0.68, 0.75), Color(0.13, 0.14, 0.17), Color(0.85, 0.42, 0.2)]:
		var preview := PanelContainer.new()
		preview.custom_minimum_size.y = 110
		preview.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		preview.clip_contents = true
		preview.add_theme_stylebox_override("panel", box(color, 0))
		var crosshair := Control.new()
		crosshair.set_script(Crosshair)
		preview.add_child(crosshair)
		previews.add_child(preview)
	rows.add_child(previews)
	var styles := HBoxContainer.new()
	styles.add_theme_constant_override("separation", 6)
	for style: String in Crosshair.STYLES:
		styles.add_child(_small_button(style, func() -> void: _use_crosshair(Crosshair.from_numbers(Crosshair.STYLES[style]))))
	rows.add_child(styles)
	var colors := _row(rows, "Color")
	for color: Color in [Color(0.2, 1.0, 0.4), Color(0.2, 0.95, 1.0), Color(1.0, 0.95, 0.2), Color(1.0, 0.35, 0.8), Color(1.0, 0.25, 0.2), Color.WHITE]:
		var swatch := Button.new()
		swatch.custom_minimum_size = Vector2(38, 34)
		for state: String in ["normal", "hover", "pressed"]:
			swatch.add_theme_stylebox_override(state, box(color if state == "normal" else color.lightened(0.3), 4))
		swatch.pressed.connect(func() -> void: _use_crosshair({"crosshair_color": Color(color, Settings.values.crosshair_color.a)}))
		colors.add_child(swatch)
	var picker := ColorPickerButton.new()
	picker.custom_minimum_size = Vector2(90, 34)
	picker.color = Settings.values.crosshair_color
	picker.tooltip_text = "Any color, and how see-through it is"
	picker.color_changed.connect(func(color: Color) -> void: Settings.put("crosshair_color", color))
	colors.add_child(picker)
	_number(rows, "Line length", "crosshair_size", 0, 40, 1, "%d")
	_number(rows, "Gap", "crosshair_gap", -5, 30, 1, "%d")
	_number(rows, "Thickness", "crosshair_thickness", 1, 10, 1, "%d")
	_number(rows, "Circle", "crosshair_circle", 0, 40, 1, "%d")
	_number(rows, "Dot size", "crosshair_dot_size", 1, 12, 1, "%d")
	_number(rows, "Dot size with sights up", "crosshair_sights_dot", 1, 6, 1, "%d")
	var switches := HBoxContainer.new()
	switches.add_theme_constant_override("separation", 30)
	for toggle: Array in [["Center dot", "crosshair_dot"], ["Top line", "crosshair_top"], ["Dark outline", "crosshair_outline"]]:
		var column := HBoxContainer.new()
		column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_toggle(column, toggle[0], toggle[1])
		column.get_child(0).size_flags_horizontal = Control.SIZE_EXPAND_FILL
		switches.add_child(column)
	rows.add_child(switches)
	var share := HBoxContainer.new()
	share.add_theme_constant_override("separation", 6)
	var copy := _small_button("Copy crosshair code", func() -> void: pass)
	copy.pressed.connect(func() -> void:
		DisplayServer.clipboard_set(Crosshair.write_code(Settings.values))
		copy.text = "Copied")
	share.add_child(copy)
	var paste := _small_button("Paste crosshair code", func() -> void: pass)
	paste.pressed.connect(func() -> void:
		var values := Crosshair.read_code(DisplayServer.clipboard_get())
		if values:
			_use_crosshair(values)
		else:
			paste.text = "No code copied")
	share.add_child(paste)
	rows.add_child(share)


func _use_crosshair(values: Dictionary) -> void:
	for key: String in values:
		Settings.put(key, values[key])
	_show_settings("Crosshair")


func _small_button(text: String, action: Callable) -> Button:
	var button := _button(text, action)
	button.alignment = HORIZONTAL_ALIGNMENT_CENTER
	button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	button.add_theme_font_size_override("font_size", 18)
	return button


func _apply_settings() -> void:
	player.sensitivity = Settings.values.sensitivity
	player.sights_sensitivity = Settings.values.sights_sensitivity


func _take_bind(event: InputEvent) -> void:
	var code := 0
	if event is InputEventKey and event.pressed:
		code = event.physical_keycode
	elif event is InputEventMouseButton and event.pressed:
		code = -event.button_index
	if code == 0:
		return
	get_viewport().set_input_as_handled()
	if code != KEY_ESCAPE:
		Settings.bind(binding, code)
	binding = ""
	_show_settings("Keys")


# Building blocks.

func _new_page(title: String, subtitle := "") -> VBoxContainer:
	_clear(page)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	var heading := title(40)
	heading.text = title
	rows.add_child(heading)
	if subtitle:
		var text := label(19, Color(1, 1, 1, 0.65))
		text.text = subtitle
		rows.add_child(text)
	_space(rows, 8)
	page.add_child(rows)
	page.reset_size()
	page.show()
	return rows


func _clear(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()


func _space(parent: Node, height: float) -> void:
	var space := Control.new()
	space.custom_minimum_size.y = height
	parent.add_child(space)


func _button(text: String, action: Callable, strong := false) -> Button:
	var button := Button.new()
	button.text = text
	button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	button.pressed.connect(action)
	if strong:
		button.add_theme_stylebox_override("normal", slanted(ACCENT, 14))
		button.add_theme_stylebox_override("hover", slanted(ACCENT.lightened(0.2), 14))
		button.add_theme_color_override("font_color", Color(0.08, 0.06, 0.03))
		button.add_theme_color_override("font_hover_color", Color(0.08, 0.06, 0.03))
	return button


func _row(parent: Node, title: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 14)
	var text := label(21)
	text.text = title
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(text)
	parent.add_child(row)
	return row


func _number(parent: Node, title: String, key: String, low: float, high: float, step: float, format: String) -> void:
	var row := _row(parent, title)
	var slider := HSlider.new()
	slider.min_value = low
	slider.max_value = high
	slider.step = step
	slider.value = Settings.values[key]
	slider.custom_minimum_size.x = 300
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var entry := LineEdit.new()
	entry.text = format % Settings.values[key]
	entry.custom_minimum_size.x = 84
	entry.alignment = HORIZONTAL_ALIGNMENT_CENTER
	slider.value_changed.connect(func(value: float) -> void:
		Settings.put(key, value)
		entry.text = format % value)
	# Exact values, such as a sensitivity copied from CS, can be typed.
	var accept := func(_text := "") -> void:
		if entry.text.is_valid_float():
			slider.value = entry.text.to_float()
		entry.text = format % slider.value
	entry.text_submitted.connect(accept)
	entry.focus_exited.connect(accept)
	row.add_child(slider)
	row.add_child(entry)


func _text(parent: Node, title: String, key: String, hint: String, longest: int, secret := false) -> void:
	var row := _row(parent, title)
	var entry := LineEdit.new()
	entry.text = Settings.values[key]
	entry.placeholder_text = hint
	entry.max_length = longest
	entry.secret = secret
	entry.custom_minimum_size.x = 398
	entry.text_changed.connect(func(text: String) -> void: Settings.put(key, text.strip_edges()))
	row.add_child(entry)


func _toggle(parent: Node, title: String, key: String) -> void:
	var row := _row(parent, title)
	var check := CheckButton.new()
	check.button_pressed = Settings.values[key]
	check.toggled.connect(func(on: bool) -> void: Settings.put(key, on))
	row.add_child(check)


func _choice(parent: Node, title: String, key: String, names: Array, options: Array) -> void:
	var row := _row(parent, title)
	var picker := OptionButton.new()
	picker.custom_minimum_size.x = 200
	for text: String in names:
		picker.add_item(text)
	picker.selected = options.find(Settings.values[key])
	picker.item_selected.connect(func(index: int) -> void: Settings.put(key, options[index]))
	row.add_child(picker)


func _bind_row(action: String, title: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	var text := label(18)
	text.text = title
	text.custom_minimum_size.x = 200
	row.add_child(text)
	var button := Button.new()
	button.text = Settings.bind_name(action)
	button.custom_minimum_size.x = 180
	button.add_theme_font_size_override("font_size", 17)
	button.add_theme_stylebox_override("normal", box(Color(1, 1, 1, 0.08), 6))
	button.pressed.connect(func() -> void:
		binding = action
		button.text = "press a key")
	row.add_child(button)
	return row


func _theme() -> Theme:
	var theme := Theme.new()
	theme.default_font_size = 21
	theme.set_font("font", "Button", FONT)
	theme.set_stylebox("normal", "Button", slanted(Color(1, 1, 1, 0.07), 14))
	theme.set_stylebox("hover", "Button", slanted(Color(1, 1, 1, 0.16), 14))
	theme.set_stylebox("pressed", "Button", slanted(Color(ACCENT, 0.5), 14))
	theme.set_stylebox("focus", "Button", StyleBoxEmpty.new())
	theme.set_stylebox("normal", "OptionButton", box(Color(1, 1, 1, 0.08), 8))
	theme.set_stylebox("hover", "OptionButton", box(Color(1, 1, 1, 0.16), 8))
	theme.set_stylebox("normal", "LineEdit", box(Color(0, 0, 0, 0.35), 6))
	var bar := box(Color(1, 1, 1, 0.14), 0, 3)
	bar.content_margin_top = 3
	bar.content_margin_bottom = 3
	theme.set_stylebox("slider", "HSlider", bar)
	var filled := box(ACCENT, 0, 3)
	theme.set_stylebox("grabber_area", "HSlider", filled)
	theme.set_stylebox("grabber_area_highlight", "HSlider", filled)
	return theme
