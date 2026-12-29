class_name ScaledLayer
extends CanvasLayer
## A screen layer laid out as if the screen were 1080 pixels tall, so text is
## equally readable on every monitor. Also the look that all of them share.

const ACCENT := Color(0.80, 0.98, 0.25)
const INK := Color(0.035, 0.045, 0.085)
const DIM := Color(0.68, 0.73, 0.86)
const FRIEND := Color(0.45, 0.76, 1.0)
const ENEMY := Color(1.0, 0.47, 0.36)
const RED := Color(1.0, 0.33, 0.30)
const GOLD := Color(1.0, 0.72, 0.28)

const FONT := preload("res://fonts/ChakraPetch-Bold.ttf")
const STRONG := preload("res://fonts/ChakraPetch-SemiBold.ttf")
const TEXT := preload("res://fonts/ChakraPetch-Medium.ttf")

## By number of a gun, and of `get_slot` for everything else.
const GUN_ICONS := ["rifle", "smg", "marksman", "pistol", "heavy", "shotgun", "sniper"]
const SLOT_ICONS := ["rifle", "portal_gun", "smoke", "flash", "blast", "portal_pair", "knife", "pistol", "sensor", "bomb"]
const ICON_COLORS := {"smoke": Color(0.55, 0.95, 0.82), "flash": Color(1.0, 0.90, 0.55), "blast": Color(1.0, 0.52, 0.42), "portal_pair": Color(0.80, 0.62, 1.0), "sensor": Color(0.55, 0.90, 1.0), "bomb": GOLD}

var root := Control.new()


func _enter_tree() -> void:
	if root.get_parent() == null:
		root.mouse_filter = Control.MOUSE_FILTER_IGNORE
		root.theme = Theme.new()
		root.theme.default_font = TEXT
		root.theme.default_font_size = 21
		add_child(root)
	get_viewport().size_changed.connect(_fit)
	_fit()


func _fit() -> void:
	var screen := get_viewport().get_visible_rect().size
	scale = Vector2.ONE * screen.y / 1080.0
	root.size = screen / scale.y


## Text with a soft shadow, to read it in front of the game.
static func label(size: int, color := Color.WHITE, font: Font = TEXT) -> Label:
	var text := plain(size, color, font)
	text.add_theme_color_override("font_shadow_color", Color(0.02, 0.02, 0.06, 0.75))
	text.add_theme_constant_override("shadow_offset_x", 0)
	text.add_theme_constant_override("shadow_offset_y", 1)
	text.add_theme_constant_override("shadow_outline_size", 5)
	return text


## Text on a panel.
static func plain(size: int, color := Color.WHITE, font: Font = TEXT) -> Label:
	var text := Label.new()
	text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	text.add_theme_font_override("font", font)
	text.add_theme_font_size_override("font_size", size)
	text.add_theme_color_override("font_color", color)
	return text


## Names and headings.
static func title(size: int, color := Color.WHITE) -> Label:
	return plain(size, color, FONT)


## Small words above something, spaced out.
static func caption(words: String, color := DIM) -> Label:
	var spaced := FontVariation.new()
	spaced.base_font = STRONG
	spaced.spacing_glyph = 2
	var text := plain(14, color, spaced)
	text.text = words.to_upper()
	return text


## The picture of a weapon, by its name in `icons/`.
static func icon(name: String, height: float) -> TextureRect:
	var picture := TextureRect.new()
	picture.mouse_filter = Control.MOUSE_FILTER_IGNORE
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.custom_minimum_size = Vector2(height * 8.0 / 3.0, height)
	set_icon(picture, name)
	return picture


static func set_icon(picture: TextureRect, name: String) -> void:
	picture.texture = load("res://icons/%s.png" % name)
	picture.self_modulate = ICON_COLORS.get(name, Color.WHITE)


## A key as it looks on the keyboard.
static func key_cap(text: String, size := 15) -> PanelContainer:
	var cap := PanelContainer.new()
	cap.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := box(Color(1, 1, 1, 0.10), 0, 5)
	style.set_border_width_all(1)
	style.border_color = Color(1, 1, 1, 0.22)
	style.content_margin_left = 8
	style.content_margin_right = 8
	style.content_margin_top = 1
	style.content_margin_bottom = 1
	cap.add_theme_stylebox_override("panel", style)
	var letter := plain(size, Color.WHITE, STRONG)
	letter.text = text
	letter.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	letter.custom_minimum_size.x = 14
	cap.add_child(letter)
	return cap


## A dark see-through panel with one bright edge.
static func frame(padding := 24) -> StyleBoxFlat:
	var style := box(Color(INK, 0.88), padding, 10)
	style.set_border_width_all(1)
	style.border_color = Color(1, 1, 1, 0.09)
	return style


## Behind parts of the display in the game.
static func chip(padding := 10, strength := 0.55) -> StyleBoxFlat:
	return box(Color(INK, strength), padding, 6)


static func box(color: Color, padding := 12, radius := 6) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = color
	style.set_corner_radius_all(radius)
	style.corner_detail = 5
	style.set_content_margin_all(padding)
	return style
