extends Control
## The map from above: walls, teammates, enemies your team can see, smokes and
## the bomb. North is always up, so positions are easy to call out.

const FRIEND := ScaledLayer.FRIEND
const ENEMY := ScaledLayer.RED

var player: Player
var shapes: Array[Rect2] = []
## What lies below the street.
var depths: Array[Rect2] = []
var sites: Array = []
var half := 1.0


func setup(from: Player) -> void:
	player = from
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	clip_contents = true
	player.game_started.connect(func() -> void:
		shapes = player.get_map_shapes()
		depths = player.get_map_depths()
		sites = player.get_sites()
		half = player.get_map_half_size())


func _process(_delta: float) -> void:
	visible = not player.get_round().is_empty()
	if visible:
		queue_redraw()


func _spot(at: Vector3) -> Vector2:
	return (Vector2(at.x, at.z) / half * 0.5 + Vector2(0.5, 0.5)) * size


func _draw() -> void:
	if player.get_round().is_empty():
		return
	draw_style_box(ScaledLayer.frame(0), Rect2(Vector2.ZERO, size))
	for shape in depths:
		var from := _spot(Vector3(shape.position.x, 0, shape.position.y))
		var to := _spot(Vector3(shape.end.x, 0, shape.end.y))
		draw_rect(Rect2(from, to - from), Color(0.10, 0.34, 0.42, 0.45))
	for shape in shapes:
		var from := _spot(Vector3(shape.position.x, 0, shape.position.y))
		var to := _spot(Vector3(shape.end.x, 0, shape.end.y))
		draw_rect(Rect2(from, to - from), Color(0.34, 0.39, 0.56, 0.75))
	var font := ScaledLayer.FONT
	for site: Array in sites:
		var middle := _spot((site[1] + site[2]) / 2.0)
		var corner := _spot(site[1])
		draw_rect(Rect2(corner, _spot(site[2]) - corner), Color(1.0, 0.62, 0.2, 0.25))
		draw_string(font, middle + Vector2(-7, 8), site[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 22, Color(1.0, 0.7, 0.35))
	for smoke in player.get_smoke_spots():
		draw_circle(_spot(smoke), 4.6 / half * 0.5 * size.x, Color(0.8, 0.82, 0.85, 0.6))
	for flying in player.get_flying():
		draw_circle(_spot(flying[2]), 2.0, Color.WHITE)

	for sensor in player.get_sensors():
		var at := _spot(sensor[1])
		var color := ScaledLayer.ICON_COLORS.sensor if sensor[3] else ENEMY
		draw_circle(at, 3.0, color)
		if sensor[3]:
			var far := Player.get_sensor_range() / half * 0.5 * size.x
			var fresh := clampf(1.0 - sensor[4] / 2.5, 0.0, 1.0) if sensor[4] >= 0.0 else 0.0
			draw_circle(at, far, Color(ENEMY, 0.22 * fresh))
			draw_arc(at, far, 0, TAU, 40, Color(color.lerp(ENEMY, fresh), 0.25 + 0.6 * fresh), 1.2, true)

	var fighters := player.get_fighters()
	for i in fighters.size():
		var fighter: Dictionary = fighters[i]
		if not fighter.alive:
			continue
		if i == 0 or fighter.friend:
			_arrow(_spot(fighter.position), fighter.yaw, Color.WHITE if i == player.get_watched() else FRIEND)
		elif fighter.seen_ago >= 0.0 and fighter.seen_ago < 4.0:
			var fade: float = 1.0 - fighter.seen_ago / 4.0
			draw_circle(_spot(fighter.seen_at), 5.0, Color(ENEMY, 0.25 + 0.75 * fade))

	for spot in player.get_marks():
		var at := _spot(spot.position)
		var color := ENEMY if spot.enemy else ScaledLayer.ACCENT
		draw_colored_polygon(PackedVector2Array([at + Vector2(0, -6), at + Vector2(6, 0), at + Vector2(0, 6), at + Vector2(-6, 0)]), color)
		draw_arc(at, 6.0 + 60.0 * (1.0 - spot.left), 0, TAU, 32, Color(color, clampf(spot.left * 6.0 - 5.0, 0.0, 1.0)), 1.5, true)

	var now := player.get_round()
	var known: bool = now.attacking or now.bomb != "carried" and now.bomb != "dropped"
	if known and now.bomb in ["carried", "dropped", "planted"]:
		var at := _spot(now.bomb_at)
		draw_rect(Rect2(at - Vector2(3, 3), Vector2(6, 6)), Color(1.0, 0.55, 0.1))


func _arrow(at: Vector2, yaw: float, color: Color) -> void:
	var ahead := Vector2(-sin(yaw), -cos(yaw))
	var side := ahead.orthogonal()
	draw_colored_polygon(PackedVector2Array([at + ahead * 9.0, at - ahead * 5.0 + side * 5.5, at - ahead * 5.0 - side * 5.5]), color)
