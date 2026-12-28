extends Node3D
## Light, sky and everything that nobody can touch: a city far away, and neon
## signs and lamps flat against the walls. The color of the light tells you
## which part of the map you are in.

const WALL_PIECE := preload("res://style/wall_piece.gdshader")
const CITY := preload("res://style/city.gdshader")
const UNIT := 0.0254
const METAL := Color(0.20, 0.21, 0.27)
const PANEL := Color(0.055, 0.06, 0.10)
## East, west, middle, attackers' base, defenders' base.
const NEON: Array[Color] = [Color(1.0, 0.16, 0.50), Color(0.08, 0.92, 0.74), Color(1.0, 0.76, 0.16), Color(0.62, 0.34, 1.0), Color(0.18, 0.50, 1.0)]
## Distance between a sign and the next lamp.
const SPACING := 3.4

@onready var player: Player = $"../Player"

## Portals cut holes in these, see portals.gd.
var wall_materials: Array[ShaderMaterial] = []
var pieces: Node3D
var by_color := {}


func _ready() -> void:
	_build_air()
	_build_skyline()
	player.game_started.connect(_dress_walls)
	# For the start screen.
	_dress_walls.call_deferred()


func _build_air() -> void:
	var sky := Sky.new()
	var painted := ShaderMaterial.new()
	painted.shader = preload("res://style/sky.gdshader")
	sky.sky_material = painted
	sky.process_mode = Sky.PROCESS_MODE_QUALITY
	sky.radiance_size = Sky.RADIANCE_SIZE_32
	var air := Environment.new()
	air.background_mode = Environment.BG_SKY
	air.sky = sky
	air.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	air.ambient_light_color = Color(0.74, 0.75, 0.90)
	air.ambient_light_energy = 0.78
	air.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	air.fog_enabled = true
	air.fog_light_color = Color(0.34, 0.22, 0.46)
	air.fog_density = 0.0022
	air.fog_sky_affect = 0.0
	air.glow_enabled = true
	air.glow_intensity = 0.7
	air.glow_bloom = 0.0
	air.glow_hdr_threshold = 1.0
	$"../Environment".environment = air


func _dress_walls() -> void:
	if pieces:
		pieces.queue_free()
	pieces = Node3D.new()
	add_child(pieces)
	by_color.clear()
	wall_materials.clear()
	var surface: ShaderMaterial = $"../Arena".surface
	surface.set_shader_parameter("neon", NEON)
	surface.set_shader_parameter("has_sites", not player.get_sites().is_empty())
	var boxes: Array = player.get_solid_boxes()
	for box: AABB in boxes:
		if box.size.y < 5.0 or box.end.y < 5.0:
			continue
		var middle := box.get_center()
		for turn in 4:
			var out := Vector3(0, 0, 1).rotated(Vector3.UP, turn * PI / 2).round()
			var along := Vector3(1, 0, 0).rotated(Vector3.UP, turn * PI / 2).round()
			var long := absf(box.size.dot(along))
			var count := floori((long - 0.6) / SPACING)
			for i in count:
				var at := middle + out * absf(box.size.dot(out)) / 2.0 + along * (i - (count - 1) / 2.0) * SPACING
				at.y = 0.0
				var board := (i + turn) % 2 == 0
				if _is_free(boxes, at, out, along, 0.75 if board else 0.6):
					var place := Transform3D(Basis(along, Vector3.UP, out), at)
					if board:
						_sign(place, _area_color(at))
					else:
						_lamp(place, _area_color(at))
	for color: Color in by_color:
		var tool: SurfaceTool = by_color[color]
		var material := ShaderMaterial.new()
		material.shader = WALL_PIECE
		material.set_shader_parameter("color", color)
		material.set_shader_parameter("edge_strength", 0.0)
		material.set_shader_parameter("metal", 0.6 if color == METAL else 0.0)
		material.set_shader_parameter("light_out", 1.25 if color in NEON else 0.0)
		wall_materials.append(material)
		var part := MeshInstance3D.new()
		part.mesh = tool.commit()
		part.material_override = material
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		pieces.add_child(part)


## Room in front of the wall, and wall behind it.
func _is_free(boxes: Array, at: Vector3, out: Vector3, along: Vector3, half: float) -> bool:
	var edge: float = player.get_map_half_size() + 0.1
	if absf(at.x + out.x * 0.5) > edge or absf(at.z + out.z * 0.5) > edge:
		return false
	var space := AABB(at + out * 0.05 - along * half + Vector3.UP * 2.4, Vector3.ZERO).expand(at + out * 0.6 + along * half + Vector3.UP * 5.1)
	return not boxes.any(func(box: AABB) -> bool: return box.intersects(space))


func _area_color(at: Vector3) -> Color:
	if player.get_sites().is_empty():
		return NEON[0 if at.x > 0.0 else 1]
	var x := at.x / UNIT
	var z := at.z / UNIT
	if z > 960.0:
		return NEON[3]
	if z < -968.0:
		return NEON[4]
	return NEON[0 if x > 319.0 else 1 if x < -319.0 else 2]


func _add(color: Color, mesh: Mesh, place: Transform3D) -> void:
	if not by_color.has(color):
		by_color[color] = SurfaceTool.new()
		by_color[color].begin(Mesh.PRIMITIVE_TRIANGLES)
	by_color[color].append_from(mesh, 0, place)


func _box(color: Color, size: Vector3, place: Transform3D, at: Vector3) -> void:
	_add(color, Style._box(size.x, size.y, size.z), place.translated_local(at))


## A dark board with a column of glowing signs in a script of our own.
func _sign(place: Transform3D, color: Color) -> void:
	var luck := RandomNumberGenerator.new()
	luck.seed = hash(place.origin.snapped(Vector3.ONE * 0.1))
	_box(METAL, Vector3(0.94, 2.34, 0.05), place, Vector3(0, 3.78, 0.03))
	_box(PANEL, Vector3(0.86, 2.26, 0.02), place, Vector3(0, 3.78, 0.06))
	_box(color, Vector3(0.03, 2.1, 0.02), place, Vector3(-0.37, 3.78, 0.07))
	for bracket: float in [2.85, 4.7]:
		_box(METAL, Vector3(0.3, 0.06, 0.05), place, Vector3(-0.58, bracket, 0.03))
	for i in 3:
		var middle := Vector3(0.05, 4.46 - i * 0.68, 0.07)
		# Strokes on a grid of three by three points, never fewer than four.
		var rows := [0, 1, 2].filter(func(_row: int) -> bool: return luck.randf() < 0.75)
		if rows.size() < 2:
			rows = [0, 2]
		for row: int in rows:
			_box(color, Vector3(0.46, 0.055, 0.02), place, middle + Vector3(0, (row - 1) * 0.2, 0))
		for column in 3:
			var start := luck.randi_range(0, 1)
			var long := luck.randi_range(1, 2 - start)
			if column == 1 or luck.randf() < 0.7:
				_box(color, Vector3(0.055, 0.2 * long + 0.055, 0.02), place, middle + Vector3((column - 1) * 0.2, (start + long / 2.0 - 1.0) * 0.2, 0))


## A tube of light in a metal rail.
func _lamp(place: Transform3D, color: Color) -> void:
	_box(METAL, Vector3(1.10, 0.13, 0.06), place, Vector3(0, 3.05, 0.03))
	_box(color, Vector3(0.96, 0.045, 0.05), place, Vector3(0, 3.05, 0.08))
	var shine := OmniLight3D.new()
	shine.light_color = color.lerp(Color.WHITE, 0.25)
	shine.light_energy = 1.1
	shine.omni_range = 4.2
	shine.distance_fade_enabled = true
	shine.distance_fade_begin = 35.0
	shine.distance_fade_length = 10.0
	shine.position = place * Vector3(0, 3.0, 0.6)
	pieces.add_child(shine)


func _tower(parent: Node3D, size: Vector3, at: Vector3, far: float, luck: float) -> void:
	var material := ShaderMaterial.new()
	material.shader = CITY
	material.set_shader_parameter("far", far)
	material.set_shader_parameter("luck", luck)
	Style._part(parent, Style._box(size.x, size.y, size.z), material, at + Vector3.UP * size.y / 2.0)


func _bright(color: Color, far: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.disable_fog = true
	material.albedo_color = color.lerp(Color(0.42, 0.20, 0.44), far * 0.6)
	return material


func _build_skyline() -> void:
	var city := Node3D.new()
	add_child(city)
	var luck := RandomNumberGenerator.new()
	luck.seed = 11
	for i in 46:
		var angle := TAU * i / 46.0 + luck.randf_range(-0.05, 0.05)
		var away := luck.randf_range(95.0, 190.0)
		var far := remap(away, 95.0, 190.0, 0.05, 0.42)
		var block := Node3D.new()
		block.position = Vector3(cos(angle), 0, sin(angle)) * away
		block.rotation.y = -angle + PI / 2 + luck.randf_range(-0.4, 0.4)
		city.add_child(block)
		var wide := luck.randf_range(10.0, 20.0)
		var deep := luck.randf_range(10.0, 16.0)
		var high := luck.randf_range(26.0, 74.0)
		_tower(block, Vector3(wide, high, deep), Vector3.ZERO, far, luck.randf())
		var neon := _bright(NEON[luck.randi() % NEON.size()], far)
		match i % 4:
			0:
				# A setback with a mast.
				_tower(block, Vector3(wide * 0.6, high * 0.3, deep * 0.6), Vector3(0, high, 0), far, luck.randf())
				Style._part(block, Style._box(0.5, high * 0.4, 0.5), _bright(Color(0.16, 0.14, 0.26), far), Vector3(0, high * 1.4, 0))
				Style._part(block, Style._box(1.0, 1.0, 1.0), _bright(Color(1.0, 0.2, 0.2), 0.0), Vector3(0, high * 1.6, 0))
			1:
				# Light along both edges.
				for side: float in [-0.5, 0.5]:
					Style._part(block, Style._box(0.5, high * 0.9, 0.5), neon, Vector3(side * wide, high * 0.52, -deep / 2))
			2:
				# A tall board facing the map.
				Style._part(block, Style._box(wide * 0.36, high * 0.42, 0.6), _bright(Color(0.07, 0.07, 0.14), far), Vector3(wide * 0.18, high * 0.72, -deep / 2 - 0.4))
				for row in 5:
					for column in 3:
						if luck.randf() < 0.7:
							Style._part(block, Style._box(wide * 0.08, high * 0.05, 0.4), neon, Vector3(wide * (0.08 + 0.10 * column), high * (0.56 + 0.08 * row), -deep / 2 - 0.8))
			3:
				Style._part(block, Style._box(wide * 1.02, 0.7, deep * 1.02), neon, Vector3(0, high * 0.94, 0))
	# The tallest tower with its rings of light, a landmark to call directions
	# by. It is in the north, behind the defenders.
	var spire := Node3D.new()
	spire.position = Vector3(52, 0, -165)
	spire.rotation.y = 0.5
	city.add_child(spire)
	_tower(spire, Vector3(22, 78, 22), Vector3.ZERO, 0.12, 0.3)
	_tower(spire, Vector3(15, 40, 15), Vector3(0, 78, 0), 0.10, 0.6)
	Style._loft(spire, _bright(Color(0.12, 0.13, 0.24), 0.1), [[118.0, 5.0, 5.0, 0.0], [150.0, 0.4, 0.4, 0.0]], 6)
	var cyan := _bright(Color(0.35, 0.95, 1.0), 0.0)
	for part: Array in [[88.0, 17.0], [100.0, 21.0], [112.0, 15.0]]:
		var ring := TorusMesh.new()
		ring.inner_radius = part[1] - 0.9
		ring.outer_radius = part[1]
		ring.rings = 48
		ring.ring_segments = 6
		Style._part(spire, ring, cyan, Vector3(0, part[0], 0)).rotation = Vector3(0.12, 0, 0.08)
	for part: MeshInstance3D in city.find_children("*", "MeshInstance3D", true, false):
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
