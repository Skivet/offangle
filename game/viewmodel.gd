extends Node3D
## What you hold in your hands. Purely visual: it never affects where bullets go.

const REST := Vector3(0.15, -0.17, -0.42)
## Where each gun is held: rifle, SMG, marksman rifle, pistol.
const HELD: Array[Vector3] = [Vector3(0.14, -0.165, -0.36), Vector3(0.14, -0.165, -0.34), Vector3(0.14, -0.175, -0.34), Vector3(0.16, -0.16, -0.44)]
## Distance from the eye with the sights up.
const SIGHTS_AT: Array[float] = [-0.34, -0.32, -0.2, -0.42]
const FLASH_SECONDS := 0.03

@onready var player: Player = $"../.."
@onready var camera: Camera3D = $".."

var muzzle := Node3D.new()
var flash := MeshInstance3D.new()
var flash_light := OmniLight3D.new()
var guns: Array[Node3D] = []
var gun := 0
var portal_gun := Node3D.new()
var knife := Node3D.new()
var crosshair: Control
var swing := 0.0
var stabbing := false
var sprint := 0.0
var portal_light: StandardMaterial3D
var grenades: Array[Node3D] = []
var slot := 0
var raise := 1.0
var portal_shots := 0

var kick := 0.0
var sway := Vector2.ZERO
var bob_phase := 0.0
var bob_amount := 0.0
var flash_left := 0.0
var last_view := Vector3.ZERO


func _ready() -> void:
	for number in 4:
		var model := GunModels.build(number, _material)
		for part: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
			part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(model)
		guns.append(model)
	_build_portal_gun()
	_build_knife()
	crosshair = get_tree().root.find_child("Crosshair", true, false)
	player.swung.connect(_on_swung)
	for kind in 4:
		var grenade: Node3D = preload("res://grenades.gd").model(kind)
		grenade.position = Vector3(0.0, -0.02, -0.16)
		grenade.scale = Vector3.ONE * 0.9
		add_child(grenade)
		grenades.append(grenade)
	guns[0].get_node("Muzzle").add_child(muzzle)

	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	glow.albedo_color = Color(1.0, 0.72, 0.3, 0.8)
	var star := SphereMesh.new()
	star.radius = 0.035
	star.height = 0.07
	star.radial_segments = 6
	star.rings = 3
	flash.mesh = star
	flash.material_override = glow
	flash.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	flash.hide()
	muzzle.add_child(flash)

	flash_light.light_color = Color(1.0, 0.75, 0.45)
	flash_light.omni_range = 5.0
	flash_light.light_energy = 1.5
	flash_light.hide()
	muzzle.add_child(flash_light)

	player.shot.connect(_on_shot)
	last_view = camera.rotation


func _process(delta: float) -> void:
	# The camera also carries recoil, so the gun trails that a little too.
	var view := camera.rotation
	var turned := Vector2(angle_difference(last_view.y, view.y), view.x - last_view.x)
	last_view = view
	sway = (sway + turned * 0.12).limit_length(0.035) * exp(-14.0 * delta)
	kick *= exp(-16.0 * delta)

	var speed := player.get_speed() if player.is_on_ground() else 0.0
	bob_phase += delta * speed * 0.05
	bob_amount = lerpf(bob_amount, clampf(speed / 215.0, 0.0, 1.0), 1.0 - exp(-10.0 * delta))
	var bob: Vector3 = Vector3(sin(bob_phase) * 0.005, -absf(cos(bob_phase)) * 0.005, 0) * bob_amount * Settings.values.view_bob

	var progress := player.get_reload_progress()
	var lowered := 0.0
	if progress >= 0.0:
		lowered = smoothstep(0.0, 0.12, progress) * (1.0 - smoothstep(0.88, 1.0, progress))
	# Out with the old magazine, in with the new one.
	guns[gun].get_node("Magazine").visible = not (progress > 0.15 and progress < 0.52)

	visible = player.get_fighters()[0].alive
	_show_slot(delta)
	lowered = maxf(lowered, 1.0 - raise)
	if player.is_pin_pulled():
		# Arm back, ready to throw.
		kick = lerpf(kick, 1.2, 1.0 - exp(-20.0 * delta))
	var sights := smoothstep(0.0, 1.0, player.get_sights())
	var zoom := player.get_sights_zoom()
	camera.fov = Settings.zoomed_fov(sights, zoom)
	crosshair.sights = sights
	# Through a scope you see no gun.
	crosshair.scope = zoom > 2.0 and sights > 0.85 and player.get_fighters()[player.get_watched()].alive
	visible = visible and not crosshair.scope
	var hip := 1.0 - sights
	sprint = move_toward(sprint, 1.0 if player.is_sprinting() and slot != 6 else 0.0, delta / 0.15)
	var carry := smoothstep(0.0, 1.0, sprint) * hip
	var eye := Vector3(0, -(GunModels.SCOPE_SIGHT if gun == GunModels.MARKSMAN else GunModels.SIGHT), SIGHTS_AT[gun])
	position = (HELD[gun] if slot in [0, 7] else REST).lerp(eye, sights) + bob * (1.0 - 0.85 * sights)
	position += Vector3(sway.x * hip, -sway.y * hip - lowered * 0.05 - carry * 0.04, kick * 0.055)
	# With the sights up the view shows all recoil already, so they stay put.
	rotation = Vector3(kick * 0.045 * hip - lowered * 0.25 - carry * 0.15, sway.x * 0.8 * hip + carry * 0.6, lowered * 0.45)

	# The stock is at your shoulder then, below what you see.
	guns[gun].get_node("Stock").visible = sights < 0.4
	# A pistol's slide jumps back with each shot.
	guns[GunModels.PISTOL].get_node("Slide").position.z = clampf(kick - 0.35, 0.0, 0.5) * 0.07

	swing = maxf(swing - delta / (0.5 if stabbing else 0.28), 0.0)
	var arc := sin(swing * PI)
	if stabbing:
		knife.position = Vector3(-0.08 * arc, 0.05 * arc, -0.22 * arc)
		knife.rotation = Vector3(0.1 * arc, 0.15 * arc, 0.0)
	else:
		knife.position = Vector3(lerpf(-0.3, 0.1, swing) * arc, 0.03 * arc, -0.1 * arc)
		knife.rotation = Vector3(0.0, 0.9 * arc, 0.9 * arc)

	flash_left -= delta
	flash.visible = flash_left > 0.0
	flash_light.visible = flash.visible


func _show_slot(delta: float) -> void:
	var now := player.get_slot()
	if now != slot:
		slot = now
		raise = 0.0
	raise = minf(raise + delta / 0.22, 1.0)
	var held := player.get_gun()
	if held >= 0 and held != gun:
		gun = held
		raise = 0.0
		muzzle.reparent(guns[gun].get_node("Muzzle"), false)
	for number in 4:
		guns[number].visible = number == held
	portal_gun.visible = slot == 1
	knife.visible = slot == 6
	for kind in 4:
		grenades[kind].visible = slot == kind + 2
	var shot := player.get_portal_shot()
	if shot[0] != portal_shots:
		portal_shots = shot[0]
		if portal_shots > 0:
			portal_light.albedo_color = preload("res://portals.gd").COLORS[shot[1]]
			portal_light.emission = portal_light.albedo_color
			if slot == 1:
				kick = 1.1


func _on_swung(info: Dictionary) -> void:
	if info.shooter == 0:
		swing = 1.0
		stabbing = info.stab


func _build_knife() -> void:
	add_child(knife)
	var steel := _material(Color(0.78, 0.8, 0.84), 0.25)
	steel.metallic = 0.6
	var grip := _material(Color(0.12, 0.12, 0.13), 0.8)
	var hand := Node3D.new()
	hand.rotation = Vector3(0.35, 0.35, -0.2)
	knife.add_child(hand)
	_box(grip, Vector3(0.03, 0.036, 0.13), Vector3(0, 0, 0.05), 0.0, hand)
	_box(grip, Vector3(0.045, 0.06, 0.012), Vector3(0, 0, -0.02), 0.0, hand)
	_box(steel, Vector3(0.007, 0.036, 0.2), Vector3(0, 0, -0.125), 0.0, hand)
	_box(steel, Vector3(0.006, 0.026, 0.05), Vector3(0, 0.004, -0.24), 14.0, hand)


func _build_portal_gun() -> void:
	add_child(portal_gun)
	var shell := _material(Color(0.86, 0.88, 0.9), 0.35)
	var dark := _material(Color(0.12, 0.13, 0.15), 0.5)
	portal_light = _material(Color(0.15, 0.55, 1.0), 0.4)
	portal_light.emission_enabled = true
	portal_light.emission = portal_light.albedo_color
	portal_light.emission_energy_multiplier = 1.5
	_box(shell, Vector3(0.11, 0.1, 0.26), Vector3(0, 0, 0.06), 0.0, portal_gun)
	_box(dark, Vector3(0.07, 0.07, 0.22), Vector3(0, 0, -0.16), 0.0, portal_gun)
	_box(portal_light, Vector3(0.05, 0.02, 0.2), Vector3(0, 0.055, -0.02), 0.0, portal_gun)
	_box(portal_light, Vector3(0.04, 0.04, 0.02), Vector3(0, 0, -0.275), 0.0, portal_gun)
	for angle in 3:
		var claw := _box(shell, Vector3(0.018, 0.018, 0.17), Vector3.ZERO, 0.0, portal_gun)
		var out := Vector2.from_angle(TAU * angle / 3.0 + PI / 2) * 0.065
		claw.position = Vector3(out.x, out.y, -0.27)


func _on_shot(info: Dictionary) -> void:
	if info.shooter != 0:
		return
	kick = minf(kick + [0.75, 0.5, 1.6, 1.0][info.gun], 1.9 if info.gun == GunModels.MARKSMAN else 1.3)
	flash_left = FLASH_SECONDS
	flash.rotation.z = randf() * TAU
	flash.scale = Vector3(1, 1, 1.8) * randf_range(0.8, 1.25)
	flash.show()
	flash_light.show()


func _material(color: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = roughness
	# Draw as if much closer to the camera, so walls don't cut into the gun.
	material.use_z_clip_scale = true
	material.z_clip_scale = 0.15
	return material


func _box(material: Material, size: Vector3, at: Vector3, tilt := 0.0, parent: Node3D = self) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = size
	part.mesh = mesh
	part.material_override = material
	part.position = at
	part.rotation_degrees.x = tilt
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(part)
	return part
