extends Control
## The banner across the screen when a round or a match is decided.

const INK := ScaledLayer.INK
const TALL := 132.0
const SLANT := 34.0

var shown := {}
var age := 0.0
var spaced := FontVariation.new()


func _ready() -> void:
	spaced.base_font = ScaledLayer.FONT
	spaced.spacing_glyph = 5
	hide()


## `state` has a title, a line below it, a color, and for rounds the score
## `wins`, with yours first, and whether you `won`. Nothing hides the banner.
func show_state(state: Dictionary) -> void:
	if state == shown:
		return
	if state.is_empty() or state.title != shown.get("title", ""):
		age = 0.0
	shown = state
	visible = not state.is_empty()
	queue_redraw()


func _process(delta: float) -> void:
	if visible and age < 1.5:
		age += delta
		queue_redraw()


func _draw() -> void:
	if shown.is_empty():
		return
	var middle := size.x / 2.0
	var color: Color = shown.color
	# It opens from the middle, with a flash that dies down.
	var open := 1.0 - pow(1.0 - clampf(age / 0.22, 0.0, 1.0), 3.0)
	var flash := exp(-age * 7.0)
	var half := 470.0 * open
	_slab(middle - half, middle + half, 0.0, TALL, Color(INK, 0.80))
	_slab(middle - half, middle + half, 0.0, TALL, Color(color, 0.10 + 0.55 * flash))
	for y: float in [0.0, TALL - 5.0]:
		_slab(middle - half, middle + half, y, 5.0, color)
	var seen := clampf((age - 0.08) / 0.14, 0.0, 1.0)
	_text(spaced, shown.title, Vector2(middle, 72), 62, Color(color.lerp(Color.WHITE, flash), seen))
	_text(ScaledLayer.STRONG, shown.below, Vector2(middle, 110), 21, Color(0.90, 0.93, 1.0, seen))
	if not shown.has("wins"):
		return
	for side in 2:
		var new: bool = shown.won == (side == 0)
		# The number that just went up lands last.
		var grown := clampf((age - 0.30) / 0.22, 0.0, 1.0) if new else 1.0
		var height := int(lerpf(110.0, 66.0, ease(grown, 0.3)))
		var tone := (color if new else ScaledLayer.DIM)
		if grown > 0.0:
			_text(ScaledLayer.FONT, str(shown.wins[side]), Vector2(middle + (-385.0 if side == 0 else 385.0), 66.0 + height * 0.36), height, Color(tone, seen * grown))


func _slab(left: float, right: float, top: float, tall: float, color: Color) -> void:
	if right - left < 1.0:
		return
	var shift := func(y: float) -> float: return SLANT * (0.5 - y / TALL)
	draw_colored_polygon(PackedVector2Array([Vector2(left + shift.call(top), top), Vector2(right + shift.call(top), top),
		Vector2(right + shift.call(top + tall), top + tall), Vector2(left + shift.call(top + tall), top + tall)]), color)


func _text(font: Font, text: String, at: Vector2, height: int, color: Color) -> void:
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, height).x
	draw_string(font, at - Vector2(width / 2.0, 0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, height, color)
