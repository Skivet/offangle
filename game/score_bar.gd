extends Control
## The top of the screen: time, score, and who is still alive in each team.

const FRIEND := ScaledLayer.FRIEND
const ENEMY := ScaledLayer.ENEMY

var player: Player
var shown := {}


## `state` has the text in the middle, a small one below it, and for rounds the
## score and the living of both teams.
func show_state(state: Dictionary) -> void:
	if state != shown:
		shown = state
		queue_redraw()


func _draw() -> void:
	if shown.is_empty():
		return
	var middle := size.x / 2.0
	var half := 74.0
	var urgent: bool = shown.get("urgent", false)
	draw_style_box(ScaledLayer.box(Color(0.55, 0.08, 0.10, 0.85) if urgent else Color(ScaledLayer.INK, 0.72), 0, 8), Rect2(middle - half, 0, half * 2.0, 62))
	_text(ScaledLayer.STRONG, shown.time, Vector2(middle, 32 if shown.below else 42), 32, Color.WHITE)
	if shown.below:
		_text(ScaledLayer.TEXT, shown.below, Vector2(middle, 53), 15, ScaledLayer.DIM)
	if not shown.has("wins"):
		return
	for team in 2:
		var color: Color = [FRIEND, ENEMY][team]
		var out := -1.0 if team == 0 else 1.0
		var box := Rect2(middle + out * (half + 6.0) - (58.0 if team == 0 else 0.0), 0, 58, 62)
		draw_style_box(ScaledLayer.box(Color(color, 0.26), 0, 8), box)
		draw_rect(Rect2(box.position + Vector2(8, 58), Vector2(42, 3)), color)
		_text(ScaledLayer.FONT, str(shown.wins[team]), Vector2(box.get_center().x, 43), 36, Color.WHITE)
		# One mark for each fighter, from the inside out.
		for i: int in shown.teams[team]:
			var x := middle + out * (half + 80.0 + i * 20.0)
			var lives: bool = i < shown.alive[team]
			var mark := PackedVector2Array([Vector2(x - 5, 18), Vector2(x + 9, 18), Vector2(x + 5, 44), Vector2(x - 9, 44)])
			draw_colored_polygon(mark, color if lives else Color(ScaledLayer.INK, 0.6))


func _text(font: Font, text: String, at: Vector2, height: int, color: Color) -> void:
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, height).x
	draw_string(font, at - Vector2(width / 2.0, 0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, height, color)
