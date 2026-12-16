class_name DiceTray
extends Node3D
## Лоток с кубиками и боевыми жетонами: две половины, слева и справа, по стороне боя.
##
## Грани решает ядро. Лоток только показывает их: бросок — кубик подпрыгивает, кувыркается
## и ложится нужной гранью вверх; физика ничего не решает. Кубик — узел `Die_<n>` внутри
## `Side_0` (левая сторона) или `Side_1` (правая) с дочерним `Body`. Готовую модель
## кубика можно положить в `res://assets/models/dice/die.glb`: её грани должны лежать
## как в [constant LAYOUT] (направление в осях модели → грань: +Y, +X, −Z — атака,
## −Y, −X — защита, +Z — боевой дух; таблица в `docs/client.md`), начало координат —
## центр кубика; ребро модели (узел `Anchor_Scale`, иначе габарит) приводится к
## [constant DIE_SIZE]. Знак каждой грани стоит так, чтобы после [method face_rotation]
## он был прямым для камеры со стороны +Z лотка: верх знака в осях модели — по
## [method symbol_up]. Без модели кубик — скруглённый куб со значками граней (атака — меч,
## защита — щит, дух — птица, [FaceShapes]; цвета [constant FaceIcon.COLORS]).
## Боевые жетоны — фишки `Chips_<side>/Chip_<грань>_<n>` у внешнего края половины.
##
## Лоток живёт в своих единицах (ребро кубика 0,46); арена увеличивает его целиком.

const MODEL_RELATIVE := "models/dice/die"
const DIE_SIZE := 0.46
const SPACING := 0.6
const PER_ROW := 4
## Грани стандартного кубика по направлениям: три атаки, две защиты, боевой дух.
const LAYOUT := {
	Vector3.UP: "offence", Vector3.RIGHT: "offence", Vector3.FORWARD: "offence",
	Vector3.DOWN: "defence", Vector3.LEFT: "defence", Vector3.BACK: "morale",
}
const FACES := ["offence", "defence", "morale"]
const BODY_COLOR := Color(0.13, 0.14, 0.19)
## Доля картинки значка грани, которую занимает силуэт, и ширина светлой кромки в точках.
const FACE_FILL := 0.8
const FACE_RIM := 2.5
const HIGHLIGHT_COLOR := Color(1.0, 0.85, 0.3)

static var _body_mesh: ArrayMesh
static var _face_textures: Dictionary = {}
static var _face_materials: Dictionary = {}
static var _body_material: StandardMaterial3D

## Ширина половины лотка.
var half_width := 2.6
## Грани кубиков по сторонам: 0 — левая, 1 — правая.
var _faces: Array = [[], []]
var _tokens: Array = [{}, {}]
var _highlighted: Array = []
var _rng := RandomNumberGenerator.new()
var _board_material: StandardMaterial3D
var _edges: Array = []


func _init() -> void:
	_rng.seed = 7
	for side in 2:
		var node := Node3D.new()
		node.name = "Side_%d" % side
		node.position = Vector3((side * 2 - 1) * (half_width / 2.0 + 0.1), 0, 0)
		add_child(node)
		var chips := Node3D.new()
		chips.name = "Chips_%d" % side
		chips.position = Vector3((side * 2 - 1) * (half_width + 0.55), 0, 0)
		add_child(chips)
	var board := MeshInstance3D.new()
	board.name = "Board"
	var mesh := BoxMesh.new()
	mesh.size = Vector3(half_width * 2.0 + 0.5, 0.06, SPACING * 2 + 0.5)
	board.mesh = mesh
	board.position.y = -0.03
	_board_material = StandardMaterial3D.new()
	_board_material.albedo_color = Color(0.05, 0.06, 0.09, 0.82)
	_board_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_board_material.roughness = 0.4
	_board_material.metallic = 0.3
	board.material_override = _board_material
	add_child(board)
	# Кромки половин цветом сторон: чьи кубики где.
	for side in 2:
		var edge := MeshInstance3D.new()
		edge.name = "Edge_%d" % side
		var line := BoxMesh.new()
		line.size = Vector3(half_width - 0.1, 0.05, 0.05)
		edge.mesh = line
		edge.position = Vector3((side * 2 - 1) * (half_width / 2.0 + 0.1), 0.01, SPACING + 0.22)
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.albedo_color = Color(0.4, 0.42, 0.5)
		edge.material_override = material
		add_child(edge)
		_edges.append(material)
	var divider := MeshInstance3D.new()
	divider.name = "Divider"
	var split := BoxMesh.new()
	split.size = Vector3(0.04, 0.08, SPACING * 2 + 0.4)
	divider.mesh = split
	var divider_material := StandardMaterial3D.new()
	divider_material.albedo_color = Color(0.3, 0.32, 0.4)
	divider.material_override = divider_material
	add_child(divider)


## Цвета сторон на кромках лотка.
func set_side_colors(colors: Array) -> void:
	for side in mini(colors.size(), _edges.size()):
		(_edges[side] as StandardMaterial3D).albedo_color = (colors[side] as Color).lightened(0.2)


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


## Кубик добавлен (с броском или с заданной гранью): падает сверху со вспышкой.
func gain(side: int, face: String, animate := true) -> void:
	var list: Array = _faces[side].duplicate()
	list.append(face)
	set_faces(side, list, animate)
	if animate:
		var die := _side(side).get_node_or_null("Die_%d" % (list.size() - 1)) as Node3D
		if die != null:
			_ring_flash(die.position + _side(side).position, Color(0.6, 1.0, 0.6))


## Ушли `count` кубиков с этой гранью (первые по порядку, как в ядре). Потраченный кубик
## взлетает и гаснет, потерянный сжимается и тонет в лотке.
func lose(side: int, face: String, count: int, spent := false, animate := false) -> void:
	var list: Array = _faces[side].duplicate()
	var removed := 0
	var kept: Array = []
	var gone: Array = []
	for index in list.size():
		var value: String = list[index]
		if value == face and removed < count:
			removed += 1
			gone.append(index)
		else:
			kept.append(value)
	if animate:
		for index: int in gone:
			var die := _side(side).get_node_or_null("Die_%d" % index) as Node3D
			if die != null:
				_ghost(die, side, spent)
	_rebuild(side, kept)


## Один кубик сменил грань: переброшен (подскок и кувырок) или перевёрнут (переворот
## на месте).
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


# --- Боевые жетоны -------------------------------------------------------------------------

## Боевые жетоны стороны: `{"offence": n, "defence": n, "morale": n}` из вида партии.
func set_tokens(side: int, tokens: Dictionary, animate := false) -> void:
	var root := get_node("Chips_%d" % side) as Node3D
	var old: Dictionary = _tokens[side]
	for face_index in FACES.size():
		var face: String = FACES[face_index]
		var count := int(tokens.get(face, 0))
		var before := int(old.get(face, 0))
		for index in maxi(count, before):
			var name := "Chip_%s_%d" % [face, index]
			var chip := root.get_node_or_null(name) as Node3D
			if index < count and chip == null:
				chip = make_chip(face)
				chip.name = name
				root.add_child(chip)
				var rest := Vector3(0, 0.04 + index * 0.075, (face_index - 1) * 0.42)
				chip.position = rest
				if animate and is_inside_tree():
					chip.position = rest + Vector3(0, 0.8, 0)
					chip.scale = Vector3.ONE * 0.2
					var tween := chip.create_tween().set_parallel(true)
					tween.tween_property(chip, "position", rest, 0.3).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
					tween.tween_property(chip, "scale", Vector3.ONE, 0.25)
			elif index >= count and chip != null:
				root.remove_child(chip)
				if animate and is_inside_tree():
					add_child(chip)
					chip.position = root.position + chip.position
					var tween := chip.create_tween().set_parallel(true)
					tween.tween_property(chip, "position:y", chip.position.y + 0.8, 0.35)
					tween.tween_property(chip, "scale", Vector3.ONE * 0.05, 0.35)
					tween.chain().tween_callback(chip.queue_free)
				else:
					chip.queue_free()
	_tokens[side] = tokens.duplicate()


func tokens(side: int) -> Dictionary:
	return _tokens[side]


## Фишка боевого жетона: тёмный диск со значком грани сверху.
static func make_chip(face: String) -> Node3D:
	var chip := Node3D.new()
	var disc := MeshInstance3D.new()
	disc.name = "Disc"
	var mesh := CylinderMesh.new()
	mesh.top_radius = 0.19
	mesh.bottom_radius = 0.2
	mesh.height = 0.07
	mesh.radial_segments = 16
	disc.mesh = mesh
	var rim := StandardMaterial3D.new()
	rim.albedo_color = (FaceIcon.COLORS[face] as Color).darkened(0.55)
	rim.metallic = 0.4
	rim.roughness = 0.5
	disc.material_override = rim
	chip.add_child(disc)
	var top := MeshInstance3D.new()
	top.name = "Icon"
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE * 0.34
	top.mesh = quad
	top.position.y = 0.037
	top.rotation.x = -PI / 2.0
	top.material_override = face_material(face)
	chip.add_child(top)
	return chip


# --- Кубик ---------------------------------------------------------------------------------

func _side(side: int) -> Node3D:
	return get_node("Side_%d" % side) as Node3D


func _slot(index: int) -> Vector3:
	var row := index / PER_ROW
	var column := index % PER_ROW
	return Vector3((column - (PER_ROW - 1) / 2.0) * SPACING, DIE_SIZE / 2.0, (row - 0.5) * SPACING)


func _make_die(index: int) -> Node3D:
	var die := make_die()
	die.name = "Die_%d" % index
	return die


## Кубик: `Body` (модель или скруглённый куб со значками) и кольцо выбора `Glow`.
## Его же берёт заставка перед боем.
static func make_die() -> Node3D:
	var die := Node3D.new()
	var body: Node3D
	var model := Assets.instantiate(MODEL_RELATIVE)
	if model != null:
		# Модель приводится к ребру [constant DIE_SIZE] и ставится центром в начало
		# координат; поворачивается узел `Body`, поэтому модель лежит в нём. Ребро модели —
		# подсказка `Anchor_Scale` (выступающие значки не уменьшают кубик), без неё — габарит.
		var box := Models.measure(model)
		var edge := Models.nominal_size(model)
		if edge <= 0.0:
			edge = maxf(maxf(box.size.x, box.size.y), box.size.z)
		var factor := DIE_SIZE / maxf(edge, 0.01)
		model.scale = Vector3.ONE * factor
		model.position = -box.get_center() * factor
		model.name = "Model"
		body = Node3D.new()
		body.add_child(model)
	else:
		body = build_body()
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


## Скруглённый куб со значками граней по [constant LAYOUT].
static func build_body() -> Node3D:
	var root := Node3D.new()
	var cube := MeshInstance3D.new()
	cube.name = "Cube"
	cube.mesh = _rounded_cube()
	if _body_material == null:
		_body_material = StandardMaterial3D.new()
		_body_material.albedo_color = BODY_COLOR
		_body_material.roughness = 0.35
		_body_material.metallic = 0.15
		_body_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	cube.material_override = _body_material
	root.add_child(cube)
	for direction: Vector3 in LAYOUT:
		var face := String(LAYOUT[direction])
		var icon := MeshInstance3D.new()
		icon.name = "Face_" + face
		var quad := QuadMesh.new()
		quad.size = Vector2.ONE * DIE_SIZE * 0.82
		icon.mesh = quad
		icon.material_override = face_material(face)
		# Плоскость смотрит наружу грани (её +Z — по направлению грани), верх картинки —
		# по [method symbol_up], как у модели художника.
		icon.basis = Basis.looking_at(-direction, symbol_up(direction))
		icon.position = direction * (DIE_SIZE / 2.0 + 0.003)
		root.add_child(icon)
	return root


static func _rounded_cube() -> ArrayMesh:
	if _body_mesh != null:
		return _body_mesh
	var half := DIE_SIZE / 2.0
	var radius := DIE_SIZE * 0.16
	var steps := 6
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var axes := [[Vector3.RIGHT, Vector3.UP, Vector3.BACK], [Vector3.LEFT, Vector3.UP, Vector3.FORWARD],
		[Vector3.UP, Vector3.BACK, Vector3.RIGHT], [Vector3.DOWN, Vector3.FORWARD, Vector3.RIGHT],
		[Vector3.BACK, Vector3.UP, Vector3.LEFT], [Vector3.FORWARD, Vector3.UP, Vector3.RIGHT]]
	var base := 0
	for axis: Array in axes:
		var normal: Vector3 = axis[0]
		var v: Vector3 = axis[1]
		var u: Vector3 = axis[2]
		for j in steps + 1:
			for i in steps + 1:
				var point: Vector3 = (normal + u * (float(i) / steps * 2.0 - 1.0) + v * (float(j) / steps * 2.0 - 1.0)) * half
				var inner := point.clamp(Vector3.ONE * -(half - radius), Vector3.ONE * (half - radius))
				var out := point - inner
				var n := out.normalized() if out.length() > 0.0001 else normal
				tool.set_normal(n)
				tool.add_vertex(inner + n * radius)
		for j in steps:
			for i in steps:
				var a := base + j * (steps + 1) + i
				var b := a + 1
				var c := a + steps + 1
				var d := c + 1
				tool.add_index(a)
				tool.add_index(c)
				tool.add_index(b)
				tool.add_index(b)
				tool.add_index(c)
				tool.add_index(d)
		base += (steps + 1) * (steps + 1)
	_body_mesh = tool.commit()
	return _body_mesh


## Материал значка грани: картинка рисуется при первом запросе и дальше берётся из кэша.
static func face_material(face: String) -> StandardMaterial3D:
	if _face_materials.has(face):
		return _face_materials[face]
	var material := StandardMaterial3D.new()
	material.albedo_texture = face_texture(face)
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR
	material.alpha_scissor_threshold = 0.4
	material.emission_enabled = true
	material.emission_texture = material.albedo_texture
	material.emission_operator = BaseMaterial3D.EMISSION_OP_MULTIPLY
	material.emission = Color(0.6, 0.6, 0.6)
	material.roughness = 0.5
	_face_materials[face] = material
	return material


## Картинка значка грани 128×128: цветной силуэт из [constant FaceShapes.POLYGONS] (меч,
## щит, птица) со светлой кромкой на прозрачном фоне.
static func face_texture(face: String) -> ImageTexture:
	if _face_textures.has(face):
		return _face_textures[face]
	var size := 128
	var coverage := _face_coverage(face, size)
	var depth := _inner_distance(coverage, size)
	var image := Image.create(size, size, false, Image.FORMAT_RGBA8)
	var color: Color = FaceIcon.COLORS.get(face, Color.WHITE)
	var rim := color.lightened(0.55)
	for y in size:
		for x in size:
			var alpha: float = coverage[y * size + x]
			if alpha <= 0.0:
				image.set_pixel(x, y, Color(0, 0, 0, 0))
				continue
			# Кромка шириной около трёх точек: дальше от края — цвет грани.
			var pixel := rim.lerp(color, clampf(depth[y * size + x] - FACE_RIM, 0.0, 1.0))
			pixel.a = alpha
			image.set_pixel(x, y, pixel)
	var texture := ImageTexture.create_from_image(image)
	_face_textures[face] = texture
	return texture


## Доля каждой точки картинки, покрытая силуэтом (4×4 замера на точку, построчная заливка
## по правилу чётности). Силуэт занимает [constant FACE_FILL] картинки, по центру.
static func _face_coverage(face: String, size: int) -> PackedFloat32Array:
	var coverage := PackedFloat32Array()
	coverage.resize(size * size)
	var polygons: Array = FaceShapes.POLYGONS.get(face, [])
	var scale := size * FACE_FILL
	var offset := size * (1.0 - FACE_FILL) / 2.0
	var edges: Array = []
	for polygon: Array in polygons:
		for i in polygon.size():
			edges.append([(polygon[i] as Vector2) * scale + Vector2.ONE * offset,
				(polygon[(i + 1) % polygon.size()] as Vector2) * scale + Vector2.ONE * offset])
	const SUB := 4
	var weight := 1.0 / (SUB * SUB)
	for row in size * SUB:
		var y := (row + 0.5) / SUB
		var crossings: Array = []
		for edge: Array in edges:
			var a: Vector2 = edge[0]
			var b: Vector2 = edge[1]
			if (a.y <= y) != (b.y <= y):
				crossings.append(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x))
		crossings.sort()
		var line := (row / SUB) * size
		for k in range(0, crossings.size() - 1, 2):
			# Замеры по X внутри отрезка: x = (i + 0,5) / SUB.
			var first := maxi(ceili(crossings[k] * SUB - 0.5), 0)
			var last := mini(ceili(crossings[k + 1] * SUB - 0.5) - 1, size * SUB - 1)
			for i in range(first, last + 1):
				coverage[line + i / SUB] += weight
	return coverage


## Расстояние внутрь силуэта от его края, в точках картинки (фаска 3-4, два прохода).
static func _inner_distance(coverage: PackedFloat32Array, size: int) -> PackedFloat32Array:
	var far := float(size * 4)
	var depth := PackedFloat32Array()
	depth.resize(size * size)
	for i in size * size:
		depth[i] = far if coverage[i] >= 0.5 else 0.0
	for y in size:
		for x in size:
			var i := y * size + x
			if depth[i] == 0.0:
				continue
			var best := depth[i]
			best = minf(best, (depth[i - 1] if x > 0 else 0.0) + 1.0)
			best = minf(best, (depth[i - size] if y > 0 else 0.0) + 1.0)
			best = minf(best, (depth[i - size - 1] if x > 0 and y > 0 else 0.0) + 1.4)
			best = minf(best, (depth[i - size + 1] if x < size - 1 and y > 0 else 0.0) + 1.4)
			depth[i] = best
	for y in range(size - 1, -1, -1):
		for x in range(size - 1, -1, -1):
			var i := y * size + x
			if depth[i] == 0.0:
				continue
			var best := depth[i]
			best = minf(best, (depth[i + 1] if x < size - 1 else 0.0) + 1.0)
			best = minf(best, (depth[i + size] if y < size - 1 else 0.0) + 1.0)
			best = minf(best, (depth[i + size + 1] if x < size - 1 and y < size - 1 else 0.0) + 1.4)
			best = minf(best, (depth[i + size - 1] if x > 0 and y < size - 1 else 0.0) + 1.4)
			depth[i] = best
	return depth


## Повернуть кубик гранью `face` вверх; с анимацией — подскок и кувырок.
func _show_face(die: Node3D, face: String, animate: bool) -> void:
	var body := die.get_node("Body") as Node3D
	var target := face_rotation(face, _rng)
	var rest := _slot(die.get_index())
	if not animate or not die.is_inside_tree():
		body.quaternion = target
		die.position = rest
		return
	tumble(die, body, target, rest, rest + Vector3(0, 0.45, 0), 0.55, _rng)


## Куда в осях кубика смотрит верх знака на грани `direction`: туда, откуда после поворота
## этой грани вверх (кратчайшей дугой, как в [method face_rotation]) верх знака уходит
## к −Z, прочь от камеры, смотрящей со стороны +Z. Получается таблица художника: грани +Y,
## +X, −X — к −Z; −Y — к +Z; −Z — к −Y; +Z — к +Y.
static func symbol_up(direction: Vector3) -> Vector3:
	return (_lift(direction).inverse() * Vector3.FORWARD).round()


## Поворот кратчайшей дугой, кладущий грань `direction` вверх (нижнюю — через ось X).
static func _lift(direction: Vector3) -> Quaternion:
	return Quaternion(direction, Vector3.UP) if direction != Vector3.DOWN \
		else Quaternion(Vector3.RIGHT, PI)


## Поворот кубика, при котором грань `face` смотрит вверх (направление выбирается
## случайно среди граней этого вида, разворот вокруг вертикали — немного).
static func face_rotation(face: String, rng: RandomNumberGenerator) -> Quaternion:
	var directions: Array = []
	for direction: Vector3 in LAYOUT:
		if LAYOUT[direction] == face:
			directions.append(direction)
	if directions.is_empty():
		return Quaternion.IDENTITY
	var direction: Vector3 = directions[rng.randi_range(0, directions.size() - 1)]
	return Quaternion(Vector3.UP, rng.randf_range(-0.3, 0.3)) * _lift(direction)


## Кувырок: кубик летит по дуге из `from` в `rest`, вращаясь, и ложится в поворот `target`.
static func tumble(die: Node3D, body: Node3D, target: Quaternion, rest: Vector3, from: Vector3,
		duration: float, rng: RandomNumberGenerator) -> Tween:
	var axis := Vector3(rng.randf_range(-1, 1), rng.randf_range(-0.3, 0.3), rng.randf_range(-1, 1)).normalized()
	var spins := rng.randf_range(2.0, 3.5) * TAU
	var height := maxf(from.y - rest.y, 0.0) + DIE_SIZE * 0.8
	var tween := die.create_tween()
	tween.tween_method(func(t: float) -> void:
		if not is_instance_valid(body):
			return
		var eased := 1.0 - pow(1.0 - t, 3.0)
		body.quaternion = Quaternion(axis, spins * (1.0 - eased)) * target
		# Дуга с одним отскоком в конце.
		var flat := from.lerp(rest, eased)
		var lift := sin(minf(t / 0.8, 1.0) * PI) * height * (1.0 - t * 0.6)
		if t > 0.8:
			lift = sin((t - 0.8) / 0.2 * PI) * DIE_SIZE * 0.25
		die.position = flat + Vector3(0, lift, 0), 0.0, 1.0, duration)
	return tween


## Тающая копия ушедшего кубика: потраченный взлетает, потерянный сжимается.
func _ghost(die: Node3D, side: int, spent: bool) -> void:
	var ghost := make_die()
	var body := ghost.get_node("Body") as Node3D
	body.quaternion = (die.get_node("Body") as Node3D).quaternion
	add_child(ghost)
	ghost.position = die.position + _side(side).position
	var tween := ghost.create_tween().set_parallel(true)
	if spent:
		tween.tween_property(ghost, "position:y", ghost.position.y + 1.2, 0.45).set_ease(Tween.EASE_OUT)
		tween.tween_property(ghost, "scale", Vector3.ONE * 0.4, 0.45)
		_ring_flash(ghost.position, Color(1.0, 0.85, 0.4))
	else:
		tween.tween_property(ghost, "scale", Vector3.ONE * 0.05, 0.4).set_ease(Tween.EASE_IN)
		tween.tween_property(ghost, "position:y", ghost.position.y - 0.2, 0.4)
		_ring_flash(ghost.position, Color(1.0, 0.4, 0.3))
	tween.chain().tween_callback(ghost.queue_free)


## Вспышка-кольцо на лотке: кубик пришёл или ушёл.
func _ring_flash(at: Vector3, color: Color) -> void:
	if not is_inside_tree():
		return
	var ring := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = DIE_SIZE * 0.5
	torus.outer_radius = DIE_SIZE * 0.62
	ring.mesh = torus
	var material := flash_material(color)
	ring.material_override = material
	ring.position = Vector3(at.x, 0.03, at.z)
	add_child(ring)
	var tween := ring.create_tween().set_parallel(true)
	tween.tween_property(ring, "scale", Vector3.ONE * 2.4, 0.45)
	tween.tween_property(material, "albedo_color:a", 0.0, 0.45)
	tween.chain().tween_callback(ring.queue_free)


## Материал вспышки-кольца: свой у каждой вспышки (она гаснет через прозрачность цвета).
## Его же рисует прогрев ([Warmup]), чтобы шейдер был готов к первой вспышке.
static func flash_material(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color = color
	return material
