class_name Fall
extends RefCounted
## How someone goes down who was killed: the knees give in, the body tips over
## away from the shot, and what was in the hand drops beside it. Everything here
## is in the space of the feet, turned the way the person faced.

## Hips of someone lying down, and the soles of their feet, above the ground.
const LYING := 0.135
const SOLES := 0.05
const TIPPING := 0.58
## Where to try to fall, in degrees away from the shot's direction.
const WAYS := [0, 35, -35, 70, -70, 110, -110, 150, -150, 180]
const LENGTH := 1.15

var time := 0.0
var body: Dictionary
## Which way the head goes, and how the body turns to land on its back or front.
var way: Vector3
var twist: float
var on_back: bool
## How far the ground rises that way, as an angle.
var slope := 0.0
var in_head: bool
var hip: float
var standing: float
var was_upper: Transform3D
var was_head: Vector3
var soles: Array[Vector3] = []
## What drops, how it was held, and its way to the ground.
var dropped: Node3D
var held: Transform3D
var from: Transform3D
var to: Transform3D


## `push` is where the shot went, in the world.
func _init(player: Player, of: Dictionary, push: Vector3, headshot: bool) -> void:
	body = of
	in_head = headshot
	hip = body.hip
	var root: Node3D = body.root
	push.y = 0.0
	if push.length() < 0.01:
		push = root.basis.z
	_find_room(player, root, push.normalized())
	# From here on, 0 is ahead and PI behind.
	var angle := atan2(-way.x, -way.z)
	on_back = absf(angle) > PI / 2
	twist = 0.75 * (angle - signf(angle) * PI if on_back else angle)

	was_upper = body.upper.transform
	was_head = body.head.rotation
	standing = (was_upper * Vector3(0, hip, 0)).y
	for leg: Node3D in body.legs:
		var shin: Node3D = leg.get_node("Shin")
		soles.append(leg.transform * shin.transform * Vector3(0, -hip * (1.0 - People.KNEE), 0))

	for thing: Node3D in body.guns + [body.knife] + body.grenades:
		if thing.visible:
			dropped = thing
	if dropped:
		held = dropped.transform
		from = root.global_transform.affine_inverse() * dropped.global_transform
		var beside := Vector3(0.50, 0, 0) + way * 0.15
		var ground := player.land(root.global_transform * from.origin, root.global_transform * (Vector3(beside.x, from.origin.y, beside.z)))
		# Flat on its side.
		var lying := Basis(Vector3.UP, randf_range(-1.2, 1.2)) * Basis(Vector3.BACK, PI / 2)
		to = Transform3D(lying, root.global_transform.affine_inverse() * ground + Vector3(0, 0.02, 0))


## Falls where no wall is in the way and the ground goes on.
func _find_room(player: Player, root: Node3D, push: Vector3) -> void:
	var middle := root.global_position + Vector3(0, 0.5, 0)
	var most := -1.0
	for degrees: int in WAYS:
		var there := push.rotated(Vector3.UP, deg_to_rad(degrees))
		var end := player.land(middle, middle + there * LENGTH)
		var rise := end.y - root.global_position.y
		var room := Vector2(end.x - middle.x, end.z - middle.z).length()
		var worth := room - (0.6 if absf(rise) > 0.6 else 0.0)
		if worth > most + 0.05:
			most = worth
			way = root.global_basis.inverse() * there
			slope = atan2(rise, maxf(room, 0.4)) if absf(rise) < 0.6 else 0.0
		if worth > LENGTH - 0.08:
			return


func advance(delta: float) -> void:
	# Someone who lies still costs nothing.
	if time > 2.0:
		return
	time += delta
	var late := 0.0 if in_head else 0.05
	var t := maxf(time - late, 0.0)
	var share := clampf(t / TIPPING, 0.0, 1.0)
	var tipped := pow(share, 1.7)
	var after := maxf(t - TIPPING, 0.0)
	var tilt := (1.53 - slope) * tipped - 0.06 * exp(-9.0 * after) * absf(sin(15.0 * after))
	var turned := Basis(Vector3.UP.cross(way), tilt) * Basis(Vector3.UP, twist * smoothstep(0.1, 1.0, share))
	var middle := way * 0.24 * smoothstep(0.0, 1.0, share)
	middle.y = maxf(standing - 5.4 * t * t, LYING)
	var goal := Transform3D(turned, middle - turned * Vector3(0, hip, 0))
	body.upper.transform = was_upper.interpolate_with(goal, smoothstep(0.0, 0.14, time))

	# A hit in the head throws it back first.
	var whip := 0.7 * sin(minf(time / 0.28, 1.0) * PI) if in_head else 0.0
	var loll := Vector3(-0.12 if on_back else 0.30, 0.55 * signf(twist + 0.01), 0.15)
	body.head.rotation = was_head.lerp(loll, smoothstep(0.1, 0.6, time)) + Vector3(whip * (1.0 if on_back else -1.0), 0, 0)

	var settle := smoothstep(0.0, 0.3, time)
	var arms: Node3D = body.gun
	arms.rotation = arms.rotation.lerp(Vector3.ZERO, settle)
	arms.position = arms.position.lerp(body.gun_rest, settle)
	var arm: LeftArm = body.arm
	arm.reach(Vector3(-0.60, 1.30, 0.07) if on_back else Vector3(-0.46, 1.70, -0.06), 7.0, delta)

	var side: Vector3 = (body.upper.basis * Vector3.RIGHT).slide(Vector3.UP).normalized()
	var front: Vector3 = body.upper.basis * Vector3.FORWARD
	var gone := smoothstep(0.06, 0.55, time)
	for i in 2:
		var out: float = i * 2 - 1
		var rest: Vector3 = way * [-0.44, -0.24][i] + side * out * [0.13, 0.20][i]
		rest.y = SOLES
		var sole := soles[i].lerp(rest, gone)
		var knee_to: Vector3 = Vector3(front.x, maxf(front.y, 0.0), front.z) * (1.0 - 0.5 * gone) + side * out * (0.15 + 0.9 * gone)
		_bend_leg(body.legs[i], body.upper.transform * Vector3(out * body.hip_width, hip, 0), sole, knee_to)

	if dropped:
		var flown := clampf(time / 0.45, 0.0, 1.0)
		var at := from.origin.lerp(to.origin, flown)
		at.y = maxf(from.origin.y + 0.6 * time - 4.9 * time * time, to.origin.y)
		var spin := from.basis.get_rotation_quaternion().slerp(to.basis.get_rotation_quaternion(), smoothstep(0.0, 1.0, flown))
		dropped.global_transform = body.root.global_transform * Transform3D(Basis(spin), at)


## Skips to the end, for someone who was found dead.
func finish() -> void:
	for i in 90:
		advance(1.0 / 60.0)
	time = 3.0


## Puts everything back where the living have it.
func undo() -> void:
	if dropped:
		dropped.transform = held


## A straight leg from hip to sole that bends at the knee, towards `knee_to`.
func _bend_leg(leg: Node3D, at: Vector3, sole: Vector3, knee_to: Vector3) -> void:
	var upper := hip * People.KNEE
	var lower := hip - upper
	var down := (sole - at).normalized()
	var far := clampf(at.distance_to(sole), 0.15, hip - 0.002)
	var along := (upper * upper - lower * lower + far * far) / (2.0 * far)
	var knee := at + down * along + knee_to.slide(down).normalized() * sqrt(maxf(upper * upper - along * along, 0.0))
	knee.y = maxf(knee.y, 0.07)
	var thigh := (knee - at).normalized()
	var shin := (at + down * far - knee).normalized()
	var up := -thigh
	var back := -(knee_to.slide(thigh).normalized())
	leg.transform = Transform3D(Basis(up.cross(back), up, back), at)
	leg.get_node("Shin").rotation = Vector3(-thigh.angle_to(shin), 0, 0)
