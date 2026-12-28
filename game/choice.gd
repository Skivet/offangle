extends PanelContainer
## A few options next to each other, with the chosen one lit up.

signal chosen(index: int)

var selected := -1


func setup(names: Array, start: int) -> void:
	var style := ScaledLayer.box(Color(0, 0, 0, 0.35), 3, 7)
	add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	add_child(row)
	for i in names.size():
		var button := Button.new()
		button.text = names[i]
		button.focus_mode = Control.FOCUS_NONE
		button.custom_minimum_size.x = 74
		button.add_theme_font_size_override("font_size", 17)
		button.pressed.connect(func() -> void:
			_select(i)
			chosen.emit(i))
		row.add_child(button)
	_select(start)


func _select(index: int) -> void:
	selected = index
	var buttons := get_child(0).get_children()
	for i in buttons.size():
		var on := i == index
		var fill := ScaledLayer.ACCENT if on else Color.TRANSPARENT
		for state: String in ["normal", "hover", "pressed"]:
			var style := ScaledLayer.box(fill if on or state == "normal" else Color(1, 1, 1, 0.10), 5, 5)
			style.content_margin_left = 14
			style.content_margin_right = 14
			buttons[i].add_theme_stylebox_override(state, style)
		for state: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			buttons[i].add_theme_color_override(state, Color(0.06, 0.07, 0.04) if on else Color(0.82, 0.86, 0.95))
