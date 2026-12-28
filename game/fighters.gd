extends Node3D
## Draws everyone else, and plays the sounds they make.

const STEP_DISTANCE := 2.1
const SHOTS := [preload("res://sounds/shot.wav"), preload("res://sounds/shot_smg.wav"),
	preload("res://sounds/shot_marksman.wav"), preload("res://sounds/shot_pistol.wav")]

@onready var player: Player = $"../Player"
@onready var eye: Camera3D = $"../Player/Camera"

var bodies: Array[Dictionary] = []


func _ready() -> void:
	player.game_started.connect(_rebuild)
	player.shot.connect(_on_shot)
	player.hit.connect(_on_hit)
	player.swung.connect(_on_swung)


func _rebuild() -> void:
	for body in bodies:
		body.root.queue_free()
	bodies.clear()
	for i in player.get_fighters().size():
		bodies.append(_build(i))


func _process(delta: float) -> void:
	var fighters := player.get_fighters()
	for i in mini(bodies.size(), fighters.size()):
		_update(bodies[i], fighters[i], i, delta)


func _update(body: Dictionary, now: Dictionary, index: int, delta: float) -> void:
	var root: Node3D = body.root
	# People can walk through teammates. Don't show one from the inside.
	var inside: bool = now.friend and index != player.get_watched() and eye.global_position.distance_to(now.position + Player.get_head_center() - Vector3(0, now.drop, 0)) < 0.45
	if now.hidden or inside:
		root.hide()
		body.fallen = 0.0 if now.alive else 1.0
		return
	var appeared := not root.visible
	root.show()
	var step := Vector3(now.position.x - root.position.x, 0, now.position.z - root.position.z)
	var moved := step.length()
	root.position = now.position
	# Coming out of a portal is a jump, not a long step.
	if now.passages != body.passages or appeared:
		body.passages = now.passages
		moved = 0.0

	if now.skin != body.skin:
		body.skin = now.skin
		for model: Node3D in body.guns + [body.knife]:
			Style.dress_gun(model, Style.SKINS[now.skin % Style.SKINS.size()])
		body.hidden = null

	# The one whose eyes you look through is only visible in portals.
	var hidden := index == player.get_watched()
	if hidden != body.hidden:
		body.hidden = hidden
		for part: VisualInstance3D in root.find_children("*", "VisualInstance3D", true, false):
			part.layers = 1 << 10 if hidden else 1
			part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF if hidden else GeometryInstance3D.SHADOW_CASTING_SETTING_ON

	# Topple over when killed, get up at the next spawn.
	body.fallen = minf(body.fallen + delta / 0.25, 1.0) if not now.alive else 0.0
	var fall: float = body.fallen * body.fallen
	root.rotation = Vector3(fall * PI / 2, now.yaw, 0)

	var upper: Node3D = body.upper
	body.gun.rotation.x = now.pitch
	var head: Node3D = body.head
	head.rotation.x = now.pitch * 0.6

	# Sliding: leaning back with the hips ahead. The head stays where bullets hit
	# it.
	body.slide = move_toward(body.slide, 1.0 if now.sliding and now.alive else 0.0, delta / 0.12)
	var lean: float = 0.42 * body.slide
	var neck := Player.get_head_center().y
	upper.rotation.x = lean
	upper.position = Vector3(0, neck * (1.0 - cos(lean)) - now.drop, -neck * sin(lean))

	# Legs swing with the distance walked, backwards when backing off. Ducking
	# folds the knees, with the feet a little behind.
	var ahead := Vector3(-sin(now.yaw), 0, -cos(now.yaw))
	body.stride += (moved if step.dot(ahead) > -0.3 * moved else -moved) if now.on_ground else 0.0
	var pace: float = clampf(now.speed / 215.0, 0.0, 1.3)
	var height: float = clampf(1.0 - now.drop / body.hip, 0.2, 1.0)
	var thigh := acos(height) * 0.72
	var calf := acos(clampf(2.0 * height - cos(thigh), -1.0, 1.0))
	body.in_air = move_toward(body.in_air, 0.0 if now.on_ground or not now.alive else 1.0, delta / 0.12)
	for side in 2:
		var leg: Node3D = body.legs[side]
		var phase: float = body.stride / STEP_DISTANCE * PI + side * PI
		var swing: float = sin(phase) * pace * 0.46 * (1.0 - body.in_air)
		var lift: float = maxf(cos(phase), 0.0) * pace * 0.75 * (1.0 - body.in_air) + 0.06
		var hip_turn: float = swing + thigh + lift * 0.35 + body.in_air * [0.55, 0.15][side]
		var knee_turn: float = -thigh - calf - lift - body.in_air * [1.0, 0.55][side]
		leg.position = upper.transform * Vector3(leg.position.x, body.hip, 0)
		leg.rotation.x = lerpf(hip_turn, [1.38, 1.75][side], body.slide)
		leg.get_node("Shin").rotation.x = lerpf(knee_turn, [-0.10, -1.45][side], body.slide)
	if now.sliding and not body.was_sliding:
		body.slide_sound.play()
	elif not now.sliding and body.was_sliding:
		body.slide_sound.stop()
	body.was_sliding = now.sliding

	body.glow *= exp(-14.0 * delta)
	for material: ShaderMaterial in body.toon:
		material.set_shader_parameter("hit", body.glow)
		material.set_shader_parameter("fade", 0.55 if now.protected else 0.0)

	# What someone holds tells you what they are up to.
	body.knife.visible = now.holding == 6
	var throwing: int = now.holding - 2 if now.holding >= 2 and now.holding <= 5 else -1
	for kind in 4:
		body.grenades[kind].visible = kind == throwing
	var model := -1
	if now.holding == 1:
		model = GunModels.PORTAL
	elif now.holding == 7 or now.holding == 0:
		model = GunModels.PISTOL if now.holding == 7 or now.gun < 0 else now.gun
	if model != body.model:
		body.model = model
		for number in 5:
			body.guns[number].visible = number == model
		if model >= 0:
			body.flash.reparent(body.guns[model].get_node("Muzzle"), false)
	body.knife_swing = maxf(body.knife_swing - delta / 0.25, 0.0)
	body.knife.rotation.x = now.pitch - sin(body.knife_swing * PI) * 1.2
	if now.loudness > 0.0 and index != 0:
		body.since_step += moved
		body.step_sound.max_distance = Player.get_step_range() * now.loudness
		body.step_sound.unit_size = 5.0 * now.loudness
		if body.since_step > STEP_DISTANCE and not now.sliding:
			body.since_step = 0.0
			body.step_sound.pitch_scale = randf_range(0.85, 1.1)
			body.step_sound.play()
	else:
		body.since_step = STEP_DISTANCE * 0.6


func _on_hit(info: Dictionary) -> void:
	if info.fighter >= 0 and info.damage > 0.0:
		bodies[info.fighter].glow = 1.0


func _on_swung(info: Dictionary) -> void:
	var body := bodies[info.shooter]
	body.knife_swing = 1.0
	if info.shooter != 0:
		body.knife_sound.pitch_scale = randf_range(0.9, 1.1)
		body.knife_sound.play()


func _on_shot(info: Dictionary) -> void:
	if info.shooter != 0 and info.shooter < bodies.size():
		var body := bodies[info.shooter]
		if not body.root.visible:
			# Out of sight, but shots are heard from afar.
			body.root.position = info.from + Vector3.DOWN * 1.6
		body.shot_sound.stream = SHOTS[info.gun]
		body.shot_sound.pitch_scale = randf_range(0.95, 1.05)
		body.shot_sound.play()
		body.flash.show()
		get_tree().create_timer(0.03).timeout.connect(body.flash.hide)


## Where a fighter's gun ends, for tracers.
func muzzle(index: int, from: Vector3) -> Vector3:
	if not bodies[index].root.visible:
		return from
	return bodies[index].flash.global_position


func _build(index: int) -> Dictionary:
	var info := player.get_fighters()[index]
	var boxes := Player.get_body_boxes()

	var root := Node3D.new()
	var upper := Node3D.new()
	root.add_child(upper)
	var head := Node3D.new()
	head.position = Player.get_head_center()
	upper.add_child(head)

	var hip: float = boxes[2][1].y
	var legs: Array[Node3D] = []
	for side in [-1.0, 1.0]:
		var leg := Node3D.new()
		leg.position = Vector3(side * boxes[2][1].x / 4.0, hip, 0)
		root.add_child(leg)
		legs.append(leg)

	var gun := Node3D.new()
	gun.position = Vector3(0.12, 1.36, -0.15)
	upper.add_child(gun)
	var models: Array[Node3D] = []
	for number in 5:
		var model := GunModels.build(number)
		model.position.z = -0.12
		model.visible = number == 0
		gun.add_child(model)
		models.append(model)
	var team: Color = Style.TEAMS[1 if info.friend or index == 0 else 0]
	var toon := People.build(upper, head, legs, gun, hip, People.LOOKS[index % People.LOOKS.size()], team)

	# In the right hand.
	var knife := GunModels.knife()
	knife.position = Vector3(0.125, 1.275, -0.24)
	upper.add_child(knife)
	var grenades: Array[Node3D] = []
	for kind in 4:
		var grenade: Node3D = preload("res://grenades.gd").model(kind)
		grenade.position = Vector3(0.125, 1.335, -0.22) - gun.position
		grenade.hide()
		gun.add_child(grenade)
		grenades.append(grenade)

	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.albedo_color = Color(1.0, 0.8, 0.4)
	var ball_of_fire := SphereMesh.new()
	ball_of_fire.radius = 0.07
	ball_of_fire.height = 0.14
	var flash := _mesh(models[0].get_node("Muzzle"), ball_of_fire, glow, Vector3.ZERO)
	flash.hide()

	var shot_sound := _sound(upper, "shot", 0.0, 14.0, 6)
	var knife_sound := _sound(upper, "slash", -2.0, 4.0, 2)
	var step_sound := _sound(root, "step", -4.0, 5.0, 3)
	step_sound.max_distance = Player.get_step_range()
	var slide_sound := _sound(root, "slide", -4.0, 7.0, 1)
	slide_sound.max_distance = Player.get_step_range() * 1.6
	add_child(root)
	return {
		"root": root, "upper": upper, "head": head, "legs": legs, "hip": hip, "gun": gun, "guns": models, "model": 0, "skin": -1,
		"knife": knife, "knife_swing": 0.0, "knife_sound": knife_sound,
		"grenades": grenades, "flash": flash, "toon": toon, "shot_sound": shot_sound,
		"step_sound": step_sound, "passages": 0, "hidden": false, "fallen": 0.0, "stride": 0.0, "in_air": 0.0, "slide": 0.0, "was_sliding": false, "slide_sound": slide_sound, "since_step": 0.0, "glow": 0.0,
	}


func _mesh(parent: Node3D, mesh: Mesh, material: Material, at: Vector3) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.position = at
	parent.add_child(part)
	return part


func _sound(parent: Node3D, file: String, volume_db: float, reach: float, voices: int) -> AudioStreamPlayer3D:
	var sound := AudioStreamPlayer3D.new()
	sound.stream = load("res://sounds/%s.wav" % file)
	sound.volume_db = volume_db
	sound.unit_size = reach
	sound.max_polyphony = voices
	sound.position.y = 1.2 if parent.position.y == 0.0 else 0.0
	parent.add_child(sound)
	return sound
