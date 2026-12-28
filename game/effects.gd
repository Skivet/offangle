extends Node3D
## Sounds, tracers, bullet holes and sparks for each shot. C clears the holes.

const MAX_HOLES := 1024
const TRACER_SPEED := 450.0
const TRACER_LENGTH := 4.0

@onready var player: Player = $"../Player"
@onready var viewmodel: Node3D = $"../Player/Camera/Viewmodel"
@onready var fighters: Node3D = $"../Fighters"

var holes := MultiMesh.new()
var next_hole := 0
var tracers: Array[MeshInstance3D] = []
var next_tracer := 0
var sparks: Array[CPUParticles3D] = []
var next_spark := 0

## Rifle, SMG, marksman rifle, pistol.
var shot_sounds: Array[AudioStreamPlayer] = [_sound("shot", -6.0, 8), _sound("shot_smg", -7.0, 8), _sound("shot_marksman", -4.0, 4), _sound("shot_pistol", -6.0, 6)]
var hit_sound := _sound("hit", -8.0, 4)
var headshot_sound := _sound("headshot", -5.0, 4)
var kill_sound := _sound("kill", -8.0, 4)
var slash_sound := _sound("slash", -8.0, 2)
var knife_body_sound := _sound("knife_body", -4.0, 2)
var knife_wall_sound := _sound("knife_wall", -10.0, 2)
var reload_sound := _sound("reload", -8.0, 1)
var was_reloading := false


func _ready() -> void:
	_build_holes()
	_build_tracers()
	_build_sparks()
	player.shot.connect(_on_shot)
	player.hit.connect(_on_hit)
	player.swung.connect(_on_swung)
	player.game_started.connect(clear_holes)


func _process(delta: float) -> void:
	var reloading := player.get_reload_progress() >= 0.0
	if reloading and not was_reloading:
		reload_sound.play()
	was_reloading = reloading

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


func _on_shot(info: Dictionary) -> void:
	var yours: bool = info.shooter == 0
	if yours:
		var sound := shot_sounds[info.gun]
		sound.pitch_scale = randf_range(0.97, 1.03)
		sound.play()
	for i in range(0, info.legs.size(), 2):
		var start: Vector3 = info.legs[i]
		if i == 0:
			start = viewmodel.muzzle.global_position if yours else fighters.muzzle(info.shooter, info.from)
		_fire_tracer(start, info.legs[i + 1])

	if info.target >= 0 or info.fighter >= 0:
		_spark(info.to, (info.legs[-2] - info.to).normalized(), Color(1.0, 0.45, 0.3))
	elif info.normal != Vector3.ZERO:
		_add_hole(info.to, info.normal)
		_spark(info.to, info.normal, Color(1.0, 0.85, 0.6))


func _on_swung(info: Dictionary) -> void:
	if info.shooter != 0:
		return
	slash_sound.pitch_scale = 0.75 if info.stab else randf_range(0.95, 1.1)
	slash_sound.play()
	if info.body:
		knife_body_sound.play()
	elif info.wall:
		knife_wall_sound.play()


func _on_hit(info: Dictionary) -> void:
	if info.shooter == 0 and info.damage > 0.0:
		(headshot_sound if info.part == "head" else hit_sound).play()
		if info.killed:
			kill_sound.play()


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


func _sound(file: String, volume_db: float, voices: int) -> AudioStreamPlayer:
	var sound := AudioStreamPlayer.new()
	sound.stream = load("res://sounds/%s.wav" % file)
	sound.volume_db = volume_db
	sound.max_polyphony = voices
	add_child(sound)
	return sound
