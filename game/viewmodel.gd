extends Node3D
## The rifle in your hands. Purely visual: it never affects where bullets go.

const REST := Vector3(0.15, -0.17, -0.42)
const FLASH_SECONDS := 0.03

@onready var player: Player = $"../.."
@onready var camera: Camera3D = $".."

var muzzle := Node3D.new()
var flash := MeshInstance3D.new()
var flash_light := OmniLight3D.new()
var magazine: MeshInstance3D

var kick := 0.0
var sway := Vector2.ZERO
var bob_phase := 0.0
var bob_amount := 0.0
var flash_left := 0.0
var last_view := Vector3.ZERO


func _ready() -> void:
	var metal := _material(Color(0.13, 0.135, 0.15), 0.45)
	var wood := _material(Color(0.36, 0.2, 0.1), 0.7)
	_box(metal, Vector3(0.045, 0.07, 0.28), Vector3(0, 0, 0))
	_box(metal, Vector3(0.038, 0.02, 0.24), Vector3(0, 0.043, 0.01))
	_box(wood, Vector3(0.046, 0.05, 0.17), Vector3(0, 0.0, -0.225))
	_box(metal, Vector3(0.018, 0.018, 0.3), Vector3(0, 0.012, -0.42))
	_box(metal, Vector3(0.01, 0.045, 0.012), Vector3(0, 0.04, -0.53))
	_box(metal, Vector3(0.024, 0.024, 0.05), Vector3(0, 0.012, -0.585))
	_box(wood, Vector3(0.04, 0.075, 0.2), Vector3(0, -0.02, 0.24))
	_box(wood, Vector3(0.036, 0.1, 0.045), Vector3(0, -0.075, 0.1), 20.0)
	magazine = _box(metal, Vector3(0.03, 0.17, 0.065), Vector3(0, -0.1, -0.07), -18.0)

	muzzle.position = Vector3(0, 0.012, -0.62)
	add_child(muzzle)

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
	var bob := Vector3(sin(bob_phase) * 0.005, -absf(cos(bob_phase)) * 0.005, 0) * bob_amount

	var progress := player.get_reload_progress()
	var lowered := 0.0
	if progress >= 0.0:
		lowered = smoothstep(0.0, 0.12, progress) * (1.0 - smoothstep(0.88, 1.0, progress))
	# Out with the old magazine, in with the new one.
	magazine.visible = not (progress > 0.15 and progress < 0.52)

	position = REST + bob + Vector3(sway.x, -sway.y - lowered * 0.05, kick * 0.055)
	rotation = Vector3(kick * 0.045 - lowered * 0.25, sway.x * 0.8, lowered * 0.45)

	flash_left -= delta
	flash.visible = flash_left > 0.0
	flash_light.visible = flash.visible


func _on_shot(_info: Dictionary) -> void:
	kick = minf(kick + 0.75, 1.3)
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


func _box(material: Material, size: Vector3, at: Vector3, tilt := 0.0) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = size
	part.mesh = mesh
	part.material_override = material
	part.position = at
	part.rotation_degrees.x = tilt
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(part)
	return part
