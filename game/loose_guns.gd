extends Node3D
## Draws the guns nobody holds.

## The middle of a gun lying on its side, and of the thing the rules let fall,
## above the ground.
const LYING := 0.022
const MIDDLE := 0.05
## Beyond this many meters nobody could tell what it is.
const FAR := 60.0

@onready var player: Player = $"../Player"

var guns := {}


func _ready() -> void:
	process_priority = 5
	player.game_started.connect(_clear)


func _clear() -> void:
	for id: int in guns:
		guns[id].queue_free()
	guns.clear()


func _process(delta: float) -> void:
	var present := {}
	var fighters := []
	for loose in player.get_loose():
		var id: int = loose[0]
		present[id] = true
		var is_new := not guns.has(id)
		if is_new:
			if fighters.is_empty():
				fighters = player.get_fighters()
			guns[id] = _build(loose[1], fighters[loose[4]].skin)
			guns[id].rotation.y = fighters[loose[4]].yaw
			guns[id].set_meta("speed", loose[3])
		var gun: Node3D = guns[id]
		var place: Vector3 = loose[2] + Vector3.DOWN * (MIDDLE - LYING)
		# When someone else shoots it, the news arrives a little late. Portals and
		# new guns don't glide.
		var glides: bool = not is_new and gun.position.distance_to(place) < 1.0
		gun.position = gun.position.lerp(place, 1.0 - exp(-45.0 * delta)) if glides else place
		var falling: float = 0.0 if loose[5] else minf(loose[3] * 0.004, 1.0)
		gun.rotate_y(7.0 * falling * delta)
		var side: Node3D = gun.get_child(0)
		side.rotation.z = lerpf(side.rotation.z, PI / 2 - 0.7 * falling, 1.0 - exp(-18.0 * delta))
		# A sudden loss of speed is the ground.
		if loose[3] < gun.get_meta("speed") * 0.7 and gun.get_meta("speed") > 40.0:
			Sound.play_at("bounce", gun.position, -4.0, 4.0, 0.62)
		# A sudden gain is a bullet or a blast.
		elif loose[3] > gun.get_meta("speed") + 40.0:
			Sound.play_at("impact_metal", gun.position, -2.0, 5.0, randf_range(0.8, 0.95))
		gun.set_meta("speed", loose[3])
	for id: int in guns.keys():
		if not present.has(id):
			Sound.play_at("mag_in", guns[id].position + Vector3.UP * 0.5, -4.0, 3.0, 0.8)
			guns[id].queue_free()
			guns.erase(id)


func _build(model: int, skin: int) -> Node3D:
	var gun := Node3D.new()
	var side := GunModels.build(model)
	Style.dress_gun(side, Style.SKINS[skin % Style.SKINS.size()])
	for part: GeometryInstance3D in side.find_children("*", "GeometryInstance3D", true, false):
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		part.visibility_range_end = FAR
	gun.add_child(side)
	add_child(gun)
	return gun
