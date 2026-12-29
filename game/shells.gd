class_name Shells
extends MultiMeshInstance3D
## The empty shells your own guns throw out. They drop to the ground, hop once,
## and lie there for a while.

const COUNT := 64
const GRAVITY := 9.8
const LIES := 5.0
const FADE := 0.3
## Radius and length, in the order of GunModels.
const SIZES: Array[Vector2] = [Vector2(0.0045, 0.030), Vector2(0.0045, 0.019), Vector2(0.0058, 0.044), Vector2(0.0045, 0.018), Vector2(0.0056, 0.026), Vector2(0.0095, 0.052), Vector2(0.0078, 0.074)]
## How they sound on the ground.
const PITCHES: Array[float] = [1.0, 1.2, 0.8, 1.2, 0.95, 0.55, 0.62]
## How hard each gun throws them: to the right, up, and back. Low enough that
## they never cross what you aim at.
const THROWN: Array[Vector3] = [Vector3(2.1, 0.45, 0.30), Vector3(2.0, 0.40, 0.25), Vector3(1.8, 0.60, 0.40), Vector3(1.6, 0.40, 0.35), Vector3(1.6, 0.45, 0.40), Vector3(1.7, 0.40, 0.45), Vector3(1.5, 0.55, 0.50)]

var player: Player
var shells := []
var next := 0


func _ready() -> void:
	var mesh := CylinderMesh.new()
	mesh.top_radius = 0.82
	mesh.bottom_radius = 1.0
	mesh.height = 1.0
	mesh.radial_segments = 8
	mesh.rings = 0
	var tool := SurfaceTool.new()
	# Lying along Z.
	tool.append_from(mesh, 0, Transform3D(Basis(Vector3.RIGHT, -PI / 2), Vector3.ZERO))
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = tool.commit()
	multimesh.instance_count = COUNT
	material_override = Style.toon(Color(0.50, 0.36, 0.19), Color.BLACK, 0.35)
	material_override.set_shader_parameter("edge_strength", 0.0)
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	custom_aabb = AABB(Vector3(-100, -20, -100), Vector3(200, 60, 200))
	clear()


func clear() -> void:
	shells.resize(COUNT)
	shells.fill(null)
	for i in COUNT:
		multimesh.set_instance_transform(i, _nowhere())


## `at` is the gun's port, `view` where you look from, and `carried` how fast
## you move yourself.
func eject(gun: int, at: Vector3, view: Transform3D, carried: Vector3) -> void:
	var thrown := THROWN[gun] * randf_range(0.85, 1.15)
	var speed := view.basis * thrown + carried
	# Where it comes down decides how long it falls. That can be a ledge or a
	# wall away from here, so the walls have a say in it.
	var level := Vector3(speed.x, 0.0, speed.z)
	var below := player.land(view.origin, at + level * _falling(speed.y, 1.5))
	var seconds := _falling(speed.y, maxf(at.y - below.y, 0.05))
	var across := Vector3(below.x - at.x, 0.0, below.z - at.z) / seconds
	var stopped := across.length() < level.length() * 0.6
	shells[next] = {
		"gun": gun, "at": at, "up": speed.y, "across": across, "below": below - Vector3(0.0, 0.0127 - SIZES[gun].x, 0.0), "falls": seconds,
		"age": 0.0, "landed": false, "still": false, "yaw": randf() * TAU,
		"turned": view.basis.orthonormalized(), "axis": Vector3(randf_range(-0.4, 0.4), 1.0, randf_range(-0.4, 0.4)).normalized(), "spin": randf_range(18.0, 32.0),
		"hop": randf_range(0.7, 1.2), "on": Vector3.ZERO if stopped else across.limit_length(2.0) * randf_range(0.15, 0.35),
	}
	next = (next + 1) % COUNT


func _process(delta: float) -> void:
	for i in COUNT:
		if shells[i] == null:
			continue
		var shell: Dictionary = shells[i]
		shell.age += delta
		if not shell.still or shell.age > LIES:
			_move(i, shell)


func _move(i: int, shell: Dictionary) -> void:
	var age: float = shell.age
	var after: float = age - shell.falls
	var hops: float = 2.0 * shell.hop / GRAVITY
	var size := SIZES[shell.gun]
	var spot: Vector3
	var turned: Basis
	if after < 0.0:
		spot = shell.at + shell.across * age + Vector3.UP * (shell.up * age - GRAVITY * age * age / 2.0)
		turned = Basis(shell.axis, shell.spin * age) * shell.turned
	else:
		if not shell.landed:
			shell.landed = true
			Sound.play_at("shell", shell.below, -19.0, 1.5, randf_range(0.9, 1.1) * PITCHES[shell.gun], 8.0)
		var hop := minf(after, hops)
		spot = shell.below + shell.on * hop + Vector3.UP * (shell.hop * hop - GRAVITY * hop * hop / 2.0)
		# Flat on the ground in the end.
		turned = Basis(Vector3.UP, shell.yaw) * Basis(Vector3.RIGHT, (1.0 - hop / hops) * PI)
		shell.still = after >= hops
	var left := clampf((LIES + FADE - age) / FADE, 0.0, 1.0)
	if left <= 0.0:
		shells[i] = null
		multimesh.set_instance_transform(i, _nowhere())
		return
	multimesh.set_instance_transform(i, Transform3D(turned.scaled_local(Vector3(size.x, size.x, size.y) * left), spot))


## Seconds until something thrown up at some speed is that far below.
func _falling(up: float, depth: float) -> float:
	return (up + sqrt(up * up + 2.0 * GRAVITY * depth)) / GRAVITY


func _nowhere() -> Transform3D:
	return Transform3D(Basis.from_scale(Vector3.ONE * 0.00001), Vector3(0.0, -10.0, 0.0))
