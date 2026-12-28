extends Control
## Flashes around the crosshair when a shot lands: white for a hit, gold for
## a headshot, red for a kill.

@onready var player: Player = $"../../Player"
@onready var details: Label = $"../HitDetails"

var strength := 0.0
var color := Color.WHITE


func _ready() -> void:
	details.text = ""
	details.label_settings.font = ScaledLayer.STRONG
	details.label_settings.outline_color = Color(ScaledLayer.INK, 0.6)
	player.hit.connect(_on_hit)


func _on_hit(info: Dictionary) -> void:
	if info.shooter != 0 or info.damage <= 0.0:
		return
	strength = 1.0
	color = Color.WHITE
	if info.part == "head":
		color = Color(1.0, 0.8, 0.25)
	if info.killed:
		color = Color(1.0, 0.25, 0.2)
	details.text = "%d  %s" % [roundi(info.damage), info.part]
	details.modulate = color


func _process(delta: float) -> void:
	if strength <= 0.0:
		return
	strength = maxf(strength - delta / 0.35, 0.0)
	details.modulate.a = minf(strength * 2.0, 1.0)
	queue_redraw()


func _draw() -> void:
	if strength <= 0.0:
		return
	var center := size / 2.0
	for corner: Vector2 in [Vector2(1, 1), Vector2(1, -1), Vector2(-1, 1), Vector2(-1, -1)]:
		draw_line(center + corner * 9.0, center + corner * 17.0, Color(color, strength), 2.5, true)
