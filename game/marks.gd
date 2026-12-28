class_name Marks
extends MultiMeshInstance3D
## What bullets leave on the walls, the ground and everything else that stands
## around. Metal glows for a moment, and wood splinters.

const COUNT := 1024
const COOLS := 0.45
enum {STONE, METAL, WOOD}
## Half the width of a mark in each of them.
const REACH: Array[float] = [0.085, 0.075, 0.075]
const SHADER_NUMBER: Array[float] = [0.0, 1.0, 0.5]

var player: Player
var material := ShaderMaterial.new()
var next := 0
var hot := {}


func _ready() -> void:
	material.shader = preload("res://style/mark.gdshader")
	# Drawn before smoke, which then covers it.
	material.render_priority = -2
	material_override = material
	var mesh := QuadMesh.new()
	mesh.size = Vector2(2, 2)
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_colors = true
	multimesh.use_custom_data = true
	multimesh.mesh = mesh
	multimesh.instance_count = COUNT
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	# They can be anywhere on the map, so never cull them as a group.
	custom_aabb = AABB(Vector3(-100, -20, -100), Vector3(200, 60, 200))
	clear()


func clear() -> void:
	multimesh.visible_instance_count = 0
	next = 0
	hot.clear()


func add(at: Vector3, normal: Vector3, made_of: int) -> void:
	var up := Vector3.RIGHT if absf(normal.y) > 0.9 else Vector3.UP
	var facing := Basis.looking_at(-normal, up)
	var reach := REACH[made_of] * randf_range(0.88, 1.12)
	var room := player.get_surface_room(at, normal, facing.x * reach, facing.y * reach)
	multimesh.set_instance_transform(next, Transform3D(facing.scaled_local(Vector3(reach, reach, 1.0)), at + normal * 0.004))
	multimesh.set_instance_custom_data(next, Color(room.x, room.y, room.z, room.w))
	var made := Color(SHADER_NUMBER[made_of], randf(), 0.0)
	multimesh.set_instance_color(next, made)
	hot.erase(next)
	if made_of == METAL:
		hot[next] = [made, 1.0]
	multimesh.visible_instance_count = maxi(multimesh.visible_instance_count, next + 1)
	next = (next + 1) % COUNT


func _process(delta: float) -> void:
	for i: int in hot.keys():
		var made: Color = hot[i][0]
		var heat: float = maxf(hot[i][1] - delta / COOLS, 0.0)
		hot[i][1] = heat
		made.b = heat * heat
		multimesh.set_instance_color(i, made)
		if heat == 0.0:
			hot.erase(i)
