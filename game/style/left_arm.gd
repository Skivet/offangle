class_name LeftArm
extends Skeleton3D
## The left arm of someone else. It stands where the feet are, like the model,
## and bends at the elbow to bring the hand anywhere within reach.

## From the wrist to what the hand closes around.
const GRAB := Vector3(0.054, 0.043, -0.020)
## Where the hand goes for a fresh magazine: a pouch on the belt.
const POUCH := Vector3(-0.185, 1.04, -0.205)
## Beside a pistol's grip, and up as a guard when the other hand has a knife or
## a grenade.
const ON_PISTOL := Vector3(0.062, 1.236, -0.205)
const ON_GUARD := Vector3(-0.030, 1.235, -0.300)
## The side of the bomb, while planting it.
const ON_BOMB := Vector3(-0.085, 1.215, -0.290)

## The shoulder, the elbow and the wrist as they were modeled.
var shoulder: Vector3
var elbow: Vector3
var wrist: Vector3
## Where the wrist is now, and where it was when the bones were last turned.
var at: Vector3
var bent: Vector3


static func make(mesh: Mesh, weights: Skin, rests: Dictionary) -> LeftArm:
	var arm := LeftArm.new()
	for bone: String in rests:
		arm.set_bone_rest(arm.add_bone(bone), rests[bone])
	arm.reset_bone_poses()
	arm.shoulder = arm._joint("Upper")
	arm.elbow = arm._joint("Fore")
	arm.wrist = arm._joint("Hand")
	arm.at = arm.wrist
	arm.bent = arm.wrist
	var skin := MeshInstance3D.new()
	skin.mesh = mesh
	skin.skin = weights
	# The hand goes further than where it was modeled.
	skin.extra_cull_margin = 0.5
	arm.add_child(skin)
	skin.skeleton = NodePath("..")
	return arm


## Brings the wrist closer to a place, and all the way within a moment.
func reach(goal: Vector3, haste: float, delta: float) -> void:
	at = goal if at.distance_to(goal) < 0.001 else at.lerp(goal, 1.0 - exp(-haste * delta))
	# Turning bones costs a little, so leave a resting arm alone.
	if at.distance_to(bent) > 0.0005 or (at == goal and bent != goal):
		bent = at
		_bend()


func _bend() -> void:
	var upper := shoulder.distance_to(elbow)
	var lower := elbow.distance_to(wrist)
	var way := (at - shoulder).normalized()
	var far := clampf(at.distance_to(shoulder), 0.12, upper + lower - 0.004)
	var along := (upper * upper - lower * lower + far * far) / (2.0 * far)
	# The elbow stays on the side where it was modeled.
	var straight := (wrist - shoulder).normalized()
	var out := (elbow - shoulder).slide(straight).normalized()
	var out_now := out.slide(way).normalized()
	var elbow_now := shoulder + way * along + out_now * sqrt(maxf(upper * upper - along * along, 0.0))
	var wrist_now := shoulder + way * far
	var turn := _facing(elbow_now - shoulder, out_now) * _facing(elbow - shoulder, out).inverse()
	_place("Upper", shoulder, turn, shoulder)
	turn = _facing(wrist_now - elbow_now, out_now) * _facing(wrist - elbow, out).inverse()
	_place("Fore", elbow, turn, elbow_now)
	# The hand keeps some of its own direction.
	_place("Hand", wrist, Basis(Quaternion.IDENTITY.slerp(turn.get_rotation_quaternion(), 0.65)), wrist_now)


func _facing(way: Vector3, up: Vector3) -> Basis:
	return Basis.looking_at(way, up)


func _joint(bone: String) -> Vector3:
	return get_bone_rest(find_bone(bone)).origin


func _place(bone: String, from: Vector3, turn: Basis, to: Vector3) -> void:
	var index := find_bone(bone)
	var rest := get_bone_rest(index)
	set_bone_pose(index, Transform3D(turn, to) * Transform3D(Basis(), -from) * rest)
