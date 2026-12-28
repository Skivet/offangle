extends Control
## The crosshair. It stays still on purpose, so aim never has to chase it. With
## the sights up, only a dot is left.

var sights := 0.0:
	set(value):
		if value != sights:
			sights = value
			queue_redraw()


func _ready() -> void:
	Settings.changed.connect(queue_redraw)


func _draw() -> void:
	var s: Dictionary = Settings.values
	if sights > 0.5:
		var center := (size / 2.0).floor()
		draw_circle(center, 3.0, Color(0, 0, 0, 0.6))
		draw_circle(center, 2.0, s.crosshair_color)
		return
	if s.crosshair_outline:
		_draw_lines(s, 1.0, Color(0, 0, 0, 0.75))
	_draw_lines(s, 0.0, s.crosshair_color)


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
		if length > 0.0:
			draw_rect(Rect2(center + rect.position, rect.size).grow(grow), color)
	if s.crosshair_dot:
		draw_rect(Rect2(center - Vector2(half, half), Vector2(half, half) * 2).grow(grow), color)
