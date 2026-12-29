extends Node3D
## Draws portals. An open one shows a live picture from a camera placed behind
## its exit, exactly as your own eye would be.

## As in the shaders of the walls.
const MAX_HOLES := 40
## The portal gun's pair, then the grenades' pair.
const COLORS := [Color(0.15, 0.55, 1.0), Color(1.0, 0.5, 0.08), Color(0.62, 0.30, 1.0), Color(0.22, 0.95, 0.50)]
const HALF := Vector2(32, 56) * 0.0254
const DEPTH := 0.3
## Seconds that the burst lasts when a portal opens.
const BURST := 0.95

# Render layers. The main camera sees LIVE, portal cameras see FLAT and SELF.
const SELF_LAYER := 11
const FLAT_LAYER := 12
const LIVE_LAYER := 13
## Each portal camera also has a layer of its own, which tells the walls'
## shader what to leave out.
const FIRST_CAMERA_LAYER := 14
const CAMERAS := 6
## A portal's picture only covers the part of the screen it needs. It grows and
## shrinks in steps, as each new size takes time to set up.
const STEPS := 8
## Around it, in shares of the screen's height, for glow from beyond the edge.
const MARGIN := 0.05

@onready var player: Player = $"../Player"
@onready var camera: Camera3D = $"../Player/Camera"
@onready var walls: ShaderMaterial = $"../Arena".surface
@onready var scenery: Node3D = $"../Scenery"

var shown := {}
var cameras: Array[Dictionary] = []
var last_shot := 0
var whose := 0
var last_passages := 0


func _ready() -> void:
	# After the player has moved the camera, before anything is drawn.
	process_priority = 10
	for i in CAMERAS:
		var viewport := SubViewport.new()
		viewport.render_target_update_mode = SubViewport.UPDATE_DISABLED
		viewport.audio_listener_enable_3d = false
		# Keeps the brightness of neon, so that it glows in the main picture.
		viewport.use_hdr_2d = true
		var eye := Camera3D.new()
		eye.cull_mask = (1 << 10) - 1
		eye.set_cull_mask_value(SELF_LAYER, true)
		eye.set_cull_mask_value(FLAT_LAYER, true)
		eye.set_cull_mask_value(FIRST_CAMERA_LAYER + i, true)
		viewport.add_child(eye)
		add_child(viewport)
		eye.current = true
		cameras.append({"viewport": viewport, "eye": eye, "steps": Vector2i.ZERO})
	_share_air.call_deferred()
	Settings.changed.connect(_share_air, CONNECT_DEFERRED)
	camera.cull_mask = (1 << 10) - 1
	camera.set_cull_mask_value(LIVE_LAYER, true)
	player.game_started.connect(func() -> void:
		whose = player.get_watched()
		last_shot = player.get_portal_shot()[0]
		last_passages = player.get_passages())


## The main picture adds the glow and the contrast, once for everything.
func _share_air() -> void:
	var air: Environment = $"../Environment".environment.duplicate()
	air.glow_enabled = false
	air.adjustment_enabled = false
	for each in cameras:
		each.eye.environment = air


func _process(delta: float) -> void:
	var portals := player.get_portals()
	var present := {}
	for portal in portals:
		present[portal.key] = true
		if not shown.has(portal.key):
			shown[portal.key] = _build(COLORS[portal.end + (2 if portal.thrown else 0)])
			# You hear your own already.
			if portal.owner != 0 and not portal.thrown:
				Sound.play_at("portal", portal.place.origin + portal.place.basis.z * 0.1, -2.0, 10.0)
		_update(shown[portal.key], portal, delta)
	for key: int in shown.keys():
		if not present.has(key):
			var place: Transform3D = shown[key].root.transform
			Sound.play_at("portal_close", place.origin + place.basis.z * 0.1, -6.0, 6.0)
			shown[key].root.queue_free()
			shown.erase(key)

	_cut_holes(portals)
	_aim_cameras(portals)
	_play_sounds()


func _update(view: Dictionary, portal: Dictionary, delta: float) -> void:
	var root: Node3D = view.root
	var place: Transform3D = portal.place
	if not root.transform.is_equal_approx(place):
		root.transform = place
		view.opened = 0.0
		_burst(view)
	# And once more when its partner appears.
	if portal.open and not view.linked:
		_burst(view)
	view.linked = portal.open
	if view.burst.visible:
		view.age += delta / BURST
		view.burst.visible = view.age < 1.0
		view.burst_material.set_shader_parameter("age", view.age)
	view.opened = minf(view.opened + delta / 0.18, 1.0)
	view.rim_material.set_shader_parameter("opened", view.opened)
	view.rim.scale = Vector3.ONE * lerpf(0.5, 1.0, ease(view.opened, 0.3))
	view.tube.visible = portal.open
	# A closed portal is the same flat swirl for everyone.
	view.flat.set_layer_mask_value(LIVE_LAYER, not portal.open)


func _burst(view: Dictionary) -> void:
	view.age = 0.0
	view.burst.show()
	view.burst_material.set_shader_parameter("turn", randf() * TAU)


func _cut_holes(portals: Array) -> void:
	var centers := PackedVector3Array()
	var rights := PackedVector3Array()
	var ups := PackedVector3Array()
	var normals := PackedVector3Array()
	for portal: Dictionary in portals:
		if portal.open and centers.size() < MAX_HOLES:
			var place: Transform3D = portal.place
			centers.append(place.origin)
			rights.append(place.basis.x / HALF.x)
			ups.append(place.basis.y / HALF.y)
			normals.append(place.basis.z)
	var marks: ShaderMaterial = $"../Effects".marks.material
	for material: ShaderMaterial in [walls, marks]:
		material.set_shader_parameter("hole_count", centers.size())
		if centers:
			material.set_shader_parameter("hole_center", centers)
			material.set_shader_parameter("hole_right", rights)
			material.set_shader_parameter("hole_up", ups)
			material.set_shader_parameter("hole_normal", normals)
	for material: ShaderMaterial in scenery.wall_materials:
		material.set_shader_parameter("hole_count", centers.size())
		if centers:
			material.set_shader_parameter("hole_center", centers)


## Gives a camera to each open portal in view, nearest first.
func _aim_cameras(portals: Array) -> void:
	var eye := camera.global_position
	var visible_portals := portals.filter(func(portal: Dictionary) -> bool:
		return portal.open and _is_in_view(portal.place) and _is_uncovered(portal.place))
	visible_portals.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		return a.place.origin.distance_squared_to(eye) < b.place.origin.distance_squared_to(eye))

	var screen := Vector2i(get_viewport().get_visible_rect().size)
	var quality: float = Settings.values.portal_quality * Settings.values.render_scale
	var planes := PackedVector4Array()
	planes.resize(CAMERAS)
	for i in CAMERAS:
		var viewport: SubViewport = cameras[i].viewport
		if i >= visible_portals.size():
			viewport.render_target_update_mode = SubViewport.UPDATE_DISABLED
			continue
		var portal: Dictionary = visible_portals[i]
		var exit: Transform3D = portal.exit
		var through: Transform3D = exit * Transform3D(Basis(Vector3.UP, PI), Vector3.ZERO) * portal.place.affine_inverse()

		var step := Vector2i((Vector2(screen) / STEPS).ceil())
		var window := _window(portal.place, screen, step, cameras[i].steps)
		cameras[i].steps = window.size / step
		var size := Vector2i(Vector2(window.size) * quality).max(Vector2i.ONE * 2)
		if viewport.size != size:
			viewport.size = size
		viewport.msaa_3d = get_viewport().msaa_3d
		viewport.screen_space_aa = get_viewport().screen_space_aa
		viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		var view: Camera3D = cameras[i].eye
		view.global_transform = through * camera.global_transform
		var near := _distance_to_exit(view, exit)
		# The window's part of the full view, in meters at that distance.
		var pixel := 2.0 * near * tan(deg_to_rad(camera.fov) / 2.0) / screen.y
		var center := Vector2(window.position) + Vector2(window.size) / 2.0 - Vector2(screen) / 2.0
		view.set_frustum(window.size.y * pixel, Vector2(center.x, -center.y) * pixel, near, camera.far)

		var normal := exit.basis.z
		planes[i] = Vector4(normal.x, normal.y, normal.z, normal.dot(exit.origin))
		var tube_material: ShaderMaterial = shown[portal.key].tube_material
		tube_material.set_shader_parameter("view", viewport.get_texture())
		tube_material.set_shader_parameter("window", Vector4(window.position.x, window.position.y, window.size.x, window.size.y)
				/ Vector4(screen.x, screen.y, screen.x, screen.y))
	walls.set_shader_parameter("exit_plane", planes)
	$"../Effects".marks.material.set_shader_parameter("exit_plane", planes)


## The part of the screen that shows a portal, in pixels. `had` is how many steps
## it was wide and high before.
func _window(place: Transform3D, screen: Vector2i, step: Vector2i, had: Vector2i) -> Rect2i:
	var low := Vector2.INF
	var high := -Vector2.INF
	for corner: Vector2 in [Vector2(1, 1), Vector2(1, -1), Vector2(-1, 1), Vector2(-1, -1)]:
		var at := place * Vector3(corner.x * HALF.x, corner.y * HALF.y, 0)
		# Too close for all of it to be in front of the eye.
		if (at - camera.global_position).dot(-camera.global_basis.z) < 0.15:
			return Rect2i(Vector2i.ZERO, step * STEPS)
		var spot := camera.unproject_position(at)
		low = low.min(spot)
		high = high.max(spot)
	var margin := Vector2.ONE * MARGIN * screen.y
	low = (low - margin).clamp(Vector2.ZERO, screen)
	high = (high + margin).clamp(Vector2.ZERO, screen)
	var needed := Vector2i(((high - low) / Vector2(step)).ceil()).clampi(1, STEPS)
	# Don't go back and forth between two sizes.
	for axis in 2:
		if had[axis] == needed[axis] + 1:
			needed[axis] = had[axis]
	var size := needed * step
	var first := Vector2i((low + high) / 2.0) - size / 2
	return Rect2i(first.clamp(Vector2i.ZERO, step * STEPS - size), size)


## Starting the picture at the exit keeps out people standing behind it.
func _distance_to_exit(view: Camera3D, exit: Transform3D) -> float:
	var nearest := INF
	var forward := -view.global_basis.z
	for corner: Vector2 in [Vector2(1, 1), Vector2(1, -1), Vector2(-1, 1), Vector2(-1, -1)]:
		var at := exit * Vector3(corner.x * HALF.x, corner.y * HALF.y, 0)
		nearest = minf(nearest, (at - view.global_position).dot(forward))
	return clampf(nearest - 0.02, 0.05, 50.0)


func _is_in_view(place: Transform3D) -> bool:
	var eye := camera.global_position
	if (eye - place.origin).dot(place.basis.z) < -0.1:
		return false
	if eye.distance_to(place.origin) < 2.0:
		return true
	for x in [-1, 0, 1]:
		for y in [-1, 0, 1]:
			if camera.is_position_in_frustum(place * Vector3(x * HALF.x, y * HALF.y, 0)):
				return true
	return false


## Whether any of it shows past the walls. Looks a little beyond the edge, so the
## picture is ready when it comes into sight.
func _is_uncovered(place: Transform3D) -> bool:
	var spots := PackedVector3Array()
	for x in range(-2, 3):
		for y in range(-2, 3):
			spots.append(place * Vector3(x * HALF.x * 0.6, y * HALF.y * 0.6, 0.05))
	return player.is_any_in_sight(camera.global_position, spots)


func _play_sounds() -> void:
	var shot := player.get_portal_shot()
	if player.get_watched() != whose:
		# Portals of someone you only now begin to watch aren't new.
		whose = player.get_watched()
		last_shot = shot[0]
	if shot[0] > last_shot:
		Sound.play("portal" if shot[3] else "portal_fail", -8.0)
	last_shot = shot[0]
	var passages := player.get_passages()
	if passages > last_passages:
		Sound.play("portal_pass", -7.0, randf_range(0.95, 1.05))
	last_passages = passages


func _build(color: Color) -> Dictionary:
	var root := Node3D.new()

	var tube_material := ShaderMaterial.new()
	tube_material.shader = preload("res://portal_view.gdshader")
	var cylinder := CylinderMesh.new()
	cylinder.top_radius = 1.0
	cylinder.bottom_radius = 1.0
	cylinder.height = DEPTH
	cylinder.rings = 0
	cylinder.radial_segments = 48
	var tube := _mesh(root, cylinder, tube_material, LIVE_LAYER)
	tube.transform = Transform3D(
			Basis(Vector3(HALF.x, 0, 0), Vector3(0, 0, 1), Vector3(0, -HALF.y, 0)),
			Vector3(0, 0, -DEPTH / 2.0 - 0.001))

	var flat_material := ShaderMaterial.new()
	flat_material.shader = preload("res://portal_flat.gdshader")
	flat_material.set_shader_parameter("color", color)
	var disc := QuadMesh.new()
	disc.size = HALF * 2.0
	var flat := _mesh(root, disc, flat_material, FLAT_LAYER)
	flat.position.z = 0.004

	var rim_material := ShaderMaterial.new()
	rim_material.shader = preload("res://portal_rim.gdshader")
	rim_material.set_shader_parameter("color", color)
	var quad := QuadMesh.new()
	quad.size = HALF * 2.0 * 1.25
	var rim := _mesh(root, quad, rim_material, 1)
	rim.position.z = 0.012

	var burst_material := ShaderMaterial.new()
	burst_material.shader = preload("res://portal_burst.gdshader")
	burst_material.set_shader_parameter("color", color)
	var star := QuadMesh.new()
	star.size = HALF * 2.0 * 1.9
	var burst := _mesh(root, star, burst_material, 1)
	burst.position.z = 0.010
	burst.hide()

	var hum := AudioStreamPlayer3D.new()
	hum.stream = Sound.streams.hum
	hum.volume_db = -16.0
	hum.unit_size = 1.5
	hum.max_distance = 7.0
	hum.position.z = 0.1
	hum.autoplay = true
	root.add_child(hum)

	add_child(root)
	return {"root": root, "tube": tube, "tube_material": tube_material, "flat": flat,
		"rim": rim, "rim_material": rim_material, "opened": 0.0,
		"burst": burst, "burst_material": burst_material, "age": 1.0, "linked": false}


func _mesh(parent: Node3D, mesh: Mesh, material: Material, layer: int) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.layers = 0
	part.set_layer_mask_value(layer, true)
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(part)
	return part
