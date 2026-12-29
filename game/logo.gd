class_name Logo
extends TextureRect
## The mark and OFF/ANGLE, drawn by tools/make_logo.py.


func _init(width: float) -> void:
	texture = load("res://logo.png")
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	custom_minimum_size = Vector2(width, width * texture.get_height() / texture.get_width())
	size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
