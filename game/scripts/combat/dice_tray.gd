class_name DiceTray
extends Node3D
## Лоток с кубиками на постановке боя: две половины, слева и справа, по стороне боя.
##
## Грани решает ядро. Лоток только показывает их: бросок — кубик подпрыгивает, кувыркается
## и ложится нужной гранью вверх; физика ничего не решает. Кубик — узел `Die_<n>` внутри
## `Side_0` (левая сторона) или `Side_1` (правая) с дочерним `Body`. Готовую модель
## кубика можно положить в `res://assets/models/dice/die.glb`: её грани должны лежать
## как в [constant LAYOUT] (направление → грань), начало координат — центр кубика.

const MODEL_PATH := "res://assets/models/dice/die.glb"
const DIE_SIZE := 0.46
const SPACING := 0.6
const PER_ROW := 4
## Грани стандартного кубика по направлениям: три атаки, две защиты, боевой дух.
const LAYOUT := {
	Vector3.UP: "offence", Vector3.RIGHT: "offence", Vector3.FORWARD: "offence",
	Vector3.DOWN: "defence", Vector3.LEFT: "defence", Vector3.BACK: "morale",
}
const BODY_COLOR := Color(0.16, 0.17, 0.22)
const HIGHLIGHT_COLOR := Color(1.0, 0.85, 0.3)

## Ширина половины лотка, метры карты.
var half_width := 2.6
## Грани кубиков по сторонам: 0 — левая, 1 — правая.
var _faces: Array = [[], []]
var _highlighted: Array = []
var _rng := RandomNumberGenerator.new()


func _ready() -> void:
	_rng.seed = 7
	for side in 2:
		var node := Node3D.new()
		node.name = "Side_%d" % side
		node.position = Vector3((side * 2 - 1) * (half_width / 2.0 + 0.1), 0, 0)
		add_child(node)
	var board := MeshInstance3D.new()
	board.name = "Board"
	var mesh := BoxMesh.new()
	mesh.size = Vector3(half_width * 2.0 + 0.5, 0.06, SPACING * 2 + 0.5)
	board.mesh = mesh
	board.position.y = -0.03
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.07, 0.08, 0.12)
	material.roughness = 0.95
	board.material_override = material
	add_child(board)
	var divider := MeshInstance3D.new()
	divider.name = "Divider"
	var line := BoxMesh.new()
	line.size = Vector3(0.04, 0.08, SPACING * 2 + 0.4)
	divider.mesh = line
	divider.material_override = material.duplicate()
	(divider.material_override as StandardMaterial3D).albedo_color = Color(0.3, 0.32, 0.4)
	add_child(divider)


func faces(side: int) -> Array:
	return _faces[side]


## Показать грани стороны. С анимацией кувыркаются только кубики, грань которых изменилась,
## и новые; лишние исчезают.
func set_faces(side: int, new_faces: Array, animate := false) -> void:
	var root := _side(side)
	var old: Array = _faces[side]
	for index in new_faces.size():
		var face := String(new_faces[index])
		var die := root.get_node_or_null("Die_%d" % index) as Node3D
		if die == null:
			die = _make_die(index)
			root.add_child(die)
			die.position = _slot(index)
			_show_face(die, face, animate)
		elif index >= old.size() or String(old[index]) != face:
			_show_face(die, face, animate)
		else:
			die.position = _slot(index)
	for index in range(new_faces.size(), root.get_child_count()):
		var extra := root.get_node_or_null("Die_%d" % index)
		if extra != null:
			root.remove_child(extra)
			extra.queue_free()
	_faces[side] = new_faces.duplicate()


## Новый бросок стороны: все кубики кувыркаются.
func roll(side: int, new_faces: Array, animate := true) -> void:
	clear_side(side)
	set_faces(side, new_faces, animate)


func clear_side(side: int) -> void:
	for child in _side(side).get_children():
		child.free()
	_faces[side] = []


## Кубик добавлен (с броском или с заданной гранью).
func gain(side: int, face: String, animate := true) -> void:
	var list: Array = _faces[side].duplicate()
	list.append(face)
	set_faces(side, list, animate)


## Ушли `count` кубиков с этой гранью (первые по порядку, как в ядре).
func lose(side: int, face: String, count: int) -> void:
	var list: Array = _faces[side].duplicate()
	var removed := 0
	var kept: Array = []
	for value: String in list:
		if value == face and removed < count:
			removed += 1
		else:
			kept.append(value)
	_rebuild(side, kept)


## Один кубик сменил грань: переброшен (кувырок) или перевёрнут.
func change(side: int, from: String, to: String, animate := true) -> void:
	var list: Array = _faces[side].duplicate()
	var index := list.find(from)
	if index < 0:
		return
	list[index] = to
	set_faces(side, list, animate)


func _rebuild(side: int, list: Array) -> void:
	clear_side(side)
	set_faces(side, list, false)


func die_nodes(side: int) -> Array:
	return _side(side).get_children()


## Выделить кубики стороны с этими гранями (их можно выбрать щелчком).
func highlight(side: int, face_names: Array) -> void:
	for index in _faces[side].size():
		if face_names.has(String(_faces[side][index])):
			var die := _side(side).get_node_or_null("Die_%d" % index) as Node3D
			if die != null:
				var ring := die.get_node("Glow") as MeshInstance3D
				ring.visible = true
				_highlighted.append(ring)


func clear_highlight() -> void:
	for ring: Node3D in _highlighted:
		if is_instance_valid(ring):
			ring.visible = false
	_highlighted.clear()


## Кубик под точкой экрана: `{"side", "index", "face"}` или пустой словарь.
func die_at(point: Vector2, camera: Camera3D, radius := 20.0) -> Dictionary:
	var best := {}
	var best_distance := radius
	for side in 2:
		for index in _faces[side].size():
			var die := _side(side).get_node_or_null("Die_%d" % index) as Node3D
			if die == null or not die.is_visible_in_tree() or camera.is_position_behind(die.global_position):
				continue
			var distance := point.distance_to(camera.unproject_position(die.global_position))
			if distance < best_distance:
				best_distance = distance
				best = {"side": side, "index": index, "face": String(_faces[side][index])}
	return best


func _side(side: int) -> Node3D:
	return get_node("Side_%d" % side) as Node3D


func _slot(index: int) -> Vector3:
	var row := index / PER_ROW
	var column := index % PER_ROW
	return Vector3((column - (PER_ROW - 1) / 2.0) * SPACING, DIE_SIZE / 2.0, (row - 0.5) * SPACING)


func _make_die(index: int) -> Node3D:
	var die := Node3D.new()
	die.name = "Die_%d" % index
	var body: Node3D
	if ResourceLoader.exists(MODEL_PATH):
		body = (load(MODEL_PATH) as PackedScene).instantiate() as Node3D
	else:
		body = _build_body()
	body.name = "Body"
	die.add_child(body)
	var glow := MeshInstance3D.new()
	glow.name = "Glow"
	var torus := TorusMesh.new()
	torus.inner_radius = DIE_SIZE * 0.72
	torus.outer_radius = DIE_SIZE * 0.86
	glow.mesh = torus
	glow.position.y = -DIE_SIZE / 2.0 + 0.02
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = HIGHLIGHT_COLOR
	glow.material_override = material
	glow.visible = false
	die.add_child(glow)
	return die


func _build_body() -> Node3D:
	var root := Node3D.new()
	var cube := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3.ONE * DIE_SIZE
	cube.mesh = box
	var material := StandardMaterial3D.new()
	material.albedo_color = BODY_COLOR
	material.roughness = 0.6
	cube.material_override = material
	root.add_child(cube)
	for direction: Vector3 in LAYOUT:
		var face := String(LAYOUT[direction])
		var icon := MeshInstance3D.new()
		var shape := CylinderMesh.new()
		shape.height = 0.012
		match face:
			"offence":
				shape.top_radius = DIE_SIZE * 0.36
				shape.radial_segments = 3
			"defence":
				shape.top_radius = DIE_SIZE * 0.32
				shape.radial_segments = 4
			_:
				shape.top_radius = DIE_SIZE * 0.26
				shape.radial_segments = 16
		shape.bottom_radius = shape.top_radius
		icon.mesh = shape
		var icon_material := StandardMaterial3D.new()
		icon_material.albedo_color = FaceIcon.COLORS[face]
		icon_material.emission_enabled = true
		icon_material.emission = FaceIcon.COLORS[face] * 0.4
		icon.material_override = icon_material
		# Ось цилиндра смотрит наружу грани.
		icon.basis = Basis(Quaternion(Vector3.UP, direction)) if direction != Vector3.DOWN \
			else Basis(Vector3.RIGHT, PI)
		if face == "defence":
			icon.basis = icon.basis * Basis(Vector3.UP, PI / 4.0)
		icon.position = direction * (DIE_SIZE / 2.0 + 0.004)
		root.add_child(icon)
	return root


## Повернуть кубик гранью `face` вверх; с анимацией — подскок и кувырок.
func _show_face(die: Node3D, face: String, animate: bool) -> void:
	var directions: Array = []
	for direction: Vector3 in LAYOUT:
		if LAYOUT[direction] == face:
			directions.append(direction)
	if directions.is_empty():
		return
	var direction: Vector3 = directions[_rng.randi_range(0, directions.size() - 1)]
	var up := Quaternion(direction, Vector3.UP) if direction != Vector3.DOWN \
		else Quaternion(Vector3.RIGHT, PI)
	var target := Quaternion(Vector3.UP, _rng.randf_range(-0.3, 0.3)) * up
	var body := die.get_node("Body") as Node3D
	var rest := _slot(die.get_index())
	if not animate or not die.is_inside_tree():
		body.quaternion = target
		die.position = rest
		return
	var axis := Vector3(_rng.randf_range(-1, 1), _rng.randf_range(-0.3, 0.3), _rng.randf_range(-1, 1)).normalized()
	var spins := _rng.randf_range(2.0, 3.5) * TAU
	var tween := die.create_tween()
	tween.tween_method(func(t: float) -> void:
		var eased := 1.0 - pow(1.0 - t, 3.0)
		body.quaternion = Quaternion(axis, spins * (1.0 - eased)) * target
		die.position = rest + Vector3(0, sin(t * PI) * 0.45, 0), 0.0, 1.0, 0.55)
