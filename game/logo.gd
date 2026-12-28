class_name Logo
extends Control
## OFF/ANGLE, with a slash in the accent color that reaches past the letters.

var height := 58


func _init(font_size: int) -> void:
	height = font_size
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	custom_minimum_size = Vector2(_after() + _width("ANGLE"), height * 1.15)


func _width(text: String) -> float:
	return ScaledLayer.FONT.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, height).x


## Where the second word starts.
func _after() -> float:
	return _width("OFF") + height * 0.47


func _draw() -> void:
	var font := ScaledLayer.FONT
	var line := size.y / 2.0 + height * 0.35
	draw_string(font, Vector2(0, line), "OFF", HORIZONTAL_ALIGNMENT_LEFT, -1, height)
	draw_string(font, Vector2(_after(), line), "ANGLE", HORIZONTAL_ALIGNMENT_LEFT, -1, height)
	var low := Vector2(_width("OFF") + height * 0.03, line + height * 0.11)
	var high := low + Vector2(height * 0.31, -height * 0.92)
	var thick := Vector2(height * 0.12, 0)
	var slash := PackedVector2Array([low, high, high + thick, low + thick])
	draw_colored_polygon(slash, ScaledLayer.ACCENT)
	slash.append(low)
	draw_polyline(slash, ScaledLayer.ACCENT, 1.0, true)
