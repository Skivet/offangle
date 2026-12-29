extends Node3D
## Sounds, tracers, marks and sparks for each shot. C clears the marks.

const TRACER_SPEED := 450.0
const TRACER_LENGTH := 4.0
const METERS := 0.0254
const STEP := preload("res://fighters.gd").STEP_DISTANCE
## How loud your own guns are, in the order of GunModels.
const OWN_SHOTS: Array[float] = [-6.0, -7.0, -4.0, -6.0, -5.0, -4.5, -3.0]

@onready var player: Player = $"../Player"
@onready var viewmodel: Node3D = $"../Player/Camera/Viewmodel"
@onready var fighters: Node3D = $"../Fighters"

var tracers: Array[MeshInstance3D] = []
var next_tracer := 0
var sparks: Array[CPUParticles3D] = []
var next_spark := 0
## Everything that isn't stone, and what it is.
var boxes: Array[AABB] = []
var made: Array[int] = []
var shells := Shells.new()
var marks := Marks.new()
var dust := Dust.new()

## Your own steps and gun handling, as they were a moment ago.
var reload := -1.0
var since_step := 0.0
var falling := 0.0
var on_ground := true
var vaulting := false
var slot := -1
var scoped := false
var pin := false
var with_bomb := false


func _ready() -> void:
	Sound.player = player
	_build_tracers()
	_build_sparks()
	for part in [shells, marks, dust]:
		part.player = player
		add_child(part)
	player.shot.connect(_on_shot)
	player.hit.connect(_on_hit)
	player.swung.connect(_on_swung)
	player.game_started.connect(clear_holes)
	player.game_started.connect(_find_materials)
	_find_materials()


func _process(delta: float) -> void:
	_hear_yourself(delta)
	for tracer in tracers:
		if not tracer.visible:
			continue
		var travelled: float = tracer.get_meta("travelled") + TRACER_SPEED * delta
		tracer.set_meta("travelled", travelled)
		_place_tracer(tracer, travelled)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("clear_holes"):
		clear_holes()


func clear_holes() -> void:
	marks.clear()
	shells.clear()
	dust.clear()


func _on_shot(info: Dictionary) -> void:
	var yours: bool = info.shooter == 0
	var first: bool = info.pellet == 0
	# From the hands on screen, which are a teammate's while you watch one.
	var shown: bool = info.shooter == player.get_watched()
	if yours and first:
		Sound.play(Sound.SHOTS[info.gun], OWN_SHOTS[info.gun], randf_range(0.98, 1.02))
	if shown and first:
		_eject(info.gun)
	for i in range(0, info.legs.size(), 2):
		var start: Vector3 = info.legs[i]
		if i == 0 and not info.goes_on:
			start = viewmodel.muzzle.global_position if shown else fighters.muzzle(info.shooter, info.from)
		_fire_tracer(start, info.legs[i + 1])
		if not shown and first:
			_hear_bullet(info.legs[i], info.legs[i + 1])

	if info.target >= 0 or info.fighter >= 0:
		_spark(info.to, (info.legs[-2] - info.to).normalized(), Color(1.0, 0.45, 0.3))
	elif info.normal != Vector3.ZERO:
		_mark_surface(info.to, info.normal, info.pellet % 3 == 0 or info.goes_on)
	for i in range(0, info.holes.size(), 2):
		_mark_surface(info.holes[i], info.holes[i + 1], i == 0 and info.pellet % 3 == 0)


func _mark_surface(at: Vector3, normal: Vector3, heard: bool) -> void:
	var made_of := _what_is(at)
	marks.add(at, normal, made_of)
	match made_of:
		Marks.METAL:
			_spark(at, normal, Color(2.2, 1.5, 0.7), 1.5)
		Marks.WOOD:
			_spark(at, normal, Color(0.85, 0.62, 0.36), 0.8)
			dust.chip(at, normal)
		_:
			_spark(at, normal, Color(0.30, 0.28, 0.33), 0.7)
			dust.chip(at, normal)
	if heard:
		# Wood sounds hollow.
		var pitch := randf_range(0.92, 1.08) * (0.6 if made_of == Marks.WOOD else 1.0)
		Sound.play_at("impact_metal" if made_of == Marks.METAL else "impact", at, -6.0, 3.0, pitch, 30.0)


## The shell comes out when the bolt is back, on the shotgun a moment later.
func _eject(gun: int) -> void:
	var wait: float = viewmodel.CYCLE_AFTER[gun]
	if wait > 0.0:
		await get_tree().create_timer(wait + 0.08).timeout
		if player.get_gun() != gun:
			return
	shells.eject(gun, viewmodel.port(gun), viewmodel.camera.global_transform, viewmodel.carried)


func _on_swung(info: Dictionary) -> void:
	if info.shooter != 0:
		return
	Sound.play("slash", -8.0, 0.75 if info.stab else randf_range(0.95, 1.1))
	if info.body:
		Sound.play("knife_body", -4.0)
	elif info.wall:
		Sound.play("knife_wall", -9.0)


func _on_hit(info: Dictionary) -> void:
	# Hitting a teammate is nothing to cheer about.
	var mate: bool = info.fighter > 0 and player.get_fighters()[info.fighter].friend
	if info.shooter == 0 and info.damage > 0.0 and not mate:
		if info.part == "head":
			Sound.play("headshot", -4.0)
		else:
			Sound.play("hit", -6.0)
		if info.killed:
			Sound.play("kill", -9.0)


## Steps you hear yourself make are steps others can hear.
func _hear_yourself(delta: float) -> void:
	var you: Dictionary = player.get_fighters()[0]
	if player.paused or not you.alive:
		reload = -1.0
		slot = -1
		on_ground = true
		return
	var now := player.get_reload_progress()
	var part := Sound.reload_part(reload, now)
	reload = now
	if part:
		Sound.play(part, -9.0, Sound.HANDLING_PITCH[maxi(player.get_gun(), 0)])

	if you.loudness > 0.0 and not you.sliding:
		since_step += you.speed * METERS * delta
		if since_step > STEP:
			since_step = 0.0
			Sound.play("step", -15.0, randf_range(0.93, 1.07))
	else:
		since_step = STEP * 0.6
	var grounded := player.is_on_ground()
	if grounded and not on_ground and falling > 0.25:
		Sound.play("land", -13.0, randf_range(0.95, 1.05))
		since_step = 0.0
	elif on_ground and not grounded and Input.is_action_pressed("jump"):
		Sound.play("jump", -15.0)
	if player.is_vaulting() and not vaulting:
		Sound.play("land", -11.0, randf_range(1.10, 1.20))
	vaulting = player.is_vaulting()
	falling = 0.0 if grounded or vaulting else falling + delta
	on_ground = grounded

	if player.get_slot() != slot:
		if slot >= 0:
			Sound.play("draw", -10.0, randf_range(0.95, 1.05))
		slot = player.get_slot()
	var pulled := player.is_pin_pulled()
	if pulled:
		with_bomb = slot == Hands.BOMB
	# The bomb has no pin to pull for this, and is heard where it flies.
	if pulled != pin and not with_bomb:
		Sound.play("pin" if pulled else "throw", -10.0)
		pin = pulled
	var through_scope := player.get_sights_zoom() > 2.0 and player.get_sights() > 0.5
	if through_scope and not scoped:
		Sound.play("scope", -6.0)
	scoped = through_scope


## A bullet that passes close by cracks.
func _hear_bullet(from: Vector3, to: Vector3) -> void:
	var ear := get_viewport().get_camera_3d().global_position
	var nearest := Geometry3D.get_closest_point_to_segment(ear, from, to)
	var passed := nearest.distance_to(from) > 3.0 and nearest.distance_to(to) > 0.5
	if passed and nearest.distance_to(ear) < 2.5:
		Sound.play_at("flyby", nearest, -4.0, 1.6, randf_range(0.93, 1.07))


## Containers and posts ring, crates splinter, and all the rest is stone.
func _what_is(at: Vector3) -> int:
	for i in boxes.size():
		if boxes[i].has_point(at):
			return made[i]
	return Marks.STONE


func _find_materials() -> void:
	boxes.clear()
	made.clear()
	var looks := player.get_box_looks()
	var all := player.get_solid_boxes()
	for i in all.size():
		if looks[i].r > 0.6:
			boxes.append(all[i].grow(0.02))
			made.append(Marks.WOOD if looks[i].r > 0.9 else Marks.METAL)


func _fire_tracer(from: Vector3, to: Vector3) -> void:
	var tracer := tracers[next_tracer]
	next_tracer = (next_tracer + 1) % tracers.size()
	tracer.set_meta("from", from)
	tracer.set_meta("to", to)
	tracer.set_meta("travelled", 0.0)
	# The first frame already shows a full streak leaving the barrel.
	_place_tracer(tracer, TRACER_LENGTH)


func _place_tracer(tracer: MeshInstance3D, travelled: float) -> void:
	var from: Vector3 = tracer.get_meta("from")
	var to: Vector3 = tracer.get_meta("to")
	var distance := from.distance_to(to)
	var tail := maxf(travelled - TRACER_LENGTH, 0.0)
	var head := minf(travelled, distance)
	tracer.visible = tail < distance and distance > 0.5
	if not tracer.visible:
		return
	var direction := (to - from) / distance
	var up := Vector3.RIGHT if absf(direction.y) > 0.99 else Vector3.UP
	var facing := Basis.looking_at(direction, up).scaled_local(Vector3(1, 1, head - tail))
	tracer.global_transform = Transform3D(facing, from + direction * (head + tail) / 2.0)


func _spark(at: Vector3, direction: Vector3, color: Color, speed := 1.0) -> void:
	var burst := sparks[next_spark]
	next_spark = (next_spark + 1) % sparks.size()
	burst.global_position = at
	burst.direction = direction
	burst.color = color
	burst.speed_scale = speed
	burst.restart()


func _build_tracers() -> void:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	material.albedo_color = Color(1.0, 0.8, 0.45, 0.55)
	# Drawn before smoke, which then covers it.
	material.render_priority = -1
	var mesh := BoxMesh.new()
	mesh.size = Vector3(0.012, 0.012, 1.0)
	for i in 12:
		var tracer := MeshInstance3D.new()
		tracer.mesh = mesh
		tracer.material_override = material
		tracer.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		tracer.hide()
		add_child(tracer)
		tracers.append(tracer)


func _build_sparks() -> void:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	var mesh := BoxMesh.new()
	mesh.size = Vector3.ONE * 0.014
	mesh.material = material
	for i in 12:
		var burst := CPUParticles3D.new()
		burst.mesh = mesh
		burst.emitting = false
		burst.one_shot = true
		burst.explosiveness = 1.0
		burst.amount = 10
		burst.lifetime = 0.25
		burst.spread = 50.0
		burst.initial_velocity_min = 1.5
		burst.initial_velocity_max = 5.0
		burst.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(burst)
		sparks.append(burst)
