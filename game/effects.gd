extends Node3D
## Sounds, tracers, bullet holes and sparks for each shot. C clears the holes.

const MAX_HOLES := 1024
const TRACER_SPEED := 450.0
const TRACER_LENGTH := 4.0
const METERS := 0.0254
const STEP := preload("res://fighters.gd").STEP_DISTANCE
## How loud your own rifle, SMG, marksman rifle and pistol are.
const OWN_SHOTS: Array[float] = [-6.0, -7.0, -4.0, -6.0]

@onready var player: Player = $"../Player"
@onready var viewmodel: Node3D = $"../Player/Camera/Viewmodel"
@onready var fighters: Node3D = $"../Fighters"

var holes := MultiMesh.new()
var next_hole := 0
var tracers: Array[MeshInstance3D] = []
var next_tracer := 0
var sparks: Array[CPUParticles3D] = []
var next_spark := 0
var metal: Array[AABB] = []
var shells := Shells.new()

## Your own steps and gun handling, as they were a moment ago.
var reload := -1.0
var since_step := 0.0
var falling := 0.0
var on_ground := true
var slot := -1
var scoped := false
var pin := false


func _ready() -> void:
	Sound.player = player
	_build_holes()
	_build_tracers()
	_build_sparks()
	shells.player = player
	add_child(shells)
	player.shot.connect(_on_shot)
	player.hit.connect(_on_hit)
	player.swung.connect(_on_swung)
	player.game_started.connect(clear_holes)
	player.game_started.connect(_find_metal)
	_find_metal()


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
	holes.visible_instance_count = 0
	next_hole = 0
	shells.clear()


func _on_shot(info: Dictionary) -> void:
	var yours: bool = info.shooter == 0
	if yours:
		Sound.play(Sound.SHOTS[info.gun], OWN_SHOTS[info.gun], randf_range(0.98, 1.02))
		shells.eject(info.gun, viewmodel.port(info.gun), viewmodel.camera.global_transform, viewmodel.carried)
	for i in range(0, info.legs.size(), 2):
		var start: Vector3 = info.legs[i]
		if i == 0:
			start = viewmodel.muzzle.global_position if yours else fighters.muzzle(info.shooter, info.from)
		_fire_tracer(start, info.legs[i + 1])
		if not yours:
			_hear_bullet(info.legs[i], info.legs[i + 1])

	if info.target >= 0 or info.fighter >= 0:
		_spark(info.to, (info.legs[-2] - info.to).normalized(), Color(1.0, 0.45, 0.3))
	elif info.normal != Vector3.ZERO:
		_add_hole(info.to, info.normal)
		_spark(info.to, info.normal, Color(1.0, 0.85, 0.6))
		Sound.play_at("impact_metal" if _is_metal(info.to) else "impact", info.to, -6.0, 3.0, randf_range(0.92, 1.08), 30.0)


func _on_swung(info: Dictionary) -> void:
	if info.shooter != 0:
		return
	Sound.play("slash", -8.0, 0.75 if info.stab else randf_range(0.95, 1.1))
	if info.body:
		Sound.play("knife_body", -4.0)
	elif info.wall:
		Sound.play("knife_wall", -9.0)


func _on_hit(info: Dictionary) -> void:
	if info.shooter == 0 and info.damage > 0.0:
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
	falling = 0.0 if grounded else falling + delta
	on_ground = grounded

	if player.get_slot() != slot:
		if slot >= 0:
			Sound.play("draw", -10.0, randf_range(0.95, 1.05))
		slot = player.get_slot()
	var pulled := player.is_pin_pulled()
	if pulled != pin:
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


## Crates, containers and posts ring; streets and buildings don't.
func _is_metal(at: Vector3) -> bool:
	return metal.any(func(box: AABB) -> bool: return box.has_point(at))


func _find_metal() -> void:
	metal.clear()
	var looks := player.get_box_looks()
	var boxes := player.get_solid_boxes()
	for i in boxes.size():
		if looks[i].r > 0.4:
			metal.append(boxes[i].grow(0.02))


func _add_hole(at: Vector3, normal: Vector3) -> void:
	var up := Vector3.RIGHT if absf(normal.y) > 0.9 else Vector3.UP
	var facing := Basis.looking_at(-normal, up)
	holes.set_instance_transform(next_hole, Transform3D(facing, at + normal * 0.004))
	holes.visible_instance_count = maxi(holes.visible_instance_count, next_hole + 1)
	next_hole = (next_hole + 1) % MAX_HOLES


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


func _spark(at: Vector3, direction: Vector3, color: Color) -> void:
	var burst := sparks[next_spark]
	next_spark = (next_spark + 1) % sparks.size()
	burst.global_position = at
	burst.direction = direction
	burst.color = color
	burst.restart()


func _build_holes() -> void:
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.05, 0.05, 0.055)
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	var mesh := CylinderMesh.new()
	mesh.top_radius = 0.045
	mesh.bottom_radius = 0.045
	mesh.height = 0.001
	mesh.radial_segments = 10
	mesh.rings = 0
	var tool := SurfaceTool.new()
	# Lay the disc flat against the surface it is placed on.
	tool.append_from(mesh, 0, Transform3D(Basis(Vector3.RIGHT, PI / 2), Vector3.ZERO))
	holes.transform_format = MultiMesh.TRANSFORM_3D
	holes.mesh = tool.commit()
	holes.instance_count = MAX_HOLES
	holes.visible_instance_count = 0
	var instance := MultiMeshInstance3D.new()
	instance.multimesh = holes
	instance.material_override = material
	instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	# Holes can be anywhere in the room, so never cull them as a group.
	instance.custom_aabb = AABB(Vector3(-50, -5, -50), Vector3(100, 30, 100))
	add_child(instance)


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
