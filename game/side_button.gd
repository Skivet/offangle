extends Button
## An entry of the menu's navigation: only text, which lights up and moves aside
## for a bright bar.

var current := false:
	set(value):
		current = value
		queue_redraw()
var shift := 0.0


func _init() -> void:
	focus_mode = Control.FOCUS_NONE
	alignment = HORIZONTAL_ALIGNMENT_LEFT
	custom_minimum_size.y = 46
	for state: String in ["normal", "hover", "pressed", "focus"]:
		add_theme_stylebox_override(state, StyleBoxEmpty.new())
	# The text is drawn here instead, so it can move.
	for state: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
		add_theme_color_override(state, Color.TRANSPARENT)


func _process(delta: float) -> void:
	var wanted := 1.0 if current else 0.6 if is_hovered() else 0.0
	if shift != wanted:
		shift = move_toward(shift, wanted, delta / 0.12)
		queue_redraw()


func _draw() -> void:
	var ease_out := 1.0 - (1.0 - shift) * (1.0 - shift)
	if current:
		draw_rect(Rect2(0, 0, size.x, size.y), Color(1, 1, 1, 0.07))
	draw_rect(Rect2(0, size.y * (0.5 - 0.5 * ease_out), 4, size.y * ease_out), ScaledLayer.ACCENT)
	var font := ScaledLayer.STRONG
	var color := Color(0.80, 0.84, 0.94).lerp(Color.WHITE, ease_out)
	draw_string(font, Vector2(4 + 16 * ease_out, size.y / 2.0 + 9), text, HORIZONTAL_ALIGNMENT_LEFT, -1, 25, color)
