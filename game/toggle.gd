extends BaseButton
## An on-off switch.

var at := 0.0


func _init() -> void:
	toggle_mode = true
	focus_mode = Control.FOCUS_NONE
	custom_minimum_size = Vector2(52, 28)


func _ready() -> void:
	at = 1.0 if button_pressed else 0.0


func _process(delta: float) -> void:
	var wanted := 1.0 if button_pressed else 0.0
	if at != wanted:
		at = move_toward(at, wanted, delta / 0.10)
		queue_redraw()


func _draw() -> void:
	var off := Color(1, 1, 1, 0.16)
	draw_style_box(ScaledLayer.box(off.lerp(ScaledLayer.ACCENT, at), 0, 14), Rect2(0, 0, 52, 28))
	draw_circle(Vector2(lerpf(14, 38, at), 14), 9.5, Color.WHITE.lerp(Color(0.06, 0.07, 0.04), at), true, -1.0, true)
