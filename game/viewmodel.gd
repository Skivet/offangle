extends Node3D
## What you hold in your hands. Purely visual: it never affects where bullets go.

## Draws them as if much closer to the camera, so walls don't cut into them.
const CLIP_SCALE := 0.15
const REST := Vector3(0.15, -0.17, -0.42)
## Where each gun is held, in the order of GunModels.
const HELD: Array[Vector3] = [Vector3(0.14, -0.165, -0.36), Vector3(0.14, -0.165, -0.34), Vector3(0.14, -0.175, -0.34), Vector3(0.16, -0.16, -0.44), Vector3(0.16, -0.165, -0.43), Vector3(0.14, -0.165, -0.35), Vector3(0.175, -0.235, -0.40)]
## Distance from the eye with the sights up.
const SIGHTS_AT: Array[float] = [-0.34, -0.32, -0.2, -0.42, -0.42, -0.33, -0.2]
const FLASH_SECONDS := 0.03
## Where the empty shells come out, and the seconds in which a shot throws the
## bolt back and it comes home again.
const PORTS: Array[Vector3] = [Vector3(0.025, 0.024, -0.070), Vector3(0.024, 0.022, -0.052), Vector3(0.025, 0.026, -0.050), Vector3(0.010, 0.046, 0.000), Vector3(0.012, 0.050, -0.004), Vector3(0.028, 0.022, -0.062), Vector3(0.029, 0.028, -0.060)]
const CYCLES: Array[float] = [0.075, 0.065, 0.15, 0.09, 0.13, 0.36, 0.80]
## A pump and a bolt are pulled by hand, so it takes a moment until it moves.
const CYCLE_AFTER: Array[float] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.20, 0.35]
## How hard each gun kicks and how far that may add up, and how it rolls.
const KICKS: Array[float] = [0.75, 0.5, 1.6, 1.0, 1.7, 1.8, 2.5]
const MOST_KICK: Array[float] = [1.3, 1.3, 1.9, 1.3, 1.9, 1.9, 2.5]
const ROLLS: Array[float] = [0.022, 0.018, 0.035, 0.030, 0.045, 0.040, 0.050]
## You can shoot this long after taking something in hand, so it is up by then.
const DRAW_SECONDS := 0.3
## After a throw the arm follows through, and the rest is for what comes next.
const THROW_SECONDS := 0.2
const AFTER_THROW := 0.25
const GRENADE_SIZE := 0.9
## The slot of the bomb. While planting it is in your hands, too.
const BOMB := Hands.BOMB
const BOMB_AT := Vector3(0.0, -0.20, -0.40)
const BOMB_SIZE := 0.62
## Both arms back or down low before throwing it, and how each throw goes on.
const HEAVED: Array[Vector3] = [Vector3(0.0, 0.055, 0.075), Vector3(0.40, 0.0, 0.0)]
const LOWERED: Array[Vector3] = [Vector3(0.0, -0.055, 0.045), Vector3(-0.25, 0.0, 0.0)]
const HEAVE := [
	[0.0, HEAVED[0], HEAVED[1]],
	[0.42, Vector3(0.0, 0.06, -0.20), Vector3(-0.45, 0.0, 0.0)],
	[1.0, Vector3(0.0, -0.34, -0.10), Vector3(-0.80, 0.0, 0.0)],
]
const TOSS := [
	[0.0, LOWERED[0], LOWERED[1]],
	[0.45, Vector3(0.0, 0.03, -0.18), Vector3(0.35, 0.0, 0.0)],
	[1.0, Vector3(0.0, -0.36, -0.08), Vector3(0.10, 0.0, 0.0)],
]
## Moves of the hand, as [time from 0 to 1, position, rotation].
const SLASH := [
	[0.0, Vector3.ZERO, Vector3.ZERO],
	[0.10, Vector3(0.06, 0.05, -0.02), Vector3(0.15, -0.25, -0.25)],
	[0.38, Vector3(-0.30, -0.01, -0.14), Vector3(0.0, 1.0, 1.0)],
	[0.52, Vector3(-0.30, -0.05, -0.12), Vector3(0.0, 1.05, 1.1)],
	[1.0, Vector3.ZERO, Vector3.ZERO],
]
## The second of two quick slashes comes back the other way.
const BACKHAND := [
	[0.0, Vector3.ZERO, Vector3.ZERO],
	[0.16, Vector3(-0.27, 0.02, -0.10), Vector3(0.0, 1.0, 1.0)],
	[0.44, Vector3(0.10, 0.05, -0.16), Vector3(0.1, -0.30, -0.35)],
	[0.56, Vector3(0.11, 0.04, -0.13), Vector3(0.1, -0.32, -0.40)],
	[1.0, Vector3.ZERO, Vector3.ZERO],
]
const STAB := [
	[0.0, Vector3.ZERO, Vector3.ZERO],
	[0.10, Vector3(0.02, -0.01, 0.06), Vector3(-0.05, 0.0, 0.0)],
	[0.28, Vector3(-0.09, 0.06, -0.24), Vector3(0.12, 0.18, 0.0)],
	[0.45, Vector3(-0.09, 0.05, -0.21), Vector3(0.10, 0.16, 0.0)],
	[1.0, Vector3.ZERO, Vector3.ZERO],
]
## Arm back over the shoulder or down low, and how each throw goes on.
const WOUND_UP: Array[Vector3] = [Vector3(0.07, 0.10, 0.09), Vector3(0.55, 0.0, -0.25)]
const WOUND_LOW: Array[Vector3] = [Vector3(0.05, -0.09, 0.08), Vector3(-0.45, 0.0, -0.10)]
const OVERHAND := [
	[0.0, WOUND_UP[0], WOUND_UP[1]],
	[0.42, Vector3(-0.06, 0.05, -0.26), Vector3(-0.70, 0.10, 0.10)],
	[1.0, Vector3(-0.12, -0.34, -0.12), Vector3(-1.30, 0.20, 0.30)],
]
const UNDERHAND := [
	[0.0, WOUND_LOW[0], WOUND_LOW[1]],
	[0.45, Vector3(-0.03, 0.02, -0.26), Vector3(0.55, 0.0, 0.0)],
	[1.0, Vector3(-0.02, -0.36, -0.10), Vector3(0.20, 0.0, 0.10)],
]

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
var swing_seconds := 0.0
var moves := []
var since_slash := 1.0
var backhand := false
var sprint := 0.0
var skin := -1
var slide := 0.0
var slide_sound := AudioStreamPlayer.new()
var grenades: Array[Node3D] = []
var bomb: Node3D
## Its light, and whether the pin is out.
var lamp := Style.toon(Color(0.95, 0.16, 0.08), Color.BLACK)
var armed := false
## Planting brings it closer to the eye.
var lifted := 0.0
var typed := 0.0
var slot := 0
var raise := 1.0
var raise_seconds := DRAW_SECONDS
var portal_shots := 0
var hands := Hands.new()

## Seconds since the last shot, and which way it rolled the gun.
var since_shot := 1.0
var roll := 0.0
var vault := 0.0
## How far landing has pushed everything down, and how fast it moves.
var dip := 0.0
var dip_speed := 0.0
var in_air := 0.0
## How fast you move, in the world.
var carried := Vector3.ZERO
var last_spot := Vector3.ZERO
var pin := false
## How far the arm is back with a pulled pin, and how long since it was pulled.
var wound := 0.0
var low := false
var since_pin := 1.0
## Seconds left of a throw, and which grenade it was.
var throwing := 0.0
var thrown := 0

var kick := 0.0
var sway := Vector2.ZERO
var bob_phase := 0.0
var bob_amount := 0.0
var flash_left := 0.0
var last_view := Vector3.ZERO
## Whose hands these are: yours, or those of the teammate you watch.
var whose := 0


func _ready() -> void:
	for number in GunModels.COUNT:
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
	for kind in 5:
		var grenade: Node3D = preload("res://grenades.gd").model(kind)
		grenade.transform = _grenade_rest().scaled_local(Vector3.ONE * GRENADE_SIZE)
		for part: MeshInstance3D in grenade.find_children("*", "MeshInstance3D", true, false):
			part.material_override.set_shader_parameter("clip_scale", CLIP_SCALE)
			part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(grenade)
		grenades.append(grenade)
	bomb = Objective.model(lamp)
	bomb.transform = _bomb_rest()
	for part: MeshInstance3D in bomb.find_children("*", "MeshInstance3D", true, false):
		part.material_override.set_shader_parameter("clip_scale", CLIP_SCALE)
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(bomb)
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
	last_spot = camera.global_position


## Where the gun in your hands throws out its shells.
func port(number: int) -> Vector3:
	return guns[number].to_global(PORTS[number])


func _process(delta: float) -> void:
	if player.get_watched() != whose:
		_become(player.get_watched())
	# The camera also carries recoil, so the gun trails that a little too.
	var view := camera.rotation
	var turned := Vector2(angle_difference(last_view.y, view.y), view.x - last_view.x)
	last_view = view
	sway = (sway + turned * 0.12).limit_length(0.035) * exp(-14.0 * delta)
	kick *= exp(-16.0 * delta)
	roll *= exp(-13.0 * delta)
	since_shot += delta
	# A portal moves you much further in one frame than you could walk.
	carried = ((camera.global_position - last_spot) / maxf(delta, 0.001)).limit_length(12.0)
	last_spot = camera.global_position
	_land(delta)

	var speed := player.get_speed() if player.is_on_ground() else 0.0
	bob_phase += delta * speed * 0.05
	bob_amount = lerpf(bob_amount, clampf(speed / 215.0, 0.0, 1.0), 1.0 - exp(-10.0 * delta))
	var bob: Vector3 = Vector3(sin(bob_phase) * 0.005, -absf(cos(bob_phase)) * 0.005, 0) * bob_amount * Settings.values.view_bob

	var progress := player.get_reload_progress()
	# A reload turns the magazine towards you, and the gun feels each step.
	var work := smoothstep(0.0, 0.12, progress) * (1.0 - smoothstep(0.88, 1.0, progress))
	var pushed := _bump(progress, Hands.IN + 0.005)
	var pulled := _bump(progress, Hands.BOLT)

	visible = player.get_fighters()[whose].alive
	_throw(delta)
	_show_slot(delta)
	# Quick at first, and settled when you can use it.
	var lowered := pow(1.0 - raise, 3.0) if throwing <= 0.0 else 0.0
	var sights := smoothstep(0.0, 1.0, player.get_sights())
	var zoom := player.get_sights_zoom()
	camera.fov = Settings.zoomed_fov(sights, zoom)
	crosshair.sights = sights
	var waits := player.get_portal_waits() / Player.get_portal_recharge()
	crosshair.charge = Vector2.ONE - waits if slot == 1 else Vector2.ONE
	# Through a scope you see no gun.
	crosshair.scope = zoom > 2.0 and sights > 0.85 and visible
	visible = visible and not crosshair.scope
	var hip := 1.0 - sights
	sprint = move_toward(sprint, 1.0 if player.is_sprinting() and slot != 6 else 0.0, delta / 0.15)
	var carry := smoothstep(0.0, 1.0, sprint) * hip
	var eye := Vector3(0, -(GunModels.SCOPE_SIGHT if GunModels.has_scope(gun) else GunModels.SIGHT), SIGHTS_AT[gun])
	position = (HELD[gun] if slot in [0, 7] else BOMB_AT + Vector3(0, -0.035 * (1.0 - lifted), 0) if slot == BOMB or throwing > 0.0 and thrown == BOMB else REST).lerp(eye, sights) + bob * (1.0 - 0.85 * sights)
	position += Vector3(sway.x * hip, -sway.y * hip - lowered * 0.22 - carry * 0.04 + dip * (1.0 - 0.85 * sights), kick * 0.055)
	position += Hands.GUNS[gun].moved * work + Vector3(0, 0.010 * pushed, 0.014 * pulled)
	# With the sights up the view shows all recoil already, so they stay put.
	rotation = Vector3(kick * (0.07 if GunModels.is_sidearm(gun) else 0.045) * hip - lowered * 0.5 - carry * 0.15 + dip * 1.8 * hip, sway.x * 0.8 * hip + carry * 0.6, lowered * 0.45 + roll * hip)
	rotation += Hands.GUNS[gun].turned * work + Vector3(0.030 * pushed - 0.020 * pulled, 0.0, 0.0)
	# Held at an angle while sliding.
	slide = move_toward(slide, 1.0 if player.is_sliding() else 0.0, delta / 0.14)
	rotation.z += smoothstep(0.0, 1.0, slide) * 0.42 * hip
	position.y -= slide * 0.012 * hip
	# Out of the way while you pull yourself over something.
	vault = move_toward(vault, 1.0 if player.is_vaulting() else 0.0, delta / (0.07 if player.is_vaulting() else 0.20))
	var climbing := smoothstep(0.0, 1.0, vault) * hip
	position += Vector3(0.02, -0.10, 0.03) * climbing
	rotation += Vector3(-0.25, 0.20, 0.50) * climbing
	# A teammate's is heard from where they are.
	var heard := player.is_sliding() and whose == 0
	if heard != slide_sound.playing and (slide_sound.playing or slide < 0.2):
		slide_sound.playing = heard

	# The stock is at your shoulder then, below what you see.
	guns[gun].get_node("Stock").visible = sights < 0.4
	# Each shot throws the bolt or the slide back, and the last one leaves it there.
	var cycle := clampf((since_shot - CYCLE_AFTER[gun]) / CYCLES[gun], 0.0, 1.0)
	var back := smoothstep(0.0, 0.25, cycle) * (1.0 - smoothstep(0.35, 1.0, cycle))

	since_slash += delta
	swing = maxf(swing - delta / swing_seconds, 0.0) if swing > 0.0 else 0.0
	knife.transform = _along(moves, 1.0 - swing) if swing > 0.0 else Transform3D()

	if throwing > 0.0 and thrown == BOMB:
		var share := 1.0 - throwing / THROW_SECONDS
		hands.carry_bomb(transform, _along(TOSS if low else HEAVE, share), smoothstep(0.15, 0.4, share))
	elif throwing > 0.0:
		var share := 1.0 - throwing / THROW_SECONDS
		hands.hold_one(true, _along(UNDERHAND if low else OVERHAND, share) * _grenade_rest(), transform, smoothstep(0.15, 0.4, share))
	elif slot == BOMB:
		_hold_bomb(delta)
	elif slot == 6:
		hands.hold_one(false, knife.transform * knife.get_child(0).transform, transform)
	elif Style.grenade_in(slot) >= 0:
		var way := WOUND_LOW if low else WOUND_UP
		var arm := smoothstep(0.0, 1.0, wound)
		var held := Transform3D(Basis.from_euler(way[1] * arm), way[0] * arm) * _grenade_rest()
		grenades[Style.grenade_in(slot)].transform = held.scaled_local(Vector3.ONE * GRENADE_SIZE)
		hands.hold_one(true, held, transform)
		hands.pull_pin(_grenade_rest(), transform, clampf(since_pin / 0.24, 0.0, 1.0))
	else:
		var number := GunModels.PORTAL if slot == 1 else gun
		hands.hold_gun(number, guns[number], progress if slot != 1 else -1.0, sights, transform, delta, back, player.get_ammo() == 0)

	flash_left -= delta
	flash.visible = flash_left > 0.0
	flash_light.visible = flash.visible


## Other eyes to look through: what they hold is up already, and nothing that you
## did a moment ago goes on in their hands.
func _become(who: int) -> void:
	whose = who
	slot = BOMB if player.is_planting() else player.get_slot()
	if player.get_gun() >= 0 and player.get_gun() != gun:
		gun = player.get_gun()
		muzzle.reparent(guns[gun].get_node("Muzzle"), false)
	portal_shots = player.get_portal_shot()[0]
	raise = 1.0
	since_shot = 1.0
	since_slash = 1.0
	for still: String in ["throwing", "wound", "swing", "kick", "roll", "sprint", "slide", "vault", "dip", "dip_speed", "in_air", "flash_left"]:
		set(still, 0.0)
	pin = false
	hands.held = -1
	hands.settled = true
	sway = Vector2.ZERO
	last_view = camera.rotation
	last_spot = camera.global_position
	_change_skin()


## What you hold sinks when you land, more after a longer fall, and springs back.
func _land(delta: float) -> void:
	if player.is_on_ground():
		if in_air > 0.2:
			dip_speed -= minf(in_air, 1.0) * 1.7 * Settings.values.view_bob
		in_air = 0.0
	else:
		in_air += delta
	# In small steps, or it would swing up at a low frame rate.
	var left := minf(delta, 0.1)
	while left > 0.0:
		var step := minf(left, 0.008)
		dip_speed += (-270.0 * dip - 23.0 * dip_speed) * step
		dip += dip_speed * step
		left -= step


## Arm back while the pin is pulled, and forward when you let go.
func _throw(delta: float) -> void:
	var now := player.is_pin_pulled() and not player.is_planting()
	throwing = maxf(throwing - delta, 0.0)
	since_pin += delta
	if now and not pin:
		since_pin = 0.0
	if now:
		# The left button throws far, the right one short and low.
		low = Input.is_action_pressed("alt_fire") and not Input.is_action_pressed("fire")
		thrown = BOMB if slot == BOMB else maxi(Style.grenade_in(slot), 0)
	elif slot == BOMB and visible and player.get_slot() != BOMB and player.get_round().get("bomb", "") == "dropped":
		# With the key for throwing things, it goes far.
		low = low and pin
		thrown = BOMB
		throwing = THROW_SECONDS
	elif pin and slot != BOMB and visible and not player.paused and raise >= 1.0 and not player.is_planting():
		# Changing your mind and taking something else isn't a throw.
		if Style.grenade_in(player.get_slot()) == thrown or player.get_grenades()[thrown] == 0:
			throwing = THROW_SECONDS
	pin = now
	wound = move_toward(wound, 1.0 if now else 0.0, delta / 0.13)


## From one move of the hand to the next. `time` goes from 0 to 1.
func _along(keys: Array, time: float) -> Transform3D:
	var i := 1
	while i < keys.size() - 1 and time > keys[i][0]:
		i += 1
	var share := smoothstep(keys[i - 1][0], keys[i][0], time)
	return Transform3D(Basis.from_euler(keys[i - 1][2].lerp(keys[i][2], share)), keys[i - 1][1].lerp(keys[i][1], share))


## The bomb in both hands, ready to throw, or while you plant it.
func _hold_bomb(delta: float) -> void:
	var share := player.get_arming()
	lifted = move_toward(lifted, 1.0 if share > 0.0 else 0.0, delta / 0.15)
	if share > 0.0:
		typed += delta
		bomb.transform = _bomb_rest()
	else:
		var way := LOWERED if low else HEAVED
		var arm := smoothstep(0.0, 1.0, wound)
		var moved := Transform3D(Basis.from_euler(way[1] * arm), way[0] * arm)
		bomb.transform = moved * _bomb_rest()
		hands.carry_bomb(transform, moved)
	var live := Objective.arm(bomb, share)
	if share > 0.0:
		hands.hold_bomb(transform, typed, share, bomb.transform * (bomb.get_node("Pin").position + Objective.RING))
	if live and not armed:
		Sound.play("pin", -5.0, 0.8)
		kick = 0.5
	armed = live
	# It blinks once it is live.
	lamp.set_shader_parameter("light_out", 1.2 + 1.2 * sin(typed * 26.0) if live else 0.0)


## Tilted, so that you see the top.
func _bomb_rest() -> Transform3D:
	return Transform3D(Basis.from_euler(Vector3(0.55, 0.0, 0.0)).scaled(Vector3.ONE * BOMB_SIZE), Vector3.ZERO)


func _grenade_rest() -> Transform3D:
	return Transform3D(Basis(), Vector3(0.0, -0.02, -0.16))


## 1 at one moment of a reload, and 0 soon before and after it.
func _bump(progress: float, moment: float) -> float:
	return exp(-pow((progress - moment) / 0.022, 2.0)) if progress >= 0.0 else 0.0


func _show_slot(delta: float) -> void:
	var now := BOMB if player.is_planting() else player.get_slot()
	var switched := now != slot
	if switched:
		slot = now
		# While scrolling, the next one takes over on the way up.
		raise = minf(raise, 0.35) if raise < 1.0 and throwing <= 0.0 else 0.0
		raise_seconds = DRAW_SECONDS / (1.0 - raise)
		wound = 0.0
		since_pin = 1.0
		if not _just_threw():
			throwing = 0.0
	if throwing > 0.0:
		# What comes next waits until the arm is out of the way.
		raise = 0.0
		raise_seconds = AFTER_THROW
	raise = minf(raise + delta / raise_seconds, 1.0)
	var held := player.get_gun()
	if held >= 0 and held != gun:
		gun = held
		if not switched:
			raise = 0.0
			raise_seconds = DRAW_SECONDS
		muzzle.reparent(guns[gun].get_node("Muzzle"), false)
	for number in GunModels.PORTAL:
		guns[number].visible = number == held and slot != BOMB and throwing <= 0.0
	portal_gun.visible = slot == 1 and throwing <= 0.0
	if portal_gun.visible:
		# It spins up with every portal.
		portal_gun.get_node("Ring").rotation.z += delta * (0.6 + kick * 14.0)
		portal_gun.get_node("Core").rotation.z -= delta * 0.9
		portal_gun.get_node("Core").position.y = 0.004 + sin(Time.get_ticks_msec() * 0.0022) * 0.004
	knife.visible = slot == 6 and throwing <= 0.0
	bomb.visible = slot == BOMB and throwing <= 0.0
	for kind in 5:
		grenades[kind].visible = Style.grenade_in(slot) == kind and throwing <= 0.0
	var shot := player.get_portal_shot()
	if shot[0] != portal_shots:
		portal_shots = shot[0]
		if portal_shots > 0:
			_light_portal_gun(preload("res://portals.gd").COLORS[shot[1]])
			if slot == 1:
				kick = 1.1


## Whether the bomb or the last grenade of a kind has only just left the hand.
func _just_threw() -> bool:
	return throwing > THROW_SECONDS - 0.08 and (thrown == BOMB or player.get_grenades()[thrown] == 0)


func _on_swung(info: Dictionary) -> void:
	if info.shooter != whose:
		return
	swing = 1.0
	backhand = not info.stab and since_slash < 0.8 and not backhand
	moves = STAB if info.stab else BACKHAND if backhand else SLASH
	swing_seconds = 0.6 if info.stab else 0.38
	since_slash = 1.0 if info.stab else 0.0


## Puts on the skin from the settings, or the one a teammate chose.
func _change_skin() -> void:
	var now: int = Settings.values.gun_skin if whose == 0 else player.get_fighters()[whose].skin % Style.SKINS.size()
	if skin == now:
		return
	skin = now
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
	if info.shooter != whose or info.pellet > 0:
		return
	kick = minf(kick + KICKS[info.gun], MOST_KICK[info.gun])
	since_shot = 0.0
	roll = randf_range(-1.0, 1.0) * ROLLS[info.gun]
	flash_left = FLASH_SECONDS
	flash.rotation.z = randf() * TAU
	flash.scale = Vector3(1, 1, 1.8) * randf_range(0.8, 1.25)
	flash.show()
	flash_light.show()
