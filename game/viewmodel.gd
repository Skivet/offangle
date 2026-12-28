extends Node3D
## What you hold in your hands. Purely visual: it never affects where bullets go.

## Draws them as if much closer to the camera, so walls don't cut into them.
const CLIP_SCALE := 0.15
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
var portal_gun: Node3D
var knife := Node3D.new()
var crosshair: Control
var swing := 0.0
var stabbing := false
var sprint := 0.0
var skin := -1
var slide := 0.0
var slide_sound := AudioStreamPlayer.new()
var grenades: Array[Node3D] = []
var slot := 0
var raise := 1.0
var portal_shots := 0
var hands := Hands.new()

var kick := 0.0
var sway := Vector2.ZERO
var bob_phase := 0.0
var bob_amount := 0.0
var flash_left := 0.0
var last_view := Vector3.ZERO


func _ready() -> void:
	for number in 5:
		var model := GunModels.build(number)
		for part: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
			part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(model)
		guns.append(model)
	portal_gun = guns[GunModels.PORTAL]
	slide_sound.stream = Sound.streams.slide
	slide_sound.volume_db = -9.0
	add_child(slide_sound)
	var held := GunModels.knife()
	held.rotation = Vector3(0.35, 0.35, -0.2)
	Style.dress_gun(held, Style.SKINS[0], CLIP_SCALE)
	knife.add_child(held)
	add_child(knife)
	Settings.changed.connect(_change_skin)
	_change_skin()
	crosshair = get_tree().root.find_child("Crosshair", true, false)
	player.swung.connect(_on_swung)
	for kind in 4:
		var grenade: Node3D = preload("res://grenades.gd").model(kind)
		grenade.position = Vector3(0.0, -0.02, -0.16)
		grenade.scale = Vector3.ONE * 0.9
		for part: MeshInstance3D in grenade.find_children("*", "MeshInstance3D", true, false):
			part.material_override.set_shader_parameter("clip_scale", CLIP_SCALE)
			part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(grenade)
		grenades.append(grenade)
	guns[0].get_node("Muzzle").add_child(muzzle)
	add_child(hands)
	hands.dress(People.LOOKS[0], Style.TEAMS[1], CLIP_SCALE)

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
	# A reload turns the magazine towards you, and the gun feels each step.
	var work := smoothstep(0.0, 0.12, progress) * (1.0 - smoothstep(0.88, 1.0, progress))
	var pushed := _bump(progress, Hands.IN + 0.005)
	var pulled := _bump(progress, Hands.BOLT)

	visible = player.get_fighters()[0].alive
	_show_slot(delta)
	var lowered := 1.0 - raise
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
	position += Hands.GUNS[gun].moved * work + Vector3(0, 0.010 * pushed, 0.014 * pulled)
	# With the sights up the view shows all recoil already, so they stay put.
	rotation = Vector3(kick * 0.045 * hip - lowered * 0.25 - carry * 0.15, sway.x * 0.8 * hip + carry * 0.6, lowered * 0.45)
	rotation += Hands.GUNS[gun].turned * work + Vector3(0.030 * pushed - 0.020 * pulled, 0.0, 0.0)
	# Held at an angle while sliding.
	slide = move_toward(slide, 1.0 if player.is_sliding() else 0.0, delta / 0.14)
	rotation.z += smoothstep(0.0, 1.0, slide) * 0.42 * hip
	position.y -= slide * 0.012 * hip
	if player.is_sliding() != slide_sound.playing and (slide_sound.playing or slide < 0.2):
		slide_sound.playing = player.is_sliding()

	# The stock is at your shoulder then, below what you see.
	guns[gun].get_node("Stock").visible = sights < 0.4
	# A pistol's slide jumps back with each shot.
	var blown_back := clampf(kick - 0.35, 0.0, 0.5) * 0.07

	swing = maxf(swing - delta / (0.5 if stabbing else 0.28), 0.0)
	var arc := sin(swing * PI)
	if stabbing:
		knife.position = Vector3(-0.08 * arc, 0.05 * arc, -0.22 * arc)
		knife.rotation = Vector3(0.1 * arc, 0.15 * arc, 0.0)
	else:
		knife.position = Vector3(lerpf(-0.3, 0.1, swing) * arc, 0.03 * arc, -0.1 * arc)
		knife.rotation = Vector3(0.0, 0.9 * arc, 0.9 * arc)

	if slot == 6:
		hands.hold_one(false, knife.transform * knife.get_child(0).transform, transform)
	elif slot >= 2 and slot <= 5:
		hands.hold_one(true, grenades[slot - 2].transform.orthonormalized(), transform)
	else:
		var number := GunModels.PORTAL if slot == 1 else gun
		hands.hold_gun(number, guns[number], progress if slot != 1 else -1.0, sights, transform, delta)
		if number == GunModels.PISTOL and progress < 0.0:
			guns[number].get_node("Slide").position.z = blown_back

	flash_left -= delta
	flash.visible = flash_left > 0.0
	flash_light.visible = flash.visible


## 1 at one moment of a reload, and 0 soon before and after it.
func _bump(progress: float, moment: float) -> float:
	return exp(-pow((progress - moment) / 0.022, 2.0)) if progress >= 0.0 else 0.0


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
	if portal_gun.visible:
		# It spins up with every portal.
		portal_gun.get_node("Ring").rotation.z += delta * (0.6 + kick * 14.0)
		portal_gun.get_node("Core").rotation.z -= delta * 0.9
		portal_gun.get_node("Core").position.y = 0.004 + sin(Time.get_ticks_msec() * 0.0022) * 0.004
	knife.visible = slot == 6
	for kind in 4:
		grenades[kind].visible = slot == kind + 2
	var shot := player.get_portal_shot()
	if shot[0] != portal_shots:
		portal_shots = shot[0]
		if portal_shots > 0:
			_light_portal_gun(preload("res://portals.gd").COLORS[shot[1]])
			if slot == 1:
				kick = 1.1


func _on_swung(info: Dictionary) -> void:
	if info.shooter == 0:
		swing = 1.0
		stabbing = info.stab


## Puts on the skin from the settings.
func _change_skin() -> void:
	if skin == Settings.values.gun_skin:
		return
	skin = Settings.values.gun_skin
	for model in guns:
		Style.dress_gun(model, Style.SKINS[skin], CLIP_SCALE)
		for part: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
			part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


## The charge glows in the color of the portal opened last.
func _light_portal_gun(color: Color) -> void:
	for part: MeshInstance3D in portal_gun.find_children("*", "MeshInstance3D", true, false):
		if part.get_meta("color", "") == "portal":
			part.material_override.set_shader_parameter("color", color)


func _on_shot(info: Dictionary) -> void:
	if info.shooter != 0:
		return
	kick = minf(kick + [0.75, 0.5, 1.6, 1.0][info.gun], 1.9 if info.gun == GunModels.MARKSMAN else 1.3)
	flash_left = FLASH_SECONDS
	flash.rotation.z = randf() * TAU
	flash.scale = Vector3(1, 1, 1.8) * randf_range(0.8, 1.25)
	flash.show()
	flash_light.show()
