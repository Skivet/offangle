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

const LOOKS := [
	{"name": "Warden", "cloth": Color(0.23, 0.26, 0.30), "plate": Color(0.60, 0.64, 0.71), "dark": Color(0.10, 0.11, 0.14), "gear": Color(0.27, 0.29, 0.33)},
	{"name": "Specter", "cloth": Color(0.36, 0.37, 0.44), "plate": Color(0.12, 0.12, 0.17), "dark": Color(0.08, 0.08, 0.11), "gear": Color(0.18, 0.18, 0.24),
		"skin": Color(0.80, 0.58, 0.46), "hair": Color(0.66, 0.86, 0.86), "eyes": Color(0.95, 0.62, 0.16)},
	{"name": "Vesper", "cloth": Color(0.80, 0.79, 0.83), "plate": Color(0.17, 0.19, 0.29), "dark": Color(0.09, 0.09, 0.13), "gear": Color(0.15, 0.15, 0.21),
		"skin": Color(0.95, 0.76, 0.68), "hair": Color(0.72, 0.20, 0.16), "eyes": Color(0.25, 0.72, 0.62)},
	{"name": "Warden", "cloth": Color(0.33, 0.29, 0.26), "plate": Color(0.24, 0.25, 0.30), "dark": Color(0.09, 0.09, 0.11), "gear": Color(0.40, 0.37, 0.34)},
	{"name": "Specter", "cloth": Color(0.17, 0.18, 0.25), "plate": Color(0.55, 0.57, 0.66), "dark": Color(0.09, 0.09, 0.13), "gear": Color(0.24, 0.24, 0.31),
		"skin": Color(0.52, 0.34, 0.27), "hair": Color(0.88, 0.86, 0.90), "eyes": Color(0.40, 0.75, 0.95)},
	{"name": "Vesper", "cloth": Color(0.27, 0.23, 0.35), "plate": Color(0.62, 0.62, 0.70), "dark": Color(0.10, 0.09, 0.13), "gear": Color(0.20, 0.18, 0.25),
		"skin": Color(0.90, 0.69, 0.58), "hair": Color(0.17, 0.17, 0.27), "eyes": Color(0.70, 0.45, 0.90)},
]
## How far the knee is below the hip, as a share of the leg.
const KNEE := 0.49

## The meshes of each character by part, shared by everyone who looks like it.
static var _parts := {}


## Puts a person onto the joints that `fighters.gd` moves: `upper` turns with
## the body, `head` looks around, `gun` carries both arms, and each leg swings
## from the hip and bends at a child called Shin.
static func build(upper: Node3D, head: Node3D, legs: Array[Node3D], gun: Node3D, hip: float, look: Dictionary, team: Color) -> Array[ShaderMaterial]:
	var materials := _materials(look, team)
	var joints := {"Body": upper, "Head": head, "Arms": gun}
	for i in 2:
		var shin := Node3D.new()
		shin.name = "Shin"
		shin.position.y = -hip * KNEE
		legs[i].add_child(shin)
		joints["HipL" if i == 0 else "HipR"] = legs[i]
		joints["ShinL" if i == 0 else "ShinR"] = shin
	var meshes := _meshes(look.name)
	for part: String in joints:
		var model := MeshInstance3D.new()
		model.mesh = meshes[part]
		for surface in model.mesh.get_surface_count():
			model.set_surface_override_material(surface, materials[model.mesh.surface_get_material(surface).resource_name])
		# The arms are modeled around the feet, like the body.
		if part == "Arms":
			model.position = -gun.position
		joints[part].add_child(model)
	var all: Array[ShaderMaterial] = []
	all.assign(materials.values())
	return all


static func _meshes(character: String) -> Dictionary:
	if not _parts.has(character):
		var parts := {}
		var scene: Node = MODELS[character].instantiate()
		for model: MeshInstance3D in scene.find_children("*", "MeshInstance3D", true, false):
			parts[String(model.name)] = model.mesh
		scene.free()
		_parts[character] = parts
	return _parts[character]


static func _materials(look: Dictionary, team: Color) -> Dictionary:
	var m := {}
	for part: String in ["cloth", "plate", "dark", "gear"]:
		m[part] = Style.toon(look[part], team, 0.7 if part == "plate" else 0.15 if part == "gear" else 0.0)
	m.metal = Style.toon(Color(0.44, 0.47, 0.55), team, 0.9)
	m.team = Style.toon(team.lerp(Color(0.30, 0.30, 0.40), 0.22), team, 0.3)
	m.light = Style.toon(team, team, 0.0, 1.2)
	if look.has("skin"):
		m.skin = Style.toon(look.skin, team)
		m.skin.set_shader_parameter("shade", Color(0.85, 0.60, 0.68))
		m.skin.set_shader_parameter("edge_strength", 0.45)
		m.hair = Style.toon(look.hair, team, 0.25)
		m.hair.set_shader_parameter("edge_strength", 0.6)
		m.hair_dark = Style.toon(look.hair.darkened(0.32), team)
		m.hair_dark.set_shader_parameter("edge_strength", 0.4)
		m.hair_light = Style.toon(look.hair.lightened(0.16), team, 0.25)
		m.hair_light.set_shader_parameter("edge_strength", 0.6)
		m.eyes = Style.toon(look.eyes, team, 0.0, 0.55)
		m.white = Style.toon(Color(0.95, 0.94, 0.95), team, 0.0, 0.1)
		m.lash = Style.toon(Color(0.07, 0.05, 0.08), team)
		m.brow = Style.toon(look.hair.darkened(0.55), team)
		m.lips = Style.toon(look.skin.lerp(Color(0.72, 0.26, 0.28), 0.45), team)
		m.eyes_dark = Style.toon(look.eyes.darkened(0.62), team, 0.0, 0.1)
		m.shine = Style.toon(Color.WHITE, team, 0.0, 0.8)
		m.crease = Style.toon(look.skin.lerp(Color(0.35, 0.12, 0.16), 0.55), team)
		m.streak = Style.toon(Color(0.93, 0.92, 0.95), team, 0.25)
		for part: String in ["eyes", "eyes_dark", "shine", "crease", "white", "lash", "brow", "lips"]:
			m[part].set_shader_parameter("edge_strength", 0.0)
	return m
