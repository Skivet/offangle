extends PanelContainer
## Buying before a round, or picking a gun where they are free. The number keys
## buy, and pressing one again returns the item. Two smokes fit, so there the
## third press returns them.

const NAMES := ["Heavy pistol", "SMG", "Shotgun", "Rifle", "Marksman rifle", "Heavy sniper", "Portal gun", "Smoke", "Flash", "Blast", "Portal pair", "Sensor"]
const HINTS := ["One careful shot to the head kills. Replaces the pistol", "Fast, strong up close", "One shot clears a room, useless across a street", "Good at everything", "Slow, two hits kill at any distance", "One hit to the body kills, and it goes through people. Very slow",
	"As many pairs as you like, one every 10 seconds", "Blocks the view. You can carry two", "Blinds", "Hurts, and destroys portals", "Two halves to throw, one portal each", "Sticks to a wall and hears attackers run by"]
const ICONS := ["heavy", "smg", "shotgun", "rifle", "marksman", "sniper", "portal_gun", "smoke", "flash", "blast", "portal_pair", "sensor"]
const GUNS := 6
## The keys to the right of the 9.
const LAST_KEYS := {KEY_0: 9, KEY_MINUS: 10, KEY_EQUAL: 11}
const CARD := Vector2(224, 164)

var player: Player
var grid := GridContainer.new()
var cards: Array[Dictionary] = []
var title := ScaledLayer.title(30)
var purse := ScaledLayer.title(30, ScaledLayer.ACCENT)
var note := ScaledLayer.plain(17, ScaledLayer.DIM)
var wanted := false
var could := false
var last_game := []
## The card that a controller is on.
var marked := 3


func setup(from: Player) -> void:
	player = from
	add_to_group("shop")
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
	var key := ScaledLayer.key_cap(["-", "="][index - 10] if index >= 10 else str((index + 1) % 10), 16)
	top.add_child(key)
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
	return {"card": card, "key": key, "style": style, "price": price, "picture": picture, "name": name, "hint": hint, "short": -1}


func _process(_delta: float) -> void:
	var can := player.can_shop()
	# Before each round that costs points, it opens by itself. The practice
	# behind the menu is a shop too, so also look at which game this is.
	var game := [player.is_competitive(), player.get_round().get("number", 0)]
	if can and (not could or game != last_game):
		wanted = player.is_competitive()
	could = can
	last_game = game
	visible = can and wanted and not player.paused and not Input.is_action_pressed("scoreboard")
	if visible:
		_fill()


func _input(event: InputEvent) -> void:
	if player.paused:
		return
	if event.is_action_pressed("buy") and player.can_shop():
		wanted = not wanted
		get_viewport().set_input_as_handled()
	elif visible and wanted and event is InputEventKey and event.pressed and not event.echo:
		var code: int = event.physical_keycode
		var index: int = LAST_KEYS.get(code, code - KEY_1 if code <= KEY_9 else -1)
		if index >= 0 and index < _offered():
			player.shop(index)
			get_viewport().set_input_as_handled()


## Takes a controller button while the shop is open, and says whether it did.
func take_pad(code: int) -> bool:
	if code == JOY_BUTTON_A:
		player.shop(marked)
	elif code == JOY_BUTTON_B:
		wanted = false
		hide()
	elif code in Pad.DIRECTIONS:
		var way: Vector2i = Pad.DIRECTIONS[code]
		var next := marked + way.x + way.y * grid.columns
		# Not around the edge of a row.
		if next >= 0 and next < _offered() and (way.x == 0 or next / grid.columns == marked / grid.columns):
			marked = next
	else:
		return false
	return true


func _offered() -> int:
	if not player.is_competitive():
		return GUNS
	# The last one is only for defenders.
	return NAMES.size() if player.get_shop()[-1].offered else NAMES.size() - 1


func _fill() -> void:
	var costs := player.is_competitive()
	title.text = "Buy" if costs else "Pick your guns"
	purse.text = "You have %d points" % player.get_points() if costs else ""
	marked = mini(marked, _offered() - 1)
	var close := Settings.bind_name("buy")
	note.text = "Press a number to buy, and again to return it.   %s closes this, then %s throws your gun to a teammate." % [close, Settings.bind_name("drop_bomb")] if costs \
			else "Press a number. You keep it until you pick another. The heavy pistol replaces the small one.   %s closes this." % close
	if Pad.active:
		note.text = "%s %s.   %s closes this." % [Settings.pad_name(JOY_BUTTON_A), "buys it, and again returns it" if costs else "picks it", Settings.pad_name(JOY_BUTTON_B)]
	grid.columns = 6
	var offers := player.get_shop()
	for i in cards.size():
		var offer: Dictionary = offers[i]
		var card: Dictionary = cards[i]
		card.card.visible = i < _offered()
		var owned: int = offer.owned
		# Three looks: yours, within reach, and too expensive. The words say it
		# too, for everyone who can't tell the colors apart.
		var short: int = 0 if owned or not costs else offer.short
		card.price.text = "%s bought" % owned if owned > 1 else "yours" if owned else str(offer.price) if costs else ""
		card.price.modulate = ScaledLayer.RED if short else ScaledLayer.ACCENT if owned or costs else Color.WHITE
		card.style.border_color = ScaledLayer.ACCENT if owned else Color(1, 1, 1, 0.30) if costs and not short else Color.TRANSPARENT
		for part: CanvasItem in [card.picture, card.name, card.key]:
			part.modulate.a = 0.28 if short else 1.0
		if card.short != short:
			card.short = short
			card.hint.text = "%d points short" % short if short else HINTS[i]
			card.hint.add_theme_color_override("font_color", ScaledLayer.RED if short else ScaledLayer.DIM)
		if Pad.active and i == marked:
			card.style.border_color = Color.WHITE
		card.key.visible = not Pad.active
		card.style.bg_color = Color(ScaledLayer.ACCENT, 0.10) if owned else Color(0, 0, 0, 0.28) if short else Color(1, 1, 1, 0.10)
	reset_size()
	var area: Vector2 = get_parent().size
	position = Vector2((area.x - size.x) / 2.0, 226.0)
