extends Node
## Loads the sounds and decides how they reach you: muffled behind walls, out of
## a portal if that is the easier way, and duller from behind.

## How sounds change on their way: the highest pitch left over, and the volume.
const WAYS := {"Clear": [], "Behind": [5200.0, -1.0], "Walls": [1100.0, -1.5]}
## What you hear of a reload, from which share of it on.
const RELOAD := [["mag_out", 0.14], ["mag_in", 0.48], ["bolt", 0.84]]
## In the order of GunModels.
const SHOTS := ["shot", "shot_smg", "shot_marksman", "shot_pistol", "shot_heavy", "shot_shotgun", "shot_sniper"]
const HANDLING_PITCH: Array[float] = [1.0, 1.12, 0.84, 1.28, 1.10, 0.80, 0.72]
const POOL := 40

## Knows the walls and portals. Without one everything is heard directly.
var player: Player

var streams := {}
var pool: Array[AudioStreamPlayer3D] = []
var next := 0
var flat := {}


func _ready() -> void:
	# Many sounds at once get quieter together instead of crackling. Unlike a
	# limiter, this adds no delay.
	var squeeze := AudioEffectCompressor.new()
	squeeze.threshold = -2.0
	squeeze.ratio = 20.0
	squeeze.attack_us = 20.0
	squeeze.release_ms = 120.0
	AudioServer.add_bus_effect(0, squeeze)
	for way: String in WAYS:
		_add_bus(way)
		if WAYS[way]:
			var filter := AudioEffectLowPassFilter.new()
			filter.cutoff_hz = WAYS[way][0]
			filter.db = AudioEffectFilter.FILTER_12DB
			AudioServer.add_bus_effect(AudioServer.bus_count - 1, filter)
			AudioServer.set_bus_volume_db(AudioServer.bus_count - 1, WAYS[way][1])
	_add_bus("City")
	# From the start, so that nothing has to load in the middle of a fight.
	for file in ResourceLoader.list_directory("res://sounds"):
		if file.ends_with(".wav"):
			_load(file.trim_suffix(".wav"))

	for i in POOL:
		pool.append(emitter(self, "", 0.0, 1.0, 1))
	var city := AudioStreamPlayer.new()
	city.stream = streams.city
	city.bus = "City"
	city.volume_db = -20.0
	add_child(city)
	city.play()
	Settings.changed.connect(_set_volume)
	_set_volume()
	get_tree().node_added.connect(_on_node_added)


func _add_bus(title: String) -> void:
	AudioServer.add_bus()
	AudioServer.set_bus_name(AudioServer.bus_count - 1, title)
	AudioServer.set_bus_send(AudioServer.bus_count - 1, "Master")


func _set_volume() -> void:
	var city := AudioServer.get_bus_index("City")
	AudioServer.set_bus_mute(city, Settings.values.city_volume <= 0.0)
	AudioServer.set_bus_volume_db(city, linear_to_db(maxf(Settings.values.city_volume, 0.0001)))


## Versions of a sound, like step_1 and step_2, become one that varies.
func _load(file: String) -> void:
	var wav: AudioStreamWAV = load("res://sounds/%s.wav" % file)
	if file in ["hum", "city"]:
		wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
		wav.loop_end = roundi(wav.get_length() * wav.mix_rate)
	var end := file.rfind("_")
	if end < 0 or not file.substr(end + 1).is_valid_int():
		streams[file] = wav
		return
	var title := file.substr(0, end)
	if not streams.has(title):
		var mix := AudioStreamRandomizer.new()
		mix.playback_mode = AudioStreamRandomizer.PLAYBACK_RANDOM_NO_REPEATS
		streams[title] = mix
	streams[title].add_stream(-1, wav)


## Plays something that has no place: your own doing, or a message.
func play(title: String, volume_db: float, pitch := 1.0) -> void:
	if not flat.has(title):
		var made := AudioStreamPlayer.new()
		made.stream = streams[title]
		made.max_polyphony = 8
		add_child(made)
		flat[title] = made
	var sound: AudioStreamPlayer = flat[title]
	sound.volume_db = volume_db
	sound.pitch_scale = pitch
	sound.play()


## Plays something somewhere in the world. `reach` is how far away it is still
## as loud as given, and beyond `far` nobody hears it.
func play_at(title: String, at: Vector3, volume_db: float, reach: float, pitch := 1.0, far := 0.0) -> void:
	var sound := pool[next]
	for i in POOL:
		var other := pool[(next + i) % POOL]
		if not other.playing:
			sound = other
			break
	next = (pool.find(sound) + 1) % POOL
	sound.stream = streams[title]
	sound.volume_db = volume_db
	sound.unit_size = reach
	sound.pitch_scale = pitch
	sound.max_distance = far
	place(sound, at)
	sound.play()


## Something that makes sounds over and over. Call `place` before each.
func emitter(parent: Node, title: String, volume_db: float, reach: float, voices: int) -> AudioStreamPlayer3D:
	var sound := AudioStreamPlayer3D.new()
	if title:
		sound.stream = streams[title]
	sound.volume_db = volume_db
	sound.unit_size = reach
	sound.max_polyphony = voices
	sound.top_level = true
	parent.add_child(sound)
	return sound


## Moves a sound to where it seems to come from.
func place(sound: AudioStreamPlayer3D, source: Vector3) -> void:
	var ear := get_viewport().get_camera_3d()
	if ear == null:
		sound.global_position = source
		return
	var heard := [source, true]
	if is_instance_valid(player):
		heard = player.hear(ear.global_position, source)
	sound.global_position = heard[0]
	var toward := (ear.global_transform.affine_inverse() * (heard[0] as Vector3)).normalized()
	sound.bus = &"Walls" if not heard[1] else &"Behind" if toward.z > 0.35 else &"Clear"


## What to play when a reload got from one share to another, or "".
func reload_part(before: float, now: float) -> String:
	if before >= 0.0:
		for part: Array in RELOAD:
			if before < part[1] and now >= part[1]:
				return part[0]
	return ""


func _on_node_added(node: Node) -> void:
	if node is BaseButton:
		node.mouse_entered.connect(func() -> void:
			if not node.disabled:
				play("hover", -8.0))
		node.pressed.connect(play.bind("press", -8.0))
