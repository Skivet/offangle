class_name Hands
extends Node3D
## Your own hands and forearms. Everything is placed in the space of the gun, and
## each hand is bent around whatever it holds. `tools/make_hands.py` sculpts them.

const MODELS := {"Warden": preload("res://style/people/hands_warden.glb")}
const DIGITS := ["Thumb", "Index", "Middle", "Ring", "Little"]
## Which way the left thumb points in the model, and its back.
const THUMB_ALONG := Vector3(0.619, -0.200, -0.759)
const THUMB_BACK := Vector3(0.366, 0.930, 0.053)

# How far the three joints of each digit bend, in degrees. The thumb can also
# swing towards the palm and turn around the hand.
const AROUND_GRIP := [[10.0, 30.0, 20.0, 0.0, 50.0], [4.0, 80.0, 88.0], [48.0, 92.0, 50.0], [50.0, 92.0, 50.0], [54.0, 90.0, 50.0]]
const AROUND_PISTOL := [[10.0, 24.0, 16.0, 0.0, 44.0], [2.0, 62.0, 92.0], [48.0, 92.0, 50.0], [50.0, 92.0, 50.0], [54.0, 90.0, 50.0]]
const AROUND_HAND := [[6.0, 16.0, 12.0, 0.0, 36.0], [44.0, 62.0, 26.0], [48.0, 62.0, 28.0], [50.0, 62.0, 28.0], [54.0, 60.0, 28.0]]
const UNDER_BARREL := [[8.0, 14.0, 10.0, 6.0, 30.0], [34.0, 48.0, 22.0], [38.0, 50.0, 24.0], [40.0, 50.0, 24.0], [42.0, 50.0, 24.0]]
const AROUND_MAGAZINE := [[8.0, 26.0, 18.0, 0.0, 42.0], [30.0, 72.0, 34.0], [34.0, 74.0, 36.0], [38.0, 74.0, 36.0], [42.0, 72.0, 36.0]]
const ON_BOLT := [[6.0, 30.0, 24.0, 0.0, 36.0], [56.0, 88.0, 36.0], [60.0, 90.0, 36.0], [72.0, 90.0, 44.0], [80.0, 88.0, 44.0]]
const OVER_SLIDE := [[12.0, 28.0, 22.0, 0.0, 40.0], [40.0, 60.0, 30.0], [44.0, 62.0, 30.0], [48.0, 62.0, 30.0], [52.0, 60.0, 30.0]]
const FIST := [[16.0, 44.0, 34.0, 0.0, 56.0], [60.0, 94.0, 60.0], [64.0, 94.0, 60.0], [68.0, 94.0, 60.0], [72.0, 92.0, 60.0]]
const OPEN := [[2.0, 8.0, 6.0, 0.0, 14.0], [10.0, 16.0, 10.0], [8.0, 14.0, 10.0], [12.0, 16.0, 10.0], [16.0, 18.0, 12.0]]
const POINTING := [[16.0, 40.0, 30.0, 0.0, 50.0], [22.0, 16.0, 8.0], [58.0, 84.0, 50.0], [62.0, 86.0, 50.0], [66.0, 86.0, 50.0]]
const AROUND_GRENADE := [[4.0, 30.0, 26.0, 0.0, 48.0], [26.0, 54.0, 40.0], [30.0, 54.0, 40.0], [34.0, 54.0, 40.0], [38.0, 52.0, 40.0]]

# How far the left forearm is turned against the palm, so that its armor shows.
const UNDER_TWIST := 88.0
const SIDE_TWIST := 35.0

## When a reload does what, as shares of it. The sounds are in `sound.gd`.
const AT_MAGAZINE := 0.11
const OUT := 0.14
const IN := 0.48
const BOLT := 0.84
## The slot of the bomb.
const BOMB := 9
## When the code is in, as a share of planting.
const TYPED := 0.46

# A hold is a wrist (where, then degrees: yaw, pitch, roll), the bend of the
# fingers, and the turn of the forearm. For each gun, in the order of GunModels:
#   right, left: where the hands rest
#   magazine, bolt: the hold on each, before it moves
#   well: the way the magazine slides out, and how far until it is free
#   loads: the part that moves for the first round, how far, and with which hand
#   by_hand: the right hand works the bolt after every shot
#   pump: the left hand rests on that part and moves along
#   turned, moved: how the gun is held up during a reload
const GUNS := [
	{
		"right": [Vector3(0.031, -0.076, 0.158), Vector3(4, -10, -90), AROUND_GRIP, -20.0],
		"left": [Vector3(-0.056, -0.060, -0.232), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
		"magazine": [Vector3(-0.030, -0.150, -0.030), Vector3(-6, 18, 90), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(-0.080, -0.022, -0.082), Vector3(-14, 8, 84), ON_BOLT, SIDE_TWIST],
		"well": Vector3(0.0, -0.93, -0.37), "free": 0.065, "loads": "Bolt", "travel": 0.055, "with": 0,
		"turned": Vector3(0.20, -0.10, -0.42), "moved": Vector3(-0.045, 0.035, 0.02),
	},
	{
		"right": [Vector3(0.031, -0.076, 0.148), Vector3(4, -10, -90), AROUND_GRIP, -20.0],
		"left": [Vector3(-0.060, -0.056, -0.126), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
		"magazine": [Vector3(-0.030, -0.158, 0.010), Vector3(-6, 14, 90), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(-0.074, -0.015, 0.004), Vector3(-14, 8, 84), ON_BOLT, SIDE_TWIST],
		"well": Vector3(0.0, -0.996, -0.087), "free": 0.065, "loads": "Bolt", "travel": 0.045, "with": 0,
		"turned": Vector3(0.20, -0.10, -0.42), "moved": Vector3(-0.045, 0.045, -0.01),
	},
	{
		"right": [Vector3(0.031, -0.078, 0.163), Vector3(4, -10, -90), AROUND_GRIP, -20.0],
		"left": [Vector3(-0.058, -0.061, -0.222), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
		"magazine": [Vector3(-0.034, -0.112, 0.004), Vector3(-6, 14, 90), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(0.088, -0.014, 0.134), Vector3(14, 4, -84), ON_BOLT, -20.0],
		"well": Vector3(0.0, -0.99, -0.14), "free": 0.055, "loads": "Bolt", "travel": 0.060, "with": 1,
		"turned": Vector3(0.18, -0.06, -0.30), "moved": Vector3(-0.045, 0.030, 0.0),
	},
	{
		"right": [Vector3(0.031, -0.060, 0.140), Vector3(4, -6, -90), AROUND_PISTOL, -20.0],
		"left": [Vector3(-0.047, -0.088, 0.112), Vector3(-26, 14, 84), AROUND_HAND, SIDE_TWIST],
		"magazine": [Vector3(-0.034, -0.172, 0.140), Vector3(-10, 14, 76), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(-0.064, 0.045, 0.105), Vector3(-30, 14, 48), OVER_SLIDE, 10.0],
		"well": Vector3(0.0, -0.979, 0.205), "free": 0.115, "loads": "Slide", "travel": 0.036, "with": 0,
		"turned": Vector3(0.22, 0.10, -0.30), "moved": Vector3(-0.075, 0.060, -0.02),
	},
	{
		"right": [Vector3(0.032, -0.062, 0.142), Vector3(4, -6, -90), AROUND_PISTOL, -20.0],
		"left": [Vector3(-0.049, -0.090, 0.114), Vector3(-26, 14, 84), AROUND_HAND, SIDE_TWIST],
		"magazine": [Vector3(-0.036, -0.178, 0.142), Vector3(-10, 14, 76), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(-0.067, 0.049, 0.108), Vector3(-30, 14, 48), OVER_SLIDE, 10.0],
		"well": Vector3(0.0, -0.979, 0.205), "free": 0.115, "loads": "Slide", "travel": 0.044, "with": 0,
		"turned": Vector3(0.22, 0.10, -0.30), "moved": Vector3(-0.075, 0.060, -0.02),
	},
	{
		"right": [Vector3(0.031, -0.078, 0.158), Vector3(4, -10, -90), AROUND_GRIP, -20.0],
		"left": [Vector3(-0.060, -0.074, -0.216), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
		"magazine": [Vector3(-0.036, -0.138, 0.000), Vector3(-6, 14, 90), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(-0.060, -0.074, -0.216), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
		"well": Vector3(0.0, -0.985, -0.17), "free": 0.065, "loads": "Bolt", "travel": 0.085, "with": 0, "pump": true,
		"turned": Vector3(0.20, -0.10, -0.38), "moved": Vector3(-0.045, 0.040, 0.0),
	},
	{
		"right": [Vector3(0.031, -0.078, 0.163), Vector3(4, -10, -90), AROUND_GRIP, -20.0],
		"left": [Vector3(-0.061, -0.069, -0.250), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
		"magazine": [Vector3(-0.037, -0.126, -0.010), Vector3(-6, 14, 90), AROUND_MAGAZINE, SIDE_TWIST],
		"bolt": [Vector3(0.101, -0.036, 0.134), Vector3(14, 4, -84), ON_BOLT, -20.0],
		"well": Vector3(0.0, -0.99, -0.14), "free": 0.065, "loads": "Bolt", "travel": 0.085, "with": 1, "by_hand": true,
		"turned": Vector3(0.18, -0.06, -0.26), "moved": Vector3(-0.045, 0.030, 0.0),
	},
	{
		"right": [Vector3(0.031, -0.082, 0.198), Vector3(4, -10, -90), AROUND_GRIP, -20.0],
		"left": [Vector3(-0.066, -0.074, 0.006), Vector3(-50, 8, 180), UNDER_BARREL, UNDER_TWIST],
	},
]

## Of the left and the right arm.
var arms: Array[Node3D] = []
var bones: Array[Skeleton3D] = []
## The gun in hand, and how the left hand holds it right now.
var held := -1
var left := []
## Whether the next gun is already held firmly, as when you begin to watch someone.
var settled := false
## What each hand was last bent to: every change costs some work.
var bent := [[], []]
var aimed: Array[Quaternion] = [Quaternion(), Quaternion()]


func dress(look: Dictionary, team: Color, clip_scale: float) -> void:
	# This close, bright armor would draw the eye away from the sights.
	look = look.duplicate()
	look.plate = look.plate.darkened(0.30)
	var colors := People.materials(look, team)
	colors.plate.set_shader_parameter("metal", 0.15)
	var scene: Node3D = MODELS[look.name].instantiate()
	add_child(scene)
	for side: String in ["Left", "Right"]:
		arms.append(scene.find_child(side + "Arm", true, false))
		bones.append(arms[-1].find_children("*", "Skeleton3D", true, false)[0])
		var model: MeshInstance3D = arms[-1].find_children("*", "MeshInstance3D", true, false)[0]
		model.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		# Always in view, and bent far from how it was modeled.
		model.extra_cull_margin = 2.0
		for surface in model.mesh.get_surface_count():
			var material: ShaderMaterial = colors[model.mesh.surface_get_material(surface).resource_name]
			material.set_shader_parameter("clip_scale", clip_scale)
			model.set_surface_override_material(surface, material)


## Both hands on a gun. `reload` is how far that is, or below 0. `view` is where
## the gun is before your eyes.
## `cycle` is how far back the last shot threw what loads the next round, and a
## gun that is `empty` keeps it there.
func hold_gun(number: int, gun: Node3D, reload: float, sights: float, view: Transform3D, delta: float, cycle := 0.0, empty := false) -> void:
	var how: Dictionary = GUNS[number]
	var rest := [_hold(how.right), _hold(how.left)]
	if number != held:
		held = number
		# The left hand comes up a moment after the gun.
		left = rest[1] if settled else [rest[1][0].translated(Vector3(-0.07, -0.20, 0.10)), OPEN, rest[1][2]]
	settled = false
	arms[0].show()
	if how.has("loads"):
		var magazine: Node3D = gun.get_node("Magazine")
		var moving: Node3D = gun.get_node(how.loads)
		magazine.transform = _magazine_at(how, reload)
		var pulled := smoothstep(BOLT - 0.07, BOLT, reload) * (1.0 - smoothstep(BOLT + 0.02, BOLT + 0.035, reload))
		if empty and reload < BOLT + 0.02:
			pulled = 1.0
		moving.position.z = how.travel * maxf(pulled, cycle)
		if how.has("pump"):
			# The hand that holds the gun up also does the loading.
			rest[1][0].origin.z += moving.position.z
		if how.has("by_hand") and reload < 0.0 and cycle > 0.0:
			rest[0] = _reach(rest[0], _hold(how.bolt, moving.transform), smoothstep(0.0, 0.35, cycle))
		if reload >= 0.0:
			var on_magazine := _hold(how.magazine, magazine.transform)
			var on_bolt := _hold(how.bolt, moving.transform)
			var grab := smoothstep(0.0, AT_MAGAZINE, reload)
			var reach := smoothstep(IN + 0.03, BOLT - 0.14, reload)
			var back := smoothstep(BOLT + 0.02, 0.99, reload)
			# Whichever hand doesn't load the round goes back to its place.
			var after: Array = on_bolt if how.with == 0 else rest[1]
			left = _reach(rest[1], on_magazine, grab) if reach <= 0.0 else _reach(on_magazine, after, reach)
			if how.with == 0 and back > 0.0:
				left = _reach(on_bolt, rest[1], back)
			elif how.with == 1:
				rest[0] = _reach(rest[0], on_bolt, reach * (1.0 - back))
	if reload < 0.0 and left != rest[1]:
		# A reload that was broken off ends softly.
		left = rest[1] if left[0].is_equal_approx(rest[1][0]) else _between(left, rest[1], 1.0 - exp(-22.0 * delta))

	var eye := view.affine_inverse()
	var elbow := Vector3(-0.12, -0.44, -0.12) if GunModels.is_sidearm(number) else Vector3(-0.13, -0.42, -0.30)
	_place(0, left, eye * elbow.lerp(Vector3(-0.20, -0.36, -0.28), sights))
	_place(1, rest[0], eye * Vector3(0.27, -0.42, -0.02).lerp(Vector3(0.22, -0.36, 0.02), sights))


## A knife or a grenade in the right hand alone. `at` is where it is, and `let_go`
## how far the hand has opened.
func hold_one(grenade: bool, at: Transform3D, view: Transform3D, let_go := 0.0) -> void:
	held = -1
	arms[0].hide()
	var turned := _at(Vector3.ZERO, 14.0, 16.0, -96.0) if grenade else _at(Vector3.ZERO, 6.0, -34.0, -104.0)
	# What the fingers close around, seen from the wrist.
	var inside := Vector3(0.0, -0.046, -0.082) if grenade else Vector3(0.0, -0.031, -0.086)
	var spot := Vector3(0.0, -0.004, 0.0) if grenade else Vector3(0.0, 0.0, 0.054)
	turned.origin = spot - turned.basis * inside
	var wrist := at * turned
	# The elbow follows along, so that no swing bends the wrist too far.
	var elbow := (view.affine_inverse() * Vector3(0.30, -0.44, -0.10)).lerp(wrist * Vector3(0.0, 0.0, 0.34), 0.25 if grenade else 0.35)
	var pose := AROUND_GRENADE if grenade else FIST
	_place(1, [wrist, pose if let_go <= 0.0 else _mix(pose, OPEN, let_go), -20.0], elbow)


## Both hands hold the bomb by its sides. `moved` is where it went from its place,
## and `let_go` how far the hands have opened.
func carry_bomb(view: Transform3D, moved: Transform3D, let_go := 0.0) -> void:
	held = -1
	arms[0].show()
	var eye := view.affine_inverse()
	for side in 2:
		var hold := _beside_bomb(side)
		_place(side, [moved * hold[0], hold[1] if let_go <= 0.0 else _mix(hold[1], OPEN, let_go), hold[2]], eye * Vector3([-0.26, 0.26][side], -0.44, -0.10))


func _beside_bomb(side: int) -> Array:
	var way := 1.0 if side == 0 else -1.0
	return [_at(Vector3(-0.125 * way, -0.010, 0.085), -16.0 * way, 6.0, 78.0 * way), AROUND_MAGAZINE, SIDE_TWIST]


## Planting: the left hand holds the bomb. The right one types on it, pulls the
## pin by its ring at `ring`, and takes hold too. `share` goes from 0 to 1.
func hold_bomb(view: Transform3D, time: float, share: float, ring: Vector3) -> void:
	held = -1
	arms[0].show()
	var eye := view.affine_inverse()
	var hold := _beside_bomb(0)
	_place(0, hold, eye * Vector3(-0.26, -0.44, -0.10))
	# One key after the other, each a little further along.
	var key := floorf(time * 5.0)
	var press := sin(fposmod(time * 5.0, 1.0) * PI)
	var spot := Vector3(0.062 + 0.022 * sin(key * 2.4), 0.095 - 0.016 * press, 0.120 + 0.010 * cos(key * 1.7))
	var typing := [_at(spot, 14.0, -24.0, -8.0), POINTING, -10.0]
	var on_ring := [_at(ring + Vector3(0.050, 0.012, 0.082), 14.0, 8.0, -84.0), ON_BOLT, SIDE_TWIST]
	var right := _reach(typing, on_ring, smoothstep(TYPED, Objective.PULLS, share))
	if share > Objective.PIN_GONE:
		right = _between(on_ring, _beside_bomb(1), smoothstep(Objective.PIN_GONE, 0.95, share))
	_place(1, right, eye * Vector3(0.28, -0.40, -0.02))


## The left hand pulls the pin of a grenade that was at `at`, and leaves with it.
func pull_pin(at: Transform3D, view: Transform3D, share: float) -> void:
	arms[0].visible = share < 1.0
	if share >= 1.0:
		return
	var away := Vector3(-0.26, -0.24, 0.10) * share * share
	var wrist := _at(at.origin + Vector3(-0.050, 0.012, 0.082) + away, -14.0, 8.0 - 20.0 * share, 84.0)
	_place(0, [wrist, ON_BOLT, SIDE_TWIST], view.affine_inverse() * Vector3(-0.20, -0.42, -0.16))


## Out along the well, down out of sight, and a fresh one back the same way.
func _magazine_at(how: Dictionary, reload: float) -> Transform3D:
	var loose := smoothstep(OUT - 0.01, OUT + 0.04, reload) * (1.0 - smoothstep(IN - 0.045, IN, reload))
	var away := smoothstep(OUT + 0.025, OUT + 0.15, reload) * (1.0 - smoothstep(IN - 0.15, IN - 0.04, reload))
	return Transform3D(Basis.from_euler(Vector3(0.35, 0.25, -0.5) * away), how.well * how.free * loose + Vector3(-0.10, -0.34, 0.10) * away)


## Reads a hold from the table, on something that may have moved.
func _hold(hold: Array, on := Transform3D()) -> Array:
	return [on * _at(hold[0], hold[1].x, hold[1].y, hold[1].z), hold[2], hold[3]]


## From one hold to the next, a little away from the gun on the way.
func _reach(from: Array, to: Array, share: float) -> Array:
	var hold := _between(from, to, share)
	hold[0].origin += Vector3(-0.035 * signf(-from[0].origin.x), -0.020, 0.0) * sin(share * PI)
	return hold


func _between(from: Array, to: Array, share: float) -> Array:
	if share <= 0.0 or share >= 1.0:
		return from if share <= 0.0 else to
	return [from[0].interpolate_with(to[0], share), _mix(from[1], to[1], share), lerpf(from[2], to[2], share)]


func _mix(from: Array, to: Array, share: float) -> Array:
	var mixed := []
	for digit in from.size():
		var angles := []
		for i in from[digit].size():
			angles.append(lerpf(from[digit][i], to[digit][i], share))
		mixed.append(angles)
	return mixed


## A wrist, turned by degrees around the fingers' direction, up, and sideways.
static func _at(spot: Vector3, yaw: float, pitch: float, roll: float) -> Transform3D:
	return Transform3D(Basis.from_euler(Vector3(deg_to_rad(pitch), deg_to_rad(yaw), deg_to_rad(roll))), spot)


## Puts a wrist in its place, points the forearm at the elbow and bends the
## fingers.
func _place(side: int, hold: Array, elbow: Vector3) -> void:
	var wrist: Transform3D = hold[0]
	var pose: Array = hold[1]
	arms[side].transform = wrist
	var away := (wrist.affine_inverse() * elbow).normalized()
	var forearm := Quaternion(Vector3.BACK, away) * _around(Vector3.BACK, hold[2], 1.0)
	if forearm.angle_to(aimed[side]) > 0.004:
		aimed[side] = forearm
		_turn(side, "Forearm", forearm)
	if pose == bent[side]:
		return
	bent[side] = pose
	var sign := 1.0 if side == 0 else -1.0
	for digit in DIGITS.size():
		var angles: Array = pose[digit]
		var thumb := digit == 0
		var axis := THUMB_ALONG.cross(THUMB_BACK).normalized() if thumb else Vector3.RIGHT
		for i in 3:
			var turn := _around(axis, -angles[i], sign)
			if thumb and i == 0:
				turn = _around(Vector3.FORWARD, angles[4], sign) * _around(THUMB_BACK, angles[3], sign) * turn
			_turn(side, DIGITS[digit] + str(i + 1), turn)


## The same turn for both hands: the right one is a mirror image.
func _around(axis: Vector3, degrees: float, sign: float) -> Quaternion:
	return Quaternion(Vector3(axis.x * sign, axis.y, axis.z).normalized(), deg_to_rad(degrees) * sign)


## Turns a bone from how it was modeled, as seen from the hand.
func _turn(side: int, bone: String, turn: Quaternion) -> void:
	var skeleton := bones[side]
	var index := skeleton.find_bone(bone)
	var modeled := (skeleton.transform.basis * skeleton.get_bone_global_rest(index).basis).get_rotation_quaternion()
	skeleton.set_bone_pose_rotation(index, skeleton.get_bone_rest(index).basis.get_rotation_quaternion() * (modeled.inverse() * turn * modeled))
