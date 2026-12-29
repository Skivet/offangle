extends SceneTree
## Draws the weapon icons in icons/ from the real models, seen from the side:
## godot --path game -s tools/make_icons.gd

const SIZE := Vector2i(256, 96)
const NAMES := ["rifle", "smg", "marksman", "pistol", "heavy", "shotgun", "sniper", "portal_gun", "knife", "smoke", "flash", "blast", "portal_pair", "sensor", "bomb"]


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	DirAccess.make_dir_recursive_absolute("res://icons")
	for i in NAMES.size():
		var model: Node3D
		if i < GunModels.COUNT:
			model = GunModels.build(i)
			Style.dress_gun(model, Style.SKINS[0])
		elif i == GunModels.COUNT:
			model = GunModels.knife()
			Style.dress_gun(model, Style.SKINS[0])
		elif NAMES[i] == "bomb":
			model = load("res://objective.gd").model(Style.toon(Color.WHITE, Color.BLACK))
		else:
			model = load("res://grenades.gd").model(i - GunModels.COUNT - 1)
		await _draw(NAMES[i], model)
	quit()


func _draw(title: String, model: Node3D) -> void:
	var viewport := SubViewport.new()
	viewport.size = SIZE * 4
	viewport.transparent_bg = true
	viewport.own_world_3d = true
	viewport.msaa_3d = Viewport.MSAA_8X
	viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(viewport)
	viewport.add_child(model)

	var bounds := AABB()
	for part: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
		var own := model.global_transform.affine_inverse() * part.global_transform * part.get_aabb()
		bounds = bounds.merge(own) if bounds.size else own
		# White, with dark parts a little darker, so the shape stays readable.
		var color: Color = Color.WHITE
		var material := part.material_override as ShaderMaterial
		if material:
			color = material.get_shader_parameter("color")
		var flat := StandardMaterial3D.new()
		flat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		flat.albedo_color = Color.WHITE * (0.62 if color.get_luminance() < 0.16 else 1.0)
		flat.albedo_color.a = 1.0
		part.material_override = flat

	# From the right, so the muzzle points to the right.
	var eye := Camera3D.new()
	eye.projection = Camera3D.PROJECTION_ORTHOGONAL
	var wide := float(SIZE.x) / SIZE.y
	eye.size = maxf(bounds.size.y, bounds.size.z / wide) * 1.06
	viewport.add_child(eye)
	eye.position = bounds.get_center() + Vector3.RIGHT * 2.0
	eye.rotation.y = PI / 2.0
	eye.current = true
	for frame in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	var picture := viewport.get_texture().get_image()
	picture.convert(Image.FORMAT_RGBA8)
	picture.resize(SIZE.x, SIZE.y, Image.INTERPOLATE_LANCZOS)
	picture.save_png("res://icons/%s.png" % title)
	viewport.queue_free()
