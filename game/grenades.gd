extends Node3D
## Draws grenades, smoke, flashes, blasts and the practice throw preview.

const KINDS := ["smoke", "flash", "blast", "portal"]
const COLORS := [Color(0.55, 0.62, 0.66), Color(0.9, 0.92, 1.0), Color(0.35, 0.5, 0.25), Color(1.0, 0.5, 0.08)]
const TUNNELS := 12

@onready var player: Player = $"../Player"

var flying := {}
var smokes := {}
var heard_bangs := {}
var noise: NoiseTexture3D
var tunnels: Array[Dictionary] = []
var next_tunnel := 0
var preview := MeshInstance3D.new()
var preview_mesh := ImmediateMesh.new()
var landing := MeshInstance3D.new()


func _ready() -> void:
	process_priority = 5
	var pattern := FastNoiseLite.new()
	pattern.noise_type = FastNoiseLite.TYPE_PERLIN
	pattern.frequency = 0.06
	pattern.fractal_octaves = 3
	noise = NoiseTexture3D.new()
	noise.width = 48
	noise.height = 48
	noise.depth = 48
	noise.seamless = true
	noise.noise = pattern
	for i in TUNNELS:
		tunnels.append({"from": Vector3.ZERO, "to": Vector3.ZERO, "age": 9.0})
	_build_preview()
	player.shot.connect(_on_shot)
	player.game_started.connect(_clear)


func _clear() -> void:
	for table: Dictionary in [flying, smokes]:
		for key: int in table.keys():
			table[key].queue_free()
		table.clear()
	heard_bangs.clear()


func _process(delta: float) -> void:
	_update_flying(delta)
	_update_smokes(delta)
	for bang in player.get_bangs():
		if not heard_bangs.has(bang[0]):
			heard_bangs[bang[0]] = true
			if KINDS[bang[1]] == "portal":
				_play("portal" if bang[3] else "portal_fail", bang[2], 2.0, 14.0)
			else:
				_go_off(KINDS[bang[1]], bang[2])
	_update_preview()


func _update_flying(delta: float) -> void:
	var present := {}
	for grenade in player.get_flying():
		var id: int = grenade[0]
		present[id] = true
		if not flying.has(id):
			flying[id] = model(grenade[1])
			add_child(flying[id])
			flying[id].set_meta("speed", grenade[3])
		var body: Node3D = flying[id]
		body.position = grenade[2]
		body.rotate_object_local(Vector3(0.6, 0.2, 0.77).normalized(), grenade[3] * delta * 0.03)
		# A sudden loss of speed is a bounce.
		if grenade[3] < body.get_meta("speed") * 0.8:
			_play("bounce", body.position, -10.0, 4.0)
		body.set_meta("speed", grenade[3])
	for id: int in flying.keys():
		if not present.has(id):
			flying[id].queue_free()
			flying.erase(id)


func _update_smokes(delta: float) -> void:
	for tunnel in tunnels:
		tunnel.age += delta
	var gaps := PackedVector4Array()
	for gap in player.get_smoke_gaps():
		gaps.append(Vector4(gap[0].x, gap[0].y, gap[0].z, gap[1]))
	gaps.resize(4)
	var from := PackedVector4Array()
	var to := PackedVector3Array()
	for tunnel in tunnels:
		var width: float = 0.22 * clampf(1.0 - tunnel.age / 0.6, 0.0, 1.0)
		from.append(Vector4(tunnel.from.x, tunnel.from.y, tunnel.from.z, width))
		to.append(tunnel.to)

	var present := {}
	for smoke in player.get_smokes():
		var id: int = smoke[0]
		present[id] = true
		if not smokes.has(id):
			smokes[id] = _build_smoke(id)
		var material: ShaderMaterial = smokes[id].material_override
		material.set_shader_parameter("front", smoke[1])
		material.set_shader_parameter("left_over", smoke[2])
		material.set_shader_parameter("gaps", gaps)
		material.set_shader_parameter("tunnel_from", from)
		material.set_shader_parameter("tunnel_to", to)
	for id: int in smokes.keys():
		if not present.has(id):
			smokes[id].queue_free()
			smokes.erase(id)


func _build_smoke(id: int) -> MeshInstance3D:
	var volume := player.get_smoke_volume(id)
	var cells: Vector3i = volume.cells
	var texture := ImageTexture3D.new()
	texture.create(Image.FORMAT_RG8, cells.x, cells.y, cells.z, false, volume.slices)
	var material := ShaderMaterial.new()
	material.shader = preload("res://smoke.gdshader")
	material.set_shader_parameter("volume", texture)
	material.set_shader_parameter("noise", noise)
	material.set_shader_parameter("corner", volume.corner)
	material.set_shader_parameter("size", volume.size)
	material.set_shader_parameter("reach", volume.reach)
	var box := BoxMesh.new()
	box.size = volume.size
	var body := MeshInstance3D.new()
	body.mesh = box
	body.material_override = material
	body.position = volume.corner + volume.size / 2.0
	body.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(body)
	_play("smoke", body.position, -4.0, 10.0)
	return body


func _on_shot(info: Dictionary) -> void:
	if smokes.is_empty():
		return
	for i in range(0, info.legs.size(), 2):
		var tunnel := tunnels[next_tunnel]
		next_tunnel = (next_tunnel + 1) % TUNNELS
		tunnel.from = info.legs[i]
		tunnel.to = info.legs[i + 1]
		tunnel.age = 0.0


func _go_off(kind: String, at: Vector3) -> void:
	_play("explosion" if kind == "blast" else "flashbang", at, 6.0, 25.0)
	var light := OmniLight3D.new()
	light.position = at
	light.omni_range = 16.0
	light.light_energy = 8.0 if kind == "blast" else 16.0
	light.light_color = Color(1.0, 0.7, 0.4) if kind == "blast" else Color.WHITE
	add_child(light)
	var fade := light.create_tween()
	fade.tween_property(light, "light_energy", 0.0, 0.35 if kind == "blast" else 0.18)
	fade.tween_callback(light.queue_free)

	var ball := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = 1.0
	sphere.height = 2.0
	ball.mesh = sphere
	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	glow.albedo_color = Color(1.0, 0.6, 0.25, 0.9) if kind == "blast" else Color(1, 1, 1, 0.9)
	ball.material_override = glow
	ball.position = at
	ball.scale = Vector3.ONE * 0.2
	ball.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(ball)
	var grow := ball.create_tween().set_parallel()
	var size := 2.8 if kind == "blast" else 0.8
	grow.tween_property(ball, "scale", Vector3.ONE * size, 0.25).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_QUART)
	grow.tween_property(glow, "albedo_color:a", 0.0, 0.25)
	grow.chain().tween_callback(ball.queue_free)


## A small grenade, also used for the one in hand.
static func model(kind: int) -> Node3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = COLORS[kind]
	material.roughness = 0.5
	if kind == 3:
		material.emission_enabled = true
		material.emission = COLORS[kind]
	var body := MeshInstance3D.new()
	if kind >= 2:
		var ball := SphereMesh.new()
		ball.radius = 0.045
		ball.height = 0.1
		body.mesh = ball
	else:
		var can := CylinderMesh.new()
		can.top_radius = 0.03
		can.bottom_radius = 0.03
		can.height = 0.12
		body.mesh = can
	body.material_override = material
	var root := Node3D.new()
	root.add_child(body)
	var cap := MeshInstance3D.new()
	var lid := CylinderMesh.new()
	lid.top_radius = 0.012
	lid.bottom_radius = 0.016
	lid.height = 0.035
	cap.mesh = lid
	cap.position.y = 0.07
	var dark := StandardMaterial3D.new()
	dark.albedo_color = Color(0.15, 0.15, 0.16)
	cap.material_override = dark
	root.add_child(cap)
	return root


func _build_preview() -> void:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	preview.mesh = preview_mesh
	preview.material_override = material
	preview.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(preview)
	var ring := TorusMesh.new()
	ring.inner_radius = 0.42
	ring.outer_radius = 0.5
	landing.mesh = ring
	var paint := StandardMaterial3D.new()
	paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	paint.albedo_color = Color(0.4, 1.0, 0.6)
	# Seen through walls, to learn throws over them.
	paint.no_depth_test = true
	landing.material_override = paint
	landing.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(landing)


## Shows where a throw will go, in practice only: learning lineups is the
## point there.
func _update_preview() -> void:
	preview_mesh.clear_surfaces()
	var path := player.get_throw_preview() if player.is_practice() else PackedVector3Array()
	landing.visible = path.size() > 1
	if path.size() < 2:
		return
	landing.position = path[-1]
	preview_mesh.surface_begin(Mesh.PRIMITIVE_LINES)
	for i in range(1, path.size()):
		# A long jump from one point to the next is a portal.
		if path[i].distance_to(path[i - 1]) < 1.0:
			var fade := 0.35 + 0.65 * i / path.size()
			for point: Vector3 in [path[i - 1], path[i]]:
				preview_mesh.surface_set_color(Color(0.4, 1.0, 0.6, fade))
				preview_mesh.surface_add_vertex(point)
	preview_mesh.surface_end()


func _play(file: String, at: Vector3, volume_db: float, unit_size: float) -> void:
	var sound := AudioStreamPlayer3D.new()
	sound.stream = load("res://sounds/%s.wav" % file)
	sound.volume_db = volume_db
	sound.unit_size = unit_size
	sound.position = at
	sound.finished.connect(sound.queue_free)
	add_child(sound)
	sound.play()
