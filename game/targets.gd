extends Node3D
## Draws the practice dummies, which bullets hit like people, plus a bullseye on the wall behind the spawn for spray practice.

@onready var player: Player = $"../Player"

var bodies: Array[Node3D] = []
var materials: Array[Array] = []
var fallen: Array[float] = []
var glow: Array[float] = []
var rings: Array[Node3D] = []


func _ready() -> void:
	player.shot.connect(_on_shot)
	player.game_started.connect(_rebuild)


func _rebuild() -> void:
	for child in get_children():
		child.queue_free()
	for list: Array in [rings, bodies, materials, fallen, glow]:
		list.clear()
	for i in player.get_target_count():
		_build_dummy()
	if not bodies.is_empty():
		_build_bullseye()


func _process(delta: float) -> void:
	# It is painted on the wall, so a portal there replaces it.
	if not bodies.is_empty():
		var covered := player.get_portals().any(func(portal: Dictionary) -> bool:
			return portal.place.origin.distance_to(Vector3(0, 64, 1600) * 0.0254) < 2.0)
		for ring in rings:
			ring.visible = not covered
	for i in bodies.size():
		var up := player.is_target_up(i)
		if up:
			bodies[i].position = player.get_target_position(i)
			fallen[i] = 0.0
		else:
			fallen[i] = minf(fallen[i] + delta / 0.18, 1.0)
		bodies[i].rotation = Vector3(fallen[i] * fallen[i] * PI / 2, PI, 0)
		glow[i] *= exp(-14.0 * delta)
		for material: ShaderMaterial in materials[i]:
			material.set_shader_parameter("hit", glow[i])


func _on_shot(info: Dictionary) -> void:
	if info.target >= 0:
		glow[info.target] = 1.0


func _build_dummy() -> void:
	var body := Node3D.new()
	var head := Node3D.new()
	head.position = Player.get_head_center()
	body.add_child(head)
	var box: Vector3 = Player.get_body_boxes()[2][1]
	var legs: Array[Node3D] = []
	for side: float in [-1.0, 1.0]:
		var leg := Node3D.new()
		leg.position = Vector3(side * box.x / 4.0, box.y, 0)
		body.add_child(leg)
		legs.append(leg)
	var material := Style.person(body, head, legs, null, box.y, Style.DUMMY, Style.TEAMS[0])
	add_child(body)

	bodies.append(body)
	materials.append(material)
	fallen.append(0.0)
	glow.append(0.0)


func _build_bullseye() -> void:
	var paint := StandardMaterial3D.new()
	paint.albedo_color = Color(0.85, 0.25, 0.2)
	for radius: float in [0.12, 0.4]:
		var ring := TorusMesh.new()
		ring.outer_radius = radius
		ring.inner_radius = radius - 0.03
		# Eye height on the wall behind the spawn, lying flat against it.
		_add_part(self, ring, paint, Vector3(0, 64, 1600) * 0.0254, Vector3(PI / 2, 0, 0))
		rings.append(get_child(-1))


func _add_part(parent: Node3D, mesh: Mesh, material: Material, at: Vector3, turn := Vector3.ZERO) -> void:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.position = at
	part.rotation = turn
	parent.add_child(part)
