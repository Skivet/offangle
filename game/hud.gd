extends ScaledLayer
## Health, ammo, timer, kill feed, damage direction and scoreboard.

const ScoreBar := preload("res://score_bar.gd")
const Scoreboard := preload("res://scoreboard.gd")
const Chat := preload("res://chat.gd")
const Vote := preload("res://vote.gd")
## In the order of the number keys.
const STRIP := [0, 7, 6, 1, 2, 3, 4, 5, 8]
## Shown above the weapons while you carry it.
const BOMB := Hands.BOMB
## For this many milliseconds after the round starts, the bomb stands out.
const BOMB_LOUD := 8000
const STRIP_NAMES := ["", "Portal gun", "Smoke", "Flash", "Blast", "Portal pair", "Knife", "Pistol", "Sensor"]
const GUN_NAMES := ["Rifle", "SMG", "Marksman rifle", "Pistol", "Heavy pistol", "Shotgun", "Heavy sniper"]

@onready var player: Player = $"../Player"
@onready var camera: Camera3D = $"../Player/Camera"
@onready var menu: ScaledLayer = $"../Menu"

var stats := label(15, Color(0.86, 0.89, 0.97))
var health := label(64, Color.WHITE, FONT)
var health_bar := Control.new()
var ammo := label(64, Color.WHITE, FONT)
var ammo_rest := label(26, DIM, STRONG)
var reload_bar := ProgressBar.new()
var score := ScoreBar.new()
## What the round is about, below the score.
var banner := VBoxContainer.new()
var verdict := Control.new()
var decided := ""
## What to do right now, below the crosshair.
var prompt := VBoxContainer.new()
var feed := VBoxContainer.new()
var board := Scoreboard.new()
var chat := Chat.new()
var vote := Vote.new()
## When each fighter last marked something.
var marked := {}
var hurt_view := Control.new()
var strip := VBoxContainer.new()
var strip_rows := {}
## Where the weapons were, once you are dead.
var damage := PanelContainer.new()
var damage_known := ""
var bomb_since := 0
var blind := ColorRect.new()
var was_blind := 0.0
var radar := Control.new()
var names := Control.new()
var work_bar := ProgressBar.new()
var shop := PanelContainer.new()
var points := label(26, ACCENT, FONT)
var last_points := -1
var earned := 0
var earned_for := 0.0
var deaths := PackedInt32Array()
var last_part := {}

var hurt_at := -1.0
var hurt_strength := 0.0
var hurt_from := Vector3.ZERO
var last_health := 100.0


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
	_place(radar, Control.PRESET_TOP_LEFT, Vector2(24, 24), Vector2(290, 290))
	radar.setup(player)
	_place(stats, Control.PRESET_TOP_LEFT, Vector2(26, 20))
	stats.add_theme_constant_override("line_spacing", 1)

	_place(health, Control.PRESET_BOTTOM_LEFT, Vector2(36, -126))
	_place(health_bar, Control.PRESET_BOTTOM_LEFT, Vector2(38, -44), Vector2(300, 10))
	health_bar.draw.connect(_draw_health)
	_place(points, Control.PRESET_BOTTOM_LEFT, Vector2(38, -158))

	var rounds := HBoxContainer.new()
	rounds.alignment = BoxContainer.ALIGNMENT_END
	rounds.add_theme_constant_override("separation", 10)
	ammo_rest.size_flags_vertical = Control.SIZE_SHRINK_END
	ammo_rest.custom_minimum_size.y = 46
	rounds.add_child(ammo)
	rounds.add_child(ammo_rest)
	_place(rounds, Control.PRESET_BOTTOM_RIGHT, Vector2(-336, -126), Vector2(300, 80))
	_bar(reload_bar, ACCENT)
	_place(reload_bar, Control.PRESET_BOTTOM_RIGHT, Vector2(-186, -42), Vector2(150, 6))
	strip.alignment = BoxContainer.ALIGNMENT_END
	strip.add_theme_constant_override("separation", 3)
	_place(strip, Control.PRESET_BOTTOM_RIGHT, Vector2(-636, -540), Vector2(600, 400))
	_add_to_strip(BOMB)
	strip_rows[BOMB].back.hide()
	for slot: int in STRIP:
		_add_to_strip(slot)

	damage.add_theme_stylebox_override("panel", box(Color(INK, 0.62), 14, 6))
	damage.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	damage.grow_vertical = Control.GROW_DIRECTION_BEGIN
	damage.hide()
	_place(damage, Control.PRESET_BOTTOM_RIGHT, Vector2(-36, -44))

	_place(score, Control.PRESET_CENTER_TOP, Vector2(-400, 22), Vector2(800, 82))
	banner.alignment = BoxContainer.ALIGNMENT_BEGIN
	banner.add_theme_constant_override("separation", 2)
	_place(banner, Control.PRESET_CENTER_TOP, Vector2(-600, 112), Vector2(1200, 110))
	verdict.set_script(preload("res://round_end.gd"))
	_place(verdict, Control.PRESET_CENTER_TOP, Vector2(-600, 118), Vector2(1200, 140))
	prompt.add_theme_constant_override("separation", 8)
	_place(prompt, Control.PRESET_CENTER, Vector2(-500, 150), Vector2(1000, 90))
	_bar(work_bar, GOLD)
	_place(work_bar, Control.PRESET_CENTER, Vector2(-150, 122), Vector2(300, 8))
	_place(feed, Control.PRESET_TOP_RIGHT, Vector2(-524, 24), Vector2(500, 0))
	feed.add_theme_constant_override("separation", 5)

	root.add_child(board)
	board.setup(player)
	_place(chat, Control.PRESET_BOTTOM_LEFT, Vector2(34, -560), Vector2(600, 380))
	chat.setup(player)
	vote.grow_horizontal = Control.GROW_DIRECTION_BOTH
	vote.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_place(vote, Control.PRESET_CENTER_BOTTOM, Vector2(0, -36))
	vote.setup(player)

	shop.set_script(preload("res://shop.gd"))
	root.add_child(shop)
	shop.setup(player)

	player.hit.connect(_on_hit)
	player.game_started.connect(_on_game_started)


func _bar(bar: ProgressBar, color: Color) -> void:
	bar.show_percentage = false
	bar.add_theme_stylebox_override("background", box(Color(INK, 0.7), 0, 3))
	bar.add_theme_stylebox_override("fill", box(color, 0, 3))


func _place(control: Control, preset: Control.LayoutPreset, offset: Vector2, area := Vector2.ZERO) -> void:
	root.add_child(control)
	control.mouse_filter = Control.MOUSE_FILTER_IGNORE
	control.set_anchors_preset(preset)
	control.offset_left = offset.x
	control.offset_top = offset.y
	control.offset_right = offset.x + area.x
	control.offset_bottom = offset.y + area.y


func _on_game_started() -> void:
	for line in feed.get_children():
		line.queue_free()
	last_part.clear()
	# The match may have been going on for a while, and your place was a bot's.
	# None of that is news.
	var fighters := player.get_fighters()
	deaths = PackedInt32Array(fighters.map(func(fighter: Dictionary) -> int: return fighter.deaths))
	hurt_at = player.get_last_hurt().get("at", -1.0)
	hurt_strength = 0.0
	last_health = fighters[0].health
	last_points = -1
	earned_for = 0.0


func _process(delta: float) -> void:
	# An open menu needs the whole screen.
	root.visible = not menu.root.visible
	var fighters := player.get_fighters()
	var you := fighters[0]

	stats.visible = Settings.values.show_stats
	if stats.visible:
		stats.text = "%d fps      %d u/s%s\nspread %.2f°      stop %d ms" % [
			Engine.get_frames_per_second(), roundi(player.get_speed()),
			"" if player.is_on_ground() else " air", player.get_spread(),
			roundi(player.get_last_stop_ms()),
		]
		var line := player.get_connection()
		if line.state == "playing":
			stats.text += "\nping %d ms      view %d ms      lost %d%%" % [
				roundi(line.ping), maxi(roundi(line.view_delay), 0), roundi(line.lost * 100.0)]
	health.text = "%d" % ceili(you.health)
	health_bar.queue_redraw()
	health.modulate = RED if you.health <= 30.0 else Color.WHITE
	var reloading := player.get_reload_progress()
	ammo.text = str(player.get_ammo())
	ammo_rest.text = "/ %d" % player.get_magazine()
	ammo.modulate = Color(1, 1, 1, 0.35) if reloading >= 0.0 else RED if player.get_ammo() <= player.get_magazine() / 6 else Color.WHITE
	reload_bar.max_value = 1.0
	reload_bar.value = reloading
	_show_points(delta)

	_show_slots()
	var blindness := player.get_blindness()
	blind.color = Color(1, 1, 1, blindness)
	if blindness > was_blind + 0.3:
		Sound.play("ring", -12.0)
	was_blind = blindness

	var now := player.get_round()
	stats.position.y = 20 if now.is_empty() else 324
	names.queue_redraw()
	_feed_deaths(fighters)
	var work := player.get_work()
	work_bar.visible = work.x > 0.0 and work.y > 0.0
	work_bar.max_value = maxf(work.y, 0.1)
	work_bar.value = work.x

	var left := player.get_time_left()
	score.visible = left >= 0.0 or not now.is_empty()
	if now.is_empty():
		_show_deathmatch(fighters, left)
	else:
		_show_round(now, fighters, work)

	if player.is_match_over() or Input.is_action_pressed("scoreboard") and score.visible:
		board.refresh(delta)
	else:
		board.hide()
	prompt.visible = not board.visible and not shop.visible

	_track_damage(you, delta)


func _show_deathmatch(fighters: Array, left: float) -> void:
	var you: Dictionary = fighters[0]
	if left >= 0.0:
		score.show_state({"time": _time(left), "below": "1 kill" if you.kills == 1 else "%d kills" % you.kills, "urgent": false})
	var over := player.is_match_over()
	var winner: int = player.get_ranking()[0]
	_say(banner, [])
	_decide({"title": "VICTORY" if winner == 0 else "DEFEAT", "color": ACCENT if winner == 0 else ENEMY, "won": winner == 0,
		"below": "%s won with %d kills" % ["You" if winner == 0 else fighters[winner].name, fighters[winner].kills]} if over else {})
	if you.alive or over:
		_say(prompt, _offer_gun([]))
	else:
		_say(prompt, _about_death(fighters, you) + [["#small", "Back in %.1f" % maxf(you.respawn_in, 0.0)]])


## Shows who won, and plays it once.
func _decide(end: Dictionary) -> void:
	verdict.show_state(end)
	var title: String = end.get("title", "")
	if title != decided:
		decided = title
		if title:
			# The bomb is heard first.
			var tune := create_tween()
			tune.tween_interval(end.get("after", 0.0))
			tune.tween_callback(Sound.play.bind("won" if end.color == ACCENT else "lost", -5.0))


## Who killed you, and whether you were just too slow.
func _about_death(fighters: Array, you: Dictionary) -> Array:
	var lines := [["#line", "Killed by %s" % (_name_of(fighters[you.killer]) if you.killer >= 0 else "?")]]
	if you.killer > 0 and fighters[you.killer].get("friend", false):
		lines[0][1] += ", your teammate"
	if you.late_by > 0.0:
		lines.append(["#small", "Your last shot was %d ms late" % maxi(roundi(you.late_by), 1)])
	elif you.late_by < 0.0:
		lines.append(["#small", "Your last shot took too long to arrive"])
	return lines


## Someone's name for use in `_say`, where a bar would start a key.
func _name_of(fighter: Dictionary) -> String:
	return fighter.name.replace("|", "\u00a6")


## Fills the banner or the prompt with lines, only when they change. A line has
## a style, a text in which @action stands for the key to press, and maybe a
## color.
func _say(place: VBoxContainer, lines: Array) -> void:
	var known := str(lines) + str(Pad.active)
	if place.get_meta("said", "") == known:
		return
	place.set_meta("said", known)
	for child in place.get_children():
		place.remove_child(child)
		child.queue_free()
	for line: Array in lines:
		var color: Color = line[2] if line.size() > 2 else Color.WHITE
		var row := HBoxContainer.new()
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.alignment = BoxContainer.ALIGNMENT_CENTER
		row.add_theme_constant_override("separation", 8)
		for word: String in line[1].split("|"):
			if word.begins_with("@"):
				row.add_child(key_cap(Settings.hint(word.trim_prefix("@")), 17))
				continue
			var text := label({"#title": 44, "#line": 24, "#small": 18}[line[0]], color if line[0] != "#small" else Color(0.86, 0.89, 0.97), FONT if line[0] == "#title" else STRONG)
			text.text = word
			row.add_child(text)
		if line[0] == "#title":
			place.add_child(row)
			continue
		# Small text needs something calm behind it.
		var back := PanelContainer.new()
		back.mouse_filter = Control.MOUSE_FILTER_IGNORE
		back.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		var style := chip(6, 0.62)
		style.content_margin_left = 16
		style.content_margin_right = 16
		back.add_theme_stylebox_override("panel", style)
		back.add_child(row)
		place.add_child(back)


## Four parts, 25 health each.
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


## Says which gun on the ground you could take, above everything else.
func _offer_gun(tip: Array) -> Array:
	var gun := player.get_takeable()
	if gun < 0:
		return tip
	return [["#line", "|@use|take the %s" % (GUN_NAMES + ["Portal gun"])[gun].to_lower().replace("smg", "SMG")]] + tip


func _show_round(now: Dictionary, fighters: Array, work: Vector2) -> void:
	var alive := [0, 0]
	for i in fighters.size():
		if fighters[i].alive:
			alive[0 if i == 0 or fighters[i].friend else 1] += 1
	var planted: bool = now.bomb == "planted"
	var team := fighters.size() / 2
	score.show_state({"time": "BOMB" if planted and now.phase == "live" else _time(now.time_left), "below": "Round %d" % now.number, "urgent": planted and now.phase == "live",
		"wins": [now.wins, now.losses], "alive": alive, "teams": [team, team], "needed": now.first_to, "stage": ScoreBar.stage(now)})

	var you: Dictionary = fighters[0]
	var about := []
	var end := {}
	var tip := []
	match now.phase:
		"freeze":
			about = [["#title", "Attack" if now.attacking else "Defend", GOLD if now.attacking else FRIEND],
				["#small", "%s      |@call_a|go to A   |@call_b|go to B   |@buy|%s" % [now.plan, "buy" if player.is_competitive() else "pick a gun"]]]
			tip = _offer_gun(tip)
		"live":
			if not you.alive:
				var watched: int = player.get_watched()
				tip = _about_death(fighters, you) if watched == 0 else \
						[["#line", "Watching %s" % _name_of(fighters[watched])], ["#small", "|@fire|next"]]
			elif work.y > 0.0 and work.x == 0.0:
				tip = [["#line", "Hold |@use|to %s" % ("plant the bomb" if now.attacking else "defuse")]]
			if you.alive and work.y == 0.0:
				tip = _offer_gun(tip)
		"after", "over":
			var why: String = {"eliminated": "The enemy team is down" if now.won else "Your team is down", "exploded": "The bomb exploded",
				"defused": "The bomb was defused", "time": "Time ran out"}.get(now.reason, "")
			var over: bool = now.phase == "over"
			var ahead: bool = now.wins > now.losses if over else now.won
			end = {"title": ("VICTORY" if ahead else "DEFEAT") if over else ("ROUND WON" if ahead else "ROUND LOST"), "below": why,
				"color": ACCENT if ahead else ENEMY, "won": now.won, "wins": [now.wins, now.losses], "after": 0.9 if now.reason in ["exploded", "defused"] else 0.0}
	if player.get_connection().get("changing_team", false):
		var note := "You change teams before the next round"
		if end:
			end.below += "   ·   " + note
		else:
			about.append(["#small", note])
	_say(banner, about)
	_decide(end)
	_say(prompt, tip)


## Teammates' names and the bomb, visible through walls.
func _draw_names() -> void:
	var font := STRONG
	var scale_to_layer := root.size / get_viewport().get_visible_rect().size
	var mark := func(at: Vector3, text: String, color: Color) -> void:
		if not camera.is_position_behind(at):
			var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16).x
			var spot := camera.unproject_position(at) * scale_to_layer - Vector2(width / 2.0, 0)
			names.draw_string_outline(font, spot, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, 5, Color(INK, 0.55))
			names.draw_string(font, spot, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, color)
	var fighters := player.get_fighters()
	for i in fighters.size():
		if fighters[i].friend and fighters[i].alive and i != player.get_watched():
			mark.call(fighters[i].position + Vector3.UP * 2.1, fighters[i].name, Color(FRIEND.lerp(Color.WHITE, 0.4), 0.9))
	var now := player.get_round()
	if not now.is_empty() and (now.bomb == "planted" or now.attacking and now.bomb == "dropped"):
		mark.call(now.bomb_at + Vector3.UP * 0.5, "BOMB", GOLD)
	for spot in player.get_marks():
		if spot.at > marked.get(spot.by, -1.0) + 0.3 or spot.at < marked.get(spot.by, -1.0) - 1.0:
			Sound.play("mark", -6.0)
			marked[spot.by] = spot.at
		_draw_mark(spot, fighters[spot.by].name, scale_to_layer)
	for sensor in player.get_sensors():
		var ago: float = sensor[4]
		if sensor[3] and ago >= 0.0 and ago < 2.5:
			var warning := {"position": sensor[1], "enemy": true, "left": 1.0 - ago / 2.5, "up": 0.3}
			_draw_mark(warning, "Sensor hears %d" % sensor[5], scale_to_layer)


## What a teammate pointed out. At the edge of the screen if it is elsewhere.
func _draw_mark(spot: Dictionary, by: String, scale_to_layer: Vector2) -> void:
	var color := RED if spot.enemy else ACCENT
	color.a = clampf(spot.left * 5.0, 0.0, 1.0)
	var shadow := Color(INK, 0.6 * color.a)
	var foot: Vector3 = spot.position
	var top: Vector3 = foot + Vector3.UP * spot.get("up", 1.9 if spot.enemy else 1.0)
	var away := camera.global_position.distance_to(top)
	var at := camera.unproject_position(top) * scale_to_layer
	var middle := names.size / 2.0
	var behind := camera.is_position_behind(top)
	if behind:
		# Mirrored through the middle, so it points the shorter way.
		at = middle + (middle - at).normalized() * names.size.length()
	var area := Rect2(Vector2.ZERO, names.size).grow(-70.0)
	var outside := behind or not area.has_point(at)
	if outside:
		var way := at - middle
		var limit := area.size / 2.0
		at = middle + way * minf(limit.x / maxf(absf(way.x), 0.01), limit.y / maxf(absf(way.y), 0.01))
	elif not spot.enemy:
		var floor_at := camera.unproject_position(foot) * scale_to_layer
		names.draw_line(floor_at, at, shadow, 4.0, true)
		names.draw_line(floor_at, at, color, 2.0, true)
	var diamond := func(size: float) -> PackedVector2Array:
		return PackedVector2Array([at + Vector2(0, -size), at + Vector2(size, 0), at + Vector2(0, size), at + Vector2(-size, 0)])
	# It pops up a little larger.
	var fresh := clampf((spot.left - 0.95) / 0.05, 0.0, 1.0)
	names.draw_colored_polygon(diamond.call(13.0 + 9.0 * fresh), shadow)
	names.draw_colored_polygon(diamond.call(9.0 + 9.0 * fresh), color)
	var text := "%s   %d m" % [by, roundi(away)]
	var width := STRONG.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16).x
	var line := at + Vector2(-width / 2.0, -20.0)
	names.draw_string_outline(STRONG, line, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, 5, shadow)
	names.draw_string(STRONG, line, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, color.lerp(Color.WHITE, 0.45))


## One line of the weapons at the right: name, picture, count and key.
func _add_to_strip(slot: int) -> void:
	var back := PanelContainer.new()
	back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	back.size_flags_horizontal = Control.SIZE_SHRINK_END
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 10)
	back.add_child(row)
	var name := label(17, Color.WHITE, STRONG)
	row.add_child(name)
	var picture := icon(SLOT_ICONS[slot], 27)
	row.add_child(picture)
	var count := label(17, Color.WHITE, STRONG)
	count.custom_minimum_size.x = 24
	row.add_child(count)
	var key := key_cap("", 14)
	key.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(key)
	strip.add_child(back)
	strip_rows[slot] = {"back": back, "name": name, "picture": picture, "count": count, "key": key.get_child(0), "held": null}


func _show_slots() -> void:
	_show_bomb()
	var grenades := player.get_grenades()
	for slot: int in STRIP:
		var row: Dictionary = strip_rows[slot]
		row.back.visible = player.carries(slot)
		if not row.back.visible:
			continue
		var held := player.get_slot() == slot
		if held != row.held:
			row.held = held
			row.name.visible = held
			row.back.modulate.a = 1.0 if held else 0.85
			var style := box(Color(INK, 0.74 if held else 0.38), 4, 6)
			style.content_margin_left = 14
			style.border_width_right = 3 if held else 0
			style.border_color = ACCENT
			row.back.add_theme_stylebox_override("panel", style)
		var gun := maxi(player.get_main_gun(), 0) if slot == 0 else player.get_sidearm() if slot == 7 else -1
		if gun >= 0 and row.get("gun", -1) != gun:
			row.gun = gun
			set_icon(row.picture, GUN_ICONS[gun])
		row.name.text = STRIP_NAMES[slot] if gun < 0 else GUN_NAMES[gun]
		var kind := Style.grenade_in(slot)
		var left: int = grenades[kind] if kind >= 0 else -1
		row.count.text = "" if left < 0 else "×%d" % left
		if slot == 1:
			# Until both ends are charged again.
			var waits := player.get_portal_waits()
			var wait := maxf(waits.x, waits.y)
			row.count.text = "%d s" % ceili(wait) if wait > 0.0 else ""
		row.key.text = Settings.hint("slot_%d" % (slot + 1))
		row.key.get_parent().visible = row.key.text != ""
	var playing: bool = player.get_watched() == 0 and player.get_fighters()[0].alive
	var shoots := player.get_gun() >= 0 and playing
	ammo.visible = shoots
	ammo_rest.visible = shoots
	reload_bar.visible = shoots and player.get_reload_progress() >= 0.0
	strip.visible = playing
	_show_damage(player.get_fighters())
	health.visible = playing
	health_bar.visible = playing


## The bomb, if you carry it. Before the round starts, for its first seconds, and
## when you pick it up, nobody can miss it. Then, or once it is in your hands, it
## is one line among the others.
func _show_bomb() -> void:
	var row: Dictionary = strip_rows[BOMB]
	var now := player.get_round()
	var yours: bool = not now.is_empty() and now.bomb == "carried" and now.bomb_carrier == 0
	if yours and (not row.back.visible or now.phase == "freeze"):
		bomb_since = Time.get_ticks_msec()
	row.back.visible = yours
	if not yours:
		return
	var in_hand := player.get_slot() == BOMB
	var loud := not in_hand and Time.get_ticks_msec() - bomb_since < BOMB_LOUD
	var look := "loud" if loud else "held" if in_hand else "idle"
	if row.held != look:
		row.held = look
		row.name.text = "Bomb" if in_hand else "You have the bomb"
		row.name.visible = loud or in_hand
		row.name.modulate = INK if loud else Color.WHITE
		for color: String in ["font_shadow_color", "font_outline_color"]:
			row.name.add_theme_color_override(color, Color.TRANSPARENT)
		row.name.add_theme_font_size_override("font_size", 22 if loud else 17)
		row.picture.self_modulate = INK if loud else GOLD
		row.key.modulate = INK if loud else Color.WHITE
		var style := box(GOLD if loud else Color(INK, 0.74 if in_hand else 0.38), 8 if loud else 4, 6)
		style.content_margin_left = 14
		style.border_width_right = 3 if in_hand else 0
		style.border_color = ACCENT
		row.back.add_theme_stylebox_override("panel", style)
	# A controller has no button for it, but one that throws it.
	var key := Settings.hint("slot_%d" % (BOMB + 1))
	row.key.text = key if key else Settings.hint("drop_bomb")
	row.key.get_parent().visible = row.key.text != ""


## What you did to whom, once you may know.
func _show_damage(fighters: Array) -> void:
	damage.visible = player.knows_damage()
	if not damage.visible:
		return
	var dealt := player.get_damage()
	if str(dealt) == damage_known and damage.get_child_count() > 0:
		return
	damage_known = str(dealt)
	for child in damage.get_children():
		damage.remove_child(child)
		child.queue_free()
	dealt.sort_custom(func(a: Array, b: Array) -> bool: return a[1] > b[1])
	var rows := [["Your damage", "", ""]] if dealt else [["You did no damage", "", ""]]
	var total := 0
	for one: Array in dealt:
		# Never "0" for someone who was hit.
		var lost := maxi(roundi(one[1]), 1)
		total += lost
		var how := "killed" if one[3] else "1 hit" if one[2] == 1 else "%d hits" % one[2]
		if fighters[one[0]].friend:
			how += ", teammate"
		rows.append([fighters[one[0]].name, how, str(lost)])
	if dealt.size() > 1:
		rows.append(["Total", "", str(total)])
	var table := GridContainer.new()
	table.mouse_filter = Control.MOUSE_FILTER_IGNORE
	table.columns = 3
	table.add_theme_constant_override("h_separation", 18)
	table.add_theme_constant_override("v_separation", 3)
	for i in rows.size():
		var heading: bool = i == 0 or rows[i][0] == "Total" and i == rows.size() - 1 and dealt.size() > 1
		for column in 3:
			var quiet: bool = i == 0 or column == 1
			var text := label(15 if quiet else 18, Color(0.86, 0.89, 0.97) if quiet else ACCENT if column == 2 else Color.WHITE, STRONG if heading or column == 2 else TEXT)
			text.text = rows[i][column]
			if column == 2:
				text.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			table.add_child(text)
	damage.add_child(table)


## The points, and what was just earned.
func _show_points(delta: float) -> void:
	points.visible = player.is_competitive()
	var now := player.get_points()
	if last_points >= 0 and now > last_points and not player.can_shop():
		earned = now - last_points + (earned if earned_for > 0.0 else 0)
		earned_for = 2.5
	last_points = now
	earned_for -= delta
	points.text = "%d%s" % [now, "   +%d" % earned if earned_for > 0.0 else " points"]


func _track_damage(you: Dictionary, delta: float) -> void:
	var hurt := player.get_last_hurt()
	if hurt and hurt.at > hurt_at:
		hurt_at = hurt.at
		hurt_from = hurt.from
		hurt_strength = clampf((last_health - you.health) / 60.0, 0.35, 1.0)
		Sound.play("hurt", -6.0)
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
	var line := PanelContainer.new()
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.size_flags_horizontal = Control.SIZE_SHRINK_END
	var style := chip(5, 0.68)
	style.content_margin_left = 14
	style.content_margin_right = 14
	var teams := not player.get_round().is_empty()
	var ours := func(index: int) -> bool: return index == 0 or fighters[index].friend
	var mate: bool = teams and killer >= 0 and killer != victim and ours.call(killer) == ours.call(victim)
	if killer == 0 or victim == 0:
		style.set_border_width_all(2)
		style.border_color = ACCENT if killer == 0 and victim != 0 and not mate else RED
	line.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	line.add_child(row)
	var who := func(index: int) -> void:
		var name := plain(19, _color_of(index, fighters[index], teams), STRONG)
		name.text = fighters[index].name
		row.add_child(name)
	if killer >= 0 and killer != victim:
		who.call(killer)
	var how: Dictionary = fighters[maxi(killer, 0)]
	if part == "blast":
		row.add_child(icon("blast", 24))
	elif how.hidden:
		# Nobody saw what it was.
		var arrow := plain(19, DIM, STRONG)
		arrow.text = "›"
		row.add_child(arrow)
	else:
		var gun: int = maxi(how.gun, 0) if how.holding == 0 else how.sidearm if how.holding == 7 else -1
		row.add_child(icon(SLOT_ICONS[how.holding] if gun < 0 else GUN_ICONS[gun], 24))
	if part == "head":
		row.add_child(HeadMark.new())
	who.call(victim)
	if mate:
		var tag := plain(15, RED, STRONG)
		tag.text = "TEAMMATE"
		row.add_child(tag)
	feed.add_child(line)
	if feed.get_child_count() > 6:
		feed.get_child(0).queue_free()
	var fade := line.create_tween()
	fade.tween_interval(4.0)
	fade.tween_property(line, "modulate:a", 0.0, 0.5)
	fade.tween_callback(line.queue_free)


func _color_of(index: int, fighter: Dictionary, teams: bool) -> Color:
	if index == 0:
		return ACCENT
	if not teams:
		return Color.WHITE
	return FRIEND if fighter.friend else ENEMY


## Marks a kill by a headshot.
class HeadMark extends Control:
	func _init() -> void:
		custom_minimum_size = Vector2(20, 24)

	func _draw() -> void:
		var middle := size / 2.0
		draw_arc(middle, 7.0, 0, TAU, 24, GOLD, 2.0, true)
		draw_circle(middle, 2.5, GOLD, true, -1.0, true)
		for i in 4:
			var out := Vector2.from_angle(i * PI / 2.0)
			draw_line(middle + out * 5.0, middle + out * 10.0, GOLD, 2.0)
