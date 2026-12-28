class_name Dust
extends MultiMeshInstance3D
## Dust from slides, landings and bullets in concrete. Only for the eye: it is
## too thin and too low to hide anyone.

const COUNT := 96
const EVERY := 0.035
## Shorter falls than this raise no dust.
const FALL := 0.30

var player: Player
var puffs := []
var next := 0
## What everyone did a moment ago.
var was := {}


func _ready() -> void:
	var mesh := QuadMesh.new()
	mesh.size = Vector2(2, 2)
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	multimesh.mesh = mesh
	multimesh.instance_count = COUNT
	var material := ShaderMaterial.new()
	material.shader = preload("res://style/dust.gdshader")
	# Drawn before smoke, which then covers it.
	material.render_priority = -1
	material_override = material
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	custom_aabb = AABB(Vector3(-100, -20, -100), Vector3(200, 60, 200))
	clear()


func clear() -> void:
	puffs.resize(COUNT)
	puffs.fill(null)
	was.clear()
	for i in COUNT:
		multimesh.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ONE * 0.0001), Vector3(0, -50, 0)))


## `height` is how far the ground is below it.
func puff(at: Vector3, push: Vector3, size: float, seconds: float, thick: float, height := 9.0) -> void:
	puffs[next] = {"at": at, "push": push, "size": size, "seconds": seconds, "thick": thick, "height": height, "age": 0.0, "luck": randf()}
	next = (next + 1) % COUNT


## A bullet in concrete.
func chip(at: Vector3, normal: Vector3) -> void:
	puff(at + normal * 0.05, normal * randf_range(0.5, 0.8) + Vector3.UP * 0.1, 0.20, 0.40, 0.40)


func _process(delta: float) -> void:
	if not player.paused:
		_follow_people(delta)
	for i in COUNT:
		if puffs[i] == null:
			continue
		var puff: Dictionary = puffs[i]
		puff.age += delta / puff.seconds
		if puff.age >= 1.0:
			puffs[i] = null
			multimesh.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ONE * 0.0001), Vector3(0, -50, 0)))
			continue
		var age: float = puff.age
		# Quick at first, then it hangs in the air.
		var gone: float = 1.0 - (1.0 - age) * (1.0 - age)
		var size: float = puff.size * (0.35 + 0.65 * gone)
		var moved: Vector3 = puff.push * puff.seconds * 0.5 * gone
		multimesh.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ONE * size), puff.at + moved))
		multimesh.set_instance_custom_data(i, Color(age, puff.luck, puff.thick, puff.height + moved.y))


func _follow_people(delta: float) -> void:
	var people := player.get_fighters()
	for i in people.size():
		var now: Dictionary = people[i]
		if not now.alive or now.hidden:
			was.erase(i)
			continue
		if not was.has(i) or was[i].passages != now.passages:
			was[i] = {"at": now.position, "falling": 0.0, "since": 0.0, "passages": now.passages}
		var before: Dictionary = was[i]
		var feet: Vector3 = now.position
		var way: Vector3 = (feet - before.at) / maxf(delta, 0.001)
		before.at = feet
		if now.sliding:
			before.since += delta
			if before.since > EVERY:
				before.since = 0.0
				var side := Vector3(randf_range(-0.16, 0.16), 0.07, randf_range(-0.16, 0.16))
				puff(feet + side, way.limit_length(8.0) * 0.16 + Vector3.UP * 0.35, randf_range(0.34, 0.52), 0.65, 0.40, 0.07)
		if not now.on_ground:
			before.falling += delta
		elif before.falling > 0.0:
			if before.falling > FALL:
				_land(feet, clampf(before.falling / 0.9, 0.5, 1.0))
			before.falling = 0.0


## A ring that runs outward from the feet.
func _land(feet: Vector3, strength: float) -> void:
	var turn := randf() * TAU
	for i in 7:
		var out := Vector3.RIGHT.rotated(Vector3.UP, turn + i * TAU / 7.0)
		puff(feet + out * 0.16 + Vector3.UP * 0.06, out * 1.9 * strength + Vector3.UP * 0.15, 0.46 * strength, 0.6, 0.44 * strength, 0.06)
