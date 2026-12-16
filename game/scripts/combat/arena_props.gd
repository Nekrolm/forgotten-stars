class_name ArenaProps
extends RefCounted
## Детали арены: камни, руины, траншеи, укрепления, здания фона, обломки.
##
## Деталь с именем `name` ищется в `res://assets/models/arena/<faction>/<name>.glb` (своя
## у фракции владельца, для укреплений бастиона), затем в `arena/<name>.glb` (`.gltf`,
## `.tscn`); если файла нет, строится заглушка из примитивов. Начало координат детали —
## центр основания, +Y вверх, масштаб в метрах арены (пехотинец около 1,75 м). Материалы
## с именем `faction` перекрашиваются в цвет владельца (стены и башни бастиона), `glow` —
## в светящийся, как у моделей отрядов ([Models]); `rock*`, `concrete*`, `ground*` —
## подкрашиваются цветом рельефа ([method tint_terrain]). Остальные (`lit_windows`, `ember`,
## `rust`, `sandbag`…) остаются как в модели.
##
## Имена деталей ([constant NAMES]): камни `rock_a`, `rock_b`; руины `wall_ruin`;
## траншея `trench_straight` (отрезок 6 м вдоль оси Z) и мешки `sandbags`; бастион —
## `wall_segment` (отрезок стены 4 м вдоль Z), `tower`, `keep` (главная башня, если нет
## модели `structures/bastion`); бункер `bunker`; фон — `city_block`, `factory_hall`,
## `chimney`; обломки — `wreck_ground`, `debris_ship`; космос — `asteroid`.

## Материалы деталей из файла, которые красятся цветом рельефа ([method tint_terrain]).
const TERRAIN_SLOTS := ["rock", "concrete", "ground"]
## Доля цвета рельефа в подкрашенном материале.
const TERRAIN_TINT := 0.7
const NAMES := ["rock_a", "rock_b", "wall_ruin", "trench_straight", "sandbags", "wall_segment",
	"tower", "keep", "bunker", "city_block", "factory_hall", "chimney", "wreck_ground",
	"debris_ship", "asteroid"]

static var _materials: Dictionary = {}


## Пути поиска детали по порядку: своя у фракции, общая.
static func paths(prop: String, faction_id := "") -> Array:
	var result: Array = []
	if not faction_id.is_empty():
		result.append("models/arena/%s/%s" % [faction_id, prop])
	result.append("models/arena/" + prop)
	return result


## Есть ли файл детали (своей у фракции или общей).
static func has_file(prop: String, faction_id := "") -> bool:
	for relative: String in paths(prop, faction_id):
		if not Assets.find(relative, Assets.SCENE_EXTENSIONS).is_empty():
			return true
	return false


## Деталь арены: модель из файла или заглушка. `tint` — цвет камня или стен,
## `faction` — цвет владельца (для бастиона), `rng` — разброс формы заглушки.
## `faction_id` — фракция владельца: сначала ищется её своя деталь
## (`arena/<faction>/<name>`), затем общая (`arena/<name>`).
static func make(prop: String, rng: RandomNumberGenerator, tint: Color, faction := Color(0.5, 0.5, 0.5),
		faction_id := "") -> Node3D:
	var node := Assets.instantiate(paths(prop, faction_id))
	if node != null:
		node.name = prop
		Models.paint(node, faction)
		tint_terrain(node, tint)
		return node
	var root := Node3D.new()
	root.name = prop
	match prop:
		"rock_a", "rock_b", "asteroid":
			_rock(root, rng, tint, prop == "rock_b", prop == "asteroid")
		"wall_ruin":
			_ruin(root, rng, tint)
		"trench_straight":
			_trench(root, rng, tint)
		"sandbags":
			_sandbags(root, rng, tint, 3.0)
		"wall_segment":
			_wall(root, rng, tint, faction)
		"tower":
			_tower(root, tint, faction)
		"keep":
			_keep(root, tint, faction)
		"bunker":
			_bunker(root, tint)
		"city_block":
			_city(root, rng, tint, faction)
		"factory_hall":
			_factory(root, rng, tint)
		"chimney":
			_add(root, _cylinder(0.6, 0.8, 9.0), Vector3(0, 4.5, 0), _mat(tint.darkened(0.2)))
		"wreck_ground", "debris_ship":
			_debris(root, rng, tint)
	return root


## Подкрасить нейтральные материалы камня и бетона детали из файла цветом рельефа
## `tint`, как красятся заглушки: иначе серые детали выпадают из ярко окрашенной земли.
## Красятся материалы, имя которых начинается с [constant TERRAIN_SLOTS]; яркость
## остаётся своя (тёмный `rock_dark` темнее светлого `rock`), шероховатость и прочее тоже.
## Свет окон, жар и цвет владельца не трогаются.
static func tint_terrain(root: Node, tint: Color) -> void:
	for node in root.find_children("*", "MeshInstance3D", true, false):
		var mesh_instance := node as MeshInstance3D
		if mesh_instance.mesh == null:
			continue
		for surface in mesh_instance.mesh.get_surface_count():
			var tinted := _terrain_material(mesh_instance.get_active_material(surface), tint)
			if tinted != null:
				mesh_instance.set_surface_override_material(surface, tinted)


## Подкрашенная копия материала или `null`, если материал не из [constant TERRAIN_SLOTS].
static func _terrain_material(material: Material, tint: Color) -> Material:
	if not material is BaseMaterial3D:
		return null
	var slot := material.resource_name
	if not TERRAIN_SLOTS.any(func(prefix: String) -> bool: return slot.begins_with(prefix)):
		return null
	var key := "terrain_" + tint.to_html()
	if material.has_meta(key):
		return material.get_meta(key)
	var result := material.duplicate() as BaseMaterial3D
	for meta: StringName in result.get_meta_list():
		if String(meta).begins_with("terrain_") or String(meta).begins_with("painted_"):
			result.remove_meta(meta)
	var own: Color = (material as BaseMaterial3D).albedo_color
	# Тон рельефа при яркости своего материала: светлый бетон остаётся светлее тёмного.
	var factor := clampf(own.get_luminance() / maxf(tint.get_luminance(), 0.05), 0.2, 2.5)
	var toned := Color(tint.r * factor, tint.g * factor, tint.b * factor, own.a).clamp()
	result.albedo_color = own.lerp(toned, TERRAIN_TINT)
	material.set_meta(key, result)
	return result


# --- Заглушки ------------------------------------------------------------------------------

static func _rock(root: Node3D, rng: RandomNumberGenerator, tint: Color, flat: bool, space: bool) -> void:
	var mesh := SphereMesh.new()
	mesh.radial_segments = 7
	mesh.rings = 4
	mesh.radius = 1.0
	mesh.height = 2.0
	var count := rng.randi_range(1, 3)
	for index in count:
		var size := Vector3(rng.randf_range(0.8, 1.6), rng.randf_range(0.5, 1.1), rng.randf_range(0.8, 1.5))
		if flat:
			size.y *= 0.5
		if space:
			size = Vector3.ONE * rng.randf_range(0.7, 1.4) * Vector3(1.0, 0.8, 1.2)
		var part := MeshInstance3D.new()
		part.mesh = mesh
		part.scale = size * (1.0 if index == 0 else 0.6)
		part.position = Vector3(rng.randf_range(-0.7, 0.7) * index, size.y * 0.35, rng.randf_range(-0.6, 0.6) * index)
		part.rotation = Vector3(rng.randf() * 0.5, rng.randf() * TAU, rng.randf() * 0.5)
		part.material_override = _mat(tint.darkened(rng.randf_range(0.0, 0.25)), 0.95)
		root.add_child(part)


static func _ruin(root: Node3D, rng: RandomNumberGenerator, tint: Color) -> void:
	# Обломок стены: ряд блоков разной высоты с проломом, у подножия щебень.
	var length := rng.randf_range(4.0, 7.0)
	var blocks := int(length / 0.9)
	var material := _mat(tint.lightened(0.08), 0.9)
	for index in blocks:
		var h := rng.randf_range(0.6, 3.2) * (0.3 if index == blocks / 2 else 1.0)
		var block := MeshInstance3D.new()
		var box := BoxMesh.new()
		box.size = Vector3(0.5, h, 0.95)
		block.mesh = box
		block.position = Vector3(0, h / 2.0, (index - blocks / 2.0) * 0.9)
		block.rotation.x = rng.randf_range(-0.05, 0.05)
		block.material_override = material
		root.add_child(block)
	for index in 4:
		var rubble := MeshInstance3D.new()
		var box := BoxMesh.new()
		box.size = Vector3.ONE * rng.randf_range(0.25, 0.5)
		rubble.mesh = box
		rubble.position = Vector3(rng.randf_range(-1.0, 1.0), 0.15, rng.randf_range(-length / 2, length / 2))
		rubble.rotation = Vector3(rng.randf(), rng.randf(), rng.randf())
		rubble.material_override = material
		root.add_child(rubble)
	# Оконный проём: тёмная перемычка над проломом.
	var lintel := MeshInstance3D.new()
	var beam := BoxMesh.new()
	beam.size = Vector3(0.55, 0.3, 2.0)
	lintel.mesh = beam
	lintel.position = Vector3(0, 2.4, 0.4)
	lintel.rotation.x = 0.25
	lintel.material_override = _mat(tint.darkened(0.35))
	root.add_child(lintel)


static func _trench(root: Node3D, rng: RandomNumberGenerator, tint: Color) -> void:
	# Траншея: тёмное дно и два вала из мешков по бокам, отрезок 6 м вдоль Z.
	var floor_part := MeshInstance3D.new()
	var plane := BoxMesh.new()
	plane.size = Vector3(1.2, 0.05, 6.0)
	floor_part.mesh = plane
	floor_part.position.y = 0.02
	floor_part.material_override = _mat(Color(0.07, 0.06, 0.05))
	root.add_child(floor_part)
	for side in [-1.0, 1.0]:
		var bank := Node3D.new()
		bank.position.x = side * 0.85
		_sandbags(bank, rng, tint, 6.0)
		root.add_child(bank)


static func _sandbags(root: Node3D, rng: RandomNumberGenerator, tint: Color, length: float) -> void:
	var bag := CapsuleMesh.new()
	bag.radius = 0.16
	bag.height = 0.62
	bag.radial_segments = 6
	bag.rings = 2
	var material := _mat(tint.lerp(Color(0.55, 0.5, 0.38), 0.5), 0.95)
	var count := int(length / 0.55)
	for layer in 2:
		for index in count - layer:
			var part := MeshInstance3D.new()
			part.mesh = bag
			part.rotation = Vector3(PI / 2.0, 0, 0)
			part.position = Vector3(rng.randf_range(-0.03, 0.03), 0.15 + layer * 0.26,
				(index - (count - layer - 1) / 2.0) * 0.55)
			part.material_override = material
			root.add_child(part)


static func _wall(root: Node3D, rng: RandomNumberGenerator, tint: Color, faction: Color) -> void:
	# Отрезок стены бастиона 4 м вдоль Z: толща, зубцы, полоса цвета владельца.
	var stone := _mat(tint.lightened(0.15), 0.8)
	_add(root, _box(Vector3(1.0, 2.4, 4.0)), Vector3(0, 1.2, 0), stone)
	for index in 4:
		_add(root, _box(Vector3(1.0, 0.5, 0.55)), Vector3(0, 2.65, -1.5 + index * 1.0), stone)
	var band := _mat(faction, 0.5, "faction")
	_add(root, _box(Vector3(1.04, 0.25, 4.02)), Vector3(0, 1.85, 0), band)
	if rng.randf() < 0.3:
		_add(root, _box(Vector3(0.1, 1.2, 0.8)), Vector3(-0.55, 1.2, rng.randf_range(-1, 1)), band)


static func _tower(root: Node3D, tint: Color, faction: Color) -> void:
	var stone := _mat(tint.lightened(0.12), 0.8)
	_add(root, _cylinder(1.1, 1.3, 4.2), Vector3(0, 2.1, 0), stone)
	_add(root, _cylinder(1.35, 1.35, 0.6), Vector3(0, 4.5, 0), stone)
	_add(root, _cylinder(0.06, 0.06, 2.0), Vector3(0, 5.8, 0), _mat(Color(0.3, 0.3, 0.3)))
	var flag := _add(root, _box(Vector3(0.05, 0.7, 1.1)), Vector3(0, 6.3, 0.55), _mat(faction, 0.6, "faction"))
	flag.name = "Flag"
	_add(root, _box(Vector3(2.0, 0.2, 0.3)), Vector3(0, 3.2, 1.05), _mat(faction.lightened(0.4), 0.3, "glow"))


static func _keep(root: Node3D, tint: Color, faction: Color) -> void:
	var stone := _mat(tint.lightened(0.2), 0.75)
	_add(root, _box(Vector3(3.6, 3.6, 3.6)), Vector3(0, 1.8, 0), stone)
	_add(root, _box(Vector3(2.4, 2.2, 2.4)), Vector3(0, 4.7, 0), stone)
	for corner in 4:
		var angle := PI / 4.0 + corner * PI / 2.0
		_add(root, _cylinder(0.5, 0.55, 4.6), Vector3(cos(angle) * 1.9, 2.3, sin(angle) * 1.9), stone)
	_add(root, _box(Vector3(3.7, 0.4, 3.7)), Vector3(0, 3.0, 0), _mat(faction, 0.5, "faction"))
	_add(root, _sphere(0.45), Vector3(0, 6.2, 0), _mat(faction.lightened(0.5), 0.2, "glow"))
	var flag := _add(root, _box(Vector3(0.05, 1.0, 1.5)), Vector3(0, 7.0, 0.75), _mat(faction, 0.6, "faction"))
	flag.name = "Flag"
	_add(root, _cylinder(0.06, 0.06, 2.4), Vector3(0, 6.6, 0), _mat(Color(0.3, 0.3, 0.3)))


static func _bunker(root: Node3D, tint: Color) -> void:
	var concrete := _mat(tint.lightened(0.1), 0.9)
	_add(root, _box(Vector3(3.0, 1.2, 2.2)), Vector3(0, 0.6, 0), concrete)
	_add(root, _box(Vector3(3.2, 0.3, 2.4)), Vector3(0, 1.3, 0), concrete)
	_add(root, _box(Vector3(2.0, 0.25, 0.1)), Vector3(0, 0.9, 1.11), _mat(Color(0.03, 0.03, 0.03)))


static func _city(root: Node3D, rng: RandomNumberGenerator, tint: Color, faction: Color) -> void:
	# Квартал: несколько башен разной высоты с полосами окон.
	var windows := _mat(Color(1.0, 0.85, 0.55), 0.3, "glow_windows")
	windows.emission_enabled = true
	windows.emission = Color(1.0, 0.8, 0.5)
	windows.emission_energy_multiplier = 1.4
	for index in rng.randi_range(3, 5):
		var h := rng.randf_range(5.0, 16.0)
		var w := rng.randf_range(2.2, 3.6)
		var at := Vector3(rng.randf_range(-5, 5), h / 2.0, rng.randf_range(-3, 3))
		_add(root, _box(Vector3(w, h, w)), at, _mat(tint.lerp(Color(0.35, 0.37, 0.42), 0.6).darkened(rng.randf() * 0.3), 0.7))
		for level in int(h / 2.2):
			_add(root, _box(Vector3(w * 0.8, 0.25, w + 0.04)), at + Vector3(0, -h / 2.0 + 1.2 + level * 2.2, 0), windows)
		if rng.randf() < 0.5:
			_add(root, _cylinder(0.05, 0.05, 3.0), at + Vector3(0, h / 2.0 + 1.5, 0), _mat(faction))


static func _factory(root: Node3D, rng: RandomNumberGenerator, tint: Color) -> void:
	var metal := _mat(tint.lerp(Color(0.4, 0.38, 0.36), 0.6), 0.6)
	for index in 3:
		var at := Vector3(index * 4.2 - 4.2, 0, rng.randf_range(-0.5, 0.5))
		_add(root, _box(Vector3(4.0, 3.5, 6.0)), at + Vector3(0, 1.75, 0), metal)
		var roof := MeshInstance3D.new()
		var prism := PrismMesh.new()
		prism.size = Vector3(4.0, 1.4, 6.0)
		prism.left_to_right = 0.1
		roof.mesh = prism
		roof.position = at + Vector3(0, 4.2, 0)
		roof.material_override = _mat(tint.darkened(0.3), 0.7)
		root.add_child(roof)
	for index in 2:
		var chimney := _add(root, _cylinder(0.5, 0.7, 10.0), Vector3(-2 + index * 5.0, 5.0, -2.5), metal)
		chimney.name = "Chimney_%d" % index


static func _debris(root: Node3D, rng: RandomNumberGenerator, tint: Color) -> void:
	var material := _mat(tint.darkened(0.5), 0.6)
	for index in rng.randi_range(4, 7):
		var part := MeshInstance3D.new()
		var box := BoxMesh.new()
		box.size = Vector3(rng.randf_range(0.2, 0.9), rng.randf_range(0.1, 0.4), rng.randf_range(0.3, 1.2))
		part.mesh = box
		part.position = Vector3(rng.randf_range(-1, 1), box.size.y / 2.0, rng.randf_range(-1, 1))
		part.rotation = Vector3(rng.randf_range(-0.6, 0.6), rng.randf() * TAU, rng.randf_range(-0.6, 0.6))
		part.material_override = material
		root.add_child(part)


# --- Помощники -----------------------------------------------------------------------------

static func _add(root: Node3D, mesh: Mesh, at: Vector3, material: Material) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.position = at
	part.material_override = material
	root.add_child(part)
	return part


static func _box(size: Vector3) -> BoxMesh:
	var box := BoxMesh.new()
	box.size = size
	return box


static func _cylinder(top: float, bottom: float, height: float) -> CylinderMesh:
	var cylinder := CylinderMesh.new()
	cylinder.top_radius = top
	cylinder.bottom_radius = bottom
	cylinder.height = height
	cylinder.radial_segments = 12
	cylinder.rings = 1
	return cylinder


static func _sphere(radius: float) -> SphereMesh:
	var sphere := SphereMesh.new()
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = 12
	sphere.rings = 6
	return sphere


## Материал детали; одинаковые цвета делят один материал.
static func _mat(color: Color, roughness := 0.85, slot := "") -> StandardMaterial3D:
	var key := "%s|%.2f|%s" % [color.to_html(), roughness, slot]
	if _materials.has(key):
		return _materials[key]
	var material := StandardMaterial3D.new()
	material.resource_name = slot
	material.albedo_color = color
	material.roughness = roughness
	if slot.begins_with("glow"):
		material.emission_enabled = true
		material.emission = color
		material.emission_energy_multiplier = 1.5
	_materials[key] = material
	return material
