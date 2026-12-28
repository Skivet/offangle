class_name People
## The people in a match. Three characters, each in two sets of colors. They are
## drawn within the same boxes that bullets hit, and wear their team's color in
## the same places: shoulders, collar or mask, knees, and every strip of light.
## `tools/make_people.py` sculpts them.

const MODELS := {
	"Warden": preload("res://style/people/warden.glb"),
	"Specter": preload("res://style/people/specter.glb"),
	"Vesper": preload("res://style/people/vesper.glb"),
}

const HAIR := preload("res://style/hair.gdshader")

const LOOKS := [
	{"name": "Warden", "cloth": Color(0.23, 0.26, 0.30), "plate": Color(0.60, 0.64, 0.71), "dark": Color(0.10, 0.11, 0.14), "gear": Color(0.27, 0.29, 0.33), "mark": Color(0.76, 0.66, 0.36), "trim": Color(0.76, 0.66, 0.36)},
	{"name": "Specter", "cloth": Color(0.33, 0.34, 0.40), "plate": Color(0.15, 0.15, 0.20), "dark": Color(0.08, 0.08, 0.11), "gear": Color(0.18, 0.18, 0.24), "trim": Color(0.62, 0.64, 0.70),
		"skin": Color(0.76, 0.56, 0.45), "hair": Color(0.50, 0.52, 0.54), "eyes": Color(0.86, 0.56, 0.20)},
	{"name": "Vesper", "cloth": Color(0.80, 0.80, 0.83), "plate": Color(0.62, 0.64, 0.72), "dark": Color(0.08, 0.08, 0.11), "gear": Color(0.16, 0.165, 0.21), "trim": Color(0.80, 0.64, 0.36),
		"skin": Color(0.88, 0.70, 0.61), "hair": Color(0.44, 0.19, 0.11), "eyes": Color(0.26, 0.64, 0.54)},
	{"name": "Warden", "cloth": Color(0.33, 0.29, 0.26), "plate": Color(0.24, 0.25, 0.30), "dark": Color(0.09, 0.09, 0.11), "gear": Color(0.40, 0.37, 0.34), "mark": Color(0.76, 0.74, 0.68), "trim": Color(0.70, 0.52, 0.34)},
	{"name": "Specter", "cloth": Color(0.33, 0.36, 0.33), "plate": Color(0.20, 0.22, 0.21), "dark": Color(0.09, 0.09, 0.11), "gear": Color(0.19, 0.19, 0.22), "trim": Color(0.66, 0.68, 0.70),
		"skin": Color(0.48, 0.32, 0.25), "hair": Color(0.70, 0.68, 0.66), "eyes": Color(0.34, 0.64, 0.86)},
	{"name": "Vesper", "cloth": Color(0.29, 0.28, 0.35), "plate": Color(0.62, 0.62, 0.70), "dark": Color(0.08, 0.08, 0.10), "gear": Color(0.36, 0.34, 0.36), "trim": Color(0.78, 0.60, 0.42),
		"skin": Color(0.80, 0.60, 0.49), "hair": Color(0.13, 0.12, 0.14), "eyes": Color(0.56, 0.40, 0.72)},
]
## How far the knee is below the hip, as a share of the leg.
const KNEE := 0.49

## The meshes of each character by part, shared by everyone who looks like it.
static var _parts := {}


## Puts a person onto the joints that `fighters.gd` moves: `upper` turns with
## the body, `head` looks around, `gun` carries both arms, and each leg swings
## from the hip and bends at a child called Shin. The left arm is a `LeftArm`
## with that name.
static func build(upper: Node3D, head: Node3D, legs: Array[Node3D], gun: Node3D, hip: float, look: Dictionary, team: Color) -> Array[ShaderMaterial]:
	var colors := materials(look, team)
	var joints := {"Body": upper, "Head": head, "ArmL": gun, "ArmR": gun}
	for i in 2:
		var shin := Node3D.new()
		shin.name = "Shin"
		shin.position.y = -hip * KNEE
		legs[i].add_child(shin)
		joints["HipL" if i == 0 else "HipR"] = legs[i]
		joints["ShinL" if i == 0 else "ShinR"] = shin
	var parts := _meshes(look.name)
	for part: String in joints:
		var model := MeshInstance3D.new()
		var whole: Node3D = model
		if part == "ArmL":
			model.free()
			whole = LeftArm.make(parts[part], parts.Skin, parts.Bones)
			whole.name = "LeftArm"
			model = whole.get_child(0)
		else:
			model.mesh = parts[part]
		for surface in model.mesh.get_surface_count():
			model.set_surface_override_material(surface, colors[model.mesh.surface_get_material(surface).resource_name])
		# The arms are modeled around the feet, like the body.
		if joints[part] == gun:
			whole.position = -gun.position
		joints[part].add_child(whole)
	var all: Array[ShaderMaterial] = []
	all.assign(colors.values())
	return all


static func _meshes(character: String) -> Dictionary:
	if not _parts.has(character):
		var parts := {}
		var scene: Node = MODELS[character].instantiate()
		for model: MeshInstance3D in scene.find_children("*", "MeshInstance3D", true, false):
			parts[String(model.name)] = model.mesh
			if model.skin:
				var bones: Skeleton3D = model.get_parent()
				parts.Skin = model.skin
				parts.Bones = {}
				for bone in bones.get_bone_count():
					parts.Bones[bones.get_bone_name(bone)] = bones.get_bone_global_rest(bone)
		scene.free()
		_parts[character] = parts
	return _parts[character]


## The look of every part of someone's clothes and face, by its name.
static func materials(look: Dictionary, team: Color) -> Dictionary:
	var m := {}
	for part: String in ["cloth", "plate", "dark", "gear"]:
		m[part] = Style.toon(look[part], team, 0.7 if part == "plate" else 0.15 if part == "gear" else 0.0)
	m.metal = Style.toon(Color(0.44, 0.47, 0.55), team, 0.9)
	m.trim = Style.toon(look.trim, team, 0.8)
	m.trim.set_shader_parameter("edge_strength", 0.2)
	m.team = Style.toon(team.lerp(Color(0.30, 0.30, 0.40), 0.22), team, 0.3)
	m.light = Style.toon(team, team, 0.0, 1.2)
	if look.has("mark"):
		m.mark = Style.toon(look.mark, team)
	if look.has("skin"):
		m.skin = Style.toon(look.skin, team)
		m.skin.set_shader_parameter("shade", Color(0.85, 0.60, 0.68))
		m.skin.set_shader_parameter("edge_strength", 0.45)
		m.skin.set_shader_parameter("paint_dark", Color(0.72, 0.64, 0.76))
		m.skin.set_shader_parameter("paint_over", look.skin.lerp(Color(0.80, 0.34, 0.30), 0.5))
		m.skin.set_shader_parameter("soft", 0.40)
		m.scar = Style.toon(look.skin.lerp(Color(0.95, 0.80, 0.76), 0.45), team)
		m.hair = _hair(look.hair, team)
		m.hair_dark = _hair(look.hair.darkened(0.38), team)
		m.hair_dark.set_shader_parameter("edge_strength", 0.0)
		m.hair_light = _hair(look.hair.lightened(0.10), team)
		m.eyes = Style.toon(look.eyes, team, 0.0, 0.35)
		m.eyes.set_shader_parameter("paint_dark", Color(0.10, 0.07, 0.16))
		m.eyes.set_shader_parameter("paint_over", look.eyes.lightened(0.45))
		m.white = Style.toon(Color(0.90, 0.88, 0.89), team, 0.0, 0.10)
		m.white.set_shader_parameter("paint_dark", Color(0.50, 0.46, 0.62))
		m.lash = Style.toon(Color(0.07, 0.05, 0.08), team)
		m.brow = Style.toon(look.hair.darkened(0.45).lerp(look.skin, 0.15), team)
		m.lips = Style.toon(look.skin.lerp(Color(0.90, 0.32, 0.34), 0.30), team)
		m.lips.set_shader_parameter("paint_dark", Color(0.58, 0.46, 0.54))
		m.lips.set_shader_parameter("paint_over", look.skin.lightened(0.35))
		m.lips.set_shader_parameter("soft", 0.40)
		m.shine = Style.toon(Color.WHITE, team, 0.0, 0.4)
		m.crease = Style.toon(look.skin.lerp(Color(0.35, 0.12, 0.16), 0.55), team)
		for part: String in ["eyes", "shine", "crease", "white", "lash", "brow", "lips", "scar"]:
			m[part].set_shader_parameter("edge_strength", 0.0)
	return m


static func _hair(color: Color, team: Color) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = HAIR
	material.set_shader_parameter("color", color)
	material.set_shader_parameter("tip", color.lightened(0.14))
	material.set_shader_parameter("shine", Color.from_hsv(color.h, color.s * 0.55, minf(color.v * 0.5 + 0.55, 1.0)))
	material.set_shader_parameter("edge", team)
	material.set_shader_parameter("edge_strength", 0.5)
	material.set_shader_parameter("soft", 0.20)
	return material
