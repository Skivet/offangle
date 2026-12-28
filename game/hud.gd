extends ScaledLayer
## Health, ammo, timer, kill feed, damage direction and scoreboard.

const RED := Color(1.0, 0.35, 0.3)
const COLUMNS := 6

@onready var player: Player = $"../Player"
@onready var camera: Camera3D = $"../Player/Camera"

var stats := label(17)
var health := label(44)
var health_bar := Control.new()
var ammo := label(44)
var clock := label(30)
var message := label(34)
var feed := VBoxContainer.new()
var board := PanelContainer.new()
var board_rows := GridContainer.new()
var hurt_view := Control.new()
var slots := label(20)
var blind := ColorRect.new()
var ring_sound := AudioStreamPlayer.new()
var was_blind := 0.0
var radar := Control.new()
var names := Control.new()
var work_bar := ProgressBar.new()
var shop := PanelContainer.new()
var points := label(24, ACCENT)
var last_points := -1
var earned := 0
var earned_for := 0.0
var deaths := PackedInt32Array()
var last_part := {}

var hurt_at := -1.0
var hurt_strength := 0.0
var hurt_from := Vector3.ZERO
var last_health := 100.0
var hurt_sound := AudioStreamPlayer.new()


func _ready() -> void:
	# Anything here under the hidden cursor would catch aiming and shooting.
	root.mouse_behavior_recursive = Control.MOUSE_BEHAVIOR_DISABLED
	blind.set_anchors_preset(Control.PRESET_FULL_RECT)
	blind.mouse_filter = Control.MOUSE_FILTER_IGNORE
	blind.color = Color.TRANSPARENT
	root.add_child(blind)
	hurt_view.set_anchors_preset(Control.PRESET_FULL_RECT)
	hurt_view.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hurt_view.draw.connect(_draw_hurt)
	root.add_child(hurt_view)

	names.set_anchors_preset(Control.PRESET_FULL_RECT)
	names.mouse_filter = Control.MOUSE_FILTER_IGNORE
	names.draw.connect(_draw_names)
	root.add_child(names)
	radar.set_script(preload("res://radar.gd"))
	_place(radar, Control.PRESET_TOP_LEFT, Vector2(20, 20), Vector2(300, 300))
	radar.setup(player)
	work_bar.show_percentage = false
	work_bar.add_theme_stylebox_override("background", box(Color(0, 0, 0, 0.5), 4))
	work_bar.add_theme_stylebox_override("fill", box(Color(1.0, 0.62, 0.2), 4))
	_place(work_bar, Control.PRESET_CENTER, Vector2(-160, 90), Vector2(320, 12))
	_place(stats, Control.PRESET_TOP_LEFT, Vector2(20, 14))
	_place(health, Control.PRESET_BOTTOM_LEFT, Vector2(32, -104))
	_place(health_bar, Control.PRESET_BOTTOM_LEFT, Vector2(36, -42), Vector2(280, 12))
	health_bar.draw.connect(_draw_health)
	_place(ammo, Control.PRESET_BOTTOM_RIGHT, Vector2(-332, -84), Vector2(300, 60))
	ammo.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_place(slots, Control.PRESET_BOTTOM_RIGHT, Vector2(-332, -340), Vector2(300, 240))
	slots.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_place(clock, Control.PRESET_CENTER_TOP, Vector2(-400, 14), Vector2(800, 40))
	clock.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_place(message, Control.PRESET_CENTER, Vector2(-500, 120), Vector2(1000, 90))
	message.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_place(feed, Control.PRESET_TOP_RIGHT, Vector2(-520, 20), Vector2(500, 0))
	feed.mouse_filter = Control.MOUSE_FILTER_IGNORE

	board.add_theme_stylebox_override("panel", frame())
	board_rows.columns = COLUMNS
	board_rows.add_theme_constant_override("h_separation", 40)
	board_rows.add_theme_constant_override("v_separation", 8)
	board.add_child(board_rows)
	board.hide()
	root.add_child(board)

	shop.set_script(preload("res://shop.gd"))
	root.add_child(shop)
	shop.setup(player)
	_place(points, Control.PRESET_BOTTOM_LEFT, Vector2(32, -142))

	ring_sound.stream = load("res://sounds/ring.wav")
	ring_sound.volume_db = -12.0
	add_child(ring_sound)
	hurt_sound.stream = load("res://sounds/hurt.wav")
	hurt_sound.volume_db = -6.0
	add_child(hurt_sound)
	player.hit.connect(_on_hit)
	player.game_started.connect(_on_game_started)


func _place(control: Control, preset: Control.LayoutPreset, offset: Vector2, area := Vector2.ZERO) -> void:
	root.add_child(control)
	control.set_anchors_preset(preset)
	control.offset_left = offset.x
	control.offset_top = offset.y
	control.offset_right = offset.x + area.x
	control.offset_bottom = offset.y + area.y


func _on_game_started() -> void:
	for line in feed.get_children():
		line.queue_free()
	hurt_at = -1.0
	hurt_strength = 0.0
	last_health = 100.0
	last_part.clear()
	deaths.resize(player.get_fighters().size())
	deaths.fill(0)


func _process(delta: float) -> void:
	var fighters := player.get_fighters()
	var you := fighters[0]

	stats.visible = Settings.values.show_stats
	if stats.visible:
		stats.text = "%d fps\n%d u/s %s\nspread %.2f°\nlast stop %d ms" % [
			Engine.get_frames_per_second(), roundi(player.get_speed()),
			"" if player.is_on_ground() else "air", player.get_spread(),
			roundi(player.get_last_stop_ms()),
		]
		var line := player.get_connection()
		if line.state == "playing":
			stats.text += "\nping %d ms\nothers shown %d ms late\n%d%% lost" % [
				roundi(line.ping), maxi(roundi(line.view_delay), 0), roundi(line.lost * 100.0)]
	health.text = "%d" % ceili(you.health)
	health_bar.queue_redraw()
	health.modulate = RED if you.health <= 30.0 else Color.WHITE
	ammo.text = "reloading" if player.get_reload_progress() >= 0.0 else "%d / %d" % [player.get_ammo(), player.get_magazine()]
	ammo.modulate = RED if player.get_ammo() <= player.get_magazine() / 6 else Color.WHITE
	_show_points(delta)

	_show_slots()
	var blindness := player.get_blindness()
	blind.color = Color(1, 1, 1, blindness)
	if blindness > was_blind + 0.3:
		ring_sound.play()
	was_blind = blindness

	var now := player.get_round()
	stats.position.y = 14 if now.is_empty() else 330
	names.queue_redraw()
	_feed_deaths(fighters)
	var work := player.get_work()
	work_bar.visible = work.x > 0.0 and work.y > 0.0
	work_bar.max_value = maxf(work.y, 0.1)
	work_bar.value = work.x

	message.text = ""
	var left := player.get_time_left()
	if now.is_empty():
		clock.visible = left >= 0.0
		clock.text = "%s     %d kills" % [_time(left), you.kills]
		if player.is_match_over():
			var winner: int = player.get_ranking()[0]
			message.text = "You win!" if winner == 0 else "%s wins" % fighters[winner].name
		elif not you.alive:
			var killer: String = fighters[you.killer].name if you.killer >= 0 else "?"
			message.text = "Killed by %s\nback in %.1f" % [killer, maxf(you.respawn_in, 0.0)]
	else:
		_show_round(now, fighters, work)

	board.visible = player.is_match_over() or Input.is_action_pressed("scoreboard") and (left >= 0.0 or not now.is_empty())
	if board.visible:
		_fill_board(fighters)

	_track_damage(you, delta)


## Four slanted parts, 25 health each.
func _draw_health() -> void:
	var left: float = player.get_fighters()[0].health / 25.0
	var part := Vector2(health_bar.size.x / 4.0 - 4.0, health_bar.size.y)
	for i in 4:
		for fill: Array in [[1.0, Color(0.04, 0.05, 0.10, 0.6)], [clampf(left - i, 0.0, 1.0), RED if left <= 1.2 else Color(0.88, 0.95, 1.0)]]:
			var at := Vector2(i * (part.x + 4.0), 0)
			var wide: float = part.x * fill[0]
			if wide > 0.5:
				health_bar.draw_colored_polygon(PackedVector2Array([at + Vector2(3, 0), at + Vector2(3 + wide, 0), at + Vector2(wide - 1, part.y), at + Vector2(-1, part.y)]), fill[1])


func _time(seconds: float) -> String:
	return "%d:%02d" % [int(seconds) / 60, int(seconds) % 60]


func _show_round(now: Dictionary, fighters: Array, work: Vector2) -> void:
	var alive := [0, 0]
	for i in fighters.size():
		if fighters[i].alive:
			alive[0 if i == 0 or fighters[i].friend else 1] += 1
	var middle := "BOMB" if now.bomb == "planted" else _time(now.time_left)
	clock.visible = true
	clock.text = "%d    %s    %d\n%d v %d" % [now.wins, middle, now.losses, alive[0], alive[1]]
	if player.get_connection().get("changing_team", false):
		clock.text += "\nYou change teams before the next round"
	clock.modulate = RED if now.bomb == "planted" else Color.WHITE

	var you: Dictionary = fighters[0]
	match now.phase:
		"freeze":
			message.text = "Round %d — %s%s\nTeam plan: %s   (change: %s = A, %s = B)     %s: %s" % [
				now.number, "attack" if now.attacking else "defend",
				", you have the bomb" if now.bomb_carrier == 0 else "", now.plan,
				Settings.bind_name("call_a"), Settings.bind_name("call_b"),
				Settings.bind_name("buy"), "buy" if player.is_competitive() else "pick a gun"]
		"live":
			if not you.alive:
				var watched: int = player.get_watched()
				message.text = "Killed by %s" % fighters[you.killer].name if watched == 0 else \
						"Watching %s (click for next)" % fighters[watched].name
			elif work.y > 0.0 and work.x == 0.0:
				message.text = "Hold %s to %s" % [Settings.bind_name("use"), "plant the bomb" if now.attacking else "defuse"]
			elif now.bomb_carrier == 0:
				message.text = "You have the bomb"
		"after", "over":
			var why: String = {"eliminated": "everyone is down", "exploded": "the bomb exploded",
				"defused": "the bomb was defused", "time": "time ran out"}.get(now.reason, "")
			message.text = "%s — %s" % ["Round won" if now.won else "Round lost", why]
			if now.phase == "over":
				message.text = "%s  %d : %d" % ["Victory!" if now.wins > now.losses else "Defeat", now.wins, now.losses]


## Teammates' names and the bomb, visible through walls.
func _draw_names() -> void:
	var font := names.get_theme_default_font()
	var scale_to_layer := root.size / get_viewport().get_visible_rect().size
	var mark := func(at: Vector3, text: String, color: Color) -> void:
		if not camera.is_position_behind(at):
			var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16).x
			var spot := camera.unproject_position(at) * scale_to_layer - Vector2(width / 2.0, 0)
			names.draw_string_outline(font, spot, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, 4, Color(0, 0, 0, 0.6))
			names.draw_string(font, spot, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, color)
	var fighters := player.get_fighters()
	for i in fighters.size():
		if fighters[i].friend and fighters[i].alive and i != player.get_watched():
			mark.call(fighters[i].position + Vector3.UP * 2.1, fighters[i].name, Color(0.6, 0.8, 1.0, 0.9))
	var now := player.get_round()
	if not now.is_empty() and (now.bomb == "planted" or now.attacking and now.bomb == "dropped"):
		mark.call(now.bomb_at + Vector3.UP * 0.5, "BOMB", Color(1.0, 0.6, 0.15))


func _show_slots() -> void:
	var grenades := player.get_grenades()
	var lines := PackedStringArray()
	var main := player.get_main_gun()
	for i: int in [0, 7, 6, 1, 2, 3, 4, 5]:
		var grenade := i >= 2 and i < 6
		var left: int = grenades[i - 2] if grenade else player.get_portals_left() if i == 1 else -1
		var count := "" if left < 0 else "  ×%d" % left
		if player.carries(i):
			var held := "▸ " if player.get_slot() == i else ""
			lines.append("%s%s%s   %s" % [held, [["Rifle", "SMG", "Marksman rifle"][maxi(main, 0)], "Portal gun", "Smoke", "Flash", "Blast", "Portal pair", "Knife", "Pistol"][i], count,
				Settings.bind_name("slot_%d" % (i + 1))])
	slots.text = "\n".join(lines)
	var playing: bool = player.get_watched() == 0 and player.get_fighters()[0].alive
	ammo.visible = player.get_gun() >= 0 and playing
	slots.visible = playing
	health.visible = playing


## The points, and what was just earned.
func _show_points(delta: float) -> void:
	points.visible = player.is_competitive()
	var now := player.get_points()
	if last_points >= 0 and now > last_points and not player.can_shop():
		earned = now - last_points + (earned if earned_for > 0.0 else 0)
		earned_for = 2.5
	last_points = now
	earned_for -= delta
	points.text = "%d points%s" % [now, "   +%d" % earned if earned_for > 0.0 else ""]


func _track_damage(you: Dictionary, delta: float) -> void:
	var hurt := player.get_last_hurt()
	if hurt and hurt.at > hurt_at:
		hurt_at = hurt.at
		hurt_from = hurt.from
		hurt_strength = clampf((last_health - you.health) / 60.0, 0.35, 1.0)
		hurt_sound.play()
	last_health = you.health
	if hurt_strength > 0.0:
		hurt_strength = maxf(hurt_strength - delta * 1.1, 0.0)
		hurt_view.queue_redraw()


## A red arc on the side the damage came from.
func _draw_hurt() -> void:
	if hurt_strength <= 0.0:
		return
	var color := Color(1.0, 0.15, 0.1, hurt_strength)
	var edge := 10.0 + 26.0 * hurt_strength
	hurt_view.draw_rect(Rect2(Vector2.ZERO, root.size), Color(color, hurt_strength * 0.28), false, edge)
	var direction := camera.global_basis.inverse() * (hurt_from - camera.global_position)
	var angle := atan2(direction.x, -direction.z) - PI / 2
	hurt_view.draw_arc(root.size / 2.0, 130.0, angle - 0.35, angle + 0.35, 16, color, 7.0, true)


func _on_hit(info: Dictionary) -> void:
	if info.killed and info.fighter >= 0:
		last_part[info.fighter] = info.part


func _feed_deaths(fighters: Array) -> void:
	for i in mini(fighters.size(), deaths.size()):
		if fighters[i].deaths > deaths[i]:
			_add_kill(fighters, fighters[i].killer, i, last_part.get(i, "blast"))
			last_part.erase(i)
		deaths[i] = fighters[i].deaths


func _add_kill(fighters: Array, killer: int, victim: int, part: String) -> void:
	var line := label(20)
	var how: String = {"head": "◎", "blast": "✸"}.get(part, "▸")
	line.text = "%s %s" % [how, fighters[victim].name] if killer < 0 or killer == victim else \
			"%s  %s  %s" % [fighters[killer].name, how, fighters[victim].name]
	line.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if killer == 0:
		line.modulate = ACCENT
	elif victim == 0:
		line.modulate = RED
	feed.add_child(line)
	if feed.get_child_count() > 6:
		feed.get_child(0).queue_free()
	var fade := line.create_tween()
	fade.tween_interval(4.0)
	fade.tween_property(line, "modulate:a", 0.0, 0.5)
	fade.tween_callback(line.queue_free)


func _fill_board(fighters: Array) -> void:
	var online: bool = player.get_connection().state == "playing"
	var rows := [["", "Name", "Kills", "Deaths", "Points" if player.is_competitive() else "", "Ping" if online else ""]]
	var colors: Array[Color] = [Color(1, 1, 1, 0.55)]
	var ranking := player.get_ranking()
	for place in ranking.size():
		var fighter: Dictionary = fighters[ranking[place]]
		var ping := "" if not online else "bot" if fighter.bot else "%d" % fighter.ping
		rows.append([str(place + 1), fighter.name, str(fighter.kills), str(fighter.deaths),
				str(fighter.points) if player.is_competitive() and fighter.points >= 0 else "", ping])
		colors.append(_team_color(ranking[place], fighter))
	while board_rows.get_child_count() < rows.size() * COLUMNS:
		var cell := label(22)
		cell.custom_minimum_size.x = 220 if board_rows.get_child_count() % COLUMNS == 1 else 60
		board_rows.add_child(cell)
	for i in board_rows.get_child_count():
		var cell: Label = board_rows.get_child(i)
		cell.visible = i < rows.size() * COLUMNS
		if cell.visible:
			cell.text = rows[i / COLUMNS][i % COLUMNS]
			cell.modulate = colors[i / COLUMNS]
	board.reset_size()
	board.position = Vector2((root.size.x - board.size.x) / 2.0, root.size.y * 0.2)


func _team_color(index: int, fighter: Dictionary) -> Color:
	if index == 0:
		return ACCENT
	if player.get_round().is_empty():
		return Color.WHITE
	return Color(0.6, 0.8, 1.0) if fighter.friend else Color(1.0, 0.6, 0.55)
