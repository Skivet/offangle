extends PanelContainer
## Everyone's kills, deaths and points: a table for each team, or one for all.

const WIDTHS := [44.0, 330.0, 90.0, 90.0, 110.0, 90.0]

var player: Player
var column := VBoxContainer.new()
var stale := 0.0


func setup(from: Player) -> void:
	player = from
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_theme_stylebox_override("panel", ScaledLayer.frame(26))
	column.add_theme_constant_override("separation", 3)
	add_child(column)
	hide()


func refresh(delta: float) -> void:
	stale -= delta
	if visible and stale > 0.0:
		return
	stale = 0.2
	_fill()
	show()
	reset_size()
	var area: Vector2 = get_parent().size
	position = Vector2((area.x - size.x) / 2.0, maxf((area.y - size.y) * 0.42, 100.0))


func _fill() -> void:
	for child in column.get_children():
		column.remove_child(child)
		child.queue_free()
	var fighters := player.get_fighters()
	var ranking := Array(player.get_ranking())
	var now := player.get_round()
	if now.is_empty():
		_heading("Everyone against everyone", ScaledLayer.ACCENT, "")
		_table(fighters, ranking, Color.WHITE)
		return
	for enemies: bool in [false, true]:
		if enemies:
			var gap := Control.new()
			gap.custom_minimum_size.y = 14
			column.add_child(gap)
		var color := ScaledLayer.ENEMY if enemies else ScaledLayer.FRIEND
		var attack: bool = now.attacking != enemies
		_heading("%s   %s" % ["Other team" if enemies else "Your team", "attacks" if attack else "defends"], color, str(now.losses if enemies else now.wins))
		_table(fighters, ranking.filter(func(i: int) -> bool: return (i == 0 or fighters[i].friend) != enemies), color)


func _heading(text: String, color: Color, score: String) -> void:
	var row := HBoxContainer.new()
	var name := ScaledLayer.title(24, color)
	name.text = text
	name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(name)
	var wins := ScaledLayer.title(30, color)
	wins.text = score
	row.add_child(wins)
	column.add_child(row)


func _table(fighters: Array, places: Array, color: Color) -> void:
	var online: bool = player.get_connection().state == "playing"
	var costs := player.is_competitive()
	_row(["", "Name", "Kills", "Deaths", "Points" if costs else "", "Ping" if online else ""], ScaledLayer.DIM, 15, Color.TRANSPARENT)
	for place in places.size():
		var index: int = places[place]
		var fighter: Dictionary = fighters[index]
		var text := Color.WHITE if index == 0 else color.lerp(Color.WHITE, 0.55)
		if not fighter.alive:
			text.a = 0.42
		_row([str(place + 1), fighter.name, str(fighter.kills), str(fighter.deaths),
			str(fighter.points) if costs and fighter.points >= 0 else "",
			"" if not online else "bot" if fighter.bot else str(fighter.ping)], text, 20,
			Color(ScaledLayer.ACCENT, 0.16) if index == 0 else Color(1, 1, 1, 0.045))


func _row(cells: Array, color: Color, height: int, fill: Color) -> void:
	var back := PanelContainer.new()
	var style := ScaledLayer.box(fill, 0, 4)
	style.content_margin_left = 12
	style.content_margin_right = 12
	style.content_margin_top = 3
	style.content_margin_bottom = 3
	back.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 0)
	back.add_child(row)
	for i in cells.size():
		var cell := ScaledLayer.plain(height, color, ScaledLayer.STRONG if i == 1 and height > 15 else ScaledLayer.TEXT)
		cell.text = cells[i]
		cell.custom_minimum_size.x = WIDTHS[i]
		cell.clip_text = true
		if i > 1:
			cell.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		row.add_child(cell)
	column.add_child(back)
