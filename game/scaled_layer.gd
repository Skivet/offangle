class_name ScaledLayer
extends CanvasLayer
## A screen layer laid out as if the screen were 1080 pixels tall, so text is
## equally readable on every monitor.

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


static func box(color: Color, padding := 12, radius := 6) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = color
	style.set_corner_radius_all(radius)
	style.set_content_margin_all(padding)
	return style
