class_name GunModels
## Our own guns, built from side profiles. They point along -Z, and the line of
## sight is at the height `SIGHT` above the origin.

const RIFLE := 0
const SMG := 1
const MARKSMAN := 2
const PISTOL := 3
const HEAVY := 4
const SHOTGUN := 5
const SNIPER := 6
const PORTAL := 7
const COUNT := 8
const SIGHT := 0.066
const SCOPE_SIGHT := 0.088

## The model with the nodes "Magazine", "Stock", "Slide" (pistols only), "Bolt"
## (what the others are loaded with, on the shotgun its pump) and "Muzzle", and for the portal gun "Ring" and "Core". Style.dress_gun gives it
## its materials.
static func build(gun: int) -> Node3D:
	var model := Node3D.new()
	model.set_meta("number", gun)
	var body := Builder.new()
	var magazine := Builder.new()
	var stock := Builder.new()
	var slide := Builder.new()
	var bolt := Builder.new()
	var muzzle := 0.0
	match gun:
		RIFLE:
			muzzle = _rifle(body, magazine, stock, bolt)
		SMG:
			muzzle = _smg(body, magazine, stock, bolt)
		MARKSMAN:
			muzzle = _marksman(body, magazine, bolt)
		HEAVY:
			muzzle = _heavy(body, magazine, slide)
		SHOTGUN:
			muzzle = _shotgun(body, magazine, stock, bolt)
		SNIPER:
			muzzle = _sniper(body, magazine, stock, bolt)
		PORTAL:
			muzzle = _portal_gun(body, model)
		_:
			muzzle = _pistol(body, magazine, slide)
	body.finish(model, "Body")
	magazine.finish(model, "Magazine")
	stock.finish(model, "Stock")
	slide.finish(model, "Slide")
	bolt.finish(model, "Bolt")
	var end := Node3D.new()
	end.name = "Muzzle"
	end.position = Vector3(0, 0.008, muzzle)
	model.add_child(end)
	return model


static func is_sidearm(gun: int) -> bool:
	return gun == PISTOL or gun == HEAVY


static func has_scope(gun: int) -> bool:
	return gun == MARKSMAN or gun == SNIPER


# Each gun is a dark core under plates with gaps between them. The plates' ends
# all lean the same way.

static func _rifle(b: Builder, m: Builder, s: Builder, bolt: Builder) -> float:
	b.side("dark", [0.128, -0.028, 0.128, 0.032, -0.43, 0.032, -0.43, -0.012, -0.12, -0.026], 0.030, 0.004)
	# Receiver: top, bottom, and a slanted plate over both.
	b.side("steel", [0.136, 0.008, 0.130, 0.034, 0.114, 0.041, -0.180, 0.041, -0.196, 0.034, -0.181, 0.008], 0.044, 0.006)
	b.side("steel", [0.126, 0.004, 0.118, -0.030, 0.040, -0.036, 0.020, -0.030, 0.000, 0.004], 0.039, 0.005)
	b.pair("sand", [0.112, 0.012, 0.098, 0.034, 0.030, 0.034, 0.008, -0.004, 0.066, -0.004, 0.076, 0.012], 0.0225, 0.005, 0.0018)
	# The well leans forward with the magazine.
	b.side("sand", [-0.006, 0.004, -0.030, -0.036, -0.036, -0.064, -0.098, -0.064, -0.120, -0.026, -0.103, 0.004], 0.043, 0.006)
	b.pair("dark", [-0.040, -0.010, -0.052, -0.030, -0.086, -0.030, -0.097, -0.010], 0.0220, 0.003, 0.001)
	b.pair("inlay", [-0.048, -0.015, -0.055, -0.026, -0.060, -0.026, -0.053, -0.015], 0.0236, 0.002, 0.0)
	# The handguard is two shells with a line of light between them.
	b.side("sand", [-0.203, 0.037, -0.187, 0.011, -0.398, 0.011, -0.424, 0.037], 0.050, 0.008)
	b.side("sand", [-0.112, 0.003, -0.134, -0.026, -0.220, -0.030, -0.392, -0.025, -0.468, 0.003], 0.046, 0.008)
	b.pair("inlay", [-0.200, 0.0045, -0.200, 0.0095, -0.385, 0.0095, -0.385, 0.0045], 0.0165, 0.003, 0.0)
	for i in 4:
		var z := -0.250 - i * 0.034
		b.pair("dark", [z, 0.016, z - 0.0095, 0.031, z - 0.0215, 0.031, z - 0.012, 0.016], 0.0247, 0.002, 0.0)
	_rail(b, 0.11, -0.41, 0.040)
	# Ejection port, charging handle, selector and pins.
	b.box("dark", Vector3(0.003, 0.017, 0.062), Vector3(0.0215, 0.022, -0.070))
	b.box("steel", Vector3(0.003, 0.010, 0.040), Vector3(0.0222, 0.022, -0.066))
	b.box("dark", Vector3(0.034, 0.008, 0.022), Vector3(0, 0.030, 0.142))
	b.box("accent", Vector3(0.003, 0.004, 0.015), Vector3(-0.0205, -0.014, 0.075))
	for z: float in [0.100, -0.150]:
		b.box("dark", Vector3(0.045, 0.006, 0.006), Vector3(0, 0.016, z))
	# Barrel, gas block and brake.
	b.tube("steel", 0.0090, -0.42, -0.60, 0.012)
	b.side("steel", [-0.436, 0.000, -0.436, 0.036, -0.452, 0.036, -0.474, 0.000], 0.026, 0.004)
	b.side("dark", [-0.576, -0.002, -0.584, 0.026, -0.648, 0.026, -0.662, 0.018, -0.662, 0.004, -0.650, -0.002], 0.028, 0.005)
	for i in 3:
		var z := -0.596 - i * 0.017
		b.side("steel", [z, 0.004, z - 0.006, 0.020, z - 0.012, 0.020, z - 0.006, 0.004], 0.0295, 0.0)
	# An open stock: a bar for the cheek, a post, and a brace.
	s.side("dark", [0.120, 0.000, 0.120, 0.026, 0.215, 0.026, 0.215, 0.006], 0.026, 0.005)
	s.side("sand", [0.168, 0.036, 0.330, 0.036, 0.352, 0.028, 0.352, 0.008, 0.212, 0.004, 0.180, 0.012], 0.036, 0.007)
	s.side("sand", [0.352, 0.010, 0.358, -0.100, 0.332, -0.102, 0.306, -0.046, 0.316, 0.010], 0.034, 0.006)
	s.side("steel", [0.312, -0.034, 0.320, -0.062, 0.214, -0.006, 0.226, 0.010], 0.022, 0.004)
	s.side("dark", [0.196, 0.034, 0.210, 0.043, 0.312, 0.043, 0.322, 0.034], 0.028, 0.004)
	s.side("dark", [0.350, 0.032, 0.368, 0.026, 0.372, -0.096, 0.354, -0.104], 0.035, 0.005)
	_grip(b, "dark", 0.085, -0.030)
	_trigger(b, 0.045, -0.034)
	_posts(b, 0.05, -0.385, 0.048)
	# The handle that loads the first round slides along the left side.
	b.box("dark", Vector3(0.002, 0.006, 0.100), Vector3(-0.0225, 0.021, -0.130))
	bolt.box("steel", Vector3(0.022, 0.009, 0.012), Vector3(-0.0330, 0.021, -0.166))
	bolt.side("dark", [-0.156, 0.012, -0.159, 0.030, -0.173, 0.030, -0.176, 0.012], 0.012, 0.002, -0.0460)
	# The empty well, and the magazine with a round on top.
	b.box("dark", Vector3(0.028, 0.002, 0.050), Vector3(0, -0.0642, -0.067))
	m.side("dark", [-0.030, -0.030, -0.082, -0.030, -0.096, -0.056, -0.036, -0.056], 0.024, 0.003)
	m.side("steel", [-0.036, -0.030, -0.036, -0.023, -0.066, -0.023, -0.078, -0.027, -0.078, -0.030], 0.010, 0.002)
	m.side("dark", [-0.034, -0.052, -0.094, -0.052, -0.104, -0.104, -0.128, -0.165, -0.146, -0.196, -0.092, -0.218, -0.070, -0.178, -0.048, -0.115], 0.025, 0.004)
	m.pair("steel", [-0.056, -0.075, -0.083, -0.075, -0.095, -0.118, -0.118, -0.172, -0.096, -0.182, -0.071, -0.124], 0.0128, 0.002, 0.0006)
	m.side("sand", [-0.090, -0.212, -0.150, -0.188, -0.158, -0.200, -0.096, -0.228], 0.031, 0.004)
	return -0.665


static func _smg(b: Builder, m: Builder, s: Builder, bolt: Builder) -> float:
	b.side("dark", [0.095, -0.030, 0.100, 0.032, -0.205, 0.032, -0.205, -0.016, -0.09, -0.028], 0.030, 0.004)
	# One long shell with a slanted nose, and a second over its back.
	b.side("grey", [0.104, 0.008, 0.098, 0.032, 0.082, 0.040, -0.196, 0.040, -0.228, 0.020, -0.228, 0.008], 0.043, 0.007)
	b.pair("sand", [0.092, 0.012, 0.078, 0.036, -0.010, 0.036, -0.028, 0.012], 0.0220, 0.005, 0.0018)
	b.side("grey", [0.094, 0.003, 0.086, -0.032, 0.016, -0.036, -0.004, 0.003], 0.037, 0.005)
	b.side("sand", [-0.010, 0.003, -0.034, -0.034, -0.038, -0.062, -0.088, -0.062, -0.104, -0.030, -0.088, 0.003], 0.041, 0.006)
	b.side("grey", [-0.096, 0.003, -0.114, -0.024, -0.178, -0.022, -0.214, 0.003], 0.040, 0.006)
	b.pair("inlay", [-0.104, 0.0035, -0.104, 0.0075, -0.205, 0.0075, -0.205, 0.0035], 0.0160, 0.003, 0.0)
	for i in 3:
		var z := -0.110 - i * 0.026
		b.pair("dark", [z, 0.014, z - 0.0095, 0.029, z - 0.0195, 0.029, z - 0.010, 0.014], 0.0213, 0.002, 0.0)
	_rail(b, 0.075, -0.185, 0.039)
	b.box("dark", Vector3(0.003, 0.015, 0.050), Vector3(0.0212, 0.020, -0.052))
	b.box("dark", Vector3(0.002, 0.006, 0.070), Vector3(-0.0215, 0.028, -0.055))
	bolt.box("steel", Vector3(0.018, 0.008, 0.011), Vector3(-0.0300, 0.028, -0.080))
	bolt.side("dark", [-0.071, 0.020, -0.074, 0.036, -0.086, 0.036, -0.089, 0.020], 0.010, 0.002, -0.0420)
	# A thick shroud around the barrel.
	b.side("dark", [-0.218, -0.008, -0.218, 0.026, -0.300, 0.026, -0.322, 0.016, -0.322, 0.000, -0.312, -0.008], 0.033, 0.008)
	for i in 3:
		var z := -0.238 - i * 0.022
		b.side("steel", [z, -0.002, z - 0.008, 0.019, z - 0.014, 0.019, z - 0.006, -0.002], 0.0342, 0.0)
	b.tube("steel", 0.0085, -0.31, -0.336, 0.008)
	# A hand stop, and a thin folding stock.
	b.side("dark", [-0.146, -0.020, -0.186, -0.018, -0.206, -0.062, -0.186, -0.068], 0.026, 0.005)
	for side in [-1.0, 1.0]:
		s.side("steel", [0.095, 0.012, 0.095, 0.024, 0.290, 0.024, 0.300, 0.012], 0.007, 0.002, side * 0.0145)
	s.side("grey", [0.092, 0.004, 0.092, 0.030, 0.120, 0.030, 0.134, 0.004], 0.037, 0.005)
	s.side("dark", [0.284, 0.032, 0.306, 0.032, 0.318, -0.070, 0.300, -0.080, 0.286, -0.020], 0.034, 0.005)
	s.side("sand", [0.306, 0.028, 0.316, 0.026, 0.326, -0.068, 0.316, -0.074], 0.030, 0.003)
	_grip(b, "dark", 0.075, -0.030)
	_trigger(b, 0.035, -0.034)
	_posts(b, 0.05, -0.17, 0.047)
	b.box("dark", Vector3(0.026, 0.002, 0.042), Vector3(0, -0.0622, -0.063))
	m.side("dark", [-0.038, -0.030, -0.078, -0.030, -0.083, -0.054, -0.041, -0.054], 0.022, 0.003)
	m.side("steel", [-0.042, -0.030, -0.042, -0.024, -0.064, -0.024, -0.074, -0.028, -0.074, -0.030], 0.009, 0.002)
	m.side("dark", [-0.040, -0.050, -0.082, -0.050, -0.096, -0.205, -0.054, -0.212], 0.024, 0.004)
	m.pair("steel", [-0.052, -0.080, -0.075, -0.080, -0.084, -0.180, -0.062, -0.184], 0.0123, 0.002, 0.0006)
	m.side("sand", [-0.050, -0.206, -0.098, -0.198, -0.102, -0.216, -0.054, -0.224], 0.029, 0.004)
	return -0.34


static func _marksman(b: Builder, m: Builder, bolt: Builder) -> float:
	b.side("dark", [0.120, -0.030, 0.120, 0.034, -0.46, 0.030, -0.46, -0.006, -0.12, -0.030], 0.030, 0.004)
	b.side("steel", [0.134, 0.010, 0.128, 0.034, 0.112, 0.043, -0.190, 0.043, -0.214, 0.034, -0.198, 0.010], 0.043, 0.006)
	# The long shell below runs from the grip to the slanted front.
	b.side("green", [0.128, 0.005, 0.118, -0.032, 0.036, -0.038, 0.012, -0.030, -0.008, 0.005], 0.040, 0.006)
	b.side("green", [-0.014, 0.005, -0.036, -0.034, -0.040, -0.056, -0.106, -0.056, -0.126, -0.030, -0.106, 0.005], 0.046, 0.007)
	b.side("green", [-0.114, 0.005, -0.136, -0.030, -0.400, -0.026, -0.492, 0.005], 0.050, 0.009)
	b.side("green", [-0.206, 0.012, -0.224, 0.040, -0.420, 0.036, -0.452, 0.012], 0.046, 0.008)
	b.pair("inlay", [-0.205, 0.0060, -0.205, 0.0110, -0.440, 0.0110, -0.440, 0.0060], 0.0165, 0.003, 0.0)
	b.pair("steel", [-0.170, -0.004, -0.182, -0.022, -0.290, -0.020, -0.302, -0.004], 0.0255, 0.003, 0.001)
	b.pair("steel", [0.106, 0.014, 0.092, 0.036, 0.000, 0.036, -0.014, 0.014], 0.0220, 0.004, 0.0015)
	for i in 4:
		var z := -0.262 - i * 0.036
		b.pair("dark", [z, 0.017, z - 0.010, 0.033, z - 0.023, 0.033, z - 0.013, 0.017], 0.0227, 0.002, 0.0)
	# A heavy barrel with flutes and a long brake.
	b.tube("steel", 0.0135, -0.44, -0.54, 0.022)
	b.tube("steel", 0.0100, -0.54, -0.74, 0.022)
	b.side("dark", [-0.715, 0.006, -0.724, 0.038, -0.800, 0.038, -0.815, 0.030, -0.815, 0.014, -0.803, 0.006], 0.032, 0.006)
	for i in 3:
		var z := -0.738 - i * 0.020
		b.side("steel", [z, 0.012, z - 0.007, 0.032, z - 0.015, 0.032, z - 0.008, 0.012], 0.0335, 0.0)
	# A stock with a hole for the thumb and a cheek rest.
	b.side("green", [0.122, 0.026, 0.205, 0.022, 0.232, 0.034, 0.366, 0.034, 0.376, 0.024, 0.376, -0.006, 0.250, -0.004, 0.122, -0.010], 0.038, 0.007)
	b.side("green", [0.376, -0.004, 0.378, -0.104, 0.350, -0.106, 0.314, -0.050, 0.322, -0.004], 0.037, 0.007)
	b.side("steel", [0.318, -0.040, 0.328, -0.070, 0.238, -0.022, 0.244, -0.002], 0.024, 0.004)
	b.side("dark", [0.235, 0.036, 0.250, 0.054, 0.330, 0.054, 0.342, 0.036], 0.030, 0.006)
	b.side("dark", [0.374, 0.030, 0.392, 0.026, 0.394, -0.098, 0.376, -0.108], 0.036, 0.005)
	_grip(b, "dark", 0.09, -0.032)
	_trigger(b, 0.045, -0.034)
	b.box("dark", Vector3(0.002, 0.007, 0.080), Vector3(0.0222, 0.026, 0.080))
	bolt.box("steel", Vector3(0.028, 0.008, 0.012), Vector3(0.032, 0.026, 0.050))
	bolt.box("steel", Vector3(0.014, 0.014, 0.018), Vector3(0.050, 0.026, 0.050))
	# The scope: tube, both bells, turrets and mounts.
	_rail(b, 0.1, -0.16, 0.042)
	b.tube("dark", 0.0145, 0.1, -0.16, SCOPE_SIGHT)
	b.tube("dark", 0.0195, 0.15, 0.085, SCOPE_SIGHT)
	b.tube("steel", 0.0165, 0.082, 0.070, SCOPE_SIGHT)
	b.tube("dark", 0.024, -0.15, -0.235, SCOPE_SIGHT)
	b.tube("steel", 0.0252, -0.215, -0.224, SCOPE_SIGHT)
	b.tube("glass", 0.021, -0.232, -0.2365, SCOPE_SIGHT)
	b.side("dark", [-0.010, SCOPE_SIGHT - 0.017, -0.010, SCOPE_SIGHT + 0.018, -0.052, SCOPE_SIGHT + 0.018, -0.052, SCOPE_SIGHT - 0.017], 0.034, 0.006)
	b.box("steel", Vector3(0.018, 0.012, 0.020), Vector3(0, SCOPE_SIGHT + 0.024, -0.031))
	b.box("steel", Vector3(0.012, 0.018, 0.020), Vector3(0.022, SCOPE_SIGHT, -0.031))
	for z in [0.05, -0.11]:
		b.side("steel", [z + 0.016, 0.044, z + 0.010, SCOPE_SIGHT - 0.008, z - 0.012, SCOPE_SIGHT - 0.008, z - 0.018, 0.044], 0.024, 0.004)
	b.box("dark", Vector3(0.030, 0.002, 0.054), Vector3(0, -0.0562, -0.073))
	m.side("dark", [-0.042, -0.030, -0.098, -0.030, -0.103, -0.054, -0.041, -0.054], 0.025, 0.003)
	m.side("steel", [-0.048, -0.030, -0.048, -0.022, -0.078, -0.022, -0.092, -0.027, -0.092, -0.030], 0.012, 0.002)
	m.side("dark", [-0.040, -0.050, -0.102, -0.050, -0.110, -0.104, -0.048, -0.112], 0.027, 0.004)
	m.side("steel", [-0.046, -0.104, -0.112, -0.096, -0.114, -0.110, -0.050, -0.119], 0.031, 0.003)
	return -0.82


static func _pistol(b: Builder, m: Builder, s: Builder) -> float:
	# Frame with a slanted dust cover, and a grip in two layers.
	b.side("dark", [0.076, 0.012, 0.082, -0.002, 0.060, -0.018, 0.020, -0.020, -0.020, -0.020, -0.100, -0.018, -0.119, 0.004, -0.119, 0.012], 0.027, 0.004)
	b.side("dark", [0.070, -0.010, 0.018, -0.016, 0.040, -0.125, 0.095, -0.120], 0.028, 0.006)
	b.pair("grey", [0.066, -0.022, 0.028, -0.026, 0.046, -0.112, 0.085, -0.108], 0.0150, 0.004, 0.0015)
	b.pair("dark", [0.050, -0.045, 0.040, -0.056, 0.046, -0.082, 0.064, -0.070], 0.0172, 0.002, 0.0)
	b.box("accent", Vector3(0.0285, 0.003, 0.010), Vector3(0, -0.004, 0.040))
	for i in 3:
		b.box("steel", Vector3(0.0275, 0.004, 0.006), Vector3(0, -0.0188, -0.052 - i * 0.014))
	_trigger(b, 0.01, -0.014)
	b.box("dark", Vector3(0.020, 0.002, 0.036), Vector3(0, -0.1236, 0.066))
	m.side("dark", [0.059, -0.034, 0.030, -0.036, 0.047, -0.124, 0.082, -0.121], 0.018, 0.003)
	m.side("steel", [0.054, -0.034, 0.054, -0.029, 0.040, -0.029, 0.032, -0.033, 0.032, -0.036], 0.008, 0.002)
	m.side("steel", [0.040, -0.122, 0.095, -0.118, 0.100, -0.132, 0.040, -0.138], 0.030, 0.003)
	# Slide: the steel is cut open on a slant to show the barrel.
	s.side("dark", [0.070, 0.014, 0.070, 0.042, -0.112, 0.042, -0.112, 0.014], 0.021, 0.003)
	s.side("steel", [0.080, 0.014, 0.083, 0.040, 0.070, 0.048, -0.030, 0.048, -0.050, 0.014], 0.029, 0.005)
	s.side("steel", [-0.078, 0.014, -0.060, 0.048, -0.110, 0.048, -0.123, 0.036, -0.123, 0.014], 0.029, 0.005)
	s.side("steel", [-0.044, 0.012, -0.050, 0.022, -0.080, 0.022, -0.080, 0.012], 0.028, 0.002)
	s.pair("inlay", [-0.053, 0.027, -0.058, 0.035, -0.069, 0.035, -0.074, 0.027], 0.0105, 0.002, 0.0)
	s.tube("dark", 0.0070, -0.110, -0.131, 0.030)
	for i in 5:
		var z := 0.072 - i * 0.008
		s.pair("dark", [z, 0.018, z - 0.008, 0.041, z - 0.0115, 0.041, z - 0.0035, 0.018], 0.0144, 0.0015, 0.0)
	s.box("dark", Vector3(0.003, 0.006, 0.034), Vector3(0.0135, 0.040, 0.000))
	for side in [-1.0, 1.0]:
		s.box("dark", Vector3(0.005, SIGHT - 0.046, 0.008), Vector3(side * 0.0065, (SIGHT + 0.046) / 2.0, 0.062))
	s.box("accent", Vector3(0.0035, SIGHT - 0.046, 0.006), Vector3(0, (SIGHT + 0.046) / 2.0, -0.105))
	return -0.133


## Long and square, with a block of steel around the muzzle that keeps it down.
static func _heavy(b: Builder, m: Builder, s: Builder) -> float:
	b.side("dark", [0.078, 0.012, 0.086, -0.002, 0.062, -0.020, 0.020, -0.022, -0.020, -0.022, -0.150, -0.020, -0.176, -0.002, -0.176, 0.012], 0.032, 0.005)
	b.side("dark", [0.072, -0.010, 0.016, -0.016, 0.038, -0.130, 0.099, -0.124], 0.032, 0.007)
	b.pair("sand", [0.068, -0.024, 0.026, -0.028, 0.044, -0.116, 0.088, -0.111], 0.0165, 0.005, 0.0018)
	for i in 3:
		b.pair("dark", [0.058 + i * 0.006, -0.046 - i * 0.018, 0.034 + i * 0.006, -0.050 - i * 0.018, 0.035 + i * 0.006, -0.055 - i * 0.018, 0.059 + i * 0.006, -0.051 - i * 0.018], 0.0192, 0.001, 0.0)
	b.box("accent", Vector3(0.0335, 0.003, 0.012), Vector3(0, -0.004, 0.040))
	# The block in front, cut open on a slant like everything else.
	b.side("sand", [-0.112, -0.0215, -0.122, 0.010, -0.178, 0.010, -0.178, -0.006, -0.160, -0.0215], 0.036, 0.004)
	_trigger(b, 0.01, -0.016)
	b.box("dark", Vector3(0.022, 0.002, 0.038), Vector3(0, -0.1290, 0.068))
	m.side("dark", [0.059, -0.034, 0.030, -0.036, 0.047, -0.128, 0.084, -0.125], 0.021, 0.003)
	m.side("steel", [0.054, -0.034, 0.054, -0.028, 0.040, -0.028, 0.032, -0.033, 0.032, -0.036], 0.010, 0.002)
	m.side("steel", [0.040, -0.127, 0.099, -0.122, 0.105, -0.138, 0.040, -0.145], 0.034, 0.004)
	s.side("dark", [0.072, 0.014, 0.072, 0.046, -0.168, 0.046, -0.168, 0.014], 0.025, 0.003)
	s.side("steel", [0.083, 0.014, 0.087, 0.042, 0.072, 0.052, -0.026, 0.052, -0.050, 0.014], 0.035, 0.006)
	s.side("steel", [-0.096, 0.014, -0.074, 0.052, -0.164, 0.052, -0.180, 0.038, -0.180, 0.014], 0.035, 0.006)
	s.side("grey", [-0.040, 0.012, -0.048, 0.024, -0.100, 0.024, -0.100, 0.012], 0.034, 0.002)
	s.tube("dark", 0.0095, -0.165, -0.190, 0.030)
	# Two slots on each side let the gas out upwards.
	for i in 2:
		var z := -0.128 - i * 0.020
		s.pair("dark", [z, 0.026, z + 0.007, 0.044, z - 0.004, 0.044, z - 0.011, 0.026], 0.0170, 0.002, 0.0)
	s.pair("inlay", [-0.052, 0.029, -0.058, 0.037, -0.084, 0.037, -0.090, 0.029], 0.0125, 0.002, 0.0)
	for i in 4:
		var z := 0.076 - i * 0.011
		s.pair("dark", [z, 0.018, z - 0.009, 0.045, z - 0.0145, 0.045, z - 0.0055, 0.018], 0.0174, 0.0015, 0.0)
	s.box("dark", Vector3(0.003, 0.008, 0.040), Vector3(0.0165, 0.0413, -0.004))
	for side in [-1.0, 1.0]:
		s.box("dark", Vector3(0.005, SIGHT - 0.050, 0.009), Vector3(side * 0.0070, (SIGHT + 0.050) / 2.0, 0.064))
	s.box("accent", Vector3(0.0038, SIGHT - 0.050, 0.007), Vector3(0, (SIGHT + 0.050) / 2.0, -0.158))
	return -0.192


## Two tubes over each other, and a pump that slides on the lower one.
static func _shotgun(b: Builder, m: Builder, s: Builder, pump: Builder) -> float:
	b.side("dark", [0.118, -0.030, 0.120, 0.034, -0.215, 0.034, -0.215, -0.022, -0.110, -0.030], 0.034, 0.004)
	# The receiver: one broad block, open at the side, with a second plate on it.
	b.side("steel", [0.132, 0.006, 0.124, 0.034, 0.106, 0.043, -0.176, 0.043, -0.206, 0.026, -0.206, 0.006], 0.050, 0.008)
	b.side("steel", [0.122, 0.002, 0.112, -0.032, 0.020, -0.037, -0.002, 0.002], 0.044, 0.006)
	b.side("sand", [-0.008, 0.002, -0.026, -0.034, -0.032, -0.060, -0.104, -0.060, -0.122, -0.030, -0.196, -0.024, -0.204, 0.002], 0.047, 0.007)
	b.pair("sand", [0.110, 0.012, 0.094, 0.036, 0.018, 0.036, -0.002, 0.012], 0.0255, 0.005, 0.0018)
	b.box("dark", Vector3(0.003, 0.018, 0.074), Vector3(0.0247, 0.020, -0.062))
	b.pair("inlay", [0.004, 0.0035, 0.004, 0.0080, -0.190, 0.0080, -0.190, 0.0035], 0.0185, 0.003, 0.0)
	_rail(b, 0.105, -0.165, 0.042)
	# Barrel above, tube below, and the clamp that holds both.
	b.tube("steel", 0.0150, -0.20, -0.560, 0.022)
	b.tube("dark", 0.0125, -0.20, -0.500, -0.014)
	b.side("dark", [-0.462, -0.030, -0.470, 0.040, -0.492, 0.040, -0.508, 0.020, -0.508, -0.018, -0.496, -0.030], 0.036, 0.006)
	b.pair("inlay", [-0.474, -0.006, -0.478, 0.014, -0.488, 0.014, -0.492, -0.006], 0.0175, 0.002, 0.0)
	# A crown with teeth around the muzzle.
	b.side("dark", [-0.545, 0.002, -0.552, 0.042, -0.592, 0.042, -0.604, 0.034, -0.604, 0.010, -0.594, 0.002], 0.040, 0.006)
	for i in 2:
		var z := -0.560 - i * 0.018
		b.side("steel", [z, 0.008, z - 0.006, 0.036, z - 0.013, 0.036, z - 0.007, 0.008], 0.0415, 0.0)
	# What the hand pulls: a ribbed block around the lower tube.
	pump.side("dark", [-0.222, 0.004, -0.236, -0.036, -0.372, -0.036, -0.392, 0.004], 0.044, 0.006)
	pump.side("sand", [-0.226, 0.000, -0.240, -0.040, -0.300, -0.043, -0.374, -0.038, -0.396, -0.012, -0.390, 0.000], 0.054, 0.010)
	for i in 5:
		var z := -0.254 - i * 0.024
		pump.pair("dark", [z, -0.034, z - 0.009, -0.006, z - 0.019, -0.006, z - 0.010, -0.034], 0.0267, 0.002, 0.0)
	# A short, straight stock with a thick pad.
	s.side("dark", [0.118, -0.004, 0.118, 0.028, 0.214, 0.026, 0.214, 0.000], 0.030, 0.005)
	s.side("sand", [0.176, 0.036, 0.316, 0.034, 0.330, 0.026, 0.336, -0.092, 0.306, -0.094, 0.262, -0.026, 0.188, -0.010], 0.040, 0.008)
	s.pair("dark", [0.216, 0.018, 0.290, 0.016, 0.300, -0.030, 0.268, -0.014, 0.224, 0.000], 0.0195, 0.003, 0.0)
	s.side("dark", [0.330, 0.032, 0.352, 0.026, 0.356, -0.090, 0.334, -0.098], 0.040, 0.006)
	_grip(b, "dark", 0.085, -0.032)
	_trigger(b, 0.045, -0.036)
	_posts(b, 0.05, -0.150, 0.049)
	# A short and fat magazine.
	b.box("dark", Vector3(0.034, 0.002, 0.058), Vector3(0, -0.0602, -0.068))
	m.side("dark", [-0.036, -0.030, -0.096, -0.030, -0.100, -0.058, -0.038, -0.058], 0.031, 0.003)
	m.side("accent", [-0.042, -0.030, -0.042, -0.018, -0.090, -0.018, -0.092, -0.030], 0.018, 0.003)
	m.side("dark", [-0.036, -0.054, -0.100, -0.054, -0.116, -0.150, -0.052, -0.160], 0.034, 0.005)
	for i in 3:
		m.pair("steel", [-0.050 - i * 0.004, -0.074 - i * 0.024, -0.092 - i * 0.004, -0.070 - i * 0.024, -0.094 - i * 0.004, -0.080 - i * 0.024, -0.052 - i * 0.004, -0.084 - i * 0.024], 0.0172, 0.002, 0.0)
	m.side("sand", [-0.048, -0.154, -0.118, -0.142, -0.123, -0.160, -0.052, -0.173], 0.039, 0.005)
	return -0.608


## The one that everybody saves up for: white shells around a floating charge.
## Longer and heavier than anything else: a barrel in a square shroud, a bipod
## folded under it, and a bolt that is worked by hand.
static func _sniper(b: Builder, m: Builder, s: Builder, bolt: Builder) -> float:
	b.side("dark", [0.130, -0.030, 0.130, 0.036, -0.50, 0.032, -0.50, -0.010, -0.12, -0.034], 0.034, 0.004)
	b.side("steel", [0.146, 0.008, 0.140, 0.038, 0.118, 0.048, -0.200, 0.048, -0.232, 0.036, -0.210, 0.008], 0.050, 0.007)
	b.side("green", [0.136, 0.006, 0.126, -0.036, 0.040, -0.042, 0.014, -0.034, -0.010, 0.006], 0.046, 0.007)
	b.side("green", [-0.016, 0.006, -0.036, -0.036, -0.042, -0.062, -0.126, -0.062, -0.146, -0.036, -0.126, 0.006], 0.052, 0.008)
	# The shroud: two long slabs with a gap that shows the barrel.
	b.side("green", [-0.134, 0.004, -0.156, -0.038, -0.470, -0.034, -0.560, -0.010, -0.560, 0.004], 0.056, 0.009)
	b.side("green", [-0.226, 0.014, -0.244, 0.046, -0.500, 0.046, -0.550, 0.026, -0.550, 0.014], 0.052, 0.008)
	b.pair("inlay", [-0.230, 0.0070, -0.230, 0.0125, -0.520, 0.0125, -0.520, 0.0070], 0.0185, 0.003, 0.0)
	for i in 5:
		var z := -0.268 - i * 0.046
		b.pair("dark", [z, 0.020, z - 0.012, 0.040, z - 0.030, 0.040, z - 0.018, 0.020], 0.0257, 0.002, 0.0)
		b.pair("steel", [z, -0.028, z - 0.010, -0.010, z - 0.026, -0.010, z - 0.016, -0.028], 0.0280, 0.002, 0.0)
	# The barrel, and a brake as big as a fist.
	b.tube("steel", 0.0165, -0.50, -0.66, 0.022)
	b.tube("dark", 0.0130, -0.66, -0.90, 0.022)
	b.tube("steel", 0.0180, -0.690, -0.706, 0.022)
	b.side("dark", [-0.860, -0.002, -0.874, 0.046, -0.985, 0.046, -1.006, 0.034, -1.006, 0.010, -0.990, -0.002], 0.044, 0.008)
	for i in 4:
		var z := -0.886 - i * 0.025
		b.side("steel", [z, 0.006, z - 0.009, 0.038, z - 0.019, 0.038, z - 0.010, 0.006], 0.0455, 0.0)
	# The bipod, folded forward.
	b.side("steel", [-0.470, -0.034, -0.478, -0.052, -0.512, -0.050, -0.520, -0.026], 0.030, 0.004)
	b.pair("dark", [-0.490, -0.036, -0.494, -0.050, -0.730, -0.030, -0.740, -0.016, -0.728, -0.014], 0.020, 0.010, 0.002)
	b.pair("steel", [-0.724, -0.010, -0.730, -0.034, -0.752, -0.032, -0.754, -0.012], 0.020, 0.014, 0.003)
	# A skeleton stock with a thick pad and a cheek rest.
	s.side("green", [0.132, 0.030, 0.214, 0.026, 0.240, 0.040, 0.392, 0.040, 0.402, 0.026, 0.402, 0.004, 0.262, 0.004, 0.132, -0.010], 0.044, 0.008)
	s.side("green", [0.402, 0.006, 0.404, -0.122, 0.368, -0.124, 0.330, -0.060, 0.346, 0.006], 0.042, 0.008)
	s.side("steel", [0.334, -0.050, 0.344, -0.082, 0.240, -0.024, 0.246, 0.006], 0.026, 0.004)
	s.side("dark", [0.236, 0.042, 0.252, 0.064, 0.352, 0.064, 0.366, 0.042], 0.036, 0.007)
	s.side("dark", [0.400, 0.038, 0.426, 0.032, 0.428, -0.116, 0.402, -0.126], 0.042, 0.007)
	_grip(b, "dark", 0.09, -0.032)
	_trigger(b, 0.045, -0.034)
	b.box("dark", Vector3(0.002, 0.010, 0.120), Vector3(0.0256, 0.028, 0.060))
	bolt.box("steel", Vector3(0.034, 0.010, 0.014), Vector3(0.038, 0.026, 0.050))
	bolt.box("steel", Vector3(0.012, 0.030, 0.014), Vector3(0.056, 0.014, 0.050))
	bolt.box("dark", Vector3(0.020, 0.020, 0.022), Vector3(0.060, -0.002, 0.050))
	# The scope: a long tube with a wide front.
	_rail(b, 0.1, -0.20, 0.047)
	b.tube("dark", 0.0165, 0.1, -0.20, SCOPE_SIGHT)
	b.tube("dark", 0.0220, 0.16, 0.085, SCOPE_SIGHT)
	b.tube("steel", 0.0185, 0.082, 0.068, SCOPE_SIGHT)
	b.tube("dark", 0.0300, -0.19, -0.310, SCOPE_SIGHT)
	b.tube("steel", 0.0314, -0.284, -0.296, SCOPE_SIGHT)
	b.tube("glass", 0.0265, -0.306, -0.3115, SCOPE_SIGHT)
	b.side("dark", [-0.012, SCOPE_SIGHT - 0.019, -0.012, SCOPE_SIGHT + 0.021, -0.062, SCOPE_SIGHT + 0.021, -0.062, SCOPE_SIGHT - 0.019], 0.040, 0.007)
	b.box("steel", Vector3(0.022, 0.016, 0.024), Vector3(0, SCOPE_SIGHT + 0.028, -0.037))
	b.box("steel", Vector3(0.016, 0.022, 0.024), Vector3(0.026, SCOPE_SIGHT, -0.037))
	for z in [0.05, -0.15]:
		b.side("steel", [z + 0.020, 0.048, z + 0.012, SCOPE_SIGHT - 0.008, z - 0.014, SCOPE_SIGHT - 0.008, z - 0.022, 0.048], 0.028, 0.004)
	b.box("dark", Vector3(0.034, 0.002, 0.074), Vector3(0, -0.0622, -0.084))
	# Five long cartridges fit in here.
	m.side("dark", [-0.046, -0.034, -0.116, -0.034, -0.122, -0.060, -0.046, -0.060], 0.029, 0.003)
	m.side("steel", [-0.052, -0.034, -0.052, -0.024, -0.090, -0.024, -0.110, -0.030, -0.110, -0.034], 0.014, 0.002)
	m.side("dark", [-0.044, -0.056, -0.120, -0.056, -0.126, -0.118, -0.050, -0.124], 0.032, 0.005)
	m.side("steel", [-0.048, -0.114, -0.128, -0.108, -0.130, -0.126, -0.052, -0.133], 0.037, 0.004)
	return -1.01


static func _portal_gun(b: Builder, model: Node3D) -> float:
	b.side("ivory", [0.21, -0.002, 0.175, 0.042, 0.03, 0.056, -0.11, 0.046, -0.15, 0.008, -0.11, -0.034, 0.03, -0.046, 0.16, -0.038], 0.068, 0.014)
	b.side("inlay", [0.18, 0.040, 0.03, 0.066, -0.12, 0.054, -0.165, 0.010, -0.115, 0.044, 0.03, 0.054, 0.175, 0.030], 0.024, 0.004)
	b.side("dark", [-0.10, 0.030, -0.175, 0.020, -0.175, -0.014, -0.10, -0.024], 0.044, 0.008)
	b.side("inlay", [0.215, 0.012, 0.225, -0.002, 0.212, -0.018, 0.185, -0.022, 0.185, 0.018], 0.040, 0.007)
	# Prongs above and below that hold the ring.
	for turn: float in [1.0, -1.0]:
		var outline := [-0.07, 0.040, -0.17, 0.092, -0.30, 0.100, -0.41, 0.052, -0.31, 0.080, -0.18, 0.068, -0.11, 0.022]
		for i in outline.size() / 2:
			outline[i * 2 + 1] = outline[i * 2 + 1] * turn + 0.004
		b.side("ivory", outline, 0.020, 0.005)
		var edge := [-0.13, 0.076, -0.18, 0.099, -0.30, 0.107, -0.40, 0.060, -0.30, 0.098, -0.18, 0.090]
		for i in edge.size() / 2:
			edge[i * 2 + 1] = edge[i * 2 + 1] * turn + 0.004
		b.side("inlay", edge, 0.008, 0.002)
	for i in 3:
		for side in [-1.0, 1.0]:
			b.side("portal", [0.10 - i * 0.045, -0.012, 0.085 - i * 0.045, 0.026, 0.073 - i * 0.045, 0.026, 0.088 - i * 0.045, -0.012], 0.004, 0.0, side * 0.0335)
	_grip(b, "dark", 0.125, -0.036)
	_trigger(b, 0.075, -0.034)
	var ring := Builder.new()
	ring.ring("inlay", 0.0, 0.070, 0.0052)
	ring.ring("inlay", -0.075, 0.056, 0.0040)
	for i in 3:
		var out := Vector2.from_angle(TAU * i / 3.0) * 0.070
		ring.box("portal", Vector3(0.012, 0.012, 0.012), Vector3(out.x, out.y, 0.0))
	ring.finish(model, "Ring")
	model.get_node("Ring").position = Vector3(0, 0.004, -0.225)
	var core := Builder.new()
	core.tube("portal", 0.024, 0.030, -0.040, 0.0)
	core.tube("portal", 0.012, 0.052, -0.070, 0.0)
	core.tube("dark", 0.0265, 0.004, -0.014, 0.0)
	core.finish(model, "Core")
	model.get_node("Core").position = Vector3(0, 0.004, -0.262)
	return -0.40


## A short, broad blade that leans forward, with a groove and a strip of light.
## It points along -Z.
static func knife() -> Node3D:
	var model := Node3D.new()
	var b := Builder.new()
	b.side("blade", [-0.018, -0.016, -0.018, 0.016, -0.060, 0.026, -0.165, 0.024, -0.270, -0.010, -0.235, -0.021, -0.130, -0.019, -0.062, -0.013], 0.008, 0.0034)
	b.pair("dark", [-0.040, 0.004, -0.050, 0.016, -0.150, 0.015, -0.175, 0.004], 0.0036, 0.0016, 0.0)
	b.pair("inlay", [-0.046, 0.0065, -0.050, 0.0105, -0.145, 0.0100, -0.155, 0.0065], 0.0044, 0.0014, 0.0)
	for i in 3:
		var z := -0.066 - i * 0.012
		b.side("dark", [z, 0.0235, z - 0.004, 0.028, z - 0.007, 0.028, z - 0.003, 0.0235], 0.009, 0.0)
	b.side("grey", [0.002, -0.034, 0.012, -0.026, 0.006, 0.0, 0.014, 0.024, 0.000, 0.034, -0.026, 0.018, -0.026, -0.017], 0.019, 0.004)
	b.side("dark", [0.0, -0.013, 0.0, 0.013, 0.105, 0.016, 0.112, -0.012, 0.056, -0.017], 0.020, 0.005)
	b.pair("sand", [0.016, -0.009, 0.024, 0.010, 0.090, 0.012, 0.096, -0.008, 0.056, -0.012], 0.0105, 0.004, 0.0014)
	b.side("grey", [0.104, -0.018, 0.104, 0.020, 0.124, 0.014, 0.136, -0.006, 0.126, -0.016], 0.023, 0.005)
	b.finish(model, "Body")
	return model


static func _grip(b: Builder, color: String, z: float, y: float) -> void:
	b.side(color, [z, y, z - 0.042, y - 0.004, z - 0.034, y - 0.030, z - 0.022, y - 0.100, z + 0.028, y - 0.094, z + 0.004, y - 0.030], 0.030, 0.007)
	b.pair("steel" if color == "dark" else "dark", [z - 0.006, y - 0.034, z - 0.030, y - 0.040, z - 0.020, y - 0.084, z + 0.014, y - 0.080], 0.0152, 0.002, 0.0006)


static func _trigger(b: Builder, z: float, y: float) -> void:
	b.side("steel", [z + 0.002, y - 0.026, z - 0.006, y - 0.031, z - 0.042, y - 0.031, z - 0.056, y - 0.002, z - 0.051, y - 0.002, z - 0.040, y - 0.027, z - 0.006, y - 0.027, z + 0.002, y - 0.022], 0.007, 0.0)
	b.box("dark", Vector3(0.005, 0.02, 0.004), Vector3(0, y - 0.01, z - 0.015))


static func _rail(b: Builder, back: float, front: float, y: float) -> void:
	b.box("dark", Vector3(0.018, 0.004, back - front), Vector3(0, y + 0.001, (back + front) / 2.0))
	var z := back - 0.006
	while z > front:
		b.box("dark", Vector3(0.02, 0.004, 0.006), Vector3(0, y + 0.005, z))
		z -= 0.012


## A notch at the back and a post at the front, standing on `y`.
static func _posts(b: Builder, back: float, front: float, y: float) -> void:
	var middle := (SIGHT + y) / 2.0
	var height := SIGHT - y
	for side in [-1.0, 1.0]:
		b.box("dark", Vector3(0.004, height, 0.008), Vector3(side * 0.012, middle, back))
	b.box("dark", Vector3(0.028, 0.005, 0.014), Vector3(0, y + 0.001, back))
	b.box("dark", Vector3(0.004, height, 0.006), Vector3(0, middle, front))


## Collects shapes and makes one mesh per material out of them.
class Builder:
	var tools := {}

	func _tool(color: String) -> SurfaceTool:
		if not tools.has(color):
			var tool := SurfaceTool.new()
			tool.begin(Mesh.PRIMITIVE_TRIANGLES)
			tool.set_smooth_group(-1)
			tools[color] = tool
		return tools[color]

	func _quad(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, d: Vector3) -> void:
		for point: Vector3 in [a, b, c, a, c, d]:
			tool.add_vertex(point)

	func box(color: String, size: Vector3, at: Vector3) -> void:
		var h := size / 2.0
		side(color, [at.z + h.z, at.y - h.y, at.z + h.z, at.y + h.y, at.z - h.z, at.y + h.y, at.z - h.z, at.y - h.y], size.x, 0.0, at.x)

	## A plate with the outline given as z, y, z, y, ... seen from the side, and
	## edges cut off by `bevel`.
	func side(color: String, outline: Array, width: float, bevel := 0.003, x := 0.0) -> void:
		var points := PackedVector2Array()
		for i in outline.size() / 2:
			points.append(Vector2(outline[i * 2], outline[i * 2 + 1]))
		if Geometry2D.is_polygon_clockwise(points):
			points.reverse()
		var count := points.size()
		var inner := _inset(points, bevel)
		# Too much off a short edge would turn the face inside out.
		while not _same_turns(points, inner):
			bevel *= 0.8
			inner = _inset(points, bevel)
		var tool := _tool(color)
		var spot := func(p: Vector2, side_x: float) -> Vector3: return Vector3(x + side_x, p.y, p.x)
		var half := width / 2.0
		var triangles := Geometry2D.triangulate_polygon(inner)
		for sign: float in [1.0, -1.0]:
			for i in triangles.size() / 3:
				var corners := [inner[triangles[i * 3]], inner[triangles[i * 3 + 1]], inner[triangles[i * 3 + 2]]]
				_facing(tool, spot.call(corners[0], half * sign), spot.call(corners[1], half * sign), spot.call(corners[2], half * sign), Vector3(sign, 0, 0))
		for i in count:
			var j := (i + 1) % count
			var out := points[j] - points[i]
			var away := Vector3(0, -out.x, out.y).normalized()
			var rim := half - bevel
			_facing(tool, spot.call(points[i], rim), spot.call(points[j], rim), spot.call(points[j], -rim), away)
			_facing(tool, spot.call(points[i], rim), spot.call(points[j], -rim), spot.call(points[i], -rim), away)
			if bevel > 0.0:
				for sign: float in [1.0, -1.0]:
					var slanted := away + Vector3(sign, 0, 0)
					_facing(tool, spot.call(points[i], rim * sign), spot.call(points[j], rim * sign), spot.call(inner[j], half * sign), slanted)
					_facing(tool, spot.call(points[i], rim * sign), spot.call(inner[j], half * sign), spot.call(inner[i], half * sign), slanted)

	## The outline, this much further in.
	func _inset(points: PackedVector2Array, bevel: float) -> PackedVector2Array:
		var count := points.size()
		var inner := PackedVector2Array()
		for i in count:
			var back := (points[i] - points[(i + count - 1) % count]).normalized()
			var ahead := (points[(i + 1) % count] - points[i]).normalized()
			var inwards := Vector2(-back.y - ahead.y, back.x + ahead.x).normalized()
			inner.append(points[i] + inwards * bevel / maxf(inwards.dot(Vector2(-ahead.y, ahead.x)), 0.4))
		return inner

	## Whether every edge still runs the same way.
	func _same_turns(points: PackedVector2Array, inner: PackedVector2Array) -> bool:
		for i in points.size():
			var j := (i + 1) % points.size()
			if (points[j] - points[i]).dot(inner[j] - inner[i]) <= 0.0:
				return false
		return true

	## The same plate on both sides of the gun, `out` from its middle.
	func pair(color: String, outline: Array, out: float, thick: float, bevel: float) -> void:
		for turn: float in [-1.0, 1.0]:
			side(color, outline, thick, bevel, turn * out)

	## Adds a triangle so that it is seen from the side that `out` points to.
	func _facing(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, out: Vector3) -> void:
		# Front faces are clockwise.
		var turned := (c - a).cross(b - a).dot(out) < 0.0
		for point: Vector3 in ([a, c, b] if turned else [a, b, c]):
			tool.add_vertex(point)

	func tube(color: String, radius: float, back: float, front: float, y: float) -> void:
		var tool := _tool(color)
		var sides := 14
		for i in sides:
			var a := Vector2.from_angle(TAU * i / sides) * radius
			var b := Vector2.from_angle(TAU * (i + 1) / sides) * radius
			var out := Vector3(a.x + b.x, a.y + b.y, 0)
			var lift := Vector3(0, y, 0)
			var near_a := Vector3(a.x, a.y, back) + lift
			var near_b := Vector3(b.x, b.y, back) + lift
			var far_a := Vector3(a.x, a.y, front) + lift
			var far_b := Vector3(b.x, b.y, front) + lift
			_facing(tool, near_a, near_b, far_b, out)
			_facing(tool, near_a, far_b, far_a, out)
			_facing(tool, Vector3(0, y, back), near_a, near_b, Vector3(0, 0, 1))
			_facing(tool, Vector3(0, y, front), far_a, far_b, Vector3(0, 0, -1))

	## A ring around the line of fire.
	func ring(color: String, z: float, radius: float, thick: float) -> void:
		var tool := _tool(color)
		var spot := func(i: int, j: int) -> Vector3:
			var out := radius + cos(TAU * j / 6.0) * thick
			return Vector3(cos(TAU * i / 28.0) * out, sin(TAU * i / 28.0) * out, z + sin(TAU * j / 6.0) * thick * 1.6)
		for i in 28:
			var middle := Vector3(cos(TAU * (i + 0.5) / 28.0) * radius, sin(TAU * (i + 0.5) / 28.0) * radius, z)
			for j in 6:
				var a: Vector3 = spot.call(i, j)
				var c: Vector3 = spot.call(i + 1, j + 1)
				var out := (a + c) / 2.0 - middle
				_facing(tool, a, spot.call(i + 1, j), c, out)
				_facing(tool, a, c, spot.call(i, j + 1), out)

	func finish(parent: Node3D, title: String) -> void:
		var node := Node3D.new()
		node.name = title
		parent.add_child(node)
		for color: String in tools:
			var tool: SurfaceTool = tools[color]
			tool.generate_normals()
			var part := MeshInstance3D.new()
			part.mesh = tool.commit()
			part.set_meta("color", color)
			node.add_child(part)
