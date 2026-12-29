extends Node3D
## Light, sky and everything that nobody can touch: a city far away, and neon
## signs and lamps flat against the walls. The color of the light tells you
## which part of the map you are in.

const WALL_PIECE := preload("res://style/wall_piece.gdshader")
const HALO := preload("res://style/halo.gdshader")
const BILLBOARD := preload("res://style/billboard.gdshader")
const CITY := preload("res://style/city.gdshader")
const UNIT := 0.0254
const METAL := Color(0.20, 0.21, 0.27)
const PANEL := Color(0.055, 0.06, 0.10)
## East, west, middle, attackers' base, defenders' base.
const NEON: Array[Color] = [Color(1.0, 0.16, 0.50), Color(0.08, 0.92, 0.74), Color(1.0, 0.76, 0.16), Color(0.62, 0.34, 1.0), Color(0.18, 0.50, 1.0)]
const DARK := Color(0.10, 0.105, 0.14)
const LEAF: Array[Color] = [Color(0.13, 0.30, 0.16), Color(0.22, 0.42, 0.20)]
const LANTERN: Array[Color] = [Color(1.0, 0.52, 0.18), Color(1.0, 0.30, 0.22)]
## What gives light, and how much.
const RED := Color(1.0, 0.12, 0.10)
## What can be painted or built into a bay of wall, see draw_front() in
## world.gdshader.
enum { NOTHING, SHUTTER, SHOP, DOOR, POSTERS, MURAL }
## Distance between a sign and the next lamp, and the width of a bay.
const SPACING := 3.4
## As in world.gdshader.
const MAX_MIRRORED := 96
const MAX_RAMPS := 12
const MAX_GROUPS := 32
const GROUP_SIZE := 6

@onready var player: Player = $"../Player"

## What the pieces are made of. Godot reads a shape back from the graphics card,
## which takes long while the card is busy, so each is only read once.
var box_shape := BoxMesh.new().get_mesh_arrays()
var quad_shape := QuadMesh.new().get_mesh_arrays()
var lantern_shape := Style._ball(0.13).get_mesh_arrays()
var tank_shape := _cylinder(0.95, 0.95, 1.7)
var lid_shape := _cylinder(0.1, 1.05, 0.45)

## Portals cut holes in these, see portals.gd.
var wall_materials: Array[ShaderMaterial] = []
var pieces: Node3D
var by_color := {}
var halos := {}
var air: Environment


func _ready() -> void:
	_build_air()
	_build_skyline()
	$"../Arena".surface.set_shader_parameter("dust", _dust())
	player.game_started.connect(_dress_walls)
	Settings.changed.connect(_apply_quality)
	_apply_quality()
	# For the start screen.
	_dress_walls.call_deferred()


func _build_air() -> void:
	var sky := Sky.new()
	var painted := ShaderMaterial.new()
	painted.shader = preload("res://style/sky.gdshader")
	sky.sky_material = painted
	sky.process_mode = Sky.PROCESS_MODE_QUALITY
	sky.radiance_size = Sky.RADIANCE_SIZE_32
	air = Environment.new()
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
	air.adjustment_enabled = true
	air.adjustment_contrast = 1.06
	air.adjustment_saturation = 1.12
	air.ssao_radius = 0.9
	air.ssao_intensity = 2.2
	air.ssao_power = 1.4
	# Painted shadows: a little of it also shows in the light.
	air.ssao_light_affect = 0.25
	$"../Environment".environment = air


## What the video settings change. Brightness, haze and who casts a shadow stay
## the same, so that no setting helps to see others.
func _apply_quality() -> void:
	var values := Settings.values
	air.glow_enabled = values.glow
	air.ssao_enabled = values.shading > 0
	RenderingServer.environment_set_ssao_quality(
			RenderingServer.ENV_SSAO_QUALITY_LOW if values.shading < 2 else RenderingServer.ENV_SSAO_QUALITY_MEDIUM,
			true, 0.5, 2, 40.0, 90.0)
	RenderingServer.directional_shadow_atlas_set_size([2048, 4096, 4096, 4096][values.shadows], true)
	RenderingServer.directional_soft_shadow_filter_set_quality([
			RenderingServer.SHADOW_QUALITY_SOFT_VERY_LOW, RenderingServer.SHADOW_QUALITY_SOFT_LOW,
			RenderingServer.SHADOW_QUALITY_SOFT_MEDIUM, RenderingServer.SHADOW_QUALITY_SOFT_HIGH][values.shadows])
	var surface: ShaderMaterial = $"../Arena".surface
	surface.set_shader_parameter("detail", values.detail)
	surface.set_shader_parameter("reflections", values.reflections)


## Random numbers, for everything irregular on the walls and the ground.
func _dust() -> ImageTexture:
	var luck := RandomNumberGenerator.new()
	luck.seed = 5
	var grains := PackedByteArray()
	grains.resize(256 * 256)
	for i in grains.size():
		grains[i] = luck.randi() & 255
	return ImageTexture.create_from_image(Image.create_from_data(256, 256, false, Image.FORMAT_R8, grains))


func _dress_walls() -> void:
	if pieces:
		pieces.queue_free()
	pieces = Node3D.new()
	add_child(pieces)
	by_color.clear()
	halos.clear()
	wall_materials.clear()
	var surface: ShaderMaterial = $"../Arena".surface
	surface.set_shader_parameter("neon", NEON)
	surface.set_shader_parameter("has_sites", not player.get_sites().is_empty())
	var boxes: Array = player.get_solid_boxes()
	_give_mirror(surface, boxes)
	var fronts := Image.create(24, boxes.size() * 4, false, Image.FORMAT_RG8)
	var luck := RandomNumberGenerator.new()
	luck.seed = 23
	for number in boxes.size():
		var box: AABB = boxes[number]
		if box.size.y < 5.0 or box.end.y < 5.0:
			continue
		var middle := box.get_center()
		for turn in 4:
			var out := Vector3(0, 0, 1).rotated(Vector3.UP, turn * PI / 2).round()
			var along := Vector3(1, 0, 0).rotated(Vector3.UP, turn * PI / 2).round()
			var long := absf(box.size.dot(along))
			var count := floori((long - 0.6) / SPACING)
			var last := NOTHING
			for i in count:
				var at := middle + out * absf(box.size.dot(out)) / 2.0 + along * (i - (count - 1) / 2.0) * SPACING
				at.y = 0.0
				var color := _area_color(at)
				var place := Transform3D(Basis(along, Vector3.UP, out), at)
				var board := (i + turn) % 2 == 0
				if _is_free(boxes, at, out, along, 0.75 if board else 0.6):
					if board:
						_sign(place, color)
					else:
						_lamp(place, color)
				if i < 24 and _is_free(boxes, at, out, along, 1.6, 0.05, 2.5):
					var front := _pick_front(luck, last)
					last = front
					fronts.set_pixel(i, number * 4 + turn, Color8(front, luck.randi_range(0, 255), 0))
					if front == SHOP:
						_awning(place, color)
				# Between this bay and the next.
				var next := place.translated_local(Vector3(SPACING / 2.0, 0, 0))
				if i < count - 1 and _is_free(boxes, next.origin, out, along, 0.5):
					match luck.randi_range(0, 5):
						0, 1:
							_cooler(next, box.end.y)
						2, 3:
							_vines(next, box.end.y, luck)
				if turn < 2 and i % 2 == 1:
					_cable(boxes, place, luck)
		if minf(box.size.x, box.size.z) > 5.0:
			_roof(box, luck)
		elif box.size.y > 12.0:
			_billboards(box, luck)
	_light_depths(boxes)
	surface.set_shader_parameter("fronts", ImageTexture.create_from_image(fronts))
	for color: Color in by_color:
		var material := ShaderMaterial.new()
		material.shader = WALL_PIECE
		material.set_shader_parameter("color", color)
		material.set_shader_parameter("edge_strength", 0.0)
		material.set_shader_parameter("metal", 0.6 if color == METAL else 0.0)
		material.set_shader_parameter("light_out", 1.25 if color in NEON or color in LANTERN or color == RED else 0.0)
		wall_materials.append(material)
		var part := MeshInstance3D.new()
		part.mesh = by_color[color].finish()
		part.material_override = material
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		pieces.add_child(part)
	for color: Color in halos:
		var material := ShaderMaterial.new()
		material.shader = HALO
		material.set_shader_parameter("color", color)
		wall_materials.append(material)
		var part := MeshInstance3D.new()
		part.mesh = halos[color].finish()
		part.material_override = material
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		pieces.add_child(part)


## The floor mirrors the map by tracing rays against these boxes. Ramps come
## last, with the plane that cuts them.
func _give_mirror(surface: ShaderMaterial, boxes: Array) -> void:
	var looks: PackedColorArray = player.get_box_looks()
	var slopes: PackedVector4Array = player.get_box_slopes()
	var low := PackedVector4Array()
	var high := PackedVector4Array()
	var cuts := PackedVector4Array()
	# The floor doesn't mirror itself, but a pit mirrors its walls.
	var bottom := _bottom(boxes)
	var seen := range(boxes.size()).filter(func(i: int) -> bool: return boxes[i].end.y >= bottom + 0.1)
	var ramps := seen.filter(func(i: int) -> bool: return slopes[i] != Vector4.ZERO).slice(0, MAX_RAMPS)
	var others := seen.filter(func(i: int) -> bool: return slopes[i] == Vector4.ZERO).slice(0, MAX_MIRRORED - ramps.size())
	var groups: Array[Array] = []
	_group(boxes, others, groups)
	var group_low := PackedVector4Array()
	var group_high := PackedVector4Array()
	for group in groups + [ramps]:
		var around: AABB = boxes[group[0]] if group else AABB()
		var first := low.size()
		for i: int in group:
			var box: AABB = boxes[i]
			around = around.merge(box)
			low.append(Vector4(box.position.x, box.position.y, box.position.z, looks[i].r * 4.0))
			high.append(Vector4(box.end.x, box.end.y, box.end.z, looks[i].g))
			if slopes[i] != Vector4.ZERO:
				cuts.append(slopes[i])
		group_low.append(Vector4(around.position.x, around.position.y, around.position.z, first))
		group_high.append(Vector4(around.end.x, around.end.y, around.end.z, low.size()))
	surface.set_shader_parameter("group_count", groups.size())
	group_low.resize(MAX_GROUPS)
	group_high.resize(MAX_GROUPS)
	surface.set_shader_parameter("group_low", group_low)
	surface.set_shader_parameter("group_high", group_high)
	surface.set_shader_parameter("box_count", low.size() - cuts.size())
	surface.set_shader_parameter("ramp_count", cuts.size())
	low.resize(MAX_MIRRORED)
	high.resize(MAX_MIRRORED)
	cuts.resize(MAX_RAMPS)
	surface.set_shader_parameter("box_low", low)
	surface.set_shader_parameter("box_high", high)
	surface.set_shader_parameter("ramp_slope", cuts)


## Halves the boxes where they are spread the most until each group is small.
func _group(boxes: Array, which: Array, groups: Array[Array]) -> void:
	if which.size() <= GROUP_SIZE:
		if which:
			groups.append(which)
		return
	var centers := AABB(boxes[which[0]].get_center(), Vector3.ZERO)
	for i: int in which:
		centers = centers.expand(boxes[i].get_center())
	var axis := centers.get_longest_axis_index()
	which.sort_custom(func(a: int, b: int) -> bool: return boxes[a].get_center()[axis] < boxes[b].get_center()[axis])
	var half := which.size() / 2
	_group(boxes, which.slice(0, half), groups)
	_group(boxes, which.slice(half), groups)


## The height of the lowest floor. The street is at 0.
func _bottom(boxes: Array) -> float:
	return boxes.reduce(func(low: float, box: AABB) -> float: return minf(low, box.end.y), 0.0)


## Lamps below the street, lower than elsewhere because of the ceiling.
func _light_depths(boxes: Array) -> void:
	var bottom := _bottom(boxes)
	if bottom > -2.5:
		return
	for box: AABB in boxes:
		if box.position.y > bottom + 0.1 or box.end.y < bottom + 2.5:
			continue
		var middle := box.get_center()
		for turn in 4:
			var out := Vector3(0, 0, 1).rotated(Vector3.UP, turn * PI / 2).round()
			var along := Vector3(1, 0, 0).rotated(Vector3.UP, turn * PI / 2).round()
			var count := floori((absf(box.size.dot(along)) - 0.6) / SPACING)
			# Each lamp costs time to draw, so there are only as many as it takes.
			for i in range(count / 2 % 4, count, 4):
				var at := middle + out * absf(box.size.dot(out)) / 2.0 + along * (i - (count - 1) / 2.0) * SPACING
				at.y = bottom
				if _is_free(boxes, at, out, along, 0.6, 1.9, 2.5):
					_lamp(Transform3D(Basis(along, Vector3.UP, out), at), _area_color(at), 2.2)


## Room in front of the wall, and wall behind it.
func _is_free(boxes: Array, at: Vector3, out: Vector3, along: Vector3, half: float, from := 2.4, to := 5.1) -> bool:
	var edge: float = player.get_map_half_size() + 0.1
	if absf(at.x + out.x * 0.5) > edge or absf(at.z + out.z * 0.5) > edge:
		return false
	var space := AABB(at + out * 0.05 - along * half + Vector3.UP * from, Vector3.ZERO).expand(at + out * 0.6 + along * half + Vector3.UP * to)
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


func _add(color: Color, shape: Array, place: Transform3D, size := Vector3.ONE) -> void:
	if not by_color.has(color):
		by_color[color] = Pile.new()
	by_color[color].add(shape, place, size)


func _box(color: Color, size: Vector3, place: Transform3D, at: Vector3) -> void:
	_add(color, box_shape, place.translated_local(at), size)


static func _cylinder(top: float, bottom: float, height: float) -> Array:
	var mesh := CylinderMesh.new()
	mesh.top_radius = top
	mesh.bottom_radius = bottom
	mesh.height = height
	mesh.radial_segments = 14
	mesh.rings = 1
	return mesh.get_mesh_arrays()


func _pick_front(luck: RandomNumberGenerator, last: int) -> int:
	var options := [NOTHING, SHUTTER, SHUTTER, SHOP, SHOP, DOOR, DOOR, POSTERS, POSTERS, MURAL]
	var front: int = options[luck.randi() % options.size()]
	return NOTHING if front == last else front


## A cloth over a shop, above everyone's heads.
func _awning(place: Transform3D, color: Color) -> void:
	var tilted := place.translated_local(Vector3(0, 2.52, 0.24)).rotated_local(Vector3.RIGHT, 0.42)
	for i in 7:
		var stripe := color.lerp(Color(0.16, 0.16, 0.20), 0.62) if i % 2 == 0 else Color(0.62, 0.60, 0.60)
		_box(stripe, Vector3(0.40, 0.025, 0.52), tilted, Vector3((i - 3) * 0.40, 0, 0))
		_box(stripe, Vector3(0.40, 0.10, 0.02), tilted, Vector3((i - 3) * 0.40, -0.05, 0.26))


## An air conditioner with its pipe up to the roof.
func _cooler(place: Transform3D, top: float) -> void:
	_box(METAL, Vector3(0.84, 0.56, 0.32), place, Vector3(0, 3.7, 0.17))
	_box(DARK, Vector3(0.46, 0.46, 0.02), place, Vector3(-0.13, 3.7, 0.335))
	for i in 4:
		_box(METAL, Vector3(0.44, 0.02, 0.02), place, Vector3(-0.13, 3.54 + i * 0.105, 0.35))
	for side: float in [-0.3, 0.3]:
		_box(DARK, Vector3(0.05, 0.05, 0.34), place, Vector3(side, 3.39, 0.17))
	var long := minf(top, 5.7) - 3.98
	_box(DARK, Vector3(0.06, long, 0.06), place, Vector3(0.3, 3.98 + long / 2.0, 0.05))


## Plants that hang down from the roof.
func _vines(place: Transform3D, top: float, luck: RandomNumberGenerator) -> void:
	top = minf(top, 6.4)
	for strand in 7:
		var x := (strand - 3) * 0.20 + luck.randf_range(-0.07, 0.07)
		var long := luck.randf_range(0.7, minf(top - 2.6, 3.0)) * (1.0 - absf(strand - 3) * 0.14)
		for i in int(long / 0.09):
			var spot := place.translated_local(Vector3(x + 0.05 * sin(i * 0.7), top - i * 0.09, luck.randf_range(0.03, 0.12)))
			spot = spot.rotated_local(Vector3.FORWARD, luck.randf_range(-1.0, 1.0)).rotated_local(Vector3.RIGHT, luck.randf_range(-0.9, 0.1))
			_add(LEAF[luck.randi() % 2], quad_shape, spot, Vector3(0.16, 0.13, 1.0))


## A cable to the wall across the street, with lanterns.
func _cable(boxes: Array, place: Transform3D, luck: RandomNumberGenerator) -> void:
	var from := place * Vector3(0, 5.25, 0.02)
	var out := place.basis.z
	var across := INF
	for box: AABB in boxes:
		var hit: Variant = box.intersects_ray(from, out)
		if box.end.y > 5.5 and hit != null:
			across = minf(across, from.distance_to(hit))
	if across < 3.0 or across > 17.0 or luck.randf() < 0.35:
		return
	var parts := maxi(int(across / 1.1), 4)
	var sag := 0.045 * across
	var before := from
	var color: Color = LANTERN[luck.randi() % 2]
	for i in range(1, parts + 1):
		var t := float(i) / parts
		var next := from + out * across * t + Vector3.DOWN * sag * 4.0 * t * (1.0 - t)
		var piece := Transform3D(Basis.looking_at(next - before), (before + next) / 2.0)
		_add(DARK, box_shape, piece, Vector3(0.025, 0.025, before.distance_to(next)))
		if i < parts:
			_add(color, lantern_shape, Transform3D(Basis.IDENTITY.scaled(Vector3(1.0, 1.15, 1.0)), next + Vector3.DOWN * 0.22))
			_add(DARK, box_shape, Transform3D(Basis.IDENTITY, next + Vector3.DOWN * 0.06), Vector3(0.12, 0.04, 0.12))
		before = next


## Tanks, coolers, masts and a screen. Nobody gets up there.
func _roof(box: AABB, luck: RandomNumberGenerator) -> void:
	var middle := Vector3(box.get_center().x, box.end.y, box.get_center().z)
	var half := Vector3(box.size.x / 2.0, 0, box.size.z / 2.0)
	for corner: Vector2 in [Vector2(-1, -1), Vector2(1, -1), Vector2(-1, 1), Vector2(1, 1)]:
		var at := middle + Vector3(corner.x * (half.x - 1.7), 0, corner.y * (half.z - 1.7))
		var place := Transform3D(Basis.IDENTITY, at)
		match luck.randi_range(0, 3):
			0:
				_add(METAL, tank_shape, place.translated_local(Vector3(0, 1.9, 0)))
				_add(DARK, lid_shape, place.translated_local(Vector3(0, 2.95, 0)))
				for leg: Vector2 in [Vector2(-1, -1), Vector2(1, -1), Vector2(-1, 1), Vector2(1, 1)]:
					_box(DARK, Vector3(0.1, 1.1, 0.1), place, Vector3(leg.x * 0.6, 0.55, leg.y * 0.6))
			1:
				_box(METAL, Vector3(2.0, 1.1, 1.3), place, Vector3(0, 0.6, 0))
				_box(DARK, Vector3(1.7, 0.08, 1.0), place, Vector3(0, 1.18, 0))
				_box(METAL, Vector3(0.5, 0.7, 0.5), place, Vector3(1.4, 0.35, 0.2))
			2:
				_box(DARK, Vector3(0.10, 5.0, 0.10), place, Vector3(0, 2.5, 0))
				for bar in 3:
					_box(DARK, Vector3(1.1 - bar * 0.3, 0.05, 0.05), place, Vector3(0, 3.2 + bar * 0.6, 0))
				_box(RED, Vector3(0.16, 0.16, 0.16), place, Vector3(0, 5.05, 0))
			3:
				# A hut with stairs, and light in its window.
				_box(Color(0.30, 0.29, 0.35), Vector3(2.4, 2.3, 2.4), place, Vector3(0, 1.15, 0))
				_box(DARK, Vector3(2.7, 0.14, 2.7), place, Vector3(0, 2.35, 0))
				for side: float in [-1.0, 1.0]:
					_box(LANTERN[0], Vector3(0.8, 0.5, 0.03), place, Vector3(0, 1.5, side * 1.21))
					_box(LANTERN[0], Vector3(0.03, 0.5, 0.8), place, Vector3(side * 1.21, 1.5, 0))
	# The screen faces the nearest street in the middle of the map.
	var size := Vector2(5.4, 3.0)
	if half.x > 3.4 and half.z > 3.4:
		var side := -signf(middle.x)
		_screen(Transform3D(Basis(Vector3.UP, side * PI / 2), middle + Vector3(side * (half.x - 0.5), 2.5, 0)), size, luck.randf())


## Screens high on the walls around the map.
func _billboards(box: AABB, luck: RandomNumberGenerator) -> void:
	var middle := box.get_center()
	var wide := box.size.x > box.size.z
	var inward := Vector3(0, 0, -signf(middle.z)) if wide else Vector3(-signf(middle.x), 0, 0)
	var along := Vector3(1, 0, 0) if wide else Vector3(0, 0, 1)
	for i in 3:
		var at := middle + along * (i - 1) * 22.0 + inward * (minf(box.size.x, box.size.z) / 2.0 + 0.25)
		at.y = 8.9
		_screen(Transform3D(Basis.looking_at(-inward), at), Vector2(6.4, 3.8), luck.randf())


func _screen(place: Transform3D, size: Vector2, luck: float) -> void:
	var material := ShaderMaterial.new()
	material.shader = BILLBOARD
	material.set_shader_parameter("light", _area_color(place.origin))
	material.set_shader_parameter("luck", luck)
	material.set_shader_parameter("wide", size.x / size.y)
	var picture := QuadMesh.new()
	picture.size = size
	var part := MeshInstance3D.new()
	part.mesh = picture
	part.material_override = material
	part.transform = place.translated_local(Vector3(0, 0, 0.12))
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	pieces.add_child(part)
	_box(DARK, Vector3(size.x + 0.2, size.y + 0.2, 0.18), place, Vector3.ZERO)
	for side: float in [-0.35, 0.35]:
		_box(METAL, Vector3(0.12, size.y / 2.0 + 1.0, 0.12), place, Vector3(side * size.x, -size.y / 4.0 - 0.5, -0.15))


## A dark board with a column of glowing signs in a script of our own.
func _sign(place: Transform3D, color: Color) -> void:
	var luck := RandomNumberGenerator.new()
	luck.seed = hash(place.origin.snapped(Vector3.ONE * 0.1))
	_box(METAL, Vector3(0.94, 2.34, 0.05), place, Vector3(0, 3.78, 0.03))
	_box(PANEL, Vector3(0.86, 2.26, 0.02), place, Vector3(0, 3.78, 0.06))
	_box(color, Vector3(0.03, 2.1, 0.02), place, Vector3(-0.37, 3.78, 0.07))
	_halo(color, Vector2(3.0, 4.2), place, Vector3(0, 3.78, 0.10))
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
func _lamp(place: Transform3D, color: Color, high := 3.05) -> void:
	_box(METAL, Vector3(1.10, 0.13, 0.06), place, Vector3(0, high, 0.03))
	_box(color, Vector3(0.96, 0.045, 0.05), place, Vector3(0, high, 0.08))
	_halo(color, Vector2(3.4, 2.4), place, Vector3(0, high, 0.14))
	var shine := OmniLight3D.new()
	shine.light_color = color.lerp(Color.WHITE, 0.25)
	shine.light_energy = 1.8
	shine.omni_range = 6.5
	shine.distance_fade_enabled = true
	# From the street, nobody sees far into what lies below.
	shine.distance_fade_begin = 35.0 if place.origin.y > -1.0 else 14.0
	shine.distance_fade_length = 10.0 if place.origin.y > -1.0 else 6.0
	shine.position = place * Vector3(0, high - 0.05, 0.7)
	pieces.add_child(shine)


func _halo(color: Color, size: Vector2, place: Transform3D, at: Vector3) -> void:
	if not halos.has(color):
		halos[color] = Pile.new()
	halos[color].add(quad_shape, place.translated_local(at), Vector3(size.x, size.y, 1.0))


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


## Many small shapes in one mesh.
class Pile:
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var spots := PackedVector2Array()
	var corners := PackedInt32Array()

	func add(shape: Array, place: Transform3D, size: Vector3) -> void:
		var start := points.size()
		points.append_array(place.scaled_local(size) * (shape[Mesh.ARRAY_VERTEX] as PackedVector3Array))
		normals.append_array(Transform3D(place.basis, Vector3.ZERO) * (shape[Mesh.ARRAY_NORMAL] as PackedVector3Array))
		spots.append_array(shape[Mesh.ARRAY_TEX_UV])
		for corner: int in shape[Mesh.ARRAY_INDEX]:
			corners.append(start + corner)

	func finish() -> ArrayMesh:
		var shape := []
		shape.resize(Mesh.ARRAY_MAX)
		shape[Mesh.ARRAY_VERTEX] = points
		shape[Mesh.ARRAY_NORMAL] = normals
		shape[Mesh.ARRAY_TEX_UV] = spots
		shape[Mesh.ARRAY_INDEX] = corners
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, shape)
		return mesh
