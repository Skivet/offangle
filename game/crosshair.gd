extends Control
## The crosshair. It stays still on purpose, so aim never has to chase it. With
## the sights up, only a dot is left, or the view through a scope.

var scope := false:
	set(value):
		if value != scope:
			scope = value
			queue_redraw()

## How far the two ends of the portal gun are charged, while it is in hand.
var charge := Vector2.ONE:
	set(value):
		if value != charge:
			charge = value
			queue_redraw()

var sights := 0.0:
	set(value):
		if value != sights:
			sights = value
			queue_redraw()


## What a crosshair consists of, with the smallest and largest values. Codes
## list them in this order, so new ones go to the end.
const PARTS := [["size", 0, 40], ["gap", -5, 30], ["thickness", 1, 10], ["dot", 0, 1], ["dot_size", 1, 12],
	["top", 0, 1], ["circle", 0, 40], ["outline", 0, 1], ["sights_dot", 1, 6]]
const STYLES := {
	"Cross": [7, 3, 2, 0, 2, 1, 0, 1, 2],
	"Small": [4, 1, 1, 0, 1, 1, 0, 1, 2],
	"T": [7, 3, 2, 0, 2, 0, 0, 1, 2],
	"Dot": [0, 3, 2, 1, 4, 1, 0, 1, 2],
	"Circle": [0, 3, 2, 1, 2, 1, 10, 1, 2],
}


## The crosshair as a short text to give to a friend.
static func write_code(values: Dictionary) -> String:
	var parts := PARTS.map(func(part: Array) -> String: return str(roundi(float(values["crosshair_" + part[0]]))))
	return "XH-%s-%s" % [values.crosshair_color.to_html(), "-".join(parts).replace("--", "-n")]


## The settings in such a text, or nothing if it isn't one.
static func read_code(text: String) -> Dictionary:
	var parts := text.strip_edges().split("-")
	if parts.size() != PARTS.size() + 2 or parts[0].to_upper() != "XH" or parts[1].length() != 8 or not Color.html_is_valid(parts[1]):
		return {}
	var numbers := []
	for i in PARTS.size():
		var number := parts[i + 2].replace("n", "-")
		if not number.is_valid_int() or number.to_int() < PARTS[i][1] or number.to_int() > PARTS[i][2]:
			return {}
		numbers.append(number.to_int())
	var values := from_numbers(numbers)
	values.crosshair_color = Color.html(parts[1])
	return values


static func from_numbers(numbers: Array) -> Dictionary:
	var values := {}
	for i in PARTS.size():
		var key: String = "crosshair_" + PARTS[i][0]
		values[key] = numbers[i] != 0 if Settings.DEFAULTS[key] is bool else float(numbers[i])
	return values


func _ready() -> void:
	Settings.changed.connect(queue_redraw)


func _draw() -> void:
	var s: Dictionary = Settings.values
	if scope:
		_draw_scope()
		return
	if sights > 0.5:
		var center := (size / 2.0).floor()
		draw_circle(center, s.crosshair_sights_dot + 1.0, Color(0, 0, 0, 0.6 * s.crosshair_color.a))
		draw_circle(center, s.crosshair_sights_dot, s.crosshair_color)
		return
	if s.crosshair_outline:
		_draw_lines(s, 1.0, Color(0, 0, 0, 0.75 * s.crosshair_color.a))
	_draw_lines(s, 0.0, s.crosshair_color)
	_draw_charge()


## Half a ring on each side, blue and orange, that fills from the bottom.
func _draw_charge() -> void:
	var center := (size / 2.0).floor()
	for end in 2:
		if charge[end] >= 1.0:
			continue
		var color: Color = preload("res://portals.gd").COLORS[end]
		var way := 1.0 if end == 0 else -1.0
		var from := PI / 2.0 + way * 0.25
		var length := way * (PI - 0.5)
		draw_arc(center, 34.0, from, from + length, 32, Color(0, 0, 0, 0.45), 5.0, true)
		draw_arc(center, 34.0, from, from + length * charge[end], 32, color, 3.0, true)


func _draw_scope() -> void:
	var center := (size / 2.0).floor()
	var radius := size.y * 0.46
	# Everything outside the circle is black.
	var thick := size.length()
	draw_arc(center, radius + thick / 2.0, 0.0, TAU, 128, Color.BLACK, thick)
	draw_arc(center, radius, 0.0, TAU, 128, Color(0, 0, 0, 0.5), size.y * 0.02, true)
	for direction: Vector2 in [Vector2.LEFT, Vector2.RIGHT, Vector2.DOWN, Vector2.UP]:
		draw_line(center + direction * 5.0, center + direction * radius, Color(0, 0, 0, 0.85), 1.5)
		if direction != Vector2.UP:
			draw_line(center + direction * radius * 0.3, center + direction * radius, Color.BLACK, 5.0)
	draw_circle(center, 1.5, Settings.values.crosshair_color)


func _draw_lines(s: Dictionary, grow: float, color: Color) -> void:
	var center := (size / 2.0).floor()
	var half: float = s.crosshair_thickness / 2.0
	var start: float = s.crosshair_gap
	var length: float = s.crosshair_size
	for rect: Rect2 in [
		Rect2(start, -half, length, half * 2),
		Rect2(-start - length, -half, length, half * 2),
		Rect2(-half, start, half * 2, length),
		Rect2(-half, -start - length, half * 2, length),
	]:
		if rect.position.y < -half and not s.crosshair_top:
			continue
		if length > 0.0:
			draw_rect(Rect2(center + rect.position, rect.size).grow(grow), color)
	if s.crosshair_dot:
		var dot := Vector2.ONE * float(s.crosshair_dot_size)
		draw_rect(Rect2(center - dot / 2.0, dot).grow(grow), color)
	if s.crosshair_circle > 0.0:
		draw_arc(center, s.crosshair_circle, 0.0, TAU, 64, color, half * 2 + grow * 2, true)
