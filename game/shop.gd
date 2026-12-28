extends PanelContainer
## Buying before a round, or picking a gun where they are free. The number keys
## buy, and pressing one again returns the item. Two smokes fit, so there the
## third press returns them.

const NAMES := ["SMG", "Rifle", "Marksman rifle", "Portal gun", "Smoke", "Flash", "Blast", "Portal pair"]
const HINTS := ["Fast, strong up close", "Good at everything", "Slow, two hits kill at any distance",
	"Two portals each round", "Blocks the view. You can carry two", "Blinds", "Hurts, and destroys portals", "Two halves to throw, one portal each"]
const ICONS := ["smg", "rifle", "marksman", "portal_gun", "smoke", "flash", "blast", "portal_pair"]
const GUNS := 3
const CARD := Vector2(236, 164)

var player: Player
var grid := GridContainer.new()
var cards: Array[Dictionary] = []
var title := ScaledLayer.title(30)
var purse := ScaledLayer.title(30, ScaledLayer.ACCENT)
var note := ScaledLayer.plain(17, ScaledLayer.DIM)
var wanted := false
var could := false


func setup(from: Player) -> void:
	player = from
	add_theme_stylebox_override("panel", ScaledLayer.frame())
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 14)
	add_child(column)
	var top := HBoxContainer.new()
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(title)
	top.add_child(purse)
	column.add_child(top)
	grid.add_theme_constant_override("h_separation", 10)
	grid.add_theme_constant_override("v_separation", 10)
	column.add_child(grid)
	column.add_child(note)
	for i in NAMES.size():
		cards.append(_card(i))
	hide()


func _card(index: int) -> Dictionary:
	var card := PanelContainer.new()
	card.custom_minimum_size = CARD
	var style := ScaledLayer.box(Color(1, 1, 1, 0.06), 12, 8)
	style.set_border_width_all(2)
	style.border_color = Color.TRANSPARENT
	card.add_theme_stylebox_override("panel", style)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 3)
	card.add_child(column)
	var top := HBoxContainer.new()
	top.add_child(ScaledLayer.key_cap(str(index + 1), 16))
	var price := ScaledLayer.plain(18, Color.WHITE, ScaledLayer.STRONG)
	price.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	price.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	top.add_child(price)
	column.add_child(top)
	var picture := ScaledLayer.icon(ICONS[index], 50)
	picture.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(picture)
	var name := ScaledLayer.plain(20, Color.WHITE, ScaledLayer.STRONG)
	name.text = NAMES[index]
	column.add_child(name)
	var hint := ScaledLayer.plain(14, ScaledLayer.DIM)
	hint.text = HINTS[index]
	hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	hint.custom_minimum_size = Vector2(CARD.x - 24, 40)
	column.add_child(hint)
	grid.add_child(card)
	return {"card": card, "style": style, "price": price}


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
	title.text = "Buy" if costs else "Pick your gun"
	purse.text = "%d points" % player.get_points() if costs else ""
	var close := Settings.bind_name("buy")
	note.text = "Press a number to buy, and again to return it.   %s closes this." % close if costs \
			else "Press a number. It stays your gun until you pick another.   %s closes this." % close
	grid.columns = 4 if costs else 3
	var offers := player.get_shop()
	for i in cards.size():
		var offer: Dictionary = offers[i]
		var card: Dictionary = cards[i]
		card.card.visible = i < _offered()
		var owned: int = offer.owned
		card.price.text = "%s bought" % owned if owned > 1 else "yours" if owned else str(offer.price) if costs else ""
		card.price.modulate = ScaledLayer.ACCENT if owned else Color.WHITE
		card.style.border_color = ScaledLayer.ACCENT if owned else Color.TRANSPARENT
		card.style.bg_color = Color(ScaledLayer.ACCENT, 0.10) if owned else Color(1, 1, 1, 0.06)
		card.card.modulate.a = 1.0 if owned or offer.affordable or not costs else 0.55
	reset_size()
	var area: Vector2 = get_parent().size
	position = Vector2((area.x - size.x) / 2.0, 226.0)
