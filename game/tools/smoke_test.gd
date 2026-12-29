extends SceneTree
## Plays the game with synthetic input, checks the result, and saves pictures.
##
##   godot --path game -s tools/smoke_test.gd -- --no-save [parts] [/output/folder]
##
## The part `join` needs a running server, given as `address=127.0.0.1:27128`.

var player: Player
var camera: Camera3D
var shots: Array[Dictionary] = []
var failures := 0
var out := ""
var menu: ScaledLayer
var bot_shots := 0


func _initialize() -> void:
	_run()


func _run() -> void:
	root.add_child(load("res://main.tscn").instantiate())
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("/"):
			out = argument
	await process_frame
	player = root.get_node("Main/Player")
	camera = player.get_node("Camera")
	menu = root.get_node("Main/Menu")
	player.shot.connect(func(info: Dictionary) -> void:
		if info.shooter == 0:
			shots.append(info)
		else:
			bot_shots += 1)

	# On a Mac the window comes to the front, goes back and returns. Controllers
	# only count in front.
	var in_front := 0
	for i in 40:
		in_front = in_front + 1 if root.has_focus() else 0
		if in_front == 5:
			break
		await _seconds(0.1)
	_check("opens in the menu, paused", player.paused and menu.root.visible)

	# Parts named on the command line, or all of them.
	var parts := {"weapons": _weapons, "guns": _guns.bind([[KEY_2, 1, "smg"], [KEY_5, 2, "marksman"], [KEY_4, 0, "rifle"], [0, 3, "pistol"]]), "new_guns": _guns.bind([[KEY_1, 4, "heavy"], [KEY_3, 5, "shotgun"], [KEY_6, 6, "sniper"]]), "shop": _shop, "menus": _menus, "controller": _controller, "controller_plant": _controller_plant, "loose": _loose, "cover": _cover, "boost": _boost, "mates": _mates, "watching": _watching, "sensor": _sensor, "bomb": _bomb, "bomb_in_hand": _bomb_in_hand, "movement": _movement, "shooting": _shooting, "deathmatch": _deathmatch,
		"portals": _portals, "grenades": _grenades, "rounds": _rounds, "cistern": _cistern, "marks": _marks, "chat": _chat, "sounds": _sounds, "throws": _throws, "portal_grenade": _portal_grenade, "portal_blast": _portal_blast, "host": _host, "votes": _votes, "join": _join}
	var wanted := Array(OS.get_cmdline_user_args()).filter(func(a: String) -> bool: return a in parts)
	for part: String in wanted if wanted else parts.keys().filter(func(p: String) -> bool: return p != "join"):
		await parts[part].call()

	quit(1 if failures else 0)


func _movement() -> void:
	menu.play(player.start_practice)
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


## A made-up controller.
func _pad(code: int, pressed: bool) -> void:
	if code >= 100:
		# Triggers move through many values.
		for part: float in ([0.1, 0.4, 0.7, 1.0] if pressed else [0.8, 0.3, 0.0]):
			_stick(code - 100, part)
		return
	var event := InputEventJoypadButton.new()
	event.device = 7
	event.button_index = code as JoyButton
	event.pressed = pressed
	Input.parse_input_event(event)


func _stick(axis: int, value: float, device := 7) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = device
	event.axis = axis as JoyAxis
	event.axis_value = value
	Input.parse_input_event(event)


func _pad_tap(code: int) -> void:
	_pad(code, true)
	_pad(code, false)
	await _seconds(0.08)


func _controller() -> void:
	var pad := root.get_node("Pad")
	var settings := root.get_node("Settings")
	pad.trusted = [7] as Array[int]
	menu.open()
	_stick(JOY_AXIS_LEFT_Y, 1.0, 6)
	await _seconds(0.2)
	_check("unknown controllers are ignored", not pad.active)
	# From the menu into a game, with the controller only.
	await _pad_tap(JOY_BUTTON_A)
	_check("the first press marks a place", pad.active and pad.outline.visible and not menu.page.visible)
	while pad._focus().text != "Bomb rounds":
		await _pad_tap(JOY_BUTTON_DPAD_DOWN)
	await _pad_tap(JOY_BUTTON_A)
	_check("opens a page and goes there", menu.page.visible and menu.page.is_ancestor_of(pad._focus()))
	await _save("controller_menu")
	await _pad_tap(JOY_BUTTON_B)
	_check("goes back to where it was", not menu.page.visible and pad._focus().text == "Bomb rounds")
	menu._show_settings("Keys")
	await _pad_tap(JOY_BUTTON_RIGHT_SHOULDER)
	_check("shoulder buttons turn the settings' pages", menu.tab == "Controller")
	await _save("controller_settings")
	menu._show_settings("Buttons")
	await _seconds(0.1)
	var page: Control = menu.page
	_check("all buttons fit on the screen", page.position.y + page.size.y <= menu.root.size.y)
	await _save("controller_buttons")
	menu._show_settings("Controller")
	for i in 40:
		if pad._focus() is HSlider:
			break
		await _pad_tap(JOY_BUTTON_DPAD_DOWN)
	var speed: float = settings.values.pad_speed
	await _pad_tap(JOY_BUTTON_DPAD_RIGHT)
	_check("sliders move (%.0f to %.0f)" % [speed, settings.values.pad_speed], settings.values.pad_speed > speed)
	settings.put("pad_speed", speed)
	menu.binding = "portal_a"
	menu.binding_pad = true
	_pad(JOY_BUTTON_LEFT_SHOULDER, true)
	_pad(JOY_BUTTON_LEFT_SHOULDER, false)
	_check("buttons can be changed", settings.pad_binds.portal_a == JOY_BUTTON_LEFT_SHOULDER and settings.pad_binds.previous_weapon == -1)
	settings.pad_binds = settings.PAD.duplicate()

	menu.play(player.start_practice)
	await _seconds(0.3)
	_stick(JOY_AXIS_LEFT_Y, -1.0)
	await _seconds(0.8)
	_check("the stick runs as fast as W (%.1f)" % player.get_speed(), absf(player.get_speed() - 215.0) < 0.5)
	await _pad_tap(JOY_BUTTON_LEFT_STICK)
	await _seconds(0.5)
	_check("clicking it sprints (%.1f)" % player.get_speed(), player.get_speed() > 230.0)
	_stick(JOY_AXIS_LEFT_Y, -0.4)
	await _seconds(0.7)
	var walking := player.get_speed()
	_check("a small tilt walks (%.1f)" % walking, walking > 60.0 and walking < 150.0)
	_stick(JOY_AXIS_LEFT_Y, -0.05)
	await _seconds(0.5)
	_check("the dead zone stands still (%.1f)" % player.get_speed(), player.get_speed() < 0.5)
	await _pad_tap(JOY_BUTTON_B)
	await _seconds(0.3)
	_check("duck stays on", Input.is_action_pressed("duck"))
	_pad(JOY_BUTTON_A, true)
	await _seconds(0.15)
	_check("jumping ends it", not player.is_on_ground() and not Input.is_action_pressed("duck"))
	_pad(JOY_BUTTON_A, false)
	await _seconds(0.8)

	player.teleport(Vector3(-40, 1, 380), 0.0, 0.0)
	await _seconds(0.2)
	var before := camera.rotation.y
	var start := Time.get_ticks_usec()
	_stick(JOY_AXIS_RIGHT_X, 1.0)
	await _seconds(0.3)
	_stick(JOY_AXIS_RIGHT_X, 0.0)
	var passed := (Time.get_ticks_usec() - start) / 1000000.0
	await _frames(2)
	var rate := -rad_to_deg(angle_difference(before, camera.rotation.y)) / passed
	_check("the view turns at the chosen speed (%.0f of %.0f)" % [rate, speed], absf(rate - speed) < speed * 0.08)
	before = camera.rotation.x
	_stick(JOY_AXIS_RIGHT_Y, -0.8)
	await _seconds(0.1)
	_stick(JOY_AXIS_RIGHT_Y, 0.0)
	await _frames(2)
	_check("pushing it forward looks up", camera.rotation.x > before + 0.02)
	shots.clear()
	_pad(105, true)
	await _seconds(0.05)
	_pad(105, false)
	await _seconds(0.4)
	_check("one pull of the trigger is one bullet (%d)" % shots.size(), shots.size() == 1)
	_pad(104, true)
	await _seconds(0.5)
	_check("the other one raises the sights", player.get_sights() > 0.95)
	_pad(104, false)
	var ammo := player.get_ammo()
	await _pad_tap(JOY_BUTTON_X)
	_check("reloads (%d left)" % ammo, player.get_reload_progress() >= 0.0)
	var slot := player.get_slot()
	await _pad_tap(JOY_BUTTON_RIGHT_SHOULDER)
	_check("changes weapons", player.get_slot() != slot)
	_stick(JOY_AXIS_LEFT_Y, -1.0)
	_pad(105, true)
	await _pad_tap(JOY_BUTTON_START)
	_check("opens the menu and lets go of everything", menu.root.visible and not Input.is_action_pressed("fire"))
	_stick(JOY_AXIS_LEFT_Y, 0.0)
	_pad(105, false)
	await _pad_tap(JOY_BUTTON_START)
	_check("and closes it", not menu.root.visible)

	menu.play(player.start_rounds.bind(5, 4, true, false))
	await _seconds(0.8)
	var shop: Control = get_first_node_in_group("shop")
	_check("the shop is open", shop.visible)
	for i in 12:
		if shop.marked == 7:
			break
		await _pad_tap(JOY_BUTTON_DPAD_DOWN if shop.marked < 5 else JOY_BUTTON_DPAD_LEFT)
	await _pad_tap(JOY_BUTTON_A)
	_check("buys the marked thing", player.get_shop()[7].owned == 1)
	await _save("controller_shop")
	await _pad_tap(JOY_BUTTON_B)
	_check("and closes without ducking", not shop.visible and not Input.is_action_pressed("duck"))
	await _save("controller_round")
	_key(KEY_F9, true)
	_key(KEY_F9, false)
	_check("the keyboard takes over again", not pad.active and settings.hint("fire") == "Left mouse")
	pad.trusted.clear()


func _controller_plant() -> void:
	root.get_node("Pad").trusted = [7] as Array[int]
	# Alone in the team, you have the bomb.
	menu.play(player.start_rounds.bind(1, 4, false, false))
	await _seconds(0.5)
	while player.get_round().phase != "live":
		await _seconds(0.1)
	_check("attacks with the bomb", player.get_round().attacking and player.get_round().bomb_carrier == 0)
	_pad(105, true)
	await _seconds(0.1)
	_pad(105, false)
	await _pad_tap(JOY_BUTTON_X)
	_check("X reloads out in the street", player.get_reload_progress() >= 0.0)
	var site: Array = player.get_sites()[1]
	var middle: Vector3 = (site[1] + site[2]) / 2.0 / 0.0254
	player.teleport(Vector3(middle.x, 1, middle.z), 0.0, 0.0)
	await _seconds(0.3)
	_pad(JOY_BUTTON_X, true)
	await _seconds(0.5)
	await _save("controller_plant")
	_check("and plants at a site", player.get_work().x > 0.2)
	var hands: Node3D = root.get_node("Main/Player/Camera/Viewmodel")
	_check("with the hands on the bomb and no gun", player.is_planting() and hands.bomb.visible and hands.guns.all(func(g: Node3D) -> bool: return not g.visible))
	for i in 50:
		if player.get_round().bomb == "planted" or not player.get_fighters()[0].alive:
			break
		await _seconds(0.1)
	_check("until the bomb is down", player.get_round().bomb == "planted")
	_pad(JOY_BUTTON_X, false)
	await _seconds(0.5)
	_check("without its pin", not root.get_node("Main/Objective").bomb.get_node("Pin").visible)
	_check("then the gun comes back up", not hands.bomb.visible and hands.guns.any(func(g: Node3D) -> bool: return g.visible))


func _cover() -> void:
	menu.play(player.start_practice)
	for place: Array in [["wood", 452.0, true], ["steel", 592.0, false]]:
		# The dummy stands behind the crate, 280 units away.
		player.teleport(Vector3(place[1], 1, -60), 0.0, -rad_to_deg(atan2(24.0, 280.0)))
		await _seconds(0.5)
		shots.clear()
		_mouse(true)
		_mouse(false)
		await _seconds(0.3)
		var hit: bool = shots.size() == 1 and shots[0].target >= 0
		_check("a bullet %s %s" % ["goes through" if place[2] else "stays in front of", place[0]], hit == place[2])
		if place[2]:
			_check("and loses damage (%.0f)" % shots[0].damage, shots[0].damage > 10.0 and shots[0].damage < 30.0)
			_check("it leaves two holes", shots[0].holes.size() == 4)
	await _save("cover")


## Throwing the bomb: a long press, and it can be fetched again.
func _bomb() -> void:
	# Alone in the team, you have it.
	menu.play(player.start_rounds.bind(1, 4, false, false))
	await _seconds(0.5)
	var early: Dictionary = root.get_node("Main/Hud").strip_rows[9]
	_check("before the round, you can't miss that you have the bomb", early.back.is_visible_in_tree() and early.name.visible)
	# In pixels of the picture, whatever the size of the interface.
	var edge: float = (early.back.get_global_transform_with_canvas() * Vector2(early.back.size.x, 0)).x
	var wide: int = root.get_texture().get_width()
	_check("and it fits beside the screen's edge (%d of %d)" % [edge, wide], edge < wide - 20)
	await _save("bomb_early")
	while player.get_round().phase != "live":
		await _seconds(0.1)
	var site: Array = player.get_sites()[1]
	var middle: Vector3 = (site[1] + site[2]) / 2.0 / 0.0254
	player.teleport(Vector3(middle.x, 1, middle.z), 90.0, 8.0)
	await _seconds(0.4)
	var from: Vector3 = player.get_fighters()[0].position
	var hud: Node = root.get_node("Main/Hud")
	var row: Dictionary = hud.strip_rows[hud.BOMB]
	_check("the bomb is listed with your weapons", row.back.is_visible_in_tree() and row.key.text == "0")
	player.teleport(Vector3(0, 1, 900), 0.0, 0.0)
	await _seconds(0.4)
	_check("and nothing about it covers the view", hud.prompt.get_child_count() == 0)
	# As if the time had passed: the enemy is on the way.
	hud.bomb_since -= hud.BOMB_LOUD
	await _seconds(0.1)
	_check("its name goes away", row.back.visible and not row.name.visible)
	await _save("bomb_listed")
	player.teleport(Vector3(middle.x, 1, middle.z), 90.0, 8.0)
	await _seconds(0.4)
	_key(KEY_G, true)
	await _seconds(0.12)
	_check("a moment is not enough", player.get_round().bomb == "carried")
	await _seconds(0.35)
	var flying := player.get_round()
	_check("holding G throws the bomb", flying.bomb == "dropped" and flying.bomb_flies)
	await _save("bomb_thrown")
	_key(KEY_G, false)
	await _seconds(0.1)
	_check("and it leaves the list", not row.back.visible)
	_check("and leaves you the gun", player.get_fighters()[0].gun >= 0 and player.get_loose().is_empty())
	await _seconds(2.0)
	var lying := player.get_round()
	var bomb: Node3D = root.get_node("Main/Objective").bomb
	_check("it lies flat some way off (%.1f m)" % lying.bomb_at.distance_to(from), not lying.bomb_flies and lying.bomb_at.distance_to(from) > 2.0
			and bomb.visible and bomb.basis.y.y > 0.99)
	await _save("bomb_lying")
	player.teleport(lying.bomb_at / 0.0254 + Vector3.UP, 0.0, 0.0)
	await _seconds(0.3)
	_check("walking over it picks it up", player.get_round().bomb == "carried")
	_tap(KEY_G)
	await _seconds(0.15)
	_check("a short press throws the gun", player.get_fighters()[0].gun < 0 and player.get_round().bomb == "carried")


## The bomb in your hands: throwing it like a grenade, and planting it. All before
## the enemy gets there, who hardly hits anything.
func _bomb_in_hand() -> void:
	menu.play(player.start_rounds.bind(1, 4, false, false))
	await _seconds(0.5)
	while player.get_round().phase != "live":
		await _seconds(0.1)
	for value: Array in [["bot_reaction", 1.0], ["bot_aim_error", 5.0], ["bot_turn_speed", 2.0], ["bot_headshots", 0.0]]:
		player.set_tuning(value[0], value[1])
	var hud: Node = root.get_node("Main/Hud")
	var row: Dictionary = hud.strip_rows[hud.BOMB]
	var hands: Node3D = root.get_node("Main/Player/Camera/Viewmodel")
	var site: Array = player.get_sites()[1]
	var middle: Vector3 = (site[1] + site[2]) / 2.0 / 0.0254
	# In your hands, it is thrown like a grenade.
	_tap(KEY_0)
	await _seconds(0.6)
	_check("0 takes the bomb in both hands", player.get_slot() == 9 and hands.bomb.visible and hands.guns.all(func(g: Node3D) -> bool: return not g.visible))
	_check("and the list says so", row.name.visible and row.name.text == "Bomb")
	await _save("bomb_in_hand")
	_mouse(true)
	await _seconds(0.3)
	_check("holding the button only takes aim", player.is_pin_pulled() and player.get_round().bomb == "carried")
	await _save("bomb_aimed")
	_mouse(false)
	await _seconds(0.12)
	_check("letting go throws it", player.get_round().bomb == "dropped" and hands.throwing > 0.0)
	await _save("bomb_let_go")
	await _seconds(1.6)
	_check("and the gun is back in hand", player.get_slot() == 0 and hands.guns[0].visible)
	player.teleport(player.get_round().bomb_at / 0.0254 + Vector3.UP, 0.0, 0.0)
	await _seconds(0.2)
	_check("and the bomb can be fetched", player.get_round().bomb == "carried")
	# Planting: the code, then the pin.
	player.teleport(Vector3(middle.x, 1, middle.z), 90.0, -10.0)
	await _seconds(0.3)
	var pin: Node3D = hands.bomb.get_node("Pin")
	_key(KEY_E, true)
	for moment: Array in [["code", 0.3], ["grip", 0.6], ["pull", 0.70], ["away", 0.75], ["live", 0.93]]:
		while player.get_arming() < moment[1] and player.get_round().bomb == "carried" and player.get_fighters()[0].alive:
			await process_frame
		var here := player.get_arming() > 0.0
		_check("planting, %s" % moment[0], here and pin.visible == (moment[1] < 0.8) and hands.armed == (moment[1] > 0.68))
		await _save("plant_" + moment[0])
	_key(KEY_E, false)
	await _seconds(0.3)
	_check("the pin is back if you stop", player.get_round().bomb == "carried" and player.get_arming() == 0.0)
	player.reset_tuning()


## After you died: the hands and the gun of the teammate you look through.
func _watching() -> void:
	menu.play(player.start_rounds.bind(5, 4, false, false))
	var hands: Node3D = root.get_node("Main/Player/Camera/Viewmodel")
	var seen := {}
	var looks := 0
	var missing := 0
	var wrong := 0
	var untold := 0
	var began := Time.get_ticks_msec()
	while Time.get_ticks_msec() - began < 58000 and (looks < 400 or seen.size() < 2):
		await process_frame
		if player.get_round().phase == "live" and player.get_fighters()[0].alive:
			# Right in front of an enemy, that doesn't take long.
			for other: Dictionary in player.get_fighters():
				if other.alive and not other.friend and other != player.get_fighters()[0]:
					var ahead := Vector3(-sin(other.yaw), 0.0, -cos(other.yaw)) * 90.0
					player.teleport(other.position / 0.0254 + ahead + Vector3.UP * 2.0, 0.0, 0.0)
			await _seconds(0.5)
		var who := player.get_watched()
		var now: Dictionary = player.get_fighters()[who]
		if who == 0 or not now.alive or hands.whose != who:
			continue
		looks += 1
		untold += int(not root.get_node("Main/Hud").damage.is_visible_in_tree())
		if not seen.has(who):
			seen[who] = true
			await _save("watching_%d" % seen.size())
			continue
		if looks % 150 == 0:
			_mouse(true)
			_mouse(false)
		if hands.crosshair.scope:
			continue
		missing += int(not hands.is_visible_in_tree() or not hands.hands.is_visible_in_tree())
		var held: int = now.gun if now.holding == 0 else now.sidearm if now.holding == 7 else -1
		if held >= 0 and not now.planting:
			wrong += int(not hands.guns[held].is_visible_in_tree())
	_check("teammates were watched (%d, %d frames)" % [seen.size(), looks], looks >= 400 and seen.size() >= 2)
	_check("in casual rounds your damage shows right away (%d without)" % untold, untold <= 1)
	_check("always with their hands (%d without)" % missing, missing == 0)
	_check("and the gun they hold (%d without)" % wrong, wrong <= seen.size() * 3)


## Hurting a teammate: less than an enemy, with a warning and no hit marker.
func _mates() -> void:
	for competitive: bool in [true, false]:
		menu.play(player.start_rounds.bind(2, 4, competitive, false))
		await _seconds(0.5)
		while player.get_round().phase != "live":
			await _seconds(0.1)
		var mate := -1
		for i in player.get_fighters().size():
			if player.get_fighters()[i].friend:
				mate = i
		var full: float = player.get_fighters()[mate].health
		var warned := false
		# They walk about, so try from all sides.
		for i in 24:
			var at: Vector3 = player.get_fighters()[mate].position / 0.0254
			var side := Vector3(0, 0, 70).rotated(Vector3.UP, i * TAU / 8.0)
			player.teleport(at + side + Vector3.UP, rad_to_deg(i * TAU / 8.0), -14.0)
			await _seconds(0.05)
			_mouse(true)
			await _seconds(0.03)
			_mouse(false)
			await _seconds(0.07)
			if player.get_fighters()[mate].health < full:
				var marker: Control = root.get_node("Main/Sight/Hitmarker")
				warned = marker.mate and marker.details.text.begins_with("TEAMMATE")
				await _save("mates")
				break
			if not player.get_fighters()[mate].alive or player.get_round().phase != "live":
				break
		var lost: float = full - player.get_fighters()[mate].health
		if competitive:
			_check("a bullet hurts a teammate a little (%.0f)" % lost, lost > 1.0 and lost < 50.0)
			_check("and you are told", warned)
		else:
			_check("casual rounds have none of that", lost == 0.0)
	var hud: Node = root.get_node("Main/Hud")
	var two := [{"name": "me"}, {"name": "pal", "friend": true}]
	_check("a teammate's kill is called that", hud._about_death(two, {"killer": 1, "late_by": 0.0})[0][1] == "Killed by pal, your teammate")


func _boost() -> void:
	menu.play(player.start_practice)
	# Next to the platform stands a dummy that never moves.
	for place: Array in [["alone the platform is too high", Vector3(676, 1, 380), 20.0], ["from a head you get onto it", Vector3(676, 74, 410), 100.0]]:
		player.teleport(place[1], -90.0, 0.0)
		await _seconds(0.4)
		if place[2] > 50.0:
			_check("a head holds you", player.is_on_ground() and player.get_fighters()[0].position.y > 1.5)
			await _save("boost")
		_key(KEY_W, true)
		_key(KEY_SPACE, true)
		await _seconds(1.0)
		_key(KEY_SPACE, false)
		_key(KEY_W, false)
		await _seconds(0.3)
		var high := player.get_fighters()[0].position.y as float
		_check("%s (%.2f m)" % [place[0], high], (high > 2.0) == (place[2] > 50.0))


func _loose() -> void:
	menu.play(player.start_practice)
	player.teleport(Vector3(0, 1, 1000), 180.0, -10.0)
	await _seconds(0.5)
	var first: int = player.get_fighters()[0].gun
	_tap(KEY_G)
	await _seconds(0.1)
	_check("G drops the gun in hand", player.get_loose().size() == 1 and player.get_fighters()[0].gun < 0)
	await _save("loose_flying")
	await _seconds(1.5)
	var lying: Array = player.get_loose()[0]
	_check("it comes to rest", lying[5] and lying[1] == first)
	_tap(KEY_G)
	await _seconds(0.1)
	_check("the small pistol stays", player.get_loose().size() == 1)
	_tap(KEY_4)
	player.teleport(Vector3(0, 1, 1000), 90.0, -10.0)
	await _seconds(0.4)
	_tap(KEY_G)
	await _seconds(0.1)
	await _seconds(1.5)
	_check("the portal gun goes too", player.get_loose().size() == 2)

	# Look at the first from two steps away.
	var spot: Vector3 = lying[2]
	player.teleport(Vector3(spot.x, 0.0, spot.z - 1.6) / 0.0254 + Vector3.UP, 180.0, -44.0)
	await _seconds(0.4)
	_check("offers the gun you look at (%d)" % player.get_takeable(), player.get_takeable() == first)
	await _save("loose_offer")
	_tap(KEY_E)
	await _seconds(0.1)
	_check("E takes it", player.get_fighters()[0].gun == first and player.get_slot() == 0 and player.get_loose().size() == 1)

	root.get_node("Pad").trusted = [7] as Array[int]
	await _seconds(0.4)
	_pad(105, true)
	await _seconds(0.05)
	_pad(105, false)
	await _seconds(0.3)
	await _pad_tap(JOY_BUTTON_DPAD_DOWN)
	await _seconds(1.5)
	player.teleport(player.get_loose()[-1][2] / 0.0254 * Vector3(1, 0, 1) + Vector3(0, 1, -60), 180.0, -44.0)
	await _seconds(0.4)
	await _pad_tap(JOY_BUTTON_X)
	_check("on a controller, X takes it instead of reloading", player.get_fighters()[0].gun == first and player.get_reload_progress() < 0.0)
	await _seconds(0.4)
	await _pad_tap(JOY_BUTTON_X)
	_check("and reloads again after that", player.get_reload_progress() >= 0.0)
	root.get_node("Pad").trusted.clear()

	# A round among bots: the dead leave their guns.
	menu.play(player.start_rounds.bind(5, 4, false, true))
	for i in 400:
		await _seconds(0.1)
		if player.get_loose().size() >= 4:
			break
	await _seconds(1.0)
	var all := player.get_loose()
	_check("the dead leave their guns (%d)" % all.size(), all.size() >= 4)
	_check("each is drawn once", root.get_node("Main/LooseGuns").get_child_count() == all.size())
	var place: Vector3 = all[0][2]
	var eye := Camera3D.new()
	root.add_child(eye)
	eye.global_position = place + Vector3(1.6, 1.5, 1.6)
	eye.look_at(place)
	eye.current = true
	await _seconds(0.2)
	await _save("loose_dead")
	eye.queue_free()
	camera.current = true


func _shooting() -> void:
	menu.play(player.start_practice)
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
	shots.clear()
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


func _quality_levels() -> void:
	var settings := root.get_node("Settings")
	var air: Environment = root.get_node("Main/Environment").environment
	var before: Array = [air.ambient_light_energy, air.fog_density, air.adjustment_contrast]
	var kept := true
	for level in settings.QUALITY.size():
		settings.use_quality(level)
		kept = kept and settings.quality() == level and air.ssao_enabled == (settings.values.shading > 0)
	_check("every graphics level is recognized and used", kept)
	_check("no level changes brightness or haze", before == [air.ambient_light_energy, air.fog_density, air.adjustment_contrast])
	settings.put("shading", 0)
	_check("a mix of settings is no level", settings.quality() == -1)
	settings.use_quality(2)


## Labels stay as printed while Shift is held, on a keyboard that answers with what
## a key types right now.
func _key_labels() -> void:
	var settings := root.get_node("Settings")
	var real: Callable = settings.read_label
	var held := [false]
	settings.read_label = func(code: int) -> int:
		return {KEY_1: KEY_EXCLAM, KEY_2: KEY_AT}.get(code, code) if held[0] else {KEY_Q: KEY_A}.get(code, code)
	settings.labels.clear()
	_shift(false)
	await _frames(2)
	_check("labels follow the keyboard", settings.code_name(KEY_1) == "1" and settings.code_name(KEY_Q) == "A")
	held[0] = true
	_shift(true)
	await _frames(2)
	_check("Shift changes no label", settings.code_name(KEY_1) == "1" and settings.code_name(KEY_Q) == "A")
	_check("nor one shown for the first time", settings.code_name(KEY_2) == "2")
	held[0] = false
	_shift(false)
	await _frames(2)
	_check("nor afterwards", settings.code_name(KEY_1) == "1" and settings.code_name(KEY_2) == "2")
	settings.read_label = real
	settings.labels.clear()


func _shift(down: bool) -> void:
	var event := InputEventMouseMotion.new()
	event.shift_pressed = down
	Input.parse_input_event(event)


func _menus() -> void:
	await _key_labels()
	menu.open()
	await _save("menu")
	menu._show_deathmatch()
	await _save("menu_deathmatch")
	for tab: String in menu.TABS:
		menu._show_settings(tab)
		await _save("settings_" + tab.to_lower())
		var end: float = menu.page.position.y + menu.page.size.y
		_check("the %s settings fit on the screen (%d of %d)" % [tab, end, menu.root.size.y], end <= menu.root.size.y)
	_crosshairs()
	_quality_levels()
	var settings := root.get_node("Settings")
	settings.values.merge({"name": "Someone", "address": "play.example.org", "password": "ab-c", "fov": 100.0}, true)
	settings.reset()
	_check("a reset keeps who and where you are", settings.values.fov == 90.0 and settings.values.name == "Someone"
			and settings.values.address == "play.example.org" and settings.values.password == "ab-c")
	menu._show_online()
	await _save("menu_online")
	for line: String in ["play.example.org#ab-c#d", " <https://play.example.org/#ab-c#d>\n", "`play.example.org#ab-c#d`"]:
		var invite := Invite.read(line)
		_check("reads the invite %s" % line.strip_edges(), invite == {"address": "play.example.org", "password": "ab-c#d"})
	_check("reads an invite without password", Invite.read("192.0.2.1:27128") == {"address": "192.0.2.1:27128", "password": ""})
	_check("invites survive the trip", Invite.read(Invite.write("192.0.2.1", "x y")) == {"address": "192.0.2.1", "password": "x y"})
	for line: String in ["", "hello", "see you at 8. ok?", "#secret", "a.b c#d", "-\nplay.example.org#x"]:
		_check("no invite in '%s'" % line.c_escape(), Invite.read(line).is_empty())
	DisplayServer.clipboard_set("nothing useful")
	menu._join_invite()
	_check("stays in the menu without an invite", not menu.connecting and menu.page.visible)
	await _save("menu_no_invite")
	var updates: Node = menu.updates
	for bad: Variant in [null, {"message": "Not Found"}, [1, {}, {"tag_name": "v0.0.9"}, {"tag_name": "v99.x.1"}]]:
		updates.compare(bad)
	_check("no notice without a newer version", updates.newer == "")
	updates.compare([{"tag_name": "v98.1.9"}, {"tag_name": "v98.1.10"}, {"tag_name": "v0.0.1"}])
	_check("notices the newest version", updates.newer == "98.1.10")
	menu.open()
	await _save("menu_update")


func _crosshairs() -> void:
	var settings := root.get_node("Settings")
	var drawn: GDScript = load("res://crosshair.gd")
	var before: Dictionary = settings.values.duplicate()
	menu._use_crosshair(drawn.from_numbers([9, -4, 3, 1, 5, 0, 12, 0, 3]))
	settings.put("crosshair_color", Color(1.0, 0.2, 0.4, 0.6))
	var code: String = drawn.write_code(settings.values)
	var read: Dictionary = drawn.read_code(" %s\n" % code)
	_check("a crosshair survives as code %s" % code, read.size() == 10 and read.keys().all(func(k: String) -> bool:
		return read[k].is_equal_approx(settings.values[k]) if read[k] is Color else read[k] == settings.values[k]))
	for bad: String in ["", "XH", "XH-ff0000ff-1-2-3", code + "-1", code.replace("-9-", "-999-"), code.replace("ff", "zz"), "play.example.org#x"]:
		_check("no crosshair in '%s'" % bad, drawn.read_code(bad).is_empty())
	for key: String in before:
		settings.put(key, before[key])


func _weapons() -> void:
	menu.play(player.start_practice)
	var camera: Camera3D = player.get_node("Camera")
	await _seconds(0.5)
	var wide := camera.fov
	await _save("weapon_rifle")
	_mouse(true, MOUSE_BUTTON_RIGHT)
	await _seconds(0.4)
	_check("sights come up and zoom in", player.get_sights() == 1.0 and camera.fov < wide * 0.85)
	await _save("weapon_sights")
	_key(KEY_W, true)
	await _seconds(0.6)
	_check("slow with sights up (%.0f)" % player.get_speed(), absf(player.get_speed() - 107.5) < 2.0)
	_mouse(true)
	await _seconds(0.45)
	await _save("weapon_sights_firing")
	_mouse(false)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	_key(KEY_W, false)
	await _seconds(0.5)
	_check("sights go down again", player.get_sights() == 0.0 and is_equal_approx(camera.fov, wide))

	player.teleport(Vector3(0, 1, 1300), 0.0, 0.0)
	_key(KEY_W, true)
	_key(KEY_SHIFT, true)
	await _seconds(0.8)
	_check("sprints (%.0f)" % player.get_speed(), absf(player.get_speed() - 279.5) < 2.0)
	await _save("weapon_sprint")
	_key(KEY_CTRL, true)
	await _seconds(0.25)
	_check("ducking slides (%.0f)" % player.get_speed(), player.is_sliding() and player.get_speed() > 290.0)
	await _save("weapon_slide")
	_key(KEY_CTRL, false)
	await _seconds(0.6)
	_check("and ends", not player.is_sliding() and absf(player.get_speed() - 279.5) < 2.0)
	shots.clear()
	_mouse(true)
	await _frames(2)
	_check("shoots at once while sprinting", shots.size() == 1)
	_mouse(false)
	_key(KEY_SHIFT, false)
	_key(KEY_W, false)
	await _seconds(0.4)

	var seen := []
	for i in 9:
		_mouse(true, MOUSE_BUTTON_WHEEL_DOWN)
		_mouse(false, MOUSE_BUTTON_WHEEL_DOWN)
		await _seconds(0.08)
		seen.append(player.get_slot())
	_check("scrolling goes through everything %s" % [seen], seen == [7, 6, 1, 2, 3, 4, 5, 8, 0])
	# Fine wheels report every notch as eight small steps.
	seen.clear()
	for notch in 3:
		for i in 8:
			_turn_wheel(0.125)
			# As quick as a finger is, whatever the frame rate.
			if i % 4 == 3:
				await process_frame
		await _seconds(0.08)
		seen.append(player.get_slot())
	_check("a notch in small steps is one weapon %s" % [seen], seen == [7, 6, 1])
	await _seconds(0.4)
	# macOS reports how fast it turns instead, so there every event counts.
	if OS.get_name() != "macOS":
		_turn_wheel(0.25)
		await _seconds(0.1)
		_check("touching the wheel does nothing", player.get_slot() == 1)
	await _seconds(0.4)
	var changes := 0
	var last := player.get_slot()
	var began := Time.get_ticks_msec()
	while Time.get_ticks_msec() - began < 1000:
		_turn_wheel(1.0)
		await process_frame
		changes += int(player.get_slot() != last)
		last = player.get_slot()
	_check("a wheel that spins freely doesn't rush (%d in a second)" % changes, changes >= 10 and changes <= 21)
	_tap(KEY_3)
	await _seconds(0.5)
	_check("knife in hand", player.get_slot() == 6)
	await _save("weapon_knife")
	var swings := []
	var note := func(info: Dictionary) -> void: swings.append(info.stab)
	player.swung.connect(note)
	_mouse(true)
	_mouse(false)
	await _seconds(0.12)
	await _save("weapon_slash")
	await _seconds(0.5)
	_mouse(true, MOUSE_BUTTON_RIGHT)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(0.2)
	await _save("weapon_stab")
	_check("slashes and stabs %s" % [swings], swings == [false, true])
	_key(KEY_W, true)
	await _seconds(0.8)
	_check("faster with the knife (%.0f)" % player.get_speed(), absf(player.get_speed() - 250.0) < 2.0)
	_key(KEY_W, false)
	player.swung.disconnect(note)
	_old_keys()
	await _vault()


## Onto a crate in the attackers' base, 80 units high, by holding jump.
func _vault() -> void:
	menu.play(player.start_throw_practice)
	await _seconds(0.4)
	player.teleport(Vector3(-380, 1, 1260), 0.0, 0.0)
	await _seconds(0.3)
	_key(KEY_W, true)
	await _seconds(0.25)
	_key(KEY_SPACE, true)
	var seen := false
	var highest := 0.0
	for i in 400:
		await process_frame
		if player.is_vaulting() and not seen:
			seen = true
			if not out.is_empty():
				await RenderingServer.frame_post_draw
				root.get_texture().get_image().save_png(out.path_join("weapon_vault.png"))
		highest = maxf(highest, player.get_fighters()[0].position.y / 0.0254)
		if highest > 79.0 and player.is_on_ground():
			break
	_key(KEY_W, false)
	_key(KEY_SPACE, false)
	_check("holding jump vaults onto a crate (%.0f)" % highest, seen and highest > 79.0 and highest < 90.0)



## Keys chosen in an older version keep working.
func _old_keys() -> void:
	var settings := root.get_node("Settings")
	var file := ConfigFile.new()
	file.set_value("binds", "walk", [KEY_SHIFT])
	file.set_value("binds", "clear_holes", [KEY_C])
	file.set_value("binds", "jump", [KEY_SPACE, -MOUSE_BUTTON_WHEEL_DOWN])
	file.set_value("binds", "reload", [KEY_F])
	var before: Dictionary = settings.binds.duplicate()
	for action: String in ["walk", "clear_holes", "jump", "reload"]:
		settings.binds[action] = file.get_value("binds", action)
	settings._make_room(file)
	var b: Dictionary = settings.binds
	_check("Shift sprints, C walks", b.sprint == [KEY_SHIFT] and b.walk == [KEY_C] and b.clear_holes == [KEY_V])
	_check("the wheel switches, Space jumps", b.next_weapon == [-MOUSE_BUTTON_WHEEL_DOWN] and b.jump == [KEY_SPACE])
	_check("a key chosen for something else stays there", b.reload == [KEY_F])
	_check("the number keys get the new order", b.slot_7 == [KEY_3] and b.slot_8 == [KEY_2] and b.slot_2 == [KEY_4] and b.slot_6 == [KEY_8] and b.buy == [KEY_B])
	settings.binds = before.duplicate()
	file.set_value("binds", "slot_3", [KEY_X])
	settings.binds.slot_3 = [KEY_X]
	file.set_value("binds", "slot_2", [KEY_2])
	settings.binds.slot_2 = [KEY_2]
	settings._make_room(file)
	_check("keys somebody chose stay", settings.binds.slot_3 == [KEY_X] and settings.binds.slot_2 == [KEY_2])
	settings.binds = before
	for action: String in before:
		settings._apply_bind(action)


func _guns(picks: Array) -> void:
	menu.play(player.start_practice)
	await _seconds(0.5)
	var shop: Control = root.get_node("Main/Hud").shop
	_check("the shop stays closed in practice", not shop.visible)
	# Pick each gun with B and its number, then take the pistol.
	for pick: Array in picks:
		if pick[0]:
			_tap(KEY_B)
			await _seconds(0.1)
			_check("B opens the shop", shop.visible)
			if pick[2] == "smg" or pick[2] == "shotgun":
				await _save("shop_free")
			_tap(pick[0])
			await _seconds(0.1)
			_tap(KEY_B)
		if pick[1] in [3, 4]:
			_tap(KEY_2)
		await _seconds(0.7)
		_check("%s in hand" % pick[2], player.get_gun() == pick[1] and not shop.visible)
		await _save("gun_" + pick[2])
		shots.clear()
		_mouse(true)
		await _seconds(0.5)
		_mouse(false)
		if pick[1] == 6:
			await _save("gun_sniper_bolt")
		var automatic: bool = pick[1] < 2
		_check("%s shoots (%d)" % [pick[2], shots.size()], shots.size() > 3 if automatic else shots.size() == (8 if pick[1] == 5 else 1))
		_check("shots know their gun", shots.all(func(s: Dictionary) -> bool: return s.gun == pick[1]))
		await _seconds(0.6)
		_mouse(true, MOUSE_BUTTON_RIGHT)
		await _seconds(0.9)
		await _save("gun_%s_sights" % pick[2])
		var scope: bool = root.get_node("Main/Sight/Crosshair").scope
		_check("only the two long rifles have a scope", scope == (pick[1] in [2, 6]))
		_mouse(false, MOUSE_BUTTON_RIGHT)
		await _seconds(0.5)
		_key(KEY_R, true)
		_key(KEY_R, false)
		await _seconds(0.8)
		if pick[1] == 0:
			await _save("gun_reload")
		_check("%s reloads" % pick[2], player.get_reload_progress() > 0.0)
		await _seconds(3.2)
		_check("%s is full again" % pick[2], player.get_ammo() == player.get_magazine())


func _shop() -> void:
	# As from the menu, where the practice range is already running.
	menu.play(player.start_practice)
	await _seconds(0.3)
	var asked := Time.get_ticks_msec()
	menu.play(player.start_rounds.bind(5, 4, true, false))
	_check("a new map is there within a second", Time.get_ticks_msec() - asked < 1000)
	var shop: Control = root.get_node("Main/Hud").shop
	await _seconds(1.0)
	_check("the shop opens by itself with 800 points", shop.visible and player.get_points() == 800)
	await _save("shop")
	_tap(KEY_4)
	await _seconds(0.1)
	_check("a rifle is too expensive", player.get_points() == 800 and player.get_main_gun() == -1)
	_tap(KEY_8)
	await _seconds(0.1)
	_check("a smoke costs 300", player.get_points() == 500 and player.carries(2))
	_check("buying doesn't switch weapons", player.get_slot() == 7)
	await _save("shop_bought")
	_tap(KEY_8)
	await _seconds(0.1)
	_check("two smokes fit", player.get_points() == 200)
	_tap(KEY_8)
	await _seconds(0.1)
	_check("pressing again returns them", player.get_points() == 800 and not player.carries(2))
	_tap(KEY_1)
	await _seconds(0.1)
	_check("a heavy pistol costs 700", player.get_points() == 100 and player.get_gun() == 4)
	_tap(KEY_1)
	await _seconds(0.1)
	_check("without it the small one is back", player.get_points() == 800 and player.get_gun() == 3)
	_tap(KEY_B)
	await _seconds(0.1)
	_check("B closes the shop", not shop.visible)
	_tap(KEY_4)
	await _seconds(0.1)
	_check("no portal gun without buying it", player.get_slot() == 7)
	_tap(KEY_B)
	_key(KEY_TAB, true)
	await _seconds(0.2)
	await _save("shop_board")
	_key(KEY_TAB, false)
	await _seconds(11.5)
	_check("closes when the round begins", not shop.visible and player.get_round().phase == "live")
	await _save("shop_live")


func _deathmatch() -> void:
	menu.play(func() -> void: player.start_deathmatch(7, 60.0))
	await _seconds(0.5)
	_check("deathmatch has everyone", player.get_fighters().size() == 8)
	_key(KEY_TAB, true)
	await _frames(3)
	_check("shows the scoreboard", root.get_node("Main/Hud").board.is_visible_in_tree())
	var before: float = player.get_node("Camera").global_rotation.y
	var motion := InputEventMouseMotion.new()
	motion.position = Vector2(root.size) / 2.0
	motion.global_position = motion.position
	motion.relative = Vector2(30.0 / (0.022 * player.sensitivity), 0)
	motion.screen_relative = motion.relative
	Input.parse_input_event(motion)
	await _frames(3)
	var turned := rad_to_deg(angle_difference(before, player.get_node("Camera").global_rotation.y))
	_check("can look around behind the scoreboard (%.1f deg)" % turned, absf(turned + 30.0) < 0.5)
	var frames := Engine.get_process_frames()
	for i in 6:
		await _seconds(1.0)
		await _save("deathmatch_%d" % i)
		if i == 0:
			_key(KEY_TAB, false)
	print("deathmatch fps: %d" % ((Engine.get_process_frames() - frames) / 6))
	_check("bots fight (%d shots)" % bot_shots, bot_shots > 10)
	await _joins_late()
	await _bodies()


## Whoever comes into a match that is going on hears nothing of what happened
## before.
func _joins_late() -> void:
	var hud: Node = root.get_node("Main/Hud")
	var died := 0
	for i in 400:
		died = player.get_fighters().filter(func(f: Dictionary) -> bool: return f.deaths > 0).size()
		if died >= 4:
			break
		await _seconds(0.1)
	player.game_started.emit()
	await _frames(3)
	var told: int = hud.feed.get_child_count()
	_check("old kills are no news (%d died, %d told)" % [died, told], died >= 4 and told <= 1)


## The dead lie on the ground, and the head of the living is where it is hit.
func _bodies() -> void:
	var fighters: Node = root.get_node("Main/Fighters")
	var lying := {}
	var highest := 0.0
	var off := 0.0
	var until := Time.get_ticks_msec() + 12000
	while lying.size() < 3 and Time.get_ticks_msec() < until:
		await process_frame
		var all := player.get_fighters()
		for i in range(1, all.size()):
			var body: Dictionary = fighters.bodies[i]
			if not body.root.visible:
				continue
			var head: Vector3 = body.head.global_position - body.root.global_position
			if body.fall and body.fall.time > 1.0:
				lying[i] = true
				highest = maxf(highest, head.y)
			elif body.fall == null and all[i].alive:
				off = maxf(off, head.distance_to(Player.get_head_center() - Vector3(0, all[i].drop, 0)))
	_check("the dead lie on the ground (%d, heads up to %.2f m)" % [lying.size(), highest], lying.size() > 0 and highest < 0.6)
	_check("heads are where they are hit (%.4f m off)" % off, off < 0.001)


func _portals() -> void:
	menu.play(player.start_practice)
	# Blue on the back wall, orange on the right-hand wall.
	player.teleport(Vector3(0, 1, 1300), 180.0, 0.0)
	await _seconds(0.3)
	_tap(KEY_4)
	await _seconds(0.45)
	_mouse(true)
	_mouse(false)
	await _seconds(0.4)
	_check("one portal", player.get_portals().size() == 1)
	player.teleport(Vector3(1300, 1, 1000), -90.0, 0.0)
	await _seconds(0.3)
	_mouse(true, MOUSE_BUTTON_RIGHT)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(0.5)
	var portals := player.get_portals()
	_check("two open portals", portals.size() == 2 and portals[0].open and portals[1].open)
	await _save("portal_front")
	await _marks_end(portals[1] if portals[1].place.origin.x > portals[0].place.origin.x else portals[0])
	player.teleport(Vector3(1420, 1, 1100), -50.0, 5.0)
	await _seconds(0.2)
	await _save("portal_side")
	# Walk through and look for any jump in the picture.
	player.teleport(Vector3(1500, 1, 1000), -90.0, 0.0)
	await _seconds(0.2)
	_key(KEY_W, true)
	var frame := 0
	while player.get_passages() == 0 and frame < 400:
		await process_frame
		if player.get_passages() == 0 and camera.global_position.x > 1590 * 0.0254 and frame < 1000 and not out.is_empty():
			root.get_texture().get_image().save_png(out.path_join("portal_step_before.png"))
		frame += 1
	await RenderingServer.frame_post_draw
	if not out.is_empty():
		root.get_texture().get_image().save_png(out.path_join("portal_step_after.png"))
	_check("walked through", player.get_passages() == 1)
	await _seconds(0.5)
	_key(KEY_W, false)
	_check("came out of the other wall (z %.0f)" % (camera.global_position.z / 0.0254),
			camera.global_position.z / 0.0254 < 1590 and camera.global_position.z / 0.0254 > 1300)
	await _save("portal_out")
	await _portal_through_portal()
	# Portals facing each other, with yourself in between.
	player.teleport(Vector3(0, 1, 1500), 180.0, 0.0)
	await _seconds(0.3)
	var frames := Engine.get_process_frames()
	await _seconds(1.0)
	print("fps with a portal filling the view: %d" % (Engine.get_process_frames() - frames))
	await _save("portal_close")


## The portal gun's shot goes in at one portal and on from the other.
func _portal_through_portal() -> void:
	player.teleport(Vector3(1300, 1, 1000), -90.0, 0.0)
	await _seconds(0.3)
	var portal: Dictionary = player.get_portals()[1]
	var turned: Transform3D = portal.exit * Transform3D(Basis(Vector3.UP, PI), Vector3.ZERO) * portal.place.affine_inverse()
	var eye := turned * camera.global_transform
	_mouse(true)
	_mouse(false)
	await _seconds(0.5)
	var now: Transform3D = player.get_portals()[0].place
	var nearest := Geometry3D.get_closest_point_to_segment(now.origin, eye.origin, eye.origin - eye.basis.z * 200.0)
	_check("a portal shot goes through a portal (%.2f m off)" % nearest.distance_to(now.origin),
			player.get_portal_shot()[3] and now.origin.distance_to(portal.exit.origin) > 2.0 and nearest.distance_to(now.origin) < 1.5)
	await _save("portal_through")


## Marks of bullets end where the wall does, and aren't seen in open portals.
func _marks_end(portal: Dictionary) -> void:
	var tried := 0
	var worst := 0.0
	var slopes := player.get_box_slopes()
	var boxes := player.get_solid_boxes()
	for i in boxes.size():
		var box := boxes[i]
		# A ramp doesn't fill its box.
		if slopes[i] != Vector4.ZERO:
			continue
		for side: float in [-1.0, 1.0]:
			# Three centimeters below the upper edge.
			var out_of := Vector3(side, 0, 0)
			var at := Vector3(box.position.x if side < 0.0 else box.end.x, box.end.y - 0.03, box.get_center().z)
			var free := func(point: Vector3) -> bool:
				return player.get_solid_boxes().all(func(other: AABB) -> bool: return not other.grow(0.001).has_point(point))
			if box.size.y < 0.5 or not free.call(at + out_of * 0.05) or not free.call(at - out_of * 0.01 + Vector3.UP * 0.05):
				continue
			var room := player.get_surface_room(at, out_of, Vector3(0, 0, 0.1), Vector3(0, 0.1, 0))
			tried += 1
			worst = maxf(worst, absf(room.z * 0.1 - 0.03) + float(room.w < 1.0))
	_check("marks end at the edge of walls (%d edges, %.4f m off)" % [tried, worst], tried > 3 and worst < 0.002)

	Engine.time_scale = 0.0
	var marks: Marks = root.get_node("Main/Effects").marks
	marks.clear()
	var place: Transform3D = portal.place
	var eye := Camera3D.new()
	root.add_child(eye)
	eye.look_at_from_position(place * Vector3(0, 0, 3.0), place.origin)
	eye.make_current()
	var pictures: Array[Image] = []
	for spots: Array in [[], [Vector2(0, 0), Vector2(0.3, 0.5), Vector2(-0.4, -0.6)], [Vector2(1.3, 0)]]:
		for spot: Vector2 in spots:
			marks.add(place * Vector3(spot.x, spot.y, 0), place.basis.z, false)
		await _frames(8)
		await RenderingServer.frame_post_draw
		var picture := root.get_texture().get_image()
		picture.convert(Image.FORMAT_RGB8)
		pictures.append(picture)
	var changed: float = pictures[0].compute_image_metrics(pictures[1], true).max
	_check("no marks float in an open portal (%.0f)" % changed, changed <= 2.0)
	changed = pictures[1].compute_image_metrics(pictures[2], true).max
	_check("but beside it they are seen (%.0f)" % changed, changed > 20.0)
	marks.clear()
	eye.queue_free()
	player.get_node("Camera").make_current()
	Engine.time_scale = 1.0


func _grenades() -> void:
	menu.play(player.start_practice)
	player.teleport(Vector3(0, 1, 380), 0.0, 8.0)
	_tap(KEY_5)
	await _seconds(0.5)
	_mouse(true)
	await _seconds(0.2)
	_check("shows where the throw will land", player.get_throw_preview().size() > 100)
	await _save("throw_preview")
	_mouse(false)
	await _seconds(0.2)
	_check("grenade is flying", player.get_flying().size() == 1)
	var waited := 0.0
	while player.get_smokes().is_empty() and waited < 8.0:
		await _seconds(0.1)
		waited += 0.1
	_check("smoke went off", player.get_smokes().size() == 1)
	await _seconds(0.25)
	await _save("smoke_blooming")
	await _seconds(1.5)
	await _save("smoke_full")
	await _smoke_hides()
	player.teleport(Vector3(0, 1, -300), 0.0, 0.0)
	_tap(KEY_1)
	await _seconds(0.5)
	_mouse(true)
	await _seconds(0.35)
	await _save("smoke_bullets")
	_mouse(false)
	var frames := Engine.get_process_frames()
	await _seconds(1.0)
	print("fps near smoke: %d" % (Engine.get_process_frames() - frames))
	_tap(KEY_6)
	await _seconds(0.5)
	player.teleport(Vector3(0, 1, -300), 0.0, -30.0)
	_mouse(true, MOUSE_BUTTON_RIGHT)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(1.75)
	_check("flash blinds (%.2f)" % player.get_blindness(), player.get_blindness() > 0.8)


func _portal_grenade() -> void:
	menu.play(player.start_practice)
	# One half out of sight to the right, the other behind.
	for half in 2:
		player.teleport(Vector3([900, 0][half], 1, [1000, 1250][half]), [-90.0, 180.0][half], 20.0)
		await _seconds(0.3)
		_tap(KEY_8)
		await _seconds(0.5)
		_check("portal pair in hand", player.get_slot() == 5)
		_mouse(true)
		await _seconds(0.2)
		if half == 0:
			await _save("portal_grenade_preview")
		var path := player.get_throw_preview()
		_mouse(false)
		var waited := 0.0
		while player.get_portals().size() <= half and waited < 7.0:
			await _seconds(0.1)
			waited += 0.1
		var portals := player.get_portals()
		_check("half %d opens (%.1f s)" % [half + 1, waited], portals.size() == half + 1 and portals[-1].thrown and portals[-1].open == (half == 1))
		_check("where the line showed", path.size() > 10 and portals[-1].place.origin.distance_to(path[-1]) < 1.6)
	await _seconds(0.4)
	await _save("portal_grenade_open")


func _portal_blast() -> void:
	menu.play(player.start_practice)
	player.teleport(Vector3(0, 1, 1300), 180.0, 0.0)
	await _seconds(0.3)
	_tap(KEY_4)
	await _seconds(0.45)
	_mouse(true)
	_mouse(false)
	await _seconds(0.4)
	_check("a portal to destroy", player.get_portals().size() == 1)
	_tap(KEY_7)
	await _seconds(0.5)
	_mouse(true, MOUSE_BUTTON_RIGHT)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(0.3)
	player.teleport(Vector3(0, 1, 1000), 180.0, 0.0)
	await _seconds(0.6)
	await _save("portal_blast_before")
	await _seconds(0.75)
	await _save("portal_blast_after")
	_check("the blast destroyed it", player.get_portals().is_empty())
	menu.play(player.start_rounds.bind(5, 4, false, false))
	await _seconds(0.5)
	while player.get_round().phase != "live":
		await _seconds(0.1)
	_tap(KEY_4)
	await _seconds(0.45)
	_mouse(true)
	_mouse(false)
	await _seconds(0.4)
	_check("one end alone costs nothing", player.get_portals().size() >= 1 and player.get_portal_waits() == Vector2.ZERO)
	player.teleport(player.get_fighters()[0].position / 0.0254, 100.0, 0.0)
	await _seconds(0.2)
	_mouse(true, MOUSE_BUTTON_RIGHT)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(1.0)
	var waits := player.get_portal_waits()
	var ring: Vector2 = root.get_node("Main/Sight/Crosshair").charge
	_check("a pair recharges (%.1f s)" % waits.x, waits.x > 8.0 and waits.y > 8.0 and ring.x < 0.2 and ring.y < 0.2)
	await _save("portal_recharge")


func _throws() -> void:
	menu.play(player.start_throw_practice)
	await _seconds(0.3)
	await _save("throws_overview")
	var lineup: Dictionary = player.get_lineups()[3]
	var direction: Vector3 = lineup.direction
	player.teleport(lineup.from / 0.0254, rad_to_deg(atan2(-direction.x, -direction.z)), rad_to_deg(asin(direction.y)))
	_tap(KEY_5)
	await _seconds(0.5)
	await _save("throws_marker")
	_mouse(true)
	await _seconds(0.1)
	_mouse(false)
	var waited := 0.0
	while player.get_smoke_spots().is_empty() and waited < 9.0:
		await _seconds(0.1)
		waited += 0.1
	var miss := 999.0 if player.get_smoke_spots().is_empty() else player.get_smoke_spots()[0].distance_to(lineup.lands)
	_check("marked throw lands on its spot (%.2f m off)" % miss, miss < 0.5)
	await _seconds(1.5)
	player.teleport(Vector3(-1080, 1, -420), 0.0, 0.0)
	await _seconds(0.2)
	await _save("throws_smoke")
	# The most expensive view there is: standing inside the smoke.
	player.teleport(lineup.lands / 0.0254 + Vector3(0, 1, 60), 0.0, 0.0)
	await _seconds(0.2)
	var frames := Engine.get_process_frames()
	await _seconds(1.0)
	print("fps inside smoke: %d" % (Engine.get_process_frames() - frames))
	await _save("throws_inside")


func _rounds() -> void:
	menu.play(player.start_rounds.bind(5, 4, true, true))
	await _seconds(1.0)
	_check("ten fighters", player.get_fighters().size() == 10)
	await _save("round_freeze")
	await _seconds(16.0)
	await _save("round_live")
	var frames := Engine.get_process_frames()
	var started := Time.get_ticks_msec()
	var pictures := 0
	var planted := false
	var ended := false
	# The longest of 109 measured rounds took 50 seconds.
	var damage: Control = root.get_node("Main/Hud").damage
	var too_soon := false
	for i in 500:
		await _seconds(0.1)
		var now := player.get_round()
		too_soon = too_soon or now.phase == "live" and damage.visible
		if now.bomb == "planted" and not planted:
			planted = true
			await _save("round_planted")
		if not player.get_fighters()[0].alive and pictures == 0 and player.get_watched() != 0:
			pictures = 1
			await _save("round_watching")
		if now.phase == "after":
			ended = true
			await _seconds(0.8)
			var banner: Control = root.get_node("Main/Hud").verdict
			_check("the banner says who won (%s, %s)" % [banner.shown.get("title"), banner.shown.get("wins")], banner.is_visible_in_tree()
					and banner.shown.title == ("ROUND WON" if now.won else "ROUND LOST") and banner.shown.wins == [now.wins, now.losses] and now.wins + now.losses == 1)
			_check("damage shows once the round is over, not before", not too_soon and damage.visible != player.get_fighters()[0].alive)
			await _save("round_after")
			break
	_check("the round came to an end", ended)
	var bar: Script = load("res://score_bar.gd")
	var stages := []
	for at: Array in [[1, 0, 0], [6, 3, 2], [7, 3, 3], [10, 6, 3], [12, 5, 6], [13, 6, 6]]:
		stages.append(bar.stage({"phase": "live", "first_to": 7, "number": at[0], "wins": at[1], "losses": at[2]})[0])
	_check("the score says how far the match is %s" % [stages], stages == ["First to 7 wins", "Sides switch next", "First to 7 wins", "MATCH POINT", "MATCH POINT", "FINAL ROUND"])
	var hud: Node = root.get_node("Main/Hud")
	var place := VBoxContainer.new()
	hud._say(place, [["#line", "Killed by %s" % hud._name_of({"name": "a|@x|b"})]])
	var words := place.find_children("*", "Label", true, false)
	_check("a name can't pretend to be a key", words.size() == 1 and words[0].text == "Killed by a\u00a6@x\u00a6b")
	var two := [{"name": "me"}, {"name": "foe"}]
	var told: Array = hud._about_death(two, {"killer": 1, "late_by": 11.6})
	_check("you are told how late your shot was", told.size() == 2 and told[1][1] == "Your last shot was 12 ms late")
	_check("and nothing if there was none", hud._about_death(two, {"killer": 1, "late_by": 0.0}).size() == 1)
	place.free()
	print("average fps in rounds: %d" % ((Engine.get_process_frames() - frames) / ((Time.get_ticks_msec() - started) / 1000.0)))


func _sensor() -> void:
	menu.play(player.start_practice)
	await _seconds(0.4)
	_check("no sensor yet", player.get_sensors().is_empty())
	_tap(KEY_9)
	await _seconds(0.5)
	_check("9 takes the sensor", player.get_slot() == 8)
	await _save("sensor_hand")
	_mouse(true, MOUSE_BUTTON_RIGHT)
	await _seconds(0.4)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(3.0)
	var sensors: Array = player.get_sensors()
	_check("it sticks where it lands", sensors.size() == 1 and sensors[0][3])
	if sensors.is_empty():
		return
	_check("and hears nobody standing", sensors[0][4] < 0.0)
	await _seconds(1.0)
	_key(KEY_D, true)
	await _seconds(0.35)
	_key(KEY_D, false)
	_key(KEY_A, true)
	await _seconds(0.35)
	_key(KEY_A, false)
	sensors = player.get_sensors()
	_check("running wakes it", sensors[0][4] >= 0.0 and sensors[0][5] == 1)
	await _save("sensor_hears")
	var drawn: Node3D = root.get_node("Main/Grenades").sensors.values()[0]
	_check("it is drawn there", drawn.position.distance_to(sensors[0][1]) < 0.01)
	# From close up, a little to the side.
	var at: Vector3 = sensors[0][1]
	var from: Vector3 = at + (camera.global_position - at).normalized() * 1.6
	player.teleport(Vector3(from.x, 0, from.z) / 0.0254 + Vector3.UP, 0.0, 0.0)
	await _seconds(0.3)
	var way: Vector3 = at - camera.global_position
	player.teleport(Vector3(from.x, 0, from.z) / 0.0254 + Vector3.UP, rad_to_deg(atan2(-way.x, -way.z)), rad_to_deg(asin(way.normalized().y)))
	await _seconds(0.3)
	await _save("sensor_near")
	_tap(KEY_1)
	await _seconds(0.6)
	_mouse(true)
	_mouse(false)
	await _seconds(0.3)
	_check("a shot breaks it", player.get_sensors().is_empty())

	# You attack first, and attackers have none.
	menu.play(player.start_rounds.bind(5, 4, true, false))
	await _seconds(1.0)
	var attacks: bool = player.get_round().attacking
	_check("only defenders are offered one", player.get_shop()[-1].offered != attacks)
	await _save("sensor_shop")


func _sounds() -> void:
	var sound := root.get_node("Sound")
	var named := RegEx.create_from_string("Sound\\.play(_at)?\\(\"([a-z_]+)\"")
	var missing := []
	for file in DirAccess.get_files_at("res://"):
		if file.ends_with(".gd"):
			for found in named.search_all(FileAccess.get_file_as_string("res://" + file)):
				if not sound.streams.has(found.get_string(2)):
					missing.append(found.get_string(2))
	_check("every sound exists %s" % [missing], missing.is_empty() and sound.streams.size() > 30)

	var record := AudioEffectRecord.new()
	AudioServer.add_bus_effect(0, record)
	record.set_recording_active(true)
	menu.play(player.start_practice)
	player.teleport(Vector3(0, 1, 1300), 180.0, 0.0)
	await _seconds(0.5)
	var heard := func(title: String) -> bool: return sound.flat.has(title) and sound.flat[title].playing
	_key(KEY_C, true)
	_key(KEY_S, true)
	await _seconds(0.7)
	_check("walking is silent", not heard.call("step"))
	_key(KEY_C, false)
	await _seconds(0.75)
	_check("running is not", heard.call("step"))
	_key(KEY_S, false)
	_mouse(true)
	await _seconds(0.1)
	_check("shots are heard", heard.call("shot"))
	await _seconds(0.4)
	_mouse(false)
	_tap(KEY_R)
	var parts := []
	var until := Time.get_ticks_msec() + 2600
	while Time.get_ticks_msec() < until:
		for part: String in ["mag_out", "mag_in", "bolt"]:
			if heard.call(part) and part not in parts:
				parts.append(part)
		await process_frame
	_check("a reload is heard in order %s" % [parts], parts == ["mag_out", "mag_in", "bolt"])

	# Blue on the back wall, orange on the right-hand wall, as in `portals`.
	player.teleport(Vector3(0, 1, 1300), 180.0, 0.0)
	_tap(KEY_4)
	await _seconds(0.7)
	_mouse(true)
	_mouse(false)
	await _seconds(0.4)
	player.teleport(Vector3(1300, 1, 1000), -90.0, 0.0)
	await _seconds(0.4)
	_mouse(true, MOUSE_BUTTON_RIGHT)
	_mouse(false, MOUSE_BUTTON_RIGHT)
	await _seconds(0.5)
	var place := func(source: Vector3) -> AudioStreamPlayer3D:
		sound.place(sound.pool[0], source)
		return sound.pool[0]
	var portals := player.get_portals()
	_check("two portals to listen through", portals.size() == 2 and portals[0].open)
	player.teleport(Vector3(1450, 1, 1000), -90.0, 0.0)
	await _seconds(0.2)
	var ahead := -camera.global_basis.z
	var ear := camera.global_position
	_check("sounds ahead are clear", place.call(ear + ahead).bus == &"Clear")
	_check("and duller from behind", place.call(ear - ahead * 2.0).bus == &"Behind")
	_check("and muffled behind walls", place.call(ear + ahead * 12.0).bus == &"Walls")
	if portals.size() == 2:
		var other: Transform3D = portals[0].place if portals[0].place.origin.distance_to(ear) > portals[1].place.origin.distance_to(ear) else portals[1].place
		var source := other.origin + other.basis.z * 1.0
		var at: Vector3 = place.call(source).global_position - ear
		_check("a sound at the far portal comes out of the near one (%.1f instead of %.1f m)" % [at.length(), source.distance_to(ear)],
				at.length() < source.distance_to(ear) and at.normalized().dot(ahead) > 0.9)

	menu.play(player.start_deathmatch.bind(9, 100.0))
	await _seconds(12.0)
	record.set_recording_active(false)
	if not out.is_empty():
		record.get_recording().save_to_wav(out.path_join("sounds.wav"))
	AudioServer.remove_bus_effect(0, AudioServer.get_bus_effect_count(0) - 1)


## The map with a floor below the street.
func _cistern() -> void:
	player.choose_map(2)
	menu.play(player.start_rounds.bind(1, 4, false, false))
	while player.get_round().phase != "live":
		await _seconds(0.1)
	player.teleport(Vector3(0, -100, 200), 0.0, 0.0)
	await _seconds(0.5)
	var feet: float = player.get_fighters()[0].position.y
	_check("stands in the cistern (%.2f m)" % feet, player.is_on_ground() and absf(feet + 3.25) < 0.05)
	_check("which is on the radar", not player.get_map_depths().is_empty())
	await _save("cistern")
	player.choose_map(0)


func _marks() -> void:
	menu.play(player.start_rounds.bind(5, 4, false, false))
	await _seconds(0.5)
	player.teleport(Vector3(0, 1, 1300), 0.0, -12.0)
	await _seconds(0.3)
	_mouse(true, MOUSE_BUTTON_MIDDLE)
	_mouse(false, MOUSE_BUTTON_MIDDLE)
	await _seconds(0.3)
	var marks := player.get_marks()
	_check("the middle mouse button marks a spot", marks.size() == 1 and marks[0].by == 0 and not marks[0].enemy)
	if marks:
		var away: Vector3 = marks[0].position - camera.global_position
		_check("where you look (%.1f m away)" % away.length(), away.z < -2.0 and absf(away.x) < 0.3 and marks[0].position.y < 0.2)
	await _save("mark_spot")
	player.teleport(Vector3(0, 1, 1300), 150.0, -5.0)
	await _save("mark_behind")
	await _seconds(6.0)
	_check("and it goes away again", player.get_marks().is_empty())
	# Bots shoot back, and walls get in the way: try all sides of everyone, over
	# several rounds.
	var found := false
	var tries := 0
	var dead := 0
	var until := Time.get_ticks_msec() + 45000
	while not found and Time.get_ticks_msec() < until:
		await _seconds(0.05)
		var fighters := player.get_fighters()
		if not fighters[0].alive or player.get_round().phase != "live":
			dead += 0 if fighters[0].alive else 1
			continue
		for index in fighters.size():
			var fighter: Dictionary = player.get_fighters()[index]
			if fighter.friend or not fighter.alive or found:
				continue
			var turn := tries * PI / 2
			tries += 1
			# Follow them, since they keep running.
			for frame in 4:
				var there: Vector3 = player.get_fighters()[index].position / 0.0254
				player.teleport(there + Vector3(0, 1, 160).rotated(Vector3.UP, turn), rad_to_deg(turn), -5.0)
				await _frames(1)
			_mouse(true, MOUSE_BUTTON_MIDDLE)
			_mouse(false, MOUSE_BUTTON_MIDDLE)
			await _seconds(0.12)
			found = player.get_marks().any(func(m: Dictionary) -> bool: return m.by == 0 and m.enemy)
			if found:
				await _save("mark_enemy")
			else:
				await _seconds(0.35)
	print("marks: %d tries, dead for %d checks" % [tries, dead])
	_check("pointing at an enemy marks the enemy", found)


func _type(text: String) -> void:
	for letter in text:
		for pressed: bool in [true, false]:
			var event := InputEventKey.new()
			event.physical_keycode = KEY_SPACE if letter == " " else OS.find_keycode_from_string(letter.to_upper())
			event.keycode = event.physical_keycode
			event.unicode = letter.unicode_at(0)
			event.pressed = pressed
			Input.parse_input_event(event)
		await process_frame


func _chat() -> void:
	player.host_address = "127.0.0.1"
	var settings := root.get_node("Settings")
	settings.values.name = "Host"
	settings.values.host_mode = 0
	settings.values.gun_skin = 1
	settings.changed.emit()
	menu._host()
	await _online_starts()
	var chat: Node = get_first_node_in_group("chat")
	await _seconds(0.5)
	var before := camera.global_position
	_tap(KEY_Y)
	await _frames(2)
	_check("Y opens the chat", chat.typing and chat.entry.text.is_empty())
	await _type("two wait at b")
	await _seconds(0.3)
	_check("typing goes into the chat (%s)" % chat.entry.text, chat.entry.text == "two wait at b")
	_check("and nowhere else", camera.global_position.distance_to(before) < 0.05 and not menu.root.visible)
	await _save("chat_typing")
	_tap(KEY_ENTER)
	await _seconds(0.5)
	_check("the message comes back from the server", chat.lines.get_child_count() == 1 and not chat.typing)
	_tap(KEY_U)
	await _frames(2)
	await _type("rush")
	await _seconds(0.5)
	_tap(KEY_ENTER)
	await _seconds(0.6)
	_check("so does one for the team", chat.lines.get_child_count() == 2)
	await _save("chat_lines")
	_tap(KEY_Y)
	await _frames(2)
	await _type("no")
	_tap(KEY_ESCAPE)
	await _seconds(0.4)
	_check("escape closes it without sending", not chat.typing and not menu.root.visible and chat.lines.get_child_count() == 2)
	_check("the controls work again", not player.paused and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED)
	_tap(KEY_Y)
	await _frames(2)
	menu.open()
	await _frames(3)
	_check("the menu closes it too, and stays in charge", not chat.typing and player.paused and menu.root.visible)
	menu.resume()
	_check("everyone sees your skin", player.get_fighters()[0].skin == 1)
	var skins := {}
	for fighter in player.get_fighters():
		skins[fighter.skin] = true
	_check("and there are others", skins.size() == 3)
	menu._leave()


func _host() -> void:
	player.host_address = "127.0.0.1"
	menu._show_online()
	await _save("online_menu")
	root.get_node("Settings").values.name = "Host"
	root.get_node("Settings").values.host_mode = 0
	menu._host()
	await _online_starts()
	_check("your own name is known", player.get_fighters()[0].name == "Host")
	_check("bots fill up the teams", player.get_fighters().filter(func(f: Dictionary) -> bool: return f.bot).size() == 9)
	await _save("online_freeze")
	await _seconds(8.0)
	_key(KEY_TAB, true)
	await _save("online_board")
	_key(KEY_TAB, false)
	for i in 200:
		if player.get_round().phase == "live":
			break
		await _seconds(0.1)
	_check("the round is live", player.get_round().phase == "live")
	menu.open()
	menu._show_teams()
	await _save("online_change_team")
	var attacking: bool = player.get_round().attacking
	menu.team_buttons[1].pressed.emit()
	await _seconds(0.4)
	_check("later changes wait for the next round", player.get_connection().changing_team and player.get_round().attacking == attacking)
	await _save("online_changing")
	menu.open()
	menu._show_teams()
	menu.team_buttons[0].pressed.emit()
	await _seconds(0.4)
	_check("and can be taken back", not player.get_connection().changing_team)
	# Joining again makes the pick a first one, which counts at once.
	menu._leave()
	await _seconds(0.3)
	menu._host()
	while not menu.online:
		await _seconds(0.05)
	attacking = player.get_round().attacking
	menu.team_buttons[1].pressed.emit()
	await _seconds(0.5)
	_check("the first pick counts at once", player.get_round().attacking != attacking and player.get_fighters()[0].name == "Host")
	await _save("online_other_team")
	menu.open()
	var before: float = player.get_round().time_left
	await _seconds(0.5)
	_check("the game goes on behind the menu", player.get_round().time_left < before - 0.3)
	menu._leave()
	await _seconds(0.3)
	_check("leaving goes back to practice", player.get_connection().state == "offline" and player.is_practice())
	menu._join("127.0.0.1", "")
	await _seconds(9.0)
	var trouble: String = player.get_connection().trouble
	_check("a closed server is reported (%s)" % trouble, not trouble.is_empty() and menu.root.visible)
	await _save("online_trouble")


## Restarts, other maps and the choice after a match, alone on an own server.
func _votes() -> void:
	player.host_address = "127.0.0.1"
	var values: Dictionary = root.get_node("Settings").values
	values.merge({"host_mode": 0, "map": 1, "team_size": 1, "first_to": 1, "difficulty": 2}, true)
	var vote: Control = root.get_node("Main/Hud").vote
	menu._host()
	await _online_starts()
	await _seconds(0.3)
	_check("the server begins on the chosen map", player.get_map_number() == 1)
	_check("and plays the others after it", player.get_server_maps() == PackedInt32Array([1, 2, 0]))
	_check("no vote yet", not vote.visible)
	menu.open()
	menu._show_vote()
	await _save("vote_menu")
	_check("the menu offers a restart and two maps", menu.page.find_children("*", "Button", true, false).size() == 3)
	menu._propose(2)
	await _seconds(0.5)
	_check("alone, you decide at once", vote.visible and player.get_vote().result == 0 and not menu.root.visible)
	await _save("vote_passed")
	await _seconds(4.0)
	_check("the other map is there", player.get_map_number() == 2 and player.get_map_depths().size() > 0)
	await _save("vote_new_map")
	# Someone has to win this round. Whoever stands still loses soon.
	for i in 1800:
		if player.is_match_over():
			break
		await _seconds(0.1)
	_check("the match ends", player.is_match_over())
	await _seconds(0.7)
	var now := player.get_vote()
	_check("then everyone chooses the next map", now.get("about") == "next_map" and now.maps == PackedInt32Array([0, 1, 2]))
	await _save("vote_next_map")
	menu.open()
	menu._show_vote()
	await _save("vote_next_map_menu")
	menu.resume()
	await _frames(2)
	_tap(KEY_2)
	await _seconds(0.5)
	_check("a number key votes", player.get_vote().get("yours", -1) == 1 and player.get_vote().result == 1)
	await _save("vote_decided")
	await _seconds(9.0)
	_check("that map is next", player.get_map_number() == 1 and not player.is_match_over())
	# As if someone else had asked.
	player.propose(-1)
	await _seconds(0.4)
	menu._leave()
	await _frames(2)
	_check("votes stay on the server", player.get_vote().is_empty() and not vote.visible)


func _join() -> void:
	var address := "127.0.0.1"
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("address="):
			address = argument.trim_prefix("address=")
	root.get_node("Settings").values.name = "Joiner"
	menu._join(address, OS.get_environment("OFFANGLE_PASSWORD"))
	await _online_starts()
	await _seconds(2.0)
	# Nobody can move while the teams still shop, and who comes in the middle of a
	# round watches until the next one.
	print("joined: phase %s, alive %s" % [player.get_round().get("phase", ""), player.get_fighters()[0].alive])
	for i in 1500:
		if player.get_round().get("phase", "live") == "live" and player.get_fighters()[0].alive:
			break
		await _seconds(0.1)
	_tap(KEY_2)
	await _seconds(0.6)
	var fastest := 0.0
	_key(KEY_W, true)
	for i in 30:
		await _seconds(0.05)
		fastest = maxf(fastest, player.get_speed())
	_key(KEY_W, false)
	# Running along a wall is a little faster, as in Counter-Strike.
	_check("walks at full speed (%.1f)" % fastest, fastest > 238.0 and fastest < 262.0)
	var instant := 0
	var clicks := 0
	for i in 90:
		await _seconds(0.17)
		# Nobody can shoot while the teams shop.
		if player.get_round().get("phase", "live") == "freeze":
			continue
		if not player.get_fighters()[0].alive or player.get_ammo() == 0 or player.get_reload_progress() >= 0.0:
			continue
		clicks += 1
		shots.clear()
		_mouse(true)
		_mouse(false)
		await _frames(2)
		var you := player.get_fighters()[0]
		if shots.is_empty():
			print("no shot: phase %s, alive %s, ammo %d, reloading %.2f, slot %d, health %.0f, protected %s" % [
				player.get_round().get("phase", ""), you.alive, player.get_ammo(), player.get_reload_progress(), player.get_slot(), you.health, you.protected])
		# Dying in that very moment is no failure.
		if not you.alive:
			clicks -= 1
			continue
		instant += mini(shots.size(), 1)
	_check("clicks fire within a frame (%d of %d)" % [instant, clicks], clicks > 5 and instant == clicks)
	await _save("online_joined")
	var others := player.get_fighters().filter(func(f: Dictionary) -> bool: return not f.bot).size()
	var line := player.get_connection()
	print("people %d, ping %d ms, others shown %.1f ms late, %.1f%% lost, %d corrections, fps %d" % [
		others, line.ping, line.view_delay, line.lost * 100.0, line.corrections, Engine.get_frames_per_second()])
	_check("others play too (%d shots)" % bot_shots, bot_shots > 0)


func _online_starts() -> void:
	var waited := 0.0
	while not menu.online and waited < 6.0:
		await _seconds(0.05)
		waited += 0.05
	_check("gets into the game (%.2f s)" % waited, menu.online and player.get_connection().state == "playing")
	await _save("online_teams")
	_check("asks for a team first", menu.page.visible and menu.team_buttons.size() == 2 and player.paused)
	menu.team_buttons[0].pressed.emit()
	await _frames(2)
	_check("then starts to play", not menu.root.visible and not player.paused)


func _tap(code: Key) -> void:
	_key(code, true)
	_key(code, false)


## Down by a share of a notch.
func _turn_wheel(share: float) -> void:
	for pressed: bool in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = MOUSE_BUTTON_WHEEL_DOWN
		event.pressed = pressed
		event.factor = share
		Input.parse_input_event(event)


func _mouse(pressed: bool, button := MOUSE_BUTTON_LEFT) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.pressed = pressed
	Input.parse_input_event(event)


func _frames(count: int) -> void:
	for i in count:
		await process_frame


## Whoever stands in smoke must not change a single pixel in front of them.
func _smoke_hides() -> void:
	Engine.time_scale = 0.0
	var box := MeshInstance3D.new()
	box.mesh = BoxMesh.new()
	box.mesh.size = Vector3(0.5, 1.7, 0.5)
	root.add_child(box)
	box.position = player.get_smoke_spots()[0] + Vector3(0, 0.95, 0)
	var eye := Camera3D.new()
	root.add_child(eye)
	eye.look_at_from_position(box.position + Vector3(0, 0.4, 7.0), box.position)
	eye.make_current()
	var pictures: Array[Image] = []
	for there: bool in [false, true]:
		box.visible = there
		await _frames(4)
		await RenderingServer.frame_post_draw
		var picture := root.get_texture().get_image()
		var part := picture.get_size() / 4
		picture = picture.get_region(Rect2i(picture.get_size() / 2 - part / 2, part))
		picture.convert(Image.FORMAT_RGB8)
		pictures.append(picture)
	_check("smoke hides whoever is in it", pictures[0].compute_image_metrics(pictures[1], true).max <= 2.0)
	box.queue_free()
	eye.queue_free()
	player.get_node("Camera").make_current()
	Engine.time_scale = 1.0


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
