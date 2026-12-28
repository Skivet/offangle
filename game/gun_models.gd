class_name GunModels
## Our own guns, built from side profiles. They point along -Z, and the line of
## sight is at the height `SIGHT` above the origin.

const RIFLE := 0
const SMG := 1
const MARKSMAN := 2
const PISTOL := 3
const SIGHT := 0.066
const SCOPE_SIGHT := 0.088

## Materials by name, in the order they are used below.
const COLORS := {
	"steel": Color(0.15, 0.16, 0.18), "dark": Color(0.075, 0.08, 0.09),
	"sand": Color(0.52, 0.43, 0.31), "green": Color(0.23, 0.28, 0.2),
	"grey": Color(0.3, 0.32, 0.35), "accent": Color(0.9, 0.42, 0.12),
	"glass": Color(0.25, 0.35, 0.6),
}
const ROUGHNESS := {"steel": 0.35, "glass": 0.08, "accent": 0.6}


## The model with the nodes "Magazine", "Stock", "Slide" (pistol only) and
## "Muzzle".
## `material` turns a color and a roughness into a material.
static func build(gun: int, material: Callable) -> Node3D:
	var model := Node3D.new()
	var body := Builder.new()
	var magazine := Builder.new()
	var stock := Builder.new()
	var slide := Builder.new()
	var muzzle := 0.0
	match gun:
		RIFLE:
			muzzle = _rifle(body, magazine, stock)
		SMG:
			muzzle = _smg(body, magazine, stock)
		MARKSMAN:
			muzzle = _marksman(body, magazine)
		_:
			muzzle = _pistol(body, magazine, slide)
	body.finish(model, "Body", material)
	magazine.finish(model, "Magazine", material)
	stock.finish(model, "Stock", material)
	slide.finish(model, "Slide", material)
	var end := Node3D.new()
	end.name = "Muzzle"
	end.position = Vector3(0, 0.008, muzzle)
	model.add_child(end)
	return model


static func _rifle(b: Builder, m: Builder, s: Builder) -> float:
	b.side("steel", [0.13, -0.004, 0.135, 0.03, 0.12, 0.038, -0.2, 0.038, -0.2, -0.004], 0.042)
	b.side("steel", [0.125, -0.004, 0.12, -0.03, 0.03, -0.036, -0.02, -0.052, -0.095, -0.052, -0.105, -0.004], 0.034)
	b.side("sand", [-0.2, 0.036, -0.2, -0.02, -0.24, -0.026, -0.43, -0.018, -0.455, -0.004, -0.455, 0.032], 0.05, 0.008)
	for i in 5:
		for side in [-1.0, 1.0]:
			b.box("dark", Vector3(0.003, 0.012, 0.026), Vector3(side * 0.0245, 0.01, -0.25 - i * 0.04))
	_rail(b, 0.11, -0.44, 0.038)
	# Ejection port, charging handle and selector.
	b.box("dark", Vector3(0.003, 0.018, 0.06), Vector3(0.0205, 0.016, -0.06))
	b.box("dark", Vector3(0.03, 0.008, 0.02), Vector3(0, 0.03, 0.137))
	b.box("accent", Vector3(0.003, 0.004, 0.014), Vector3(-0.0185, -0.012, 0.06))
	b.tube("steel", 0.0085, -0.45, -0.6, 0.008)
	b.tube("dark", 0.0135, -0.59, -0.655, 0.008)
	for i in 3:
		b.box("steel", Vector3(0.029, 0.004, 0.006), Vector3(0, 0.008, -0.605 - i * 0.016))
	s.tube("steel", 0.013, 0.13, 0.2, 0.012)
	s.side("sand", [0.17, 0.03, 0.34, 0.03, 0.355, 0.022, 0.355, -0.095, 0.335, -0.1, 0.3, -0.05, 0.22, -0.014, 0.17, -0.01], 0.036, 0.007)
	s.box("dark", Vector3(0.034, 0.12, 0.014), Vector3(0, -0.035, 0.36))
	_grip(b, "dark", 0.085, -0.03)
	_trigger(b, 0.045, -0.034)
	_posts(b, 0.05, -0.41, 0.046)
	m.side("dark", [-0.028, -0.045, -0.09, -0.045, -0.1, -0.1, -0.125, -0.165, -0.15, -0.205, -0.095, -0.228, -0.066, -0.18, -0.042, -0.115], 0.025, 0.004)
	return -0.66


static func _smg(b: Builder, m: Builder, s: Builder) -> float:
	b.side("grey", [0.1, -0.008, 0.105, 0.028, 0.09, 0.038, -0.21, 0.038, -0.225, 0.028, -0.225, -0.006], 0.042, 0.007)
	b.side("dark", [0.1, -0.006, 0.09, -0.034, 0.0, -0.038, -0.03, -0.055, -0.085, -0.055, -0.09, -0.024, -0.2, -0.02, -0.215, -0.004], 0.036, 0.005)
	_rail(b, 0.08, -0.2, 0.038)
	b.box("dark", Vector3(0.003, 0.014, 0.05), Vector3(0.0205, 0.018, -0.04))
	b.box("accent", Vector3(0.012, 0.008, 0.016), Vector3(-0.025, 0.024, -0.15))
	b.tube("dark", 0.017, -0.22, -0.32, 0.008)
	b.tube("steel", 0.0075, -0.31, -0.335, 0.008)
	# A hand stop, and a thin folding stock.
	b.side("dark", [-0.155, -0.02, -0.19, -0.018, -0.2, -0.062, -0.182, -0.066], 0.026, 0.005)
	for side in [-1.0, 1.0]:
		s.box("steel", Vector3(0.006, 0.008, 0.2), Vector3(side * 0.014, 0.018, 0.2))
	s.box("steel", Vector3(0.034, 0.01, 0.01), Vector3(0, 0.018, 0.3))
	s.side("dark", [0.295, 0.028, 0.31, 0.028, 0.312, -0.075, 0.298, -0.078], 0.034, 0.004)
	_grip(b, "dark", 0.075, -0.03)
	_trigger(b, 0.035, -0.034)
	_posts(b, 0.05, -0.18, 0.046)
	m.side("dark", [-0.036, -0.05, -0.08, -0.05, -0.092, -0.215, -0.05, -0.222], 0.024, 0.004)
	return -0.34


static func _marksman(b: Builder, m: Builder) -> float:
	b.side("steel", [0.13, -0.008, 0.135, 0.03, 0.12, 0.04, -0.2, 0.04, -0.21, -0.008], 0.042)
	b.side("green", [0.13, -0.002, 0.125, -0.034, 0.03, -0.038, -0.02, -0.05, -0.1, -0.05, -0.12, -0.034, -0.44, -0.024, -0.47, -0.006, -0.47, 0.012, -0.2, 0.014, -0.2, -0.002], 0.05, 0.008)
	b.tube("steel", 0.0125, -0.2, -0.5, 0.022)
	b.tube("steel", 0.0095, -0.5, -0.74, 0.022)
	b.tube("dark", 0.016, -0.73, -0.81, 0.022)
	for i in 3:
		b.box("steel", Vector3(0.034, 0.005, 0.008), Vector3(0, 0.022, -0.745 - i * 0.02))
	# A stock with a hole for the thumb and a cheek rest.
	b.side("green", [0.12, 0.024, 0.2, 0.022, 0.23, 0.032, 0.37, 0.032, 0.38, 0.022, 0.38, -0.1, 0.355, -0.105, 0.3, -0.075, 0.24, -0.012, 0.12, -0.012], 0.038, 0.007)
	b.side("dark", [0.235, 0.034, 0.34, 0.034, 0.335, 0.05, 0.245, 0.05], 0.03, 0.005)
	b.box("dark", Vector3(0.036, 0.125, 0.014), Vector3(0, -0.038, 0.385))
	_grip(b, "green", 0.09, -0.032)
	_trigger(b, 0.045, -0.034)
	b.box("dark", Vector3(0.028, 0.008, 0.012), Vector3(0.03, 0.022, 0.05))
	# The scope: tube, both bells, turrets and mounts.
	_rail(b, 0.1, -0.16, 0.04)
	b.tube("dark", 0.0145, 0.1, -0.16, SCOPE_SIGHT)
	b.tube("dark", 0.0195, 0.15, 0.085, SCOPE_SIGHT)
	b.tube("dark", 0.024, -0.15, -0.235, SCOPE_SIGHT)
	b.tube("glass", 0.021, -0.232, -0.2365, SCOPE_SIGHT)
	b.box("dark", Vector3(0.02, 0.024, 0.024), Vector3(0, SCOPE_SIGHT + 0.018, -0.03))
	b.box("dark", Vector3(0.024, 0.02, 0.024), Vector3(0.018, SCOPE_SIGHT, -0.03))
	for z in [0.05, -0.11]:
		b.box("steel", Vector3(0.022, 0.034, 0.02), Vector3(0, 0.06, z))
	m.side("dark", [-0.022, -0.045, -0.095, -0.045, -0.1, -0.105, -0.03, -0.112], 0.026, 0.004)
	return -0.815


static func _pistol(b: Builder, m: Builder, s: Builder) -> float:
	b.side("dark", [0.075, 0.012, 0.08, -0.002, 0.06, -0.018, 0.02, -0.02, -0.02, -0.018, -0.115, -0.014, -0.12, 0.012], 0.027, 0.004)
	b.side("dark", [0.07, -0.01, 0.018, -0.016, 0.04, -0.125, 0.095, -0.12], 0.03, 0.007)
	b.box("accent", Vector3(0.0285, 0.003, 0.01), Vector3(0, -0.004, 0.04))
	_trigger(b, 0.01, -0.014)
	m.side("steel", [0.04, -0.122, 0.095, -0.118, 0.098, -0.132, 0.04, -0.137], 0.026, 0.003)
	s.side("steel", [0.08, 0.014, 0.082, 0.04, 0.07, 0.048, -0.112, 0.048, -0.122, 0.036, -0.122, 0.014], 0.028, 0.005)
	s.tube("dark", 0.0065, -0.115, -0.128, 0.03)
	for i in 5:
		for side in [-1.0, 1.0]:
			s.box("dark", Vector3(0.002, 0.024, 0.003), Vector3(side * 0.0138, 0.03, 0.068 - i * 0.007))
	s.box("dark", Vector3(0.003, 0.012, 0.034), Vector3(0.0128, 0.038, -0.03))
	for side in [-1.0, 1.0]:
		s.box("dark", Vector3(0.005, SIGHT - 0.046, 0.008), Vector3(side * 0.0065, (SIGHT + 0.046) / 2.0, 0.062))
	s.box("accent", Vector3(0.0035, SIGHT - 0.046, 0.006), Vector3(0, (SIGHT + 0.046) / 2.0, -0.105))
	return -0.13


static func _grip(b: Builder, color: String, z: float, y: float) -> void:
	b.side(color, [z, y, z - 0.042, y - 0.004, z - 0.022, y - 0.1, z + 0.028, y - 0.094], 0.03, 0.007)


static func _trigger(b: Builder, z: float, y: float) -> void:
	b.box("steel", Vector3(0.006, 0.003, 0.05), Vector3(0, y - 0.03, z - 0.022))
	b.box("steel", Vector3(0.006, 0.03, 0.003), Vector3(0, y - 0.015, z - 0.047))
	b.box("dark", Vector3(0.005, 0.02, 0.004), Vector3(0, y - 0.01, z - 0.015))


static func _rail(b: Builder, back: float, front: float, y: float) -> void:
	b.box("dark", Vector3(0.018, 0.004, back - front), Vector3(0, y + 0.001, (back + front) / 2.0))
	var z := back - 0.006
	while z > front:
		b.box("dark", Vector3(0.02, 0.004, 0.006), Vector3(0, y + 0.005, z))
		z -= 0.012


## A notch at the back and a post at the front, standing on `y`.
static func _posts(b: Builder, back: float, front: float, y: float) -> void:
	var middle := (SIGHT + y) / 2.0
	var height := SIGHT - y
	for side in [-1.0, 1.0]:
		b.box("dark", Vector3(0.004, height, 0.008), Vector3(side * 0.012, middle, back))
	b.box("dark", Vector3(0.028, 0.005, 0.014), Vector3(0, y + 0.001, back))
	b.box("dark", Vector3(0.004, height, 0.006), Vector3(0, middle, front))


## Collects shapes and makes one mesh per material out of them.
class Builder:
	var tools := {}

	func _tool(color: String) -> SurfaceTool:
		if not tools.has(color):
			var tool := SurfaceTool.new()
			tool.begin(Mesh.PRIMITIVE_TRIANGLES)
			tool.set_smooth_group(-1)
			tools[color] = tool
		return tools[color]

	func _quad(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, d: Vector3) -> void:
		for point: Vector3 in [a, b, c, a, c, d]:
			tool.add_vertex(point)

	func box(color: String, size: Vector3, at: Vector3) -> void:
		var h := size / 2.0
		side(color, [at.z + h.z, at.y - h.y, at.z + h.z, at.y + h.y, at.z - h.z, at.y + h.y, at.z - h.z, at.y - h.y], size.x, 0.0, at.x)

	## A plate with the outline given as z, y, z, y, ... seen from the side, and
	## edges cut off by `bevel`.
	func side(color: String, outline: Array, width: float, bevel := 0.003, x := 0.0) -> void:
		var points := PackedVector2Array()
		for i in outline.size() / 2:
			points.append(Vector2(outline[i * 2], outline[i * 2 + 1]))
		if Geometry2D.is_polygon_clockwise(points):
			points.reverse()
		var count := points.size()
		var inner := PackedVector2Array()
		for i in count:
			var back := (points[i] - points[(i + count - 1) % count]).normalized()
			var ahead := (points[(i + 1) % count] - points[i]).normalized()
			var inwards := Vector2(-back.y - ahead.y, back.x + ahead.x).normalized()
			inner.append(points[i] + inwards * bevel / maxf(inwards.dot(Vector2(-ahead.y, ahead.x)), 0.4))
		var tool := _tool(color)
		var spot := func(p: Vector2, side_x: float) -> Vector3: return Vector3(x + side_x, p.y, p.x)
		var half := width / 2.0
		var triangles := Geometry2D.triangulate_polygon(inner)
		for sign: float in [1.0, -1.0]:
			for i in triangles.size() / 3:
				var corners := [inner[triangles[i * 3]], inner[triangles[i * 3 + 1]], inner[triangles[i * 3 + 2]]]
				_facing(tool, spot.call(corners[0], half * sign), spot.call(corners[1], half * sign), spot.call(corners[2], half * sign), Vector3(sign, 0, 0))
		for i in count:
			var j := (i + 1) % count
			var out := points[j] - points[i]
			var away := Vector3(0, -out.x, out.y).normalized()
			var rim := half - bevel
			_facing(tool, spot.call(points[i], rim), spot.call(points[j], rim), spot.call(points[j], -rim), away)
			_facing(tool, spot.call(points[i], rim), spot.call(points[j], -rim), spot.call(points[i], -rim), away)
			if bevel > 0.0:
				for sign: float in [1.0, -1.0]:
					var slanted := away + Vector3(sign, 0, 0)
					_facing(tool, spot.call(points[i], rim * sign), spot.call(points[j], rim * sign), spot.call(inner[j], half * sign), slanted)
					_facing(tool, spot.call(points[i], rim * sign), spot.call(inner[j], half * sign), spot.call(inner[i], half * sign), slanted)

	## Adds a triangle so that it is seen from the side that `out` points to.
	func _facing(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, out: Vector3) -> void:
		# Front faces are clockwise.
		var turned := (c - a).cross(b - a).dot(out) < 0.0
		for point: Vector3 in ([a, c, b] if turned else [a, b, c]):
			tool.add_vertex(point)

	func tube(color: String, radius: float, back: float, front: float, y: float) -> void:
		var tool := _tool(color)
		var sides := 14
		for i in sides:
			var a := Vector2.from_angle(TAU * i / sides) * radius
			var b := Vector2.from_angle(TAU * (i + 1) / sides) * radius
			var out := Vector3(a.x + b.x, a.y + b.y, 0)
			var lift := Vector3(0, y, 0)
			var near_a := Vector3(a.x, a.y, back) + lift
			var near_b := Vector3(b.x, b.y, back) + lift
			var far_a := Vector3(a.x, a.y, front) + lift
			var far_b := Vector3(b.x, b.y, front) + lift
			_facing(tool, near_a, near_b, far_b, out)
			_facing(tool, near_a, far_b, far_a, out)
			_facing(tool, Vector3(0, y, back), near_a, near_b, Vector3(0, 0, 1))
			_facing(tool, Vector3(0, y, front), far_a, far_b, Vector3(0, 0, -1))

	func finish(parent: Node3D, title: String, material: Callable) -> void:
		var node := Node3D.new()
		node.name = title
		parent.add_child(node)
		for color: String in tools:
			var tool: SurfaceTool = tools[color]
			tool.generate_normals()
			var part := MeshInstance3D.new()
			part.mesh = tool.commit()
			part.material_override = material.call(COLORS[color], ROUGHNESS.get(color, 0.75))
			node.add_child(part)
