extends Node3D
## Draws everyone else, and plays the sounds they make.

const STEP_DISTANCE := 2.1
## How far the hips turn towards where someone walks, in radians.
const HIP_TURN := 0.70
@onready var player: Player = $"../Player"
@onready var eye: Camera3D = $"../Player/Camera"

var bodies: Array[Dictionary] = []
## Whether the view is that of someone who was killed.
var down := false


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
	down = not fighters.is_empty() and not fighters[player.get_watched()].alive
	for i in mini(bodies.size(), fighters.size()):
		_update(bodies[i], fighters[i], i, delta)


func _update(body: Dictionary, now: Dictionary, index: int, delta: float) -> void:
	var root: Node3D = body.root
	# People can walk through teammates. Don't show one from the inside.
	var inside: bool = now.friend and index != player.get_watched() and eye.global_position.distance_to(now.position + Player.get_head_center() - Vector3(0, now.drop, 0)) < 0.45
	if now.hidden or inside or _fills_view(body, now, index):
		root.hide()
		body.reload = -1.0
		_get_up(body)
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

	# The dead may look around, but they don't turn any more.
	if body.fall == null or now.alive:
		root.rotation = Vector3(0, now.yaw, 0)
	if now.alive:
		_get_up(body)
		_stand(body, now, step, moved, delta)
	if now.sliding and index != 0:
		Sound.place(body.slide_sound, now.position + Vector3.UP * 0.5)
		if not body.was_sliding:
			body.slide_sound.play()
	elif body.was_sliding:
		body.slide_sound.stop()
	body.was_sliding = now.sliding

	body.glow *= exp(-14.0 * delta)
	for material: ShaderMaterial in body.toon:
		material.set_shader_parameter("hit", body.glow)
		material.set_shader_parameter("fade", 0.55 if now.protected else 0.0)

	if not now.alive and body.fall == null:
		_show_held(body, now)
		body.fall = Fall.new(player, body, _pushed(body, now, index), body.in_head > 0.0)
		if appeared:
			body.fall.finish()
	elif now.alive:
		_move_left_hand(body, _show_held(body, now), now.reload, delta)
		_arm_bomb(body, now, index)
	if body.fall:
		body.fall.advance(delta)
	body.in_head -= delta
	if now.vaulting and not body.vaulting and index != 0:
		body.since_step = STEP_DISTANCE * 1.01
	body.vaulting = now.vaulting
	if now.loudness > 0.0 and index != 0:
		body.since_step += moved
		body.step_sound.max_distance = Player.get_step_range() * now.loudness
		body.step_sound.unit_size = 5.0 * now.loudness
		if body.since_step > STEP_DISTANCE and not now.sliding:
			body.since_step = 0.0
			body.step_sound.pitch_scale = randf_range(0.93, 1.07)
			Sound.place(body.step_sound, now.position + Vector3.UP * 0.5)
			body.step_sound.play()
	else:
		body.since_step = STEP_DISTANCE * 0.6

	if index == 0:
		return
	var part := Sound.reload_part(body.reload, now.reload)
	body.reload = now.reload
	if part:
		var pitch: float = Sound.HANDLING_PITCH[maxi(body.model, 0) % 4]
		Sound.play_at(part, now.position + Vector3.UP * 1.3, 0.0, 3.0, pitch, Player.get_reload_range())


## When you go down, your view ends up just above the ground. Someone who fell on
## the same spot would cover most of it.
func _fills_view(body: Dictionary, now: Dictionary, index: int) -> bool:
	if now.alive or not down or index == player.get_watched():
		return false
	var at := eye.global_position
	var head: Vector3 = body.head.global_position
	var hips: Vector3 = body.upper.global_transform * Vector3(0, body.hip, 0)
	var feet: Vector3 = body.legs[0].get_node("Shin").global_position
	for bone: Array in [[head, hips], [hips, feet]]:
		if at.distance_to(Geometry3D.get_closest_point_to_segment(at, bone[0], bone[1])) < 0.9:
			return true
	return false


## Moves someone who is alive: `step` is where they went, `moved` how far.
func _stand(body: Dictionary, now: Dictionary, step: Vector3, moved: float, delta: float) -> void:
	# Recoil and pain wear off. Neither moves the head, which is where it is hit.
	body.kick *= exp(-16.0 * delta)
	body.flinch *= exp(-9.0 * delta)
	var busy := smoothstep(0.0, 0.10, now.reload) * (1.0 - smoothstep(0.88, 1.0, now.reload))
	body.busy = lerpf(body.busy, busy, 1.0 - exp(-18.0 * delta))

	var upper: Node3D = body.upper
	body.knife_swing = maxf(body.knife_swing - delta / 0.25, 0.0)
	var slash := sin(body.knife_swing * PI)
	var pain: float = absf(body.flinch)
	body.gun.rotation = Vector3(now.pitch + 0.05 * body.kick - 0.16 * pain - 0.10 * body.busy - 0.45 * slash, 0.35 * slash, 0.16 * body.busy)
	body.gun.position = body.gun_rest + Vector3(0, 0, 0.035 * body.kick)
	var head: Node3D = body.head
	head.rotation = Vector3(now.pitch * 0.6 - 0.20 * body.busy - 0.22 * pain, 0, 0.16 * body.flinch)

	# Sliding: leaning back with the hips ahead. The head stays where bullets hit
	# it.
	body.slide = move_toward(body.slide, 1.0 if now.sliding else 0.0, delta / 0.12)
	var lean: float = 0.42 * body.slide
	var neck := Player.get_head_center().y
	upper.rotation = Vector3(lean, 0.20 * body.flinch, 0)
	upper.position = Vector3(0, neck - now.drop, 0) - upper.basis * Vector3(0, neck, 0)

	# The hips turn towards where someone walks, as far as they can, and the legs
	# swing with the distance. Backing off is the same, played backwards. Ducking
	# folds the knees, with the feet a little behind.
	if moved > 0.001 and now.on_ground:
		var way := step.rotated(Vector3.UP, -now.yaw)
		var angle := atan2(-way.x, -way.z)
		# Straight sideways is close to neither edge, so nobody changes feet there.
		body.backwards = absf(angle) > (1.80 if body.backwards else 2.00)
		if body.backwards:
			angle -= signf(angle) * PI
		body.way = lerpf(body.way, angle, 1.0 - exp(-14.0 * delta))
	var walking: bool = now.on_ground and now.speed > 25.0 and not now.sliding
	var goal := clampf(body.way, -HIP_TURN, HIP_TURN) if walking else 0.0
	body.turn = lerpf(body.turn, goal, 1.0 - exp(-12.0 * delta))
	var aside: float = body.way - body.turn if walking else 0.0
	body.stride += (-moved if body.backwards else moved) if now.on_ground else 0.0
	# Steps to the side are short: bullets only hit legs close to the middle.
	var pace: float = clampf(now.speed / 215.0, 0.0, 1.3) * (1.0 - 0.55 * absf(sin(body.way)))
	var height: float = clampf(1.0 - now.drop / body.hip, 0.2, 1.0)
	var thigh := acos(height) * 0.72
	var calf := acos(clampf(2.0 * height - cos(thigh), -1.0, 1.0))
	body.in_air = move_toward(body.in_air, 0.0 if now.on_ground else 1.0, delta / 0.12)
	for side in 2:
		var leg: Node3D = body.legs[side]
		var phase: float = body.stride / STEP_DISTANCE * PI + side * PI
		var swing: float = sin(phase) * pace * 0.46 * (1.0 - body.in_air)
		var lift: float = maxf(cos(phase), 0.0) * pace * 0.75 * (1.0 - body.in_air) + 0.06
		var hip_turn: float = swing * cos(aside) + thigh + lift * 0.35 + body.in_air * [0.55, 0.15][side]
		var knee_turn: float = -thigh - calf - lift - body.in_air * [1.0, 0.55][side]
		var out: float = body.hip_width * (side * 2 - 1)
		leg.position = upper.transform * (Vector3(0, body.hip, 0) + Vector3(out, 0, 0).rotated(Vector3.UP, body.turn * 0.5))
		leg.rotation = Vector3(lerpf(hip_turn, [1.38, 1.75][side], body.slide), body.turn, -swing * sin(aside) * (1.0 - body.slide))
		leg.get_node("Shin").rotation.x = lerpf(knee_turn, [-0.10, -1.45][side], body.slide)
	body.knife.rotation.x = -0.70 * slash


## What someone holds tells you what they are up to. Returns which gun it is, if
## any.
func _show_held(body: Dictionary, now: Dictionary) -> int:
	body.knife.visible = now.holding == 6 and not now.planting
	body.bomb.visible = now.planting or now.holding == Hands.BOMB
	var throwing: int = -1 if now.planting else Style.grenade_in(now.holding)
	for kind in 5:
		body.grenades[kind].visible = kind == throwing
	var model := -1
	if now.empty or now.planting:
		pass
	elif now.holding == 1:
		model = GunModels.PORTAL
	elif now.holding == 7 or now.holding == 0:
		model = now.sidearm if now.holding == 7 or now.gun < 0 else now.gun
	if model != body.model:
		body.model = model
		for number in GunModels.COUNT:
			body.guns[number].visible = number == model
		if model >= 0:
			body.flash.reparent(body.guns[model].get_node("Muzzle"), false)
	return model


## The pin comes out while they plant, and the light goes on.
func _arm_bomb(body: Dictionary, now: Dictionary, index: int) -> void:
	if not body.bomb.visible:
		body.armed = false
		return
	var live := Objective.arm(body.bomb, now.arming)
	if live and not body.armed and index != player.get_watched():
		Sound.play_at("pin", now.position + Vector3.UP * 1.2, -2.0, 3.0, 0.8, Player.get_reload_range())
	body.armed = live
	body.lamp.set_shader_parameter("light_out", 2.0 if live else 0.0)


func _get_up(body: Dictionary) -> void:
	if body.fall:
		body.fall.undo()
		body.fall = null


## Which way the shot went that killed someone. Of enemies the game doesn't say
## where it came from, but whoever fired it is likely on your side.
func _pushed(body: Dictionary, now: Dictionary, index: int) -> Vector3:
	var from: Vector3 = now.hurt_from
	if from == Vector3.ZERO and now.killer >= 0 and now.killer != index:
		var killer: Dictionary = player.get_fighters()[now.killer]
		if not killer.hidden:
			from = killer.position
	return body.root.global_position - from if from != Vector3.ZERO else Vector3.ZERO


## Holds whatever is in the other hand, and does the work when reloading. The
## times are the ones you see on your own gun.
func _move_left_hand(body: Dictionary, model: int, reload: float, delta: float) -> void:
	var arm: LeftArm = body.arm
	if model < 0:
		arm.reach(LeftArm.ON_BOMB if body.bomb.visible else LeftArm.ON_GUARD, 14.0, delta)
		return
	var hold: Vector3 = LeftArm.ON_PISTOL if GunModels.is_sidearm(model) else arm.wrist
	var magazine: Node3D = body.guns[model].get_node("Magazine")
	if reload < 0.0:
		magazine.position = Vector3.ZERO
		magazine.show()
		arm.reach(hold, 14.0, delta)
		return
	var on_magazine: Vector3 = body.holds[model][0]
	var on_bolt: Vector3 = body.holds[model][1]
	var goal := hold.lerp(on_magazine, smoothstep(0.0, Hands.AT_MAGAZINE, reload))
	var away := smoothstep(Hands.OUT, 0.27, reload) * (1.0 - smoothstep(0.34, Hands.IN - 0.02, reload))
	goal = goal.lerp(LeftArm.POUCH, away)
	# With a scope, the bolt is on the other side.
	if not GunModels.has_scope(model):
		goal = goal.lerp(on_bolt, smoothstep(Hands.IN + 0.04, Hands.BOLT - 0.12, reload))
		goal.z += 0.055 * smoothstep(Hands.BOLT - 0.07, Hands.BOLT, reload)
		goal = goal.lerp(hold, smoothstep(Hands.BOLT + 0.02, 0.99, reload))
	else:
		goal = goal.lerp(hold, smoothstep(Hands.IN + 0.04, Hands.BOLT - 0.12, reload))
	arm.reach(goal, 45.0, delta)
	# The old magazine goes along down to the belt, and a new one comes up.
	magazine.position = arm.at - on_magazine if away > 0.0 else Vector3.ZERO
	magazine.visible = away < 0.93


func _on_hit(info: Dictionary) -> void:
	if info.fighter < 0 or info.damage <= 0.0:
		return
	var body := bodies[info.fighter]
	body.glow = 1.0
	# The body goes down a moment later.
	body.in_head = 0.2 if info.killed and info.part == "head" else 0.0
	# Turned away by the bullet: the shoulder it came at goes back.
	var from: Vector3 = body.root.global_transform.affine_inverse() * bodies[info.shooter].root.global_position
	var side := 1.0 if from.x > 0.0 else -1.0
	body.flinch = side * clampf(info.damage / 45.0, 0.45, 1.0)


func _on_swung(info: Dictionary) -> void:
	var body := bodies[info.shooter]
	body.knife_swing = 1.0
	if info.shooter != 0:
		Sound.play_at("slash", body.root.position + Vector3.UP * 1.3, -2.0, 4.0, randf_range(0.9, 1.1))


func _on_shot(info: Dictionary) -> void:
	if info.pellet > 0:
		return
	if info.shooter < bodies.size():
		bodies[info.shooter].kick = 1.0
	if info.shooter != 0 and info.shooter < bodies.size():
		var body := bodies[info.shooter]
		if not body.root.visible:
			# Out of sight, but shots are heard from afar.
			body.root.position = info.from + Vector3.DOWN * 1.6
		body.shot_sound.stream = Sound.streams[Sound.SHOTS[info.gun]]
		body.shot_sound.pitch_scale = randf_range(0.97, 1.03)
		Sound.place(body.shot_sound, info.from)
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
	for number in GunModels.COUNT:
		var model := GunModels.build(number)
		model.position.z = -0.12
		model.visible = number == 0
		gun.add_child(model)
		models.append(model)
	var team: Color = Style.TEAMS[1 if info.friend or index == 0 else 0]
	var toon := People.build(upper, head, legs, gun, hip, People.LOOKS[index % People.LOOKS.size()], team)

	# In the right hand.
	var knife := GunModels.knife()
	knife.position = Vector3(0.125, 1.275, -0.24) - gun.position
	gun.add_child(knife)
	var grenades: Array[Node3D] = []
	for kind in 5:
		var grenade: Node3D = preload("res://grenades.gd").model(kind)
		grenade.position = Vector3(0.125, 1.335, -0.22) - gun.position
		grenade.hide()
		gun.add_child(grenade)
		grenades.append(grenade)

	var lamp := Style.toon(Color(0.95, 0.16, 0.08), Color.BLACK)
	var bomb := Objective.model(lamp)
	bomb.transform = Transform3D(Basis.from_euler(Vector3(0.45, 0.0, 0.0)).scaled(Vector3.ONE * 0.7), Vector3(0.05, 1.20, -0.36) - gun.position)
	bomb.hide()
	gun.add_child(bomb)

	# Where the left wrist is when the hand is on a gun's magazine and its bolt.
	var holds: Array[Array] = []
	for model in models:
		var spots := []
		var pistol := model.get_node("Slide").get_child_count() > 0
		for part: String in ["Magazine", "Slide" if pistol else "Bolt"]:
			var box := AABB()
			for piece: MeshInstance3D in model.get_node(part).get_children():
				box = piece.get_aabb() if box.size == Vector3.ZERO else box.merge(piece.get_aabb())
			var spot := box.get_center() + Vector3(0, -0.25 * box.size.y if part == "Magazine" else 0.0, 0)
			spots.append(gun.position + model.position + spot - LeftArm.GRAB)
		holds.append(spots)

	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.albedo_color = Color(1.0, 0.8, 0.4)
	var ball_of_fire := SphereMesh.new()
	ball_of_fire.radius = 0.07
	ball_of_fire.height = 0.14
	var flash := _mesh(models[0].get_node("Muzzle"), ball_of_fire, glow, Vector3.ZERO)
	flash.hide()

	var shot_sound := Sound.emitter(root, "shot", 0.0, 14.0, 6)
	var step_sound := Sound.emitter(root, "step", -2.0, 5.0, 3)
	var slide_sound := Sound.emitter(root, "slide", -4.0, 7.0, 1)
	slide_sound.max_distance = Player.get_step_range() * 1.6
	add_child(root)
	return {
		"root": root, "upper": upper, "head": head, "legs": legs, "hip": hip, "gun": gun, "gun_rest": gun.position, "guns": models, "arm": gun.get_node("LeftArm"), "holds": holds, "model": 0, "skin": -1,
		"knife": knife, "knife_swing": 0.0, "kick": 0.0, "flinch": 0.0, "busy": 0.0,
		"grenades": grenades, "bomb": bomb, "lamp": lamp, "armed": false, "flash": flash, "toon": toon, "shot_sound": shot_sound,
		"step_sound": step_sound, "passages": 0, "hidden": false, "fall": null, "in_head": 0.0, "stride": 0.0, "way": 0.0, "turn": 0.0, "backwards": false, "hip_width": boxes[2][1].x / 4.0, "in_air": 0.0, "slide": 0.0, "was_sliding": false, "vaulting": false, "slide_sound": slide_sound, "since_step": 0.0, "reload": -1.0, "glow": 0.0,
	}


func _mesh(parent: Node3D, mesh: Mesh, material: Material, at: Vector3) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.position = at
	parent.add_child(part)
	return part
