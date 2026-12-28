extends Node3D
## Draws everyone else, and plays the sounds they make.

const ENEMY := Color(0.8, 0.3, 0.22)
const FRIEND := Color(0.22, 0.45, 0.8)
const HEAD := Color(0.95, 0.72, 0.55)
const STEP_DISTANCE := 2.1
const SHOTS := [preload("res://sounds/shot.wav"), preload("res://sounds/shot_smg.wav"),
	preload("res://sounds/shot_marksman.wav"), preload("res://sounds/shot_pistol.wav")]

@onready var player: Player = $"../Player"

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
	if now.hidden:
		root.hide()
		body.fallen = 0.0 if now.alive else 1.0
		return
	var appeared := not root.visible
	root.show()
	var moved: float = Vector2(root.position.x - now.position.x, root.position.z - now.position.z).length()
	root.position = now.position
	# Coming out of a portal is a jump, not a long step.
	if now.passages != body.passages or appeared:
		body.passages = now.passages
		moved = 0.0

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
	upper.position.y = -now.drop
	body.gun.rotation.x = now.pitch
	var head: Node3D = body.head
	head.rotation.x = now.pitch * 0.6

	# Legs swing with the distance walked, and fold when ducking.
	body.stride += moved if now.on_ground else 0.0
	var swing: float = sin(body.stride / STEP_DISTANCE * PI) * clampf(now.speed / 215.0, 0.0, 1.0) * 0.45
	for side in 2:
		var leg: Node3D = body.legs[side]
		leg.position.y = body.hip - now.drop
		leg.scale.y = maxf(1.0 - now.drop / body.hip, 0.3)
		leg.rotation.x = swing if side == 0 else -swing

	body.glow *= exp(-14.0 * delta)
	for material: StandardMaterial3D in body.materials:
		material.emission_energy_multiplier = body.glow
		material.albedo_color.a = 0.45 if now.protected else 1.0
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA if now.protected else BaseMaterial3D.TRANSPARENCY_DISABLED

	body.knife.visible = now.holding == 6
	body.gun.visible = not body.knife.visible
	var model: int = GunModels.PISTOL if now.holding == 7 or now.gun < 0 else now.gun
	if model != body.model:
		body.model = model
		for number in 4:
			body.guns[number].visible = number == model
		body.flash.reparent(body.guns[model].get_node("Muzzle"), false)
	body.knife_swing = maxf(body.knife_swing - delta / 0.25, 0.0)
	body.knife.rotation.x = now.pitch - sin(body.knife_swing * PI) * 1.2
	if now.loudness > 0.0 and index != 0:
		body.since_step += moved
		body.step_sound.max_distance = Player.get_step_range() * now.loudness
		body.step_sound.unit_size = 5.0 * now.loudness
		if body.since_step > STEP_DISTANCE:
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
	var cloth := _material(FRIEND if info.friend or index == 0 else ENEMY)
	var skin := _material(HEAD)
	var dark := _material(Color(0.13, 0.13, 0.15))
	var boxes := Player.get_body_boxes()

	var root := Node3D.new()
	var upper := Node3D.new()
	root.add_child(upper)
	for i in 2:
		_box(upper, boxes[i][1], cloth, boxes[i][0])

	var head := Node3D.new()
	head.position = Player.get_head_center()
	upper.add_child(head)
	var ball := SphereMesh.new()
	ball.radius = Player.get_head_radius()
	ball.height = ball.radius * 2.0
	_mesh(head, ball, skin, Vector3.ZERO)
	# A visor shows which way they are looking.
	_box(head, Vector3(0.2, 0.06, 0.06), dark, Vector3(0, 0.03, -0.1))

	var hip: float = boxes[2][1].y
	var legs: Array[Node3D] = []
	for side in [-1.0, 1.0]:
		var leg := Node3D.new()
		leg.position = Vector3(side * boxes[2][1].x / 4.0, hip, 0)
		var size := Vector3(boxes[2][1].x / 2.0 - 0.02, hip, boxes[2][1].z)
		_box(leg, size, cloth, Vector3(0, -hip / 2.0, 0))
		root.add_child(leg)
		legs.append(leg)

	var gun := Node3D.new()
	gun.position = Vector3(0.12, 1.36, -0.15)
	upper.add_child(gun)
	var models: Array[Node3D] = []
	for number in 4:
		var model := GunModels.build(number, _gun_material)
		model.position.z = -0.12
		model.visible = number == 0
		gun.add_child(model)
		models.append(model)

	var knife := Node3D.new()
	knife.position = Vector3(0.2, 1.3, -0.25)
	upper.add_child(knife)
	_box(knife, Vector3(0.035, 0.04, 0.12), dark, Vector3.ZERO)
	_box(knife, Vector3(0.012, 0.045, 0.24), _material(Color(0.75, 0.78, 0.82)), Vector3(0, 0, -0.17))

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
	add_child(root)
	return {
		"root": root, "upper": upper, "head": head, "legs": legs, "hip": hip, "gun": gun, "guns": models, "model": 0,
		"knife": knife, "knife_swing": 0.0, "knife_sound": knife_sound,
		"flash": flash, "materials": [cloth, skin], "shot_sound": shot_sound,
		"step_sound": step_sound, "passages": 0, "hidden": false, "fallen": 0.0, "stride": 0.0, "since_step": 0.0, "glow": 0.0,
	}


func _material(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = 0.8
	material.emission_enabled = true
	material.emission = Color(1, 0.9, 0.8)
	material.emission_energy_multiplier = 0.0
	return material


func _gun_material(color: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = roughness
	return material


func _box(parent: Node3D, size: Vector3, material: Material, at: Vector3) -> MeshInstance3D:
	var mesh := BoxMesh.new()
	mesh.size = size
	return _mesh(parent, mesh, material, at)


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
