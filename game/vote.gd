extends PanelContainer
## What people on the server vote about, at the bottom of the screen, with the
## keys to answer.

var player: Player
var rows := VBoxContainer.new()
var shown := {}
var shown_for_pad := false


func setup(from: Player) -> void:
	player = from
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_theme_stylebox_override("panel", ScaledLayer.chip(16, 0.82))
	rows.add_theme_constant_override("separation", 10)
	add_child(rows)
	hide()


## What a vote is about, in words.
static func question(vote: Dictionary) -> String:
	var who: String = vote.by
	match vote.about:
		"restart": return "%s wants to start the match again" % who
		"map": return "%s wants to play %s" % [who, Player.get_map_names()[vote.map]]
	return "Where to next?"


static func options(vote: Dictionary) -> PackedStringArray:
	if vote.about != "next_map":
		return ["Yes", "No"]
	var names := PackedStringArray()
	for map: int in vote.maps:
		names.append(Player.get_map_names()[map])
	return names


## How it ended, or an empty text.
static func outcome(vote: Dictionary) -> String:
	if vote.result < 0:
		return ""
	if vote.about == "next_map":
		return "Next: %s" % options(vote)[vote.result]
	if vote.result == 1:
		return "Not enough votes"
	return "The match starts again" if vote.about == "restart" else "On to %s" % Player.get_map_names()[vote.map]


func _process(_delta: float) -> void:
	var vote := player.get_vote()
	if vote == shown and Pad.active == shown_for_pad:
		return
	shown = vote
	shown_for_pad = Pad.active
	visible = not vote.is_empty()
	for child in rows.get_children():
		rows.remove_child(child)
		child.queue_free()
	if visible:
		_fill()
	reset_size()


func _fill() -> void:
	var decided := outcome(shown)
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 24)
	var heading := ScaledLayer.plain(24, ScaledLayer.ACCENT if decided and (shown.about == "next_map" or shown.result == 0) else Color.WHITE, ScaledLayer.STRONG)
	heading.text = decided if decided else question(shown)
	heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(heading)
	if not decided:
		var left := ScaledLayer.plain(24, ScaledLayer.DIM, ScaledLayer.FONT)
		left.text = str(shown.seconds)
		top.add_child(left)
	rows.add_child(top)

	var cards := HBoxContainer.new()
	cards.add_theme_constant_override("separation", 8)
	var names := options(shown)
	for i in names.size():
		cards.add_child(_card(i, names[i]))
	rows.add_child(cards)

	if decided:
		return
	var below := HBoxContainer.new()
	below.add_theme_constant_override("separation", 8)
	var about := ScaledLayer.plain(17, ScaledLayer.DIM)
	if shown.about == "next_map":
		about.text = "%d of %d voted" % [_sum(shown.votes), shown.people]
	else:
		about.text = "%d of %d must say yes" % [shown.people / 2 + 1, shown.people]
	below.add_child(about)
	# All buttons of a controller are taken, so it goes through the menu.
	if shown_for_pad:
		below.add_child(ScaledLayer.key_cap(Settings.pad_name(JOY_BUTTON_START)))
		var where := ScaledLayer.plain(17, ScaledLayer.DIM)
		where.text = "then Vote"
		below.add_child(where)
	rows.add_child(below)


func _card(option: int, text: String) -> PanelContainer:
	var card := PanelContainer.new()
	card.mouse_filter = Control.MOUSE_FILTER_IGNORE
	card.custom_minimum_size.x = 210
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var yours: bool = shown.yours == option
	var won: bool = shown.result == option
	var style := ScaledLayer.box(Color(ScaledLayer.ACCENT, 0.30) if won else Color(1, 1, 1, 0.07), 12, 6)
	style.set_border_width_all(2)
	style.border_color = ScaledLayer.ACCENT if yours else Color.TRANSPARENT
	card.add_theme_stylebox_override("panel", style)
	if shown.result >= 0 and not won:
		card.modulate.a = 0.45
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	card.add_child(row)
	if not shown_for_pad and shown.result < 0:
		row.add_child(ScaledLayer.key_cap(_key_name(option), 17))
	var name := ScaledLayer.plain(21, Color.WHITE, ScaledLayer.STRONG)
	name.text = text
	name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(name)
	var count := ScaledLayer.title(21, Color.WHITE if shown.votes[option] else ScaledLayer.DIM)
	count.text = str(shown.votes[option])
	row.add_child(count)
	return card


func _key_name(option: int) -> String:
	if shown.about == "next_map":
		return str(option + 1)
	return Settings.hint(["vote_yes", "vote_no"][option])


func _sum(votes: PackedInt32Array) -> int:
	var sum := 0
	for count in votes:
		sum += count
	return sum


func _unhandled_input(event: InputEvent) -> void:
	if player.paused or shown.is_empty() or shown.result >= 0:
		return
	var option := -1
	if shown.about != "next_map":
		option = 0 if event.is_action_pressed("vote_yes") else 1 if event.is_action_pressed("vote_no") else -1
	elif event is InputEventKey and event.pressed and not event.echo:
		# The match is over, so these keys have nothing else to do.
		option = event.physical_keycode - KEY_1
	if option >= 0 and option < options(shown).size():
		player.vote(option)
		get_viewport().set_input_as_handled()
