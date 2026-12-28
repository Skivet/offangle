extends Node3D
## Draws grenades, smoke, flashes, blasts and the practice throw preview.

const KINDS := ["smoke", "flash", "blast", "portal", "sensor"]
const COLORS := [Color(0.55, 0.62, 0.66), Color(0.9, 0.92, 1.0), Color(0.85, 0.20, 0.10), Color(0.62, 0.30, 1.0), Color(0.30, 0.85, 1.0)]
const TUNNELS := 12

@onready var player: Player = $"../Player"

var flying := {}
var smokes := {}
var sensors := {}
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
	for table: Dictionary in [flying, smokes, sensors]:
		for key: int in table.keys():
			table[key].queue_free()
		table.clear()
	heard_bangs.clear()


func _process(delta: float) -> void:
	_update_flying(delta)
	_update_smokes(delta)
	_update_sensors()
	for bang in player.get_bangs():
		if not heard_bangs.has(bang[0]):
			heard_bangs[bang[0]] = true
			if KINDS[bang[1]] == "portal":
				Sound.play_at("portal" if bang[3] else "portal_fail", bang[2], 2.0, 14.0)
			elif KINDS[bang[1]] == "sensor":
				Sound.play_at("mag_in" if bang[3] else "impact_metal", bang[2], -2.0, 6.0)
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
			Sound.play_at("bounce", body.position, -6.0, 4.0)
		body.set_meta("speed", grenade[3])
	for id: int in flying.keys():
		if not present.has(id):
			flying[id].queue_free()
			flying.erase(id)


## Yours glow blue and theirs red. They light up when they hear someone, and
## beep for the enemies too.
func _update_sensors() -> void:
	var present := {}
	for sensor in player.get_sensors():
		var id: int = sensor[0]
		var friend: bool = sensor[3]
		present[id] = true
		if not sensors.has(id):
			var body := Style.sensor(ScaledLayer.FRIEND if friend else ScaledLayer.ENEMY)
			var up: Vector3 = sensor[2]
			var side := up.cross(Vector3.RIGHT if absf(up.x) < 0.8 else Vector3.FORWARD).normalized()
			body.transform = Transform3D(Basis(side, up, side.cross(up)).scaled(Vector3.ONE * 2.2), sensor[1])
			var glow := OmniLight3D.new()
			glow.light_color = ScaledLayer.FRIEND if friend else ScaledLayer.ENEMY
			glow.omni_range = 2.5
			glow.position.y = 0.05
			body.add_child(glow)
			body.set_meta("glow", glow)
			body.set_meta("ago", 99.0)
			add_child(body)
			sensors[id] = body
		var body: Node3D = sensors[id]
		var ago: float = sensor[4] if sensor[4] >= 0.0 else 99.0
		if ago < body.get_meta("ago") - 0.2:
			if friend:
				Sound.play("sensor", -7.0)
			else:
				Sound.play_at("sensor", body.position, 0.0, 7.0)
		body.set_meta("ago", ago)
		body.get_meta("glow").light_energy = 0.25 + 2.5 * clampf(1.0 - ago / 0.6, 0.0, 1.0)
	for id: int in sensors.keys():
		if not present.has(id):
			sensors[id].queue_free()
			sensors.erase(id)


func _update_smokes(delta: float) -> void:
	for tunnel in tunnels:
		tunnel.age += delta
	var gaps := PackedVector4Array()
	for gap in player.get_smoke_gaps():
		gaps.append(Vector4(gap[0].x, gap[0].y, gap[0].z, gap[1]))
	var gap_count := mini(gaps.size(), 4)
	gaps.resize(4)
	var from := PackedVector4Array()
	var to := PackedVector3Array()
	for tunnel in tunnels:
		var width: float = 0.22 * clampf(1.0 - tunnel.age / 0.6, 0.0, 1.0)
		# Only the open ones, because the shader looks at each at every step.
		if width <= 0.0:
			continue
		from.append(Vector4(tunnel.from.x, tunnel.from.y, tunnel.from.z, width))
		to.append(tunnel.to)
	var tunnel_count := from.size()
	from.resize(TUNNELS)
	to.resize(TUNNELS)

	var present := {}
	for smoke in player.get_smokes():
		var id: int = smoke[0]
		present[id] = true
		if not smokes.has(id):
			smokes[id] = _build_smoke(id)
		var material: ShaderMaterial = smokes[id].material_override
		material.set_shader_parameter("front", smoke[1])
		material.set_shader_parameter("left_over", smoke[2])
		material.set_shader_parameter("gap_count", gap_count)
		if gap_count > 0:
			material.set_shader_parameter("gaps", gaps)
		material.set_shader_parameter("tunnel_count", tunnel_count)
		if tunnel_count > 0:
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
	Sound.play_at("smoke", body.position, -4.0, 10.0)
	return body


func _on_shot(info: Dictionary) -> void:
	# Of a shotgun shot, the bullets in the middle are enough.
	if smokes.is_empty() or info.pellet > 2:
		return
	for i in range(0, info.legs.size(), 2):
		var tunnel := tunnels[next_tunnel]
		next_tunnel = (next_tunnel + 1) % TUNNELS
		tunnel.from = info.legs[i]
		tunnel.to = info.legs[i + 1]
		tunnel.age = 0.0


func _go_off(kind: String, at: Vector3) -> void:
	Sound.play_at("explosion" if kind == "blast" else "flashbang", at, 6.0, 25.0)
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
	return Style.grenade(kind, COLORS[kind])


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
