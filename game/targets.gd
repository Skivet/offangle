extends Node3D
## Draws the practice dummies from the exact shapes that bullets hit, plus a
## bullseye on the wall behind the spawn for spray practice.

@onready var player: Player = $"../Player"

var bodies: Array[Node3D] = []
var materials: Array[StandardMaterial3D] = []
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
		bodies[i].rotation.x = -fallen[i] * fallen[i] * PI / 2
		glow[i] *= exp(-14.0 * delta)
		materials[i].emission_energy_multiplier = glow[i]


func _on_shot(info: Dictionary) -> void:
	if info.target >= 0:
		glow[info.target] = 1.0


func _build_dummy() -> void:
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.85, 0.42, 0.2)
	material.roughness = 0.8
	material.emission_enabled = true
	material.emission = Color(1, 0.9, 0.8)
	material.emission_energy_multiplier = 0.0
	var head_material := material.duplicate()
	head_material.albedo_color = Color(0.95, 0.75, 0.3)

	var body := Node3D.new()
	for shape in Player.get_body_boxes():
		var mesh := BoxMesh.new()
		mesh.size = shape[1]
		_add_part(body, mesh, material, shape[0])
	var head := SphereMesh.new()
	head.radius = Player.get_head_radius()
	head.height = head.radius * 2.0
	_add_part(body, head, head_material, Player.get_head_center())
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
