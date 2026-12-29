class_name Objective
extends Node3D
## Draws the bomb, the bomb sites, and the marked throws in practice.

const SITE := Color(1.0, 0.62, 0.2)
const KINDS := {2: "smoke", 3: "flash", 4: "blast"}
## The pin of the bomb, and its ring as seen from there.
const PIN_AT := Vector3(0, 0.162, -0.03)
const RING := Vector3(0.094, 0, 0)
## When someone who plants pulls it, has it out, and has thrown it away, as
## shares of the time that takes.
const PULLS := 0.56
const PIN_OUT := 0.68
const PIN_GONE := 0.80

@onready var player: Player = $"../Player"
@onready var camera: Camera3D = $"../Player/Camera"

var marks := Node3D.new()
var bomb: Node3D
var lamp: StandardMaterial3D
var beep_in := 0.0
var was := ""
var flew := false
var phase := ""
var lineups: Array[Dictionary] = []


func _ready() -> void:
	add_child(marks)
	_build_bomb()
	player.game_started.connect(_rebuild)


func _process(delta: float) -> void:
	_update_bomb(delta)
	_update_lineups()


func _rebuild() -> void:
	for child in marks.get_children():
		child.queue_free()
	lineups.clear()
	was = ""
	phase = ""
	for site in player.get_sites():
		_build_site(site[0], site[1], site[2])
	if player.is_practice():
		for lineup in player.get_lineups():
			_build_lineup(lineup)


func _build_site(title: String, low: Vector3, high: Vector3) -> void:
	# Painted onto whatever lies below, platforms included.
	for x in 2:
		_stripe(Vector3(high.x if x else low.x, low.y, (low.z + high.z) / 2), Vector2(0.08, high.z - low.z), high.y - low.y)
	for z in 2:
		_stripe(Vector3((low.x + high.x) / 2, low.y, high.z if z else low.z), Vector2(high.x - low.x, 0.08), high.y - low.y)
	var letter := Label3D.new()
	letter.text = title
	letter.font_size = 512
	letter.pixel_size = 0.004
	letter.modulate = Color(SITE, 0.8)
	letter.outline_size = 0
	letter.billboard = BaseMaterial3D.BILLBOARD_FIXED_Y
	letter.position = Vector3((low.x + high.x) / 2, 5.2, (low.z + high.z) / 2)
	marks.add_child(letter)


func _stripe(center: Vector3, size: Vector2, height: float) -> void:
	var image := GradientTexture2D.new()
	image.width = 4
	image.height = 4
	var solid := Gradient.new()
	solid.colors = PackedColorArray([SITE, SITE])
	image.gradient = solid
	var paint := Decal.new()
	paint.texture_albedo = image
	paint.size = Vector3(size.x, height, size.y)
	paint.position = center + Vector3.UP * (height / 2.0 - 0.1)
	paint.upper_fade = 0.0
	paint.lower_fade = 0.0
	paint.normal_fade = 0.9
	marks.add_child(paint)


## The bomb, with a light on top made of `light`, and the pin that keeps it safe.
static func model(light: Material) -> Node3D:
	var made := Node3D.new()
	var dark := Style.toon(Color(0.20, 0.17, 0.22), Color.BLACK)
	# A flat case in metal bands, with the charge glowing between them, and a
	# warning light on top.
	var metal := Style.toon(Color(0.42, 0.45, 0.54), Color.BLACK, 0.6)
	var glow := Style.toon(Color(1.0, 0.50, 0.12), Color.BLACK, 0.0, 1.1)
	Style._loft(made, dark, [[0.0, 0.17, 0.13, 0.0], [0.10, 0.17, 0.13, 0.0], [0.12, 0.14, 0.10, 0.0]], 8)
	for height: float in [0.0, 0.078]:
		Style._loft(made, metal, [[height, 0.177, 0.137, 0.0], [height + 0.022, 0.177, 0.137, 0.0]], 8)
	Style._loft(made, glow, [[0.045, 0.173, 0.133, 0.0], [0.055, 0.173, 0.133, 0.0]], 8)
	Style._loft(made, metal, [[0.115, 0.068, 0.062, 0.03], [0.145, 0.052, 0.050, 0.03]], 6)
	Style._loft(made, light, [[0.12, 0.035, 0.035, 0.03], [0.20, 0.035, 0.035, 0.03], [0.215, 0.022, 0.022, 0.03]], 12)
	Style._loft(made, metal, [[0.143, 0.047, 0.047, 0.03], [0.179, 0.047, 0.047, 0.03]], 12)
	# Keys for the code, on the side of whoever plants it.
	Style._part(made, Style._box(0.132, 0.012, 0.056), metal, Vector3(0, 0.121, 0.066))
	for key in 8:
		Style._part(made, Style._box(0.022, 0.006, 0.016), glow, Vector3((key % 4 - 1.5) * 0.030, 0.129, 0.055 + 0.022 * (key / 4)))
	var pin := Node3D.new()
	pin.name = "Pin"
	pin.position = PIN_AT
	made.add_child(pin)
	var yellow := Style.toon(Color(0.98, 0.76, 0.16), Color.BLACK, 0.2)
	var rod := CylinderMesh.new()
	rod.top_radius = 0.007
	rod.bottom_radius = 0.007
	rod.height = 0.125
	rod.radial_segments = 8
	Style._part(pin, rod, yellow, Vector3(0.005, 0, 0)).rotation.z = PI / 2.0
	var ring := TorusMesh.new()
	ring.inner_radius = 0.022
	ring.outer_radius = 0.033
	ring.rings = 20
	ring.ring_segments = 8
	Style._part(pin, ring, yellow, RING).rotation.x = 0.6
	return made


## Moves the pin while someone plants, from 0 to 1: it sticks at first, comes
## loose, and leaves with the hand. Returns whether the bomb is live.
static func arm(made: Node3D, share: float) -> bool:
	var pin: Node3D = made.get_node("Pin")
	var pull := clampf(inverse_lerp(PULLS, PIN_OUT, share), 0.0, 1.0)
	var away := clampf(inverse_lerp(PIN_OUT, PIN_GONE, share), 0.0, 1.0)
	pin.visible = away < 1.0
	pin.position = PIN_AT + Vector3(0.016 * pull + 0.10 * pow(pull, 6.0), 0, 0) + Vector3(0.30, -0.26, 0.22) * away * away
	pin.rotation.x = sin(share * 90.0) * 0.3 * pull * (1.0 - away)
	return pull >= 1.0


func _build_bomb() -> void:
	lamp = StandardMaterial3D.new()
	lamp.albedo_color = Color(0.9, 0.1, 0.05)
	lamp.emission_enabled = true
	lamp.emission = Color(1.0, 0.15, 0.05)
	bomb = model(lamp)
	add_child(bomb)


func _update_bomb(delta: float) -> void:
	var now := player.get_round()
	bomb.visible = not now.is_empty() and now.bomb in ["dropped", "planted", "defused"]
	if now.is_empty():
		return
	bomb.position = now.bomb_at
	# Whoever defuses it puts the pin back.
	arm(bomb, 1.0 if now.bomb == "planted" else 0.0)
	# Tumbles through the air, and lies flat on the ground.
	if now.bomb_flies:
		bomb.rotate_object_local(Vector3(1.0, 0.35, 0.0).normalized(), 7.0 * delta)
	elif bomb.visible:
		bomb.basis = Basis(Vector3.UP, bomb.rotation.y)
	if flew and not now.bomb_flies and now.bomb == "dropped":
		Sound.play_at("bounce", now.bomb_at, 0.0, 5.0, 0.55)
	flew = now.bomb_flies
	if now.phase != phase:
		phase = now.phase
		if phase == "live":
			Sound.play("round_start", -6.0)
	if now.bomb != was:
		if now.bomb == "planted" or now.bomb == "defused":
			Sound.play(now.bomb, -6.0)
		elif now.bomb == "exploded":
			_explode(now.bomb_at)
		elif now.bomb == "dropped" and was == "carried" and now.phase != "freeze":
			bomb.basis = Basis()
			Sound.play_at("throw", now.bomb_at, -4.0, 4.0, 0.8)
		elif now.bomb == "carried" and was == "dropped":
			Sound.play_at("mag_in", now.bomb_at + Vector3.UP, -2.0, 4.0, 0.7)
		was = now.bomb
		beep_in = 0.0
	lamp.emission_energy_multiplier *= exp(-9.0 * delta)
	if now.bomb == "planted" and not player.paused:
		beep_in -= delta
		if beep_in <= 0.0:
			# Faster and faster.
			beep_in = clampf(now.bomb_left / 32.0, 0.12, 1.0)
			lamp.emission_energy_multiplier = 6.0
			Sound.play_at("beep", now.bomb_at + Vector3.UP * 0.4, -2.0, 12.0)


func _explode(at: Vector3) -> void:
	Sound.play("explosion", -3.0)
	var ball := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	ball.mesh = sphere
	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow.albedo_color = Color(1.0, 0.65, 0.25, 0.95)
	glow.cull_mode = BaseMaterial3D.CULL_DISABLED
	ball.material_override = glow
	ball.position = at
	ball.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(ball)
	var grow := ball.create_tween().set_parallel()
	grow.tween_property(ball, "scale", Vector3.ONE * 34.0, 0.7).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	grow.tween_property(glow, "albedo_color", Color(0.5, 0.2, 0.1, 0.0), 1.1)
	grow.chain().tween_callback(ball.queue_free)


## A ring to stand in, and a dot to put the crosshair on.
func _build_lineup(lineup: Dictionary) -> void:
	var color: Color = {2: Color(0.5, 0.9, 1.0), 3: Color(1.0, 1.0, 0.6)}.get(lineup.slot, Color.WHITE)
	var paint := StandardMaterial3D.new()
	paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	paint.albedo_color = color
	var ring := TorusMesh.new()
	ring.inner_radius = 0.36
	ring.outer_radius = 0.42
	var spot := MeshInstance3D.new()
	spot.mesh = ring
	spot.material_override = paint
	spot.position = lineup.from + Vector3.UP * 0.02
	marks.add_child(spot)
	var name_tag := _tag(lineup.name, color)
	name_tag.position = lineup.from + Vector3.UP * 0.5
	marks.add_child(name_tag)

	var button := "left" if lineup.strength > 0.9 else ("both" if lineup.strength > 0.4 else "right")
	var dot := _tag("●\n%s\n%s click" % [lineup.name, button], color)
	# Far along the aim, so small steps inside the ring hardly matter.
	dot.position = lineup.eye + lineup.direction * 60.0
	dot.offset = Vector2(0, -44)
	marks.add_child(dot)
	lineups.append({"from": lineup.from, "dot": dot, "slot": lineup.slot, "tag": name_tag})


func _tag(text: String, color: Color) -> Label3D:
	var tag := Label3D.new()
	tag.text = text
	tag.font_size = 32
	tag.outline_size = 8
	tag.modulate = color
	tag.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	tag.no_depth_test = true
	tag.fixed_size = true
	tag.pixel_size = 0.0007
	return tag


func _update_lineups() -> void:
	for lineup in lineups:
		var away: float = Vector2(camera.global_position.x - lineup.from.x, camera.global_position.z - lineup.from.z).length()
		lineup.dot.visible = away < 0.8
		lineup.tag.visible = away >= 0.8 and away < 45.0
