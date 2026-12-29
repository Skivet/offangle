extends ScaledLayer
## Main menu, pause menu and settings.

const Crosshair := preload("res://crosshair.gd")

@onready var player: Player = $"../Player"
@onready var tuning: ScaledLayer = $"../Tuning"
@onready var viewmodel: Node3D = $"../Player/Camera/Viewmodel"

const SideButton := preload("res://side_button.gd")
const Choice := preload("res://choice.gd")
const Toggle := preload("res://toggle.gd")
const Vote := preload("res://vote.gd")

var shade := ColorRect.new()
var blur := ShaderMaterial.new()
var side := VBoxContainer.new()
var page := PanelContainer.new()
## Which page is open, to mark it on the side.
var current := ""
var opening: Tween
var in_game := false
var restart := Callable()
var was_over := false
var connecting := false
var online := false
## The action waiting for a new key, if any.
var binding := ""
var binding_button: Button
var binding_pad := false
## Which part of the settings is open.
var tab := ""
## The two teams to pick from: yours first, each with a button and who is in it.
var team_buttons: Array[Button] = []
var team_names: Array[Label] = []
var team_lists: Array[Label] = []
var team_note: Label
## The vote on the open page, to notice when it changes.
var vote_shown := {}
var vote_note: Label
var updates: HTTPRequest = preload("res://updates.gd").new()


func _ready() -> void:
	root.theme = _theme()
	blur.shader = preload("res://style/blur.gdshader")
	blur.set_shader_parameter("amount", 0.0)
	shade.material = blur
	shade.set_anchors_preset(Control.PRESET_FULL_RECT)
	root.add_child(shade)
	side.position = Vector2(84, 96)
	side.custom_minimum_size.x = 330
	side.add_theme_constant_override("separation", 2)
	root.add_child(side)
	page.position = Vector2(500, 84)
	page.custom_minimum_size = Vector2(960, 0)
	page.add_theme_stylebox_override("panel", frame(36))
	page.visibility_changed.connect(_on_page_changed)
	root.add_child(page)

	Pad.setup(player, self)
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
	# Closing the chat goes on with the game, so it comes first.
	var chat := get_tree().get_first_node_in_group("chat")
	if chat and chat.typing:
		chat.close()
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
	if page.visible and current == "Vote":
		_watch_vote()
	# Nothing in the way of the city before a game starts.
	if root.visible and not in_game:
		viewmodel.hide()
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
	var chat := get_tree().get_first_node_in_group("chat")
	if binding:
		_take_bind(event)
	elif event.is_action_pressed("ui_cancel") and chat.typing:
		chat.close()
		get_viewport().set_input_as_handled()
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_ESCAPE:
		if root.visible:
			back()
		else:
			open()
		get_viewport().set_input_as_handled()


func back() -> void:
	if page.visible:
		page.hide()
	else:
		leave_menu()


## Goes on playing, if there is a game to go back to.
func leave_menu() -> void:
	if in_game and (online or not was_over):
		resume()


func turn_tab(by: int) -> void:
	if page.visible and current == "Settings":
		var index := posmod(TABS.find(tab) + by, TABS.size())
		Pad.last_index = index
		_show_settings(TABS[index])


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("return_to_spawn") and not player.paused and player.get_time_left() < 0.0:
		player.return_to_spawn()


func _on_page_changed() -> void:
	if not page.visible:
		current = ""
	if opening:
		opening.kill()
	opening = create_tween().set_parallel().set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	opening.tween_property(blur, "shader_parameter/amount", 1.0 if page.visible else 0.0, 0.16).from_current()
	if page.visible:
		page.modulate.a = 0.0
		page.position.x = 520
		opening.tween_property(page, "modulate:a", 1.0, 0.12)
		opening.tween_property(page, "position:x", 500.0, 0.16)
	_mark_side()


func _mark_side() -> void:
	for button in side.get_children():
		if button is SideButton:
			button.current = current != "" and button.text == current


func _fill_side() -> void:
	_clear(side)
	side.add_child(Logo.new(330))
	_space(side, 34)
	if was_over:
		side.add_child(_button("Play again", func() -> void: play(restart), true))
		_space(side, 18)
	elif in_game:
		side.add_child(_button("Resume", resume, true))
		_space(side, 18)
	if online:
		if not player.get_round().is_empty():
			_side_button("Change team", _show_teams)
		_side_button("Vote", _show_vote)
		_side_button("Leave server", _leave)
		_space(side, 18)
	side.add_child(caption("Play"))
	_space(side, 4)
	_side_button("Play online", _show_online)
	_side_button("Bomb rounds", _show_rounds)
	_side_button("Deathmatch", _show_deathmatch)
	_space(side, 18)
	side.add_child(caption("Practice"))
	_space(side, 4)
	_side_button("Range", func() -> void: play(player.start_practice))
	_side_button("Throws", func() -> void: play(player.start_throw_practice))
	_space(side, 18)
	_side_button("Settings", _show_settings)
	_side_button("Quit", func() -> void: get_tree().quit())
	_space(side, 22)
	if updates.newer:
		side.add_child(_button("Get version %s" % updates.newer, updates.open_page, true))
		_space(side, 10)
	var version := plain(15, Color(DIM, 0.7))
	version.text = "Version %s" % ProjectSettings.get_setting("application/config/version")
	side.add_child(version)
	_mark_side()


func _side_button(text: String, action: Callable) -> void:
	var button := SideButton.new()
	button.text = text
	button.pressed.connect(action)
	side.add_child(button)


func _show_rounds() -> void:
	var rows := _new_page("Bomb rounds", "Attackers plant the bomb at A or B, defenders stop them. No respawns until the next\nround, and the teams swap sides at half time.")
	_map_choice(rows, "Map")
	_choice(rows, "Guns", "competitive", ["Cost points you earn", "Free to pick"], [true, false])
	_number(rows, "Players per team", "team_size", 1, 5, 1, "%d")
	_choice(rows, "Difficulty", "difficulty", ["Easy", "Normal", "Hard"], [0, 1, 2])
	_choice(rows, "First to", "first_to", ["4 rounds", "7 rounds", "13 rounds"], [4, 7, 13])
	_space(rows, 16)
	var start := func(watch: bool) -> void:
		play(func() -> void:
			player.set_difficulty(Settings.values.difficulty)
			player.choose_map(Settings.values.map)
			player.start_rounds(Settings.values.team_size, Settings.values.first_to, Settings.values.competitive, watch))
	_side_by_side(rows, [_button("Start", start.bind(false), true), _button("Just watch the bots", start.bind(true))])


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
	team_names.clear()
	var cards := HBoxContainer.new()
	cards.add_theme_constant_override("separation", 16)
	rows.add_child(cards)
	for change: bool in [false, true]:
		var card := PanelContainer.new()
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var style := box(Color(1, 1, 1, 0.05), 22, 8)
		style.border_width_top = 3
		style.border_color = ENEMY if change else FRIEND
		card.add_theme_stylebox_override("panel", style)
		var column := VBoxContainer.new()
		column.add_theme_constant_override("separation", 6)
		card.add_child(column)
		column.add_child(caption("Other team" if change else "Your team", ENEMY if change else FRIEND))
		var side_name := title(30)
		column.add_child(side_name)
		team_names.append(side_name)
		var list := plain(19, DIM)
		list.custom_minimum_size.y = 148
		column.add_child(list)
		team_lists.append(list)
		var button := _button("Switch to this team" if change else "Play in this team", func() -> void:
			player.change_team(change)
			resume(), not change)
		column.add_child(button)
		team_buttons.append(button)
		cards.add_child(card)
	_space(rows, 4)
	team_note = plain(17, DIM)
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
		team_names[team].text = side_name
		var names := people[team].duplicate()
		if bots[team]:
			names.append("1 bot" if bots[team] == 1 else "%d bots" % bots[team])
		team_lists[team].text = "\n".join(names)
	var note := "Both teams attack in one half and defend in the other."
	if player.get_connection().get("changing_team", false):
		note = "You change teams as soon as you can. Pick your own team to stay."
	elif bots[1] == 0:
		note = "The other team is full. You get a place when someone leaves or wants to trade."
	elif not team_note.get_meta("first") and now.phase in ["live", "after"]:
		note = "A change happens before the next round."
	team_note.text = note


## Answers the vote that is going on, or starts one.
func _show_vote() -> void:
	var vote := player.get_vote()
	vote_shown = _without_time(vote)
	vote_note = plain(17, DIM)
	if vote:
		var rows := _new_page("Vote", Vote.question(vote))
		var names := Vote.options(vote)
		var buttons := []
		for i in names.size():
			var button := _button("%s  ·  %d" % [names[i], vote.votes[i]], func() -> void:
				player.vote(i)
				resume(), vote.yours == i)
			button.disabled = vote.result >= 0
			buttons.append(button)
		_side_by_side(rows, buttons)
		rows.add_child(vote_note)
		_watch_vote()
		return
	var rows := _new_page("Vote", "It happens as soon as more than half of the people on the server say yes.")
	rows.add_child(_button("Start the match again", _propose.bind(-1)))
	var others := Array(player.get_server_maps()).filter(func(map: int) -> bool: return map != player.get_map_number())
	if others:
		_space(rows, 10)
		rows.add_child(caption("Or go to another map now"))
		_side_by_side(rows, others.map(func(map: int) -> Button:
			return _button(Player.get_map_names()[map], _propose.bind(map))))
	vote_note.text = "You can ask once a minute."
	if player.get_server_maps().size() > 1:
		vote_note.text += " After each match, everyone votes for the next map."
	rows.add_child(vote_note)


func _propose(map: int) -> void:
	player.propose(map)
	resume()


func _without_time(vote: Dictionary) -> Dictionary:
	var rest := vote.duplicate()
	rest.erase("seconds")
	return rest


func _watch_vote() -> void:
	var vote := player.get_vote()
	if _without_time(vote) != vote_shown:
		_show_vote()
	elif vote:
		var decided := Vote.outcome(vote)
		vote_note.text = decided if decided else "%d seconds left" % vote.seconds


func _show_online(trouble := "") -> void:
	var rows := _new_page("Play online", "Got an invite? Copy it, then press the button. The game remembers it.")
	if trouble:
		var text := plain(21, Color(1.0, 0.45, 0.35))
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
	rows.add_child(caption("Or open a server on this computer"))
	_choice(rows, "Mode", "host_mode", ["Bomb rounds", "Deathmatch"], [0, 1])
	_map_choice(rows, "First map in bomb rounds")
	_choice(rows, "Guns in bomb rounds", "competitive", ["Cost points you earn", "Free to pick"], [true, false])
	_choice(rows, "Bots", "difficulty", ["Easy", "Normal", "Hard"], [0, 1, 2])
	_text(rows, "Password", "host_password", "none: anyone can join", 64, true)
	var note := plain(17, DIM)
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
			values.first_to if rounds else values.minutes, values.difficulty, values.map, values.host_password)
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


const TABS: Array[String] = ["Mouse", "Game", "Keys", "Controller", "Buttons", "Crosshair", "Graphics", "Video", "Sound"]


func _show_settings(which := "Mouse") -> void:
	tab = which
	var rows := _new_page("Settings")
	var tabs := Choice.new()
	tabs.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	tabs.setup(TABS, TABS.find(tab))
	tabs.chosen.connect(func(index: int) -> void: _show_settings(TABS[index]))
	rows.add_child(tabs)
	_space(rows, 8)
	match tab:
		"Mouse":
			_number(rows, "Mouse sensitivity (same as CS)", "sensitivity", 0.1, 8.0, 0.01, "%.2f")
			_number(rows, "Sensitivity with sights up", "sights_sensitivity", 0.3, 2.0, 0.01, "%.2f")
		"Game":
			_toggle(rows, "Pick up guns by walking over them", "auto_pickup")
			_toggle(rows, "Switch to a gun picked up that way", "auto_equip")
			_space(rows, 8)
			var note := label(17, Color(0.86, 0.89, 0.97))
			note.text = "You can always take a gun you look at with %s. The bomb is picked up either way." % Settings.hint("use")
			rows.add_child(note)
		"Keys":
			var keys := GridContainer.new()
			keys.columns = 2
			keys.add_theme_constant_override("h_separation", 40)
			keys.add_theme_constant_override("v_separation", 1)
			for action: Array in Settings.ACTIONS:
				keys.add_child(_bind_row(action[0], action[1]))
			rows.add_child(keys)
		"Controller":
			_number(rows, "Turning speed", "pad_speed", 60, 600, 5, "%d")
			_number(rows, "Turning speed with sights up", "pad_sights", 0.2, 1.5, 0.05, "%.2f")
			_number(rows, "Finer aim at small tilts", "pad_curve", 1.0, 3.0, 0.1, "%.1f")
			_number(rows, "Dead zone of the sticks", "pad_dead_zone", 0.0, 0.4, 0.01, "%.2f")
			_toggle(rows, "Invert up and down", "pad_invert")
			_toggle(rows, "Duck stays on until pressed again", "pad_duck_toggle")
		"Buttons":
			var buttons := GridContainer.new()
			buttons.columns = 2
			buttons.add_theme_constant_override("h_separation", 40)
			buttons.add_theme_constant_override("v_separation", 4)
			for action: Array in Settings.ACTIONS:
				if not action[0] in Settings.NOT_ON_PAD:
					buttons.add_child(_bind_row(action[0], action[1], true))
			rows.add_child(buttons)
		"Crosshair":
			_crosshair_page(rows)
		"Graphics":
			var levels := _row(rows, "Quality")
			var level := Choice.new()
			level.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			level.setup(["Low", "Medium", "High", "Ultra"], Settings.quality())
			level.chosen.connect(func(index: int) -> void:
				Settings.use_quality(index)
				_show_settings("Graphics"))
			levels.add_child(level)
			# Changing one of these can make it a level of its own, or none.
			var again := func() -> void: level.setup(["Low", "Medium", "High", "Ultra"], Settings.quality())
			_choice(rows, "Antialiasing", "antialiasing", ["Off", "Fast", "2x", "4x", "8x"], [0, -1, 1, 2, 3], again)
			_choice(rows, "Shadow edges", "shadows", ["Low", "Medium", "High", "Ultra"], [0, 1, 2, 3], again)
			_choice(rows, "Shading in corners", "shading", ["Off", "On", "Fine"], [0, 1, 2], again)
			_choice(rows, "Reflections on the ground", "reflections", ["Off", "Puddles", "Everywhere"], [0, 1, 2], again)
			_choice(rows, "Surfaces", "detail", ["Flat", "Detailed"], [0, 1], again)
			_choice(rows, "Glow around lights", "glow", ["Off", "On"], [false, true], again)
			_choice(rows, "Portal picture quality", "portal_quality", ["Low", "Medium", "Full"], [0.5, 0.75, 1.0], again)
			_choice(rows, "Resolution (lower is faster)", "render_scale", ["50%", "67%", "80%", "Full"], [0.5, 0.67, 0.8, 1.0])
		"Video":
			_number(rows, "Field of view (CS uses 90)", "fov", 70, 120, 1, "%d")
			_toggle(rows, "Fullscreen", "fullscreen")
			_choice(rows, "Frame cap", "max_fps", ["158", "240", "400", "None"], [158, 240, 400, 0])
			_toggle(rows, "Vsync (adds input delay)", "vsync")
			_choice(rows, "Gun skin", "gun_skin", Style.SKINS.map(func(skin: Dictionary) -> String: return skin.name), [0, 1, 2])
			_number(rows, "Gun movement while running", "view_bob", 0.0, 1.5, 0.05, "%.2f")
			_toggle(rows, "Show speed, spread and fps", "show_stats")
		"Sound":
			_number(rows, "Volume", "volume", 0.0, 1.0, 0.01, "%.2f")
			_number(rows, "City in the background", "city_volume", 0.0, 1.0, 0.01, "%.2f")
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
	player.pad_sights = Settings.values.pad_sights
	player.wear(Settings.values.gun_skin)
	player.auto_pickup = Settings.values.auto_pickup
	player.auto_equip = Settings.values.auto_equip


func _take_bind(event: InputEvent) -> void:
	if binding_pad:
		_take_pad_bind(event)
		return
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


func _take_pad_bind(event: InputEvent) -> void:
	var code := -1
	if event is InputEventJoypadButton and event.pressed:
		code = event.button_index
	elif event is InputEventJoypadMotion and event.axis >= JOY_AXIS_TRIGGER_LEFT and event.axis_value > 0.6:
		code = 100 + event.axis
	elif not (event is InputEventKey and event.pressed and event.physical_keycode == KEY_ESCAPE):
		return
	get_viewport().set_input_as_handled()
	# The button for the menu always stays that.
	if code >= 0 and code != JOY_BUTTON_START:
		Settings.bind_pad(binding, code)
	binding = ""
	_show_settings("Buttons")


# Building blocks.

func _new_page(title: String, subtitle := "") -> VBoxContainer:
	_clear(page)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 10)
	var heading := title(42)
	heading.text = title
	rows.add_child(heading)
	if subtitle:
		var text := plain(19, DIM)
		text.text = subtitle
		rows.add_child(text)
	_space(rows, 10)
	page.add_child(rows)
	page.reset_size()
	current = "Change team" if title == "Pick your team" else title
	page.show()
	_mark_side()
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
	button.focus_mode = Control.FOCUS_NONE
	button.alignment = HORIZONTAL_ALIGNMENT_CENTER
	button.pressed.connect(action)
	if strong:
		button.add_theme_stylebox_override("normal", box(ACCENT, 13))
		button.add_theme_stylebox_override("hover", box(ACCENT.lightened(0.35), 13))
		button.add_theme_stylebox_override("pressed", box(ACCENT.darkened(0.2), 13))
		for state: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			button.add_theme_color_override(state, Color(0.06, 0.07, 0.04))
	return button


func _side_by_side(parent: Node, buttons: Array) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	for button: Control in buttons:
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(button)
	parent.add_child(row)


## A setting: its name on the left, what changes it on the right.
func _row(parent: Node, title: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.custom_minimum_size.y = 42
	row.add_theme_constant_override("separation", 14)
	var text := plain(20)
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
	slider.custom_minimum_size.x = 340
	slider.focus_mode = Control.FOCUS_NONE
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var entry := LineEdit.new()
	entry.text = format % Settings.values[key]
	entry.custom_minimum_size.x = 86
	entry.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	entry.alignment = HORIZONTAL_ALIGNMENT_CENTER
	slider.value_changed.connect(func(value: float) -> void:
		Settings.put(key, value)
		entry.text = format % value)
	# Exact values, such as a sensitivity copied from CS, can be typed.
	var accept := func(_text := "") -> void:
		if entry.text.is_valid_float():
			slider.value = entry.text.to_float()
		entry.text = format % slider.value
	entry.focus_mode = Control.FOCUS_CLICK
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
	entry.custom_minimum_size.x = 440
	entry.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	entry.text_changed.connect(func(text: String) -> void: Settings.put(key, text.strip_edges()))
	row.add_child(entry)


func _toggle(parent: Node, title: String, key: String) -> void:
	var row := _row(parent, title)
	var check := Toggle.new()
	check.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	check.set_pressed_no_signal(Settings.values[key])
	check.toggled.connect(func(on: bool) -> void: Settings.put(key, on))
	row.add_child(check)


func _choice(parent: Node, title: String, key: String, names: Array, options: Array, after := Callable()) -> void:
	var row := _row(parent, title)
	var picker := Choice.new()
	picker.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	picker.setup(names, options.find(Settings.values[key]))
	picker.chosen.connect(func(index: int) -> void:
		Settings.put(key, options[index])
		if after:
			after.call())
	row.add_child(picker)


func _map_choice(parent: Node, title: String) -> void:
	var names := Array(Player.get_map_names())
	_choice(parent, title, "map", names, range(names.size()))


func _bind_row(action: String, title: String, pad := false) -> HBoxContainer:
	var row := HBoxContainer.new()
	var text := plain(18, Color(0.88, 0.91, 0.98))
	text.text = title
	text.custom_minimum_size.x = 244
	row.add_child(text)
	var button := Button.new()
	button.text = Settings.bind_name(action)
	if pad:
		button.text = Settings.pad_name(Settings.pad_binds.get(action, -1))
		if button.text == "":
			button.text = "not set"
	button.custom_minimum_size.x = 180
	button.add_theme_font_size_override("font_size", 17)
	button.focus_mode = Control.FOCUS_NONE
	button.add_theme_stylebox_override("normal", box(Color(1, 1, 1, 0.08), 5, 5))
	button.add_theme_stylebox_override("hover", box(Color(1, 1, 1, 0.17), 5, 5))
	button.add_theme_stylebox_override("pressed", box(Color(1, 1, 1, 0.24), 5, 5))
	button.pressed.connect(func() -> void:
		binding = action
		binding_pad = pad
		button.text = "press a button" if pad else "press a key"
		button.add_theme_stylebox_override("normal", box(ACCENT, 5, 5))
		button.add_theme_color_override("font_color", Color(0.06, 0.07, 0.04)))
	row.add_child(button)
	return row


func _theme() -> Theme:
	var theme := Theme.new()
	theme.default_font = TEXT
	theme.default_font_size = 20
	theme.set_font("font", "Button", STRONG)
	theme.set_font_size("font_size", "Button", 20)
	theme.set_color("font_color", "Button", Color.WHITE)
	theme.set_stylebox("normal", "Button", box(Color(1, 1, 1, 0.08), 13))
	theme.set_stylebox("hover", "Button", box(Color(1, 1, 1, 0.17), 13))
	theme.set_stylebox("pressed", "Button", box(Color(1, 1, 1, 0.24), 13))
	theme.set_stylebox("focus", "Button", StyleBoxEmpty.new())
	var field := box(Color(0, 0, 0, 0.35), 7, 6)
	field.content_margin_left = 12
	field.set_border_width_all(1)
	field.border_color = Color(1, 1, 1, 0.12)
	theme.set_stylebox("normal", "LineEdit", field)
	var active := field.duplicate()
	active.border_color = ACCENT
	theme.set_stylebox("focus", "LineEdit", active)
	theme.set_color("font_placeholder_color", "LineEdit", Color(DIM, 0.6))
	theme.set_color("caret_color", "LineEdit", ACCENT)
	theme.set_color("selection_color", "LineEdit", Color(ACCENT, 0.3))
	var bar := box(Color(1, 1, 1, 0.14), 0, 2)
	bar.content_margin_top = 2
	bar.content_margin_bottom = 2
	theme.set_stylebox("slider", "HSlider", bar)
	var filled := box(ACCENT, 0, 2)
	theme.set_stylebox("grabber_area", "HSlider", filled)
	theme.set_stylebox("grabber_area_highlight", "HSlider", filled)
	theme.set_icon("grabber", "HSlider", _knob(9.0, Color.WHITE))
	theme.set_icon("grabber_highlight", "HSlider", _knob(11.0, Color.WHITE))
	return theme


## A smooth round knob for sliders.
func _knob(radius: float, color: Color) -> ImageTexture:
	var image := Image.create_empty(24, 24, false, Image.FORMAT_RGBA8)
	for x in 24:
		for y in 24:
			var away := Vector2(x - 11.5, y - 11.5).length()
			image.set_pixel(x, y, Color(color, clampf(radius - away + 0.5, 0.0, 1.0)))
	return ImageTexture.create_from_image(image)
