extends PanelContainer
## Buying before a round, or picking a gun where they are free. The number keys
## buy, and pressing one again returns the item. Two smokes and portal
## grenades fit, so there the third press returns them.

const NAMES := ["SMG", "Rifle", "Marksman rifle", "Portal gun", "Smoke", "Flash", "Blast", "Portal grenade"]
const HINTS := ["fast, strong up close", "good at everything", "slow, two hits kill at any distance",
	"two portals each round", "blocks the view; you can carry two", "blinds", "hurts, and destroys portals", "opens one end; two make a pair"]
const GUNS := 3

var player: Player
var rows := GridContainer.new()
var title := ScaledLayer.label(26)
var note := ScaledLayer.label(17, Color(1, 1, 1, 0.65))
var wanted := false
var could := false


func setup(from: Player) -> void:
	player = from
	add_theme_stylebox_override("panel", ScaledLayer.box(Color(0.05, 0.06, 0.08, 0.9), 24, 10))
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	add_child(column)
	column.add_child(title)
	rows.columns = 4
	rows.add_theme_constant_override("h_separation", 22)
	rows.add_theme_constant_override("v_separation", 7)
	column.add_child(rows)
	column.add_child(note)
	for i in NAMES.size() * 4:
		rows.add_child(ScaledLayer.label(20 if i % 4 != 3 else 16))
	hide()


func _process(_delta: float) -> void:
	var can := player.can_shop()
	# Before each round that costs points, it opens by itself.
	if can and not could:
		wanted = player.is_competitive()
	could = can
	visible = can and wanted and not player.paused and not Input.is_action_pressed("scoreboard")
	if visible:
		_fill()


func _input(event: InputEvent) -> void:
	if player.paused:
		return
	if event.is_action_pressed("buy") and player.can_shop():
		wanted = not wanted
		get_viewport().set_input_as_handled()
	elif visible and event is InputEventKey and event.pressed and not event.echo:
		var index: int = event.physical_keycode - KEY_1
		if index >= 0 and index < _offered():
			player.shop(index)
			get_viewport().set_input_as_handled()


func _offered() -> int:
	return NAMES.size() if player.is_competitive() else GUNS


func _fill() -> void:
	var costs := player.is_competitive()
	title.text = "Buy   —   %d points" % player.get_points() if costs else "Pick your gun"
	note.text = "Number keys buy. Press again to return it. %s closes this." % Settings.bind_name("buy") if costs \
			else "It stays your gun until you pick another. %s closes this." % Settings.bind_name("buy")
	var offers := player.get_shop()
	for i in NAMES.size():
		var offer: Dictionary = offers[i]
		var texts := [str(i + 1), NAMES[i], (["", "✓", "✓ ✓"][offer.owned] if offer.owned else str(offer.price)) if costs else ("✓" if offer.owned else ""), HINTS[i]]
		var color := Color(1.0, 0.8, 0.3) if offer.owned else Color.WHITE if offer.affordable or not costs else Color(1, 1, 1, 0.35)
		for part in 4:
			var cell: Label = rows.get_child(i * 4 + part)
			cell.visible = i < _offered()
			cell.text = texts[part]
			cell.modulate = color if part < 3 else Color(color, color.a * 0.65)
	reset_size()
	var area: Vector2 = get_parent().size
	position = Vector2((area.x - size.x) / 2.0, area.y * 0.2)
