class_name ScaledLayer
extends CanvasLayer
## A screen layer laid out as if the screen were 1080 pixels tall, so text is
## equally readable on every monitor.

const ACCENT := Color(0.80, 0.98, 0.25)
const FONT := preload("res://fonts/ChakraPetch-Bold.ttf")

var root := Control.new()


func _enter_tree() -> void:
	if root.get_parent() == null:
		root.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(root)
	get_viewport().size_changed.connect(_fit)
	_fit()


func _fit() -> void:
	var screen := get_viewport().get_visible_rect().size
	scale = Vector2.ONE * screen.y / 1080.0
	root.size = screen / scale.y


static func label(size: int, color := Color.WHITE) -> Label:
	var text := Label.new()
	text.add_theme_font_size_override("font_size", size)
	text.add_theme_color_override("font_color", color)
	text.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.7))
	text.add_theme_constant_override("outline_size", maxi(size / 5, 3))
	return text


## Names and headings.
static func title(size: int, color := Color.WHITE) -> Label:
	var text := label(size, color)
	text.add_theme_font_override("font", FONT)
	return text


## A dark panel with cut corners and a fine bright edge.
static func frame(padding := 24) -> StyleBoxFlat:
	var style := box(Color(0.035, 0.04, 0.085, 0.94), padding, 18)
	style.set_border_width_all(2)
	style.border_color = Color(ACCENT, 0.55)
	return style


## Leaning like everything you press or watch.
static func slanted(color: Color, padding := 12) -> StyleBoxFlat:
	var style := box(color, padding, 0)
	style.skew = Vector2(0.18, 0.0)
	style.content_margin_left = padding + 6
	style.content_margin_right = padding + 6
	return style


static func box(color: Color, padding := 12, radius := 6) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = color
	style.set_corner_radius_all(radius)
	style.corner_detail = 1
	style.set_content_margin_all(padding)
	return style
