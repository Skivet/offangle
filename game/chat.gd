extends VBoxContainer
## Chat with the people on the server. New messages fade out after a while.

const SHOWN_SECONDS := 9.0
const MAX_LINES := 7

var player: Player
var lines := VBoxContainer.new()
var entry := LineEdit.new()
var row := PanelContainer.new()
var to := ScaledLayer.plain(17, Color.WHITE, ScaledLayer.STRONG)
var team := false
var typing := false


func setup(from: Player) -> void:
	player = from
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	alignment = BoxContainer.ALIGNMENT_END
	add_theme_constant_override("separation", 6)
	lines.add_theme_constant_override("separation", 3)
	lines.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(lines)
	row.add_theme_stylebox_override("panel", ScaledLayer.chip(6, 0.8))
	add_child(row)
	var inside := HBoxContainer.new()
	inside.add_theme_constant_override("separation", 10)
	row.add_child(inside)
	inside.add_child(to)
	entry.max_length = 100
	entry.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for state: String in ["normal", "focus"]:
		entry.add_theme_stylebox_override(state, StyleBoxEmpty.new())
	entry.add_theme_color_override("caret_color", ScaledLayer.ACCENT)
	entry.add_theme_font_size_override("font_size", 18)
	entry.text_submitted.connect(_send)
	inside.add_child(entry)
	row.hide()
	add_to_group("chat")


func _process(delta: float) -> void:
	for info: Dictionary in player.get_new_lines():
		_show(info)
	for line: Control in lines.get_children():
		var age: float = line.get_meta("age") + delta
		line.set_meta("age", age)
		line.modulate.a = 1.0 if typing else clampf(SHOWN_SECONDS - age, 0.0, 1.0)
	if typing and player.get_connection().state != "playing":
		close()


func _unhandled_input(event: InputEvent) -> void:
	if typing or player.paused or player.get_connection().state != "playing":
		return
	for action: String in ["chat", "chat_team"]:
		if event.is_action_pressed(action):
			_open(action == "chat_team" and not player.get_round().is_empty())
			get_viewport().set_input_as_handled()
			return


func _open(only_team: bool) -> void:
	team = only_team
	typing = true
	to.text = "Team" if team else "Everyone"
	to.add_theme_color_override("font_color", ScaledLayer.FRIEND if team else ScaledLayer.ACCENT)
	entry.clear()
	row.show()
	entry.grab_focus()
	# You stand still while typing.
	player.paused = true


func close() -> void:
	typing = false
	entry.release_focus()
	row.hide()
	player.paused = false


func _send(text: String) -> void:
	player.say(team, text)
	close()


func _show(info: Dictionary) -> void:
	var line := PanelContainer.new()
	line.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.add_theme_stylebox_override("panel", ScaledLayer.chip(5, 0.62))
	line.set_meta("age", 0.0)
	var words := HBoxContainer.new()
	words.add_theme_constant_override("separation", 9)
	line.add_child(words)
	if info.team:
		var only := ScaledLayer.caption("Team")
		only.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		words.add_child(only)
	var teams := not player.get_round().is_empty()
	var color := ScaledLayer.ACCENT if info.yours else Color.WHITE if not teams else ScaledLayer.FRIEND if info.friend else ScaledLayer.ENEMY
	var name := ScaledLayer.plain(18, color, ScaledLayer.STRONG)
	name.text = info.name
	name.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	words.add_child(name)
	var text := ScaledLayer.plain(18)
	text.text = info.text
	var width := ScaledLayer.TEXT.get_string_size(info.text, HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x
	if width > 430.0:
		text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		text.custom_minimum_size.x = 430.0
	words.add_child(text)
	lines.add_child(line)
	if lines.get_child_count() > MAX_LINES:
		var oldest := lines.get_child(0)
		lines.remove_child(oldest)
		oldest.queue_free()
