class_name Style
## The look of everything that isn't a wall: materials, people, guns and small
## things.

const TOON := preload("res://style/toon.gdshader")
const GUN := preload("res://style/gun.gdshader")
const TEAMS := [Color(1.0, 0.36, 0.2), Color(0.25, 0.62, 1.0)]

## Skins only choose colors. Shapes, sizes and the team's edge light are fixed.
const SKINS := [
	{"name": "Service", "steel": Color(0.20, 0.21, 0.26), "dark": Color(0.08, 0.08, 0.11), "sand": Color(0.36, 0.38, 0.43),
		"grey": Color(0.30, 0.31, 0.37), "green": Color(0.26, 0.29, 0.32), "inlay": Color(0.52, 0.55, 0.62), "cell": Color(1.0, 0.60, 0.12), "traces": 0.0},
	{"name": "Nightshift", "steel": Color(0.76, 0.78, 0.85), "dark": Color(0.10, 0.11, 0.16), "sand": Color(0.15, 0.17, 0.26),
		"grey": Color(0.62, 0.65, 0.73), "green": Color(0.17, 0.19, 0.30), "inlay": Color(0.15, 0.85, 1.0), "cell": Color(0.15, 0.85, 1.0), "traces": 1.0},
	{"name": "Redline", "steel": Color(0.12, 0.12, 0.15), "dark": Color(0.06, 0.06, 0.08), "sand": Color(0.52, 0.06, 0.14),
		"grey": Color(0.18, 0.18, 0.22), "green": Color(0.46, 0.06, 0.13), "inlay": Color(1.0, 0.20, 0.36), "cell": Color(1.0, 0.20, 0.36), "traces": 1.0},
]
## Materials that no skin changes. The portal gun looks the same for everyone, so
## you always know what you are up against.
const FIXED := {"accent": Color(0.95, 0.45, 0.10), "glass": Color(0.25, 0.35, 0.6), "ivory": Color(0.84, 0.86, 0.92),
	"blade": Color(0.70, 0.75, 0.86), "portal": Color(0.15, 0.55, 1.0)}
const PORTAL_GUN := {"inlay": Color(0.24, 0.26, 0.33), "trace": Color(0.15, 0.55, 1.0)}
const DUMMY := {"coat": Color(0.70, 0.72, 0.77), "lining": Color(0.34, 0.36, 0.43), "gear": Color(0.24, 0.25, 0.31), "trim": Color(0.95, 0.60, 0.14),
	"pants": Color(0.55, 0.57, 0.63), "skin": Color(0.62, 0.65, 0.71), "hair": Color(0.20, 0.21, 0.26)}
const OUTFITS := [
	{"coat": Color(0.28, 0.30, 0.42), "lining": Color(0.13, 0.13, 0.18), "gear": Color(0.13, 0.13, 0.18), "trim": Color(0.48, 0.51, 0.60),
		"pants": Color(0.20, 0.20, 0.28), "skin": Color(0.90, 0.68, 0.57), "hair": Color(0.84, 0.86, 0.95), "visor": true},
	{"coat": Color(0.68, 0.69, 0.75), "lining": Color(0.17, 0.16, 0.22), "gear": Color(0.19, 0.18, 0.24), "trim": Color(0.36, 0.38, 0.46),
		"pants": Color(0.24, 0.24, 0.32), "skin": Color(0.72, 0.48, 0.37), "hair": Color(0.46, 0.15, 0.42), "visor": false},
]


## Puts a skin on a gun or knife. Below 1, `clip_scale` draws it as if closer to
## the eye, so walls don't cut into it.
static func dress_gun(gun: Node3D, colors: Dictionary, clip_scale := 1.0) -> void:
	if gun.has_node("Core"):
		colors = colors.merged(PORTAL_GUN, true)
	var old := gun.get_node_or_null("Cell")
	if old:
		gun.remove_child(old)
		old.queue_free()
	for part: MeshInstance3D in gun.find_children("*", "MeshInstance3D", true, false):
		if not part.has_meta("color"):
			continue
		part.material_override = _gun_material(part.get_meta("color"), colors, clip_scale)
	if not gun.has_node("Slide") or gun.has_node("Core"):
		return
	var cell := Node3D.new()
	cell.name = "Cell"
	gun.add_child(cell)
	# The charge shows in a small window on both sides.
	var glow := ShaderMaterial.new()
	glow.shader = GUN
	glow.set_shader_parameter("color", colors.cell)
	glow.set_shader_parameter("light_out", 1.6)
	glow.set_shader_parameter("clip_scale", clip_scale)
	var pistol: bool = gun.get_node("Slide").get_child_count() > 0
	for side: float in [-1.0, 1.0]:
		var at := Vector3(side * (0.0142 if pistol else 0.0215), 0.03 if pistol else 0.012, 0.01 if pistol else 0.055)
		var size := 0.55 if pistol else 1.0
		_part(cell, _box(0.002, 0.022 * size, 0.064 * size), _gun_material("dark", colors, clip_scale), at)
		for i in 4:
			_part(cell, _box(0.006, 0.012 * size, 0.010 * size), glow, at + Vector3(0, 0, (i - 1.5) * 0.0145 * size)).rotation.x = 0.35


static func _gun_material(color: String, colors: Dictionary, clip_scale: float) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = GUN
	material.set_shader_parameter("color", colors.get(color, FIXED.get(color, Color.WHITE)))
	material.set_shader_parameter("trace", colors.get("trace", colors.inlay))
	material.set_shader_parameter("traces", colors.traces if color in ["steel", "grey", "sand", "green"] else 1.0 if color == "ivory" else 0.0)
	material.set_shader_parameter("metal", {"steel": 0.55, "grey": 0.55, "inlay": 0.9, "blade": 0.9, "accent": 0.2, "dark": 0.25, "ivory": 0.3}.get(color, 0.12))
	material.set_shader_parameter("light_out", 1.6 if color == "portal" else 0.0)
	material.set_shader_parameter("clip_scale", clip_scale)
	return material


static func toon(color: Color, team: Color, metal := 0.0, light_out := 0.0) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = TOON
	material.set_shader_parameter("color", color)
	material.set_shader_parameter("edge", team)
	material.set_shader_parameter("metal", metal)
	material.set_shader_parameter("light_out", light_out)
	return material


## A person within the same boxes that bullets hit: `upper` turns with the
## body, `head` looks around, and each leg swings from the hip. Without a gun,
## it is a practice dummy.
static func person(upper: Node3D, head: Node3D, legs: Array[Node3D], gun: Node3D, hip: float, outfit: Dictionary, team: Color) -> Array[ShaderMaterial]:
	var m := {}
	for part: String in outfit:
		if part != "visor":
			m[part] = toon(outfit[part], team, 0.8 if part == "trim" else 0.0)
	m.team = toon(team.lerp(Color(0.35, 0.36, 0.45), 0.25), team)
	# Strips of light, always in the team's color.
	m.light = toon(team, team, 0.0, 1.1)
	m.eyes = toon(Color(0.16, 0.42, 0.55) if outfit.hair.v > 0.5 else Color(0.45, 0.26, 0.12), team, 0.0, 0.5)
	m.lash = toon(Color(0.10, 0.07, 0.09), team)
	m.white = toon(Color(0.93, 0.91, 0.90), team)
	for part: String in ["eyes", "lash", "white"]:
		m[part].set_shader_parameter("edge_strength", 0.0)
	m.brow = toon(outfit.hair.darkened(0.5) if outfit.hair.v > 0.5 else outfit.hair, team)
	m.brow.set_shader_parameter("edge_strength", 0.0)
	m.skin.set_shader_parameter("shade", Color(0.85, 0.62, 0.70))
	m.skin.set_shader_parameter("edge_strength", 0.5)

	# Chest and coat. Each ring: height, half width, half depth, forward.
	_loft(upper, m.coat, [[0.84, 0.165, 0.115, 0.0], [0.98, 0.155, 0.105, 0.0], [1.10, 0.172, 0.118, 0.0], [1.26, 0.205, 0.132, 0.01],
		[1.40, 0.212, 0.125, 0.0], [1.475, 0.150, 0.095, 0.0], [1.52, 0.070, 0.065, 0.0]])
	# The open front shows a shirt, and the coat falls in tails behind.
	_loft(upper, m.lining, [[0.90, 0.055, 0.05, 0.075], [1.10, 0.060, 0.05, 0.085], [1.30, 0.070, 0.05, 0.095], [1.46, 0.050, 0.04, 0.060]])
	_loft(upper, m.gear, [[0.905, 0.172, 0.122, 0.0], [0.95, 0.170, 0.120, 0.0]])
	_part(upper, _box(0.055, 0.045, 0.02), m.trim, Vector3(0, 0.928, -0.125))
	for side: float in [-1.0, 1.0]:
		var tail := Node3D.new()
		tail.position = Vector3(side * 0.085, 0.92, 0.05)
		tail.rotation = Vector3(0.16, 0, side * 0.10)
		upper.add_child(tail)
		_loft(tail, m.coat, [[-0.50, 0.105, 0.022, -0.02], [-0.25, 0.098, 0.045, 0.0], [0.02, 0.085, 0.065, 0.0]])
		_loft(tail, m.light, [[-0.470, 0.1065, 0.026, -0.02], [-0.458, 0.1065, 0.026, -0.02]])
		# Shoulder plates.
		var plate := Node3D.new()
		plate.position = Vector3(side * 0.215, 1.415, 0.0)
		plate.rotation.z = side * -0.5
		upper.add_child(plate)
		_loft(plate, m.gear, [[-0.075, 0.066, 0.088, 0.0], [-0.055, 0.068, 0.090, 0.0]], 8)
		_loft(plate, m.team, [[-0.055, 0.062, 0.084, 0.0], [0.0, 0.056, 0.076, 0.0], [0.035, 0.030, 0.042, 0.0], [0.045, 0.004, 0.006, 0.0]], 8)
	if gun == null:
		_dummy(upper, head, m)
	# A strap across the chest, a high collar in the team's color, and a power
	# pack on the back.
	var strap := Node3D.new()
	strap.position = Vector3(0, 1.19, 0)
	strap.rotation.z = 0.72
	upper.add_child(strap)
	_loft(strap, m.gear, [[-0.024, 0.232, 0.138, 0.005], [0.024, 0.232, 0.138, 0.005]])
	_part(upper, _box(0.085, 0.016, 0.012), m.light, Vector3(0.095, 1.345, -0.128)).rotation.y = -0.3
	_loft(upper, m.team, [[1.455, 0.112, 0.105, 0.0], [1.50, 0.110, 0.108, 0.0], [1.555, 0.096, 0.100, -0.006], [1.56, 0.080, 0.085, -0.006]], 10)
	_part(upper, _box(0.23, 0.27, 0.075), m.gear, Vector3(0, 1.27, 0.155))
	_part(upper, _box(0.17, 0.10, 0.03), m.trim, Vector3(0, 1.33, 0.20))
	for side: float in [-1.0, 1.0]:
		_part(upper, _box(0.018, 0.15, 0.012), m.light, Vector3(side * 0.085, 1.235, 0.195))

	# The head, 5 units in radius like the one that counts for hits.
	_loft(upper, m.skin, [[1.50, 0.046, 0.05, 0.0], [1.60, 0.046, 0.05, 0.0]])
	_loft(head, m.skin, [[-0.125, 0.022, 0.030, 0.035], [-0.105, 0.052, 0.062, 0.022], [-0.06, 0.076, 0.088, 0.008], [0.0, 0.088, 0.100, 0.0], [0.05, 0.088, 0.100, 0.0], [0.10, 0.060, 0.070, 0.0], [0.12, 0.004, 0.004, 0.0]], 16)
	var visor: bool = outfit.get("visor", false)
	for side: float in [-1.0, 1.0] if gun and not visor else []:
		var eye := Node3D.new()
		eye.position = Vector3(side * 0.035, 0.004, -0.0925)
		eye.rotation = Vector3(0, side * -0.36, side * 0.06)
		head.add_child(eye)
		_part(eye, _box(0.031, 0.013, 0.006), m.white, Vector3.ZERO)
		_part(eye, _box(0.013, 0.0135, 0.008), m.eyes, Vector3(side * -0.001, 0, 0))
		_part(eye, _box(0.006, 0.007, 0.0095), m.lash, Vector3(side * -0.001, 0, 0))
		_part(eye, _box(0.036, 0.0045, 0.010), m.lash, Vector3(side * 0.001, 0.0080, 0))
		_part(eye, _box(0.036, 0.005, 0.008), m.brow, Vector3(side * 0.001, 0.0250, -0.001)).rotation.z = side * 0.12
	if gun:
		_part(head, _box(0.011, 0.030, 0.014), m.skin, Vector3(0, -0.020, -0.098)).rotation.x = -0.18
		_part(head, _box(0.028, 0.0035, 0.006), m.brow, Vector3(0, -0.058, -0.0915))
		_hair(head, m.hair)
		if visor:
			_loft(head, m.gear, [[-0.022, 0.0925, 0.1040, 0.0], [0.030, 0.0935, 0.1050, 0.0]], 16)
			_loft(head, m.light, [[-0.012, 0.0935, 0.1055, 0.002], [0.018, 0.0940, 0.1060, 0.002]], 16)
		else:
			# Seams of light down the cheeks.
			for side: float in [-1.0, 1.0]:
				_part(head, _box(0.004, 0.034, 0.006), m.light, Vector3(side * 0.053, -0.036, -0.078)).rotation.y = side * -0.6
		for side: float in [-1.0, 1.0]:
			_part(head, _ball(0.020), m.trim, Vector3(side * 0.092, 0.0, 0.004))

	for i in 2:
		var side := -1.0 if i == 0 else 1.0
		var x := side * 0.012
		_loft(legs[i], m.pants, [[-hip + 0.30, 0.056, 0.064, 0.0, x], [-hip + 0.46, 0.064, 0.072, 0.0, x], [-0.18, 0.082, 0.092, 0.0, x], [0.03, 0.090, 0.104, 0.0, x]])
		_loft(legs[i], m.gear, [[-hip + 0.002, 0.050, 0.075, 0.01, x], [-hip + 0.09, 0.052, 0.074, 0.0, x], [-hip + 0.20, 0.058, 0.066, -0.004, x], [-hip + 0.38, 0.072, 0.080, -0.004, x], [-hip + 0.40, 0.066, 0.074, 0.0, x]])
		_loft(legs[i], m.gear, [[-hip + 0.002, 0.048, 0.060, 0.085, x], [-hip + 0.045, 0.046, 0.058, 0.082, x], [-hip + 0.075, 0.030, 0.036, 0.055, x]])
		_loft(legs[i], m.trim, [[-hip + 0.375, 0.074, 0.082, -0.004, x], [-hip + 0.395, 0.074, 0.082, -0.004, x]])
		_part(legs[i], _box(0.085, 0.11, 0.03), m.gear, Vector3(x, -hip + 0.46, -0.072))
		_part(legs[i], _box(0.050, 0.010, 0.008), m.light, Vector3(x, -hip + 0.47, -0.088))

	if gun == null:
		var dummy: Array[ShaderMaterial] = []
		dummy.assign(m.values())
		return dummy
	# Arms from the shoulders to the grip and the handguard, in gun space.
	for arm: Array in [[Vector3(0.20, 1.41, 0.0), Vector3(0.27, 1.17, -0.04), Vector3(0.125, 1.275, -0.20)], [Vector3(-0.20, 1.41, 0.0), Vector3(-0.17, 1.18, -0.24), Vector3(0.09, 1.335, -0.52)]]:
		var from: Vector3 = arm[0] - gun.position
		var elbow: Vector3 = arm[1] - gun.position
		var hand: Vector3 = arm[2] - gun.position
		_limb(gun, m.coat, from, elbow, [0.062, 0.058, 0.050])
		_limb(gun, m.coat, elbow, elbow.lerp(hand, 0.72), [0.050, 0.054, 0.056])
		_limb(gun, m.trim, elbow.lerp(hand, 0.70), elbow.lerp(hand, 0.75), [0.058, 0.058, 0.058])
		_limb(gun, m.gear, elbow.lerp(hand, 0.74), hand, [0.040, 0.038, 0.042])
		_part(gun, _ball(0.043), m.gear, hand)
	var all: Array[ShaderMaterial] = []
	all.assign(m.values())
	return all


static func _hair(head: Node3D, hair: Material) -> void:
	# A cap of hair with swept locks.
	_loft(head, hair, [[-0.055, 0.070, 0.060, -0.058], [0.0, 0.096, 0.080, -0.036], [0.05, 0.102, 0.102, -0.014], [0.10, 0.082, 0.090, -0.004], [0.135, 0.040, 0.048, 0.0], [0.145, 0.004, 0.004, 0.0]], 16)
	var locks := [[0.045, 0.095, -0.075, 1.9, -0.5], [-0.015, 0.105, -0.080, 2.0, 0.15], [-0.060, 0.090, -0.062, 1.8, 0.7], [0.085, 0.050, -0.030, 2.6, -0.4], [-0.088, 0.050, -0.030, 2.6, 0.4],
		[0.0, 0.10, 0.075, -1.9, 0.0], [0.055, 0.06, 0.085, -2.2, -0.3], [-0.055, 0.06, 0.085, -2.2, 0.3], [0.03, 0.0, 0.088, -2.6, -0.1], [-0.03, 0.0, 0.088, -2.6, 0.1], [0.05, 0.12, 0.02, -1.0, -0.5], [-0.04, 0.125, 0.0, -0.9, 0.5]]
	for lock: Array in locks:
		var strand := Node3D.new()
		strand.position = Vector3(lock[0], lock[1], lock[2])
		strand.rotation = Vector3(-lock[3], 0, lock[4])
		head.add_child(strand)
		_loft(strand, hair, [[-0.01, 0.026, 0.016, 0.0], [0.03, 0.024, 0.014, 0.004], [0.075, 0.003, 0.002, 0.016]], 6)


## Bare arms, a ring to aim at and a slit instead of a face.
static func _dummy(upper: Node3D, head: Node3D, m: Dictionary) -> void:
	for side: float in [-1.0, 1.0]:
		_limb(upper, m.coat, Vector3(side * 0.20, 1.41, 0), Vector3(side * 0.235, 1.15, 0.02), [0.060, 0.056, 0.050])
		_limb(upper, m.coat, Vector3(side * 0.235, 1.15, 0.02), Vector3(side * 0.225, 0.93, -0.03), [0.050, 0.048, 0.044])
		_limb(upper, m.gear, Vector3(side * 0.225, 0.95, -0.026), Vector3(side * 0.225, 0.90, -0.034), [0.049, 0.050, 0.046])
	var ring := TorusMesh.new()
	ring.inner_radius = 0.055
	ring.outer_radius = 0.075
	_part(upper, ring, m.team, Vector3(0, 1.29, -0.137)).rotation.x = PI / 2
	_part(upper, _ball(0.022), m.team, Vector3(0, 1.29, -0.135))
	_loft(head, m.gear, [[0.022, 0.092, 0.104, 0.0], [0.042, 0.092, 0.104, 0.0]], 16)
	_part(head, _box(0.075, 0.010, 0.008), m.light, Vector3(0, 0.002, -0.098))


## Canisters for smoke and light, a caged charge, and one half of a portal.
static func grenade(kind: int, color: Color) -> Node3D:
	var root := Node3D.new()
	var metal := _still(Color(0.40, 0.43, 0.51), 0.6)
	var dark := _still(Color(0.13, 0.13, 0.18))
	var light := _still([Color(0.35, 0.95, 0.75), Color(1.0, 0.92, 0.55), Color(1.0, 0.22, 0.12), color][kind], 0.0, 1.3)
	if kind < 2:
		_loft(root, _still(color, 0.3), [[-0.058, 0.027, 0.027, 0.0], [-0.052, 0.032, 0.032, 0.0], [0.030, 0.032, 0.032, 0.0], [0.040, 0.022, 0.022, 0.0]], 14 if kind == 0 else 6)
		_loft(root, dark, [[-0.030, 0.0335, 0.0335, 0.0], [0.004, 0.0335, 0.0335, 0.0]], 14 if kind == 0 else 6)
		for height: float in ([-0.013] if kind == 0 else [-0.022, -0.004]):
			_loft(root, light, [[height - 0.004, 0.0345, 0.0345, 0.0], [height + 0.004, 0.0345, 0.0345, 0.0]], 14 if kind == 0 else 6)
		_loft(root, metal, [[0.022, 0.034, 0.034, 0.0], [0.031, 0.034, 0.034, 0.0]], 14 if kind == 0 else 6)
	else:
		_loft(root, light, [[-0.034, 0.026, 0.026, 0.0], [0.034, 0.026, 0.026, 0.0]], 12)
		for height: float in [-0.044, 0.028]:
			_loft(root, dark, [[height, 0.030, 0.030, 0.0], [height + 0.004, 0.036, 0.036, 0.0], [height + 0.014, 0.036, 0.036, 0.0], [height + 0.018, 0.030, 0.030, 0.0]], 8)
		if kind == 2:
			for i in 4:
				var out := Vector2.from_angle(TAU * i / 4.0) * 0.031
				_part(root, _box(0.010, 0.062, 0.010), metal, Vector3(out.x, 0, out.y)).rotation.y = -TAU * i / 4.0
		else:
			var ring := TorusMesh.new()
			ring.inner_radius = 0.038
			ring.outer_radius = 0.045
			ring.rings = 24
			ring.ring_segments = 6
			_part(root, ring, metal, Vector3.ZERO).rotation = Vector3(0.35, 0, 0.2)
	_loft(root, dark, [[0.038, 0.014, 0.014, 0.0], [0.070, 0.012, 0.012, 0.0], [0.076, 0.016, 0.016, 0.0], [0.084, 0.014, 0.014, 0.0]], 8)
	return root


## The toon material for things without a team.
static func _still(color: Color, metal := 0.0, light_out := 0.0) -> ShaderMaterial:
	var material := toon(color, Color.BLACK, metal, light_out)
	material.set_shader_parameter("edge_strength", 0.0)
	return material


static func _limb(parent: Node3D, material: Material, from: Vector3, to: Vector3, widths: Array) -> void:
	var node := Node3D.new()
	parent.add_child(node)
	var along := (to - from).normalized()
	var side := along.cross(Vector3.RIGHT if absf(along.x) < 0.8 else Vector3.UP).normalized()
	node.transform = Transform3D(Basis(side, along, side.cross(along)), from)
	var length := from.distance_to(to)
	_loft(node, material, [[0.0, widths[0], widths[0], 0.0], [length / 2.0, widths[1], widths[1], 0.0], [length, widths[2], widths[2], 0.0]], 10)


## Smooth skin over ovals: height, half width, half depth, and optionally how
## far forward and to the right.
static func _loft(parent: Node3D, material: Material, rings: Array, sides := 14) -> void:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(0)
	var point := func(ring: Array, i: int) -> Vector3:
		var angle := TAU * i / sides
		return Vector3(cos(angle) * ring[1] + (ring[4] if ring.size() > 4 else 0.0), ring[0], sin(angle) * ring[2] - ring[3])
	for r in rings.size() - 1:
		for i in sides:
			var a: Vector3 = point.call(rings[r], i)
			var b: Vector3 = point.call(rings[r], i + 1)
			var c: Vector3 = point.call(rings[r + 1], i + 1)
			var d: Vector3 = point.call(rings[r + 1], i)
			for corner: Vector3 in [a, b, c, a, c, d]:
				tool.add_vertex(corner)
	tool.set_smooth_group(-1)
	for cap: Array in [[rings[0], false], [rings[-1], true]]:
		for i in range(1, sides - 1):
			var a: Vector3 = point.call(cap[0], 0)
			var b: Vector3 = point.call(cap[0], i)
			var c: Vector3 = point.call(cap[0], i + 1)
			for corner: Vector3 in ([a, b, c] if cap[1] else [a, c, b]):
				tool.add_vertex(corner)
	tool.index()
	tool.generate_normals()
	_part(parent, tool.commit(), material, Vector3.ZERO)


static func _part(parent: Node3D, mesh: Mesh, material: Material, at: Vector3) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.position = at
	parent.add_child(part)
	return part


static func _box(x: float, y: float, z: float) -> BoxMesh:
	var mesh := BoxMesh.new()
	mesh.size = Vector3(x, y, z)
	return mesh


static func _ball(radius: float) -> SphereMesh:
	var mesh := SphereMesh.new()
	mesh.radius = radius
	mesh.height = radius * 2.0
	mesh.radial_segments = 12
	mesh.rings = 6
	return mesh
