class_name SectorMap
extends Node3D
## Карта сектора из примитивов: системы, области, миры, штормы, стопки приказов, отряды,
## постройки, цели и плашки областей ([AreaPlates]).
##
## Карта строится по виду партии ([method show_view]) и ничего не решает сама. Поле
## (системы и области) строится один раз, фигуры сверяются с каждым новым видом по номерам:
## новые появляются, пропавшие исчезают, остальные переезжают. События из очереди показа
## ([method present_event]) только подсвечивают и двигают уже существующие узлы.
##
## Узлы с постоянными именами (части 2 и 3 этапа M2 опираются на них):
## `Systems/System_<id>` с `Area_<id>` (у мира — `World`, `Owner`, `Objective`), плашки
## областей `Plates/Plate_<id>`,
## `Systems/System_<id>/Orders` — стопка приказов, `Storms/Storm_<line>_<x>_<y>`,
## `Pieces/Unit_<id>`, `Pieces/Structure_<id>`. Геометрия: [method system_center],
## [method area_center], [method slot_position]. Подробнее в `docs/client.md`.

## Наведение мыши на область (или -1, когда мышь ушла с поля).
signal area_hovered(area: int)
## Щелчок по области.
signal area_clicked(area: int)
## Щелчок по тому, что под мышью: `{"type": "unit"|"stack"|"marker"|"area", "id", "area"}`.
## `area` — область под мышью или -1. Режимы взаимодействия слушают этот сигнал.
signal target_clicked(target: Dictionary)
## Мышь навелась на другой объект (пустой словарь — ни на что).
signal target_hovered(target: Dictionary)
## Подсветка добавлена или снята: арена боя повторяет её на своих фигурах.
signal highlights_added(refs: Dictionary, color: Color)
signal highlights_cleared

## Сторона системы и зазор между системами, метры карты.
const TILE := 12.0
const GAP := 0.8
const PITCH := TILE + GAP
const QUADRANT_OFFSETS := {
	"nw": Vector2(-1, -1), "ne": Vector2(1, -1), "se": Vector2(1, 1), "sw": Vector2(-1, 1),
}
## Цвета фракций: основной цвет фигур и маркеров. Подобраны так, чтобы любые две фракции
## различались и при нарушениях цветового зрения (протанопия, дейтеранопия, тританопия:
## наименьшее расстояние CIELAB между парами после моделирования — не меньше 43). Цвет не
## единственный признак: у каждой фракции ещё свой знак ([FactionMark]).
const FACTION_COLORS := {
	"wardens": Color(0.25, 0.4, 0.95),
	"choir": Color(0.7, 0.1, 0.22),
	"remnant": Color(0.45, 0.92, 0.72),
	"clans": Color(1.0, 0.78, 0.2),
}
const NEUTRAL_COLOR := Color(0.6, 0.6, 0.6)
## Масштаб фигур на карте: модели в метрах карты, но на обзоре сектора их нужно видеть.
const PIECE_SCALE := 2.0
## Наибольший габарит жетона цели на боку мира.
const OBJECTIVE_SIZE := 0.95
## Жетон цели прилеплен к боку мира ниже колец отрядов: широта (градусы) и поворот от
## направления на камеру вокруг оси мира (градусы), чтобы жетон не закрывал середину мира.
## С миром он не вращается: всегда на стороне камеры.
const OBJECTIVE_LATITUDE := 14.0
const OBJECTIVE_SIDE := 34.0
## Масштаб фигур на поверхности мира: мир крупнее прежнего, фигуры на нём чуть меньше.
const SURFACE_SCALE := 2.0
## Скорость вращения миров, радиан в секунду; под мышью и при выборе на мире вращение
## плавно останавливается.
const SPIN_SPEED := 0.07
## Широты колец, на которых стоят отряды (градусы): верхняя часть сферы видна с любого
## угла обычной камеры, поэтому отряды не уходят из вида, пока мир вращается.
const SURFACE_RINGS := [[60.0, 7], [42.0, 11], [26.0, 16]]
## Строй кораблей в пустоте: сколько в ряду и на какой высоте над полем.
const VOID_COLUMNS := 3
const VOID_HEIGHT := 1.0
const SPACE_SKY := preload("res://shaders/space_sky.gdshader")
const STORM_SHADER := preload("res://shaders/storm.gdshader")
const HIGHLIGHT_COLOR := Color(1.0, 0.85, 0.3)
const PULSE_COLOR := Color(1.0, 0.35, 0.2)
## Стили подсветки: доступный выбор, выбранное, опасность (станет спорной, цель удара),
## источник (откуда).
const STYLE_COLORS := {
	"option": Color(1.0, 0.85, 0.3),
	"selected": Color(0.35, 0.95, 1.0),
	"danger": Color(1.0, 0.32, 0.25),
	"source": Color(0.55, 0.75, 1.0),
	"suggest": Color(0.45, 1.0, 0.62),
}
## Насколько далеко от фигуры, стопки или метки (в пикселях) щелчок ещё попадает в неё.
const PICK_RADIUS_UNIT := 18.0
const PICK_RADIUS_STACK := 22.0
const PICK_RADIUS_MARKER := 14.0
const SPOT_COLOR := Color(0.25, 0.27, 0.33)

var view: Dictionary = {}
var names: Names

var _board_key := ""
## Стопки приказов, по которым построены жетоны (JSON вида партии).
var _orders_key := ""
var _areas: Dictionary = {}
var _systems: Dictionary = {}
var _units: Dictionary = {}
var _structures: Dictionary = {}
var _highlighted: Array = []
var _glows: Array = []
var _pulses: Array = []
## Системы, где лицо своего верхнего приказа показано постоянно (иначе — при наведении).
var _face_systems: Array = []
## Системы, где сейчас видно лицо приказа: плашки их областей спрятаны.
var _faces_shown: Dictionary = {}
var _summaries_far := true
## Плашки областей: название, вместимость, доход, ресурс, цели.
var plates: AreaPlates
var _hover: Dictionary = {}
## Метки режимов: ключ → `{"node", "a", "b"}`, отрезок для попадания мышью.
var _markers: Dictionary = {}
## Метки клеток поля (куда можно положить систему): ключ → клетка `Vector2i`.
var _cells: Dictionary = {}
var _cell_nodes: Array = []
## Узлы меток клеток по ключам и метка под мышью (ключ или пустая строка).
var _cell_marks: Dictionary = {}
var _hover_marker := ""
## Предпросмотр системы, которую игрок поворачивает (подготовка поля).
var _tile_preview: Node3D
## Надписи над областями (вместимость при расстановке): область → `Label3D`.
var _badges: Dictionary = {}
## Обзор уже наведён на непустое поле: дальше камера не прыгает к обзору сама.
var _framed := false
var _arrows: Array = []
var _storm_material: ShaderMaterial
var _storm_core_material: ShaderMaterial
var _storm_veil_material: ShaderMaterial
var _storms_key := ""
var _time := 0.0
## Вращение миров: множитель скорости по областям (0 — стоит), общий множитель.
var _spin: Dictionary = {}
var spin_enabled := true
## Области, где сейчас что-то подсвечено для выбора: их миры не вращаются.
var _held_areas: Dictionary = {}
## Мышь разбирает только [member extra_picker] (арена боя): фигуры карты не выбираются.
var exclusive_picker := false
## Постановка боя (часть 3): фигуры, которые стоят не в слотах своей области, а в строю
## сторон боя. Номер отряда (постройки) → точка карты.
var staged_units: Dictionary = {}
var staged_structures: Dictionary = {}
## Видимая часть карты: системы и области (пустые списки — всё видно). Бой показывает
## только свою область, отступление — систему боя и соседние.
var _focus_systems: Array = []
var _focus_areas: Array = []
## Дополнительный поиск цели под мышью (кубики, жетоны подкрепления на постановке боя):
## `Callable(point: Vector2) -> Dictionary`, пустой словарь — ничего.
var extra_picker: Callable

@onready var _systems_root: Node3D = $Systems
@onready var _storms_root: Node3D = $Storms
@onready var _pieces_root: Node3D = $Pieces
@onready var rig: CameraRig = $CameraRig


func _ready() -> void:
	var noise := storm_noise()
	_storm_material = ShaderMaterial.new()
	_storm_material.shader = STORM_SHADER
	_storm_material.set_shader_parameter("noise_tex", noise)
	_storm_core_material = _storm_material.duplicate() as ShaderMaterial
	_storm_core_material.set_shader_parameter("intensity", 0.9)
	_storm_core_material.set_shader_parameter("speed", 0.11)
	_storm_core_material.set_shader_parameter("seed", 3.7)
	# Бегущая завеса позади модели шторма художника: тусклее заглушки, модель видна сквозь неё.
	_storm_veil_material = _storm_material.duplicate() as ShaderMaterial
	_storm_veil_material.set_shader_parameter("intensity", 0.38)
	_storm_veil_material.set_shader_parameter("speed", 0.09)
	_storm_veil_material.set_shader_parameter("seed", 1.3)
	rig.zoom_changed.connect(_on_zoom_changed)
	plates = AreaPlates.new()
	plates.map = self
	add_child(plates)
	var environment := ($WorldEnvironment as WorldEnvironment).environment
	environment.background_mode = Environment.BG_SKY
	environment.sky = space_sky()


## Небо космоса: туманности и звёзды в шейдере неба ([code]shaders/space_sky.gdshader[/code]).
## Им же пользуется арена боя в пустоте.
static func space_sky(strength := 0.3) -> Sky:
	var material := ShaderMaterial.new()
	material.shader = SPACE_SKY
	var texture := NoiseTexture2D.new()
	texture.width = 512
	texture.height = 256
	texture.seamless = true
	var noise := FastNoiseLite.new()
	noise.seed = 2026
	noise.frequency = 0.012
	noise.fractal_octaves = 4
	texture.noise = noise
	material.set_shader_parameter("nebula_noise", texture)
	material.set_shader_parameter("nebula_strength", strength)
	var sky := Sky.new()
	sky.sky_material = material
	return sky


## Текстура шума для штормов и дыма: бесшовная, строится при запуске.
static func storm_noise() -> NoiseTexture2D:
	var texture := NoiseTexture2D.new()
	texture.width = 256
	texture.height = 128
	texture.seamless = true
	var noise := FastNoiseLite.new()
	noise.seed = 77
	noise.frequency = 0.03
	noise.fractal_octaves = 3
	texture.noise = noise
	return texture


# --- Геометрия -----------------------------------------------------------------------------

func system_center(system: int) -> Vector3:
	var data: Dictionary = view["board"]["systems"][system]
	return Vector3(float(data["pos"]["x"]) * PITCH, 0.0, float(data["pos"]["y"]) * PITCH)


func area_center(area: int) -> Vector3:
	var data: Dictionary = view["board"]["areas"][area]
	var offset: Vector2 = QUADRANT_OFFSETS[String(data["quadrant"])] * (TILE / 4.0)
	return system_center(int(data["system"])) + Vector3(offset.x, 0.0, offset.y)


func area_system(area: int) -> int:
	return int(view["board"]["areas"][area]["system"])


func is_world(area: int) -> bool:
	return view["board"]["areas"][area]["def"]["kind"] == "world"


func world_radius(area: int) -> float:
	var def: Dictionary = view["board"]["areas"][area]["def"]
	return radius_for_capacity(int(def.get("capacity", 1)))


static func radius_for_capacity(capacity: int) -> float:
	return 1.1 + 0.2 * float(capacity)


## Место фигуры номер `index` из `count` в области: на мире — точка на его поверхности
## (сейчас, с учётом вращения), в пустоте — строй кораблей.
func slot_position(area: int, index: int, count: int) -> Vector3:
	if is_world(area) and _areas.has(area):
		return surface_global(area, surface_local(area, index, count)).origin
	return area_center(area) + void_slot(index, count)


## Место корабля номер `index` из `count` в строю пустоты относительно её центра: ряды по
## [constant VOID_COLUMNS], строй и каждый неполный ряд стоят посередине области.
static func void_slot(index: int, count: int) -> Vector3:
	var total := maxi(count, index + 1)
	var rows := ceili(float(total) / float(VOID_COLUMNS))
	var row := index / VOID_COLUMNS
	var in_row := mini(total - row * VOID_COLUMNS, VOID_COLUMNS)
	var column := index % VOID_COLUMNS
	return Vector3((float(column) - float(in_row - 1) / 2.0) * 1.6, VOID_HEIGHT + 0.15 * float(row),
		(float(row) - float(rows - 1) / 2.0) * 1.9)


## Место фигуры на поверхности мира в координатах сферы: ось +Y фигуры — нормаль,
## нос смотрит вниз по меридиану (к экватору). Отряды стоят кольцами на широтах
## [constant SURFACE_RINGS], постройки — у полюса. Кольца подняты над жетоном цели на
## боку мира ([method objective_place]).
func surface_local(area: int, index: int, count: int, structure := false) -> Transform3D:
	var radius := world_radius(area)
	var latitude := 90.0
	var longitude := 0.0
	if structure:
		if count > 1:
			latitude = 74.0
			longitude = TAU * float(index) / float(count)
	else:
		var start := 0
		for ring: Array in SURFACE_RINGS:
			var size: int = ring[1]
			var in_ring := mini(count - start, size)
			if index < start + size or ring == SURFACE_RINGS[-1]:
				latitude = ring[0]
				var slot := index - start
				longitude = TAU * float(slot) / float(maxi(in_ring, 1)) + float(start) * 0.37
				break
			start += size
	var lat := deg_to_rad(latitude)
	var normal := Vector3(cos(lat) * cos(longitude), sin(lat), cos(lat) * sin(longitude))
	var south := Vector3(sin(lat) * cos(longitude), -cos(lat), sin(lat) * sin(longitude))
	if structure and count <= 1:
		south = Vector3(0, 0, 1)
	# Нос модели — −Z: ось Z фигуры смотрит против направления «на юг».
	var z := -south.normalized()
	var x := normal.cross(z).normalized()
	return Transform3D(Basis(x, normal, x.cross(normal)), normal * radius)


## Место жетона цели на боку мира радиуса `radius` относительно центра сферы: жетон лежит
## на поверхности лицом наружу, верх рисунка смотрит к полюсу. `toward` — направление от
## мира к камере (берётся его горизонтальная часть): жетон стоит на этой стороне мира,
## сдвинутый вбок на [constant OBJECTIVE_SIDE].
static func objective_place(radius: float, toward: Vector3) -> Transform3D:
	var flat := Vector3(toward.x, 0.0, toward.z)
	flat = flat.normalized() if flat.length() > 0.001 else Vector3(0, 0, 1)
	flat = flat.rotated(Vector3.UP, deg_to_rad(OBJECTIVE_SIDE))
	var lat := deg_to_rad(OBJECTIVE_LATITUDE)
	var normal := flat * cos(lat) + Vector3.UP * sin(lat)
	var south := flat * sin(lat) - Vector3.UP * cos(lat)
	var x := normal.cross(south).normalized()
	# Плоский жетон касается сферы серединой: приподнят, чтобы края не уходили в облака.
	var sag := radius - sqrt(maxf(radius * radius - OBJECTIVE_SIZE * OBJECTIVE_SIZE / 4.0, 0.0))
	return Transform3D(Basis(x, normal, x.cross(normal)), normal * (radius + 0.1 + sag * 0.35))


## Поставить жетон цели мира `area` на сторону мира, обращённую к камере; размер жетона
## (его меняют анимации появления и сбора) сохраняется.
func _seat_objective(area: int) -> void:
	var node := area_node(area)
	var world := world_node(area)
	var token := node.get_node_or_null("Objective") as Node3D if node != null else null
	if token == null or world == null:
		return
	var toward := Vector3(0, 0, 1)
	if rig != null and rig.camera != null and rig.camera.is_inside_tree() and world.is_inside_tree():
		toward = rig.camera.global_position - world.global_position
	var place := objective_place(world_radius(area), toward)
	token.transform = Transform3D(place.basis.scaled(token.scale), world.position + place.origin)


## Точка на поверхности мира в координатах карты с учётом текущего поворота сферы.
func surface_global(area: int, local: Transform3D) -> Transform3D:
	var world := world_node(area)
	if world == null:
		return Transform3D(Basis(), area_center(area) + local.origin)
	var spin := Transform3D(Basis(Vector3.UP, world.rotation.y), world.position + (_areas[area] as Node3D).position \
		+ (_systems[area_system(area)] as Node3D).position)
	return spin * local


## Вместимость пустоты: пока поле собирают, её сообщает ядро (в описании области её
## нет); иначе она берётся у любой пустоты поля.
func void_capacity() -> int:
	var setup: Variant = view.get("setup")
	if setup is Dictionary and setup.has("void_capacity"):
		return int(setup["void_capacity"])
	for area: Dictionary in view.get("board", {}).get("areas", []):
		if area["def"]["kind"] != "world":
			return int(view["areas"][int(area["id"])]["capacity"])
	return 0


## Сфера мира (`Area_<id>/World`) или `null`.
func world_node(area: int) -> MeshInstance3D:
	var node: Node3D = _areas.get(area)
	return node.get_node_or_null("World") as MeshInstance3D if node != null else null


func faction_color(seat: int) -> Color:
	var players: Array = view.get("players", [])
	if seat < 0 or seat >= players.size():
		return NEUTRAL_COLOR
	return FACTION_COLORS.get(String(players[seat]["faction"]), NEUTRAL_COLOR)


# --- Построение по виду партии -------------------------------------------------------------

## Показать вид партии: при первом виде строится поле, дальше сверяются фигуры.
func show_view(new_view: Dictionary, instant := true) -> void:
	view = new_view
	if names == null:
		names = Names.new()
		names.update(view)
	var key := JSON.stringify(view["board"]["systems"])
	if key != _board_key:
		_board_key = key
		_build_board()
	var started := Perf.now()
	_sync_storms()
	Perf.add("map.storms", started)
	started = Perf.now()
	_sync_areas()
	Perf.add("map.areas", started)
	started = Perf.now()
	_sync_orders()
	Perf.add("map.orders", started)
	started = Perf.now()
	_sync_pieces(instant)
	Perf.add("map.pieces", started)
	started = Perf.now()
	if has_focus():
		_apply_focus()
	Perf.add("map.focus", started)


func _build_board() -> void:
	for child in _systems_root.get_children():
		child.free()
	_orders_key = ""
	_areas.clear()
	_systems.clear()
	_pulses.clear()
	_highlighted.clear()
	_glows.clear()
	var rect := AABB()
	var first := true
	for system: Dictionary in view["board"]["systems"]:
		var id := int(system["id"])
		var node := Node3D.new()
		node.name = "System_%d" % id
		node.position = system_center(id)
		_systems_root.add_child(node)
		_systems[id] = node
		_build_centre(node)
		var tile_rect := AABB(node.position - Vector3(TILE / 2, 0, TILE / 2), Vector3(TILE, 0, TILE))
		rect = tile_rect if first else rect.merge(tile_rect)
		first = false
	for area: Dictionary in view["board"]["areas"]:
		_build_area(area)
	plates.rebuild()
	if first:
		return
	rig.set_bounds(rect)
	# Первое непустое поле — обзор сразу. Поле, которое растёт при подготовке, камеру
	# не дёргает: она отъезжает, только если новая система не видна.
	if not _framed:
		_framed = true
		rig.overview(true)
	else:
		frame_rect(rect)


func _build_centre(system_node: Node3D) -> void:
	var disc := MeshInstance3D.new()
	disc.name = "OrderSpot"
	var mesh := CylinderMesh.new()
	# Место для приказов — шестигранник под шестигранные жетоны.
	mesh.top_radius = Tokens.ORDER_DIAMETER * 0.62
	mesh.bottom_radius = Tokens.ORDER_DIAMETER * 0.62
	mesh.height = 0.06
	mesh.radial_segments = 6
	mesh.rings = 1
	disc.mesh = mesh
	disc.position.y = 0.04
	disc.material_override = _flat(SPOT_COLOR)
	system_node.add_child(disc)
	var ring := MeshInstance3D.new()
	ring.name = "StackRing"
	var torus := TorusMesh.new()
	torus.inner_radius = Tokens.ORDER_DIAMETER * 0.66
	torus.outer_radius = Tokens.ORDER_DIAMETER * 0.66 + 0.2
	ring.mesh = torus
	ring.position.y = 0.1
	ring.material_override = _flat(HIGHLIGHT_COLOR)
	ring.visible = false
	system_node.add_child(ring)
	var orders := Node3D.new()
	orders.name = "Orders"
	system_node.add_child(orders)


func _build_area(area: Dictionary) -> void:
	var id := int(area["id"])
	var system_node: Node3D = _systems[int(area["system"])]
	var node := Node3D.new()
	node.name = "Area_%d" % id
	node.position = area_center(id) - system_node.position
	system_node.add_child(node)
	_areas[id] = node
	var world: bool = area["def"]["kind"] == "world"

	var plate := MeshInstance3D.new()
	plate.name = "Plate"
	var plate_mesh := BoxMesh.new()
	plate_mesh.size = Vector3(TILE / 2 - 0.25, 0.12, TILE / 2 - 0.25)
	plate.mesh = plate_mesh
	plate.position.y = -0.08
	var plate_material := StandardMaterial3D.new()
	plate_material.albedo_color = Color(0.11, 0.12, 0.16) if world else Color(0.03, 0.04, 0.08, 0.55)
	if not world:
		plate_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	plate_material.roughness = 0.9
	plate.material_override = plate_material
	node.add_child(plate)

	var glow := MeshInstance3D.new()
	glow.name = "Highlight"
	var glow_mesh := PlaneMesh.new()
	glow_mesh.size = Vector2(TILE / 2 - 0.4, TILE / 2 - 0.4)
	glow.mesh = glow_mesh
	glow.position.y = 0.0
	var glow_material := _flat(HIGHLIGHT_COLOR)
	glow_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow_material.albedo_color.a = 0.25
	glow.material_override = glow_material
	glow.visible = false
	node.add_child(glow)

	var pick := Area3D.new()
	pick.name = "Pick"
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(TILE / 2 - 0.25, 5.0, TILE / 2 - 0.25)
	shape.shape = box
	shape.position.y = 2.4
	pick.add_child(shape)
	pick.set_meta("area", id)
	pick.input_ray_pickable = false
	node.add_child(pick)

	if world:
		_build_world(node, id, area["def"])
	else:
		_build_void(node)


func _build_world(node: Node3D, id: int, def: Dictionary) -> void:
	var radius := world_radius(id)
	var world_id := String(def["id"])
	build_planet(node, world_id, radius)
	_spin[id] = 1.0

	var owner_ring := MeshInstance3D.new()
	owner_ring.name = "Owner"
	var torus := TorusMesh.new()
	torus.inner_radius = radius + 0.12
	torus.outer_radius = radius + 0.24
	torus.rings = 48
	torus.ring_segments = 8
	owner_ring.mesh = torus
	owner_ring.position.y = 0.12
	owner_ring.scale = Vector3(1.0, 0.35, 1.0)
	owner_ring.visible = false
	owner_ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	node.add_child(owner_ring)

	# Жетон цели прилеплен к боку мира со стороны камеры ([method _seat_objective]).
	var objective := Tokens.objective(OBJECTIVE_SIZE, NEUTRAL_COLOR)
	objective.name = "Objective"
	objective.visible = false
	node.add_child(objective)
	_seat_objective(id)


## Мир как он выглядит на поле: сфера `World` с обликом из [PlanetLook] (поверхность,
## облака, кольца) под узлом `node`. Тем же мир показан в предпросмотре системы, которую
## ещё не выложили. Сфера вращается вокруг своей оси; фигуры на поверхности следуют за ней.
static func build_planet(node: Node3D, world_id: String, radius: float) -> MeshInstance3D:
	var sphere := MeshInstance3D.new()
	sphere.name = "World"
	var mesh := SphereMesh.new()
	mesh.radius = radius
	mesh.height = radius * 2.0
	mesh.radial_segments = 48
	mesh.rings = 24
	sphere.mesh = mesh
	sphere.position.y = radius + 0.1
	sphere.material_override = PlanetLook.material(world_id)
	# Начальный поворот у каждого мира свой: миры не крутятся «в ногу».
	sphere.rotation.y = float(PlanetLook.seed_of(world_id) % 628) / 100.0
	node.add_child(sphere)
	var look := PlanetLook.of(world_id)
	if float(look["clouds"]) > 0.0:
		var clouds := MeshInstance3D.new()
		clouds.name = "Clouds"
		var shell := SphereMesh.new()
		shell.radius = radius * 1.025
		shell.height = radius * 2.05
		shell.radial_segments = 32
		shell.rings = 16
		clouds.mesh = shell
		clouds.material_override = PlanetLook.cloud_material(world_id)
		clouds.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		sphere.add_child(clouds)
	if look["rings"]:
		var ring := MeshInstance3D.new()
		ring.name = "Rings"
		var plane := PlaneMesh.new()
		plane.size = Vector2.ONE * radius * 3.6
		ring.mesh = plane
		ring.material_override = PlanetLook.ring_material(world_id)
		ring.position.y = radius + 0.1
		ring.rotation_degrees = Vector3(-14, 30, 9)
		ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		node.add_child(ring)
	return sphere


func _build_void(node: Node3D) -> void:
	# Пустота — это открытый космос: тусклая пыль вместо плиты, чтобы её было видно.
	var dust := MeshInstance3D.new()
	dust.name = "Dust"
	var mesh := TorusMesh.new()
	mesh.inner_radius = 1.6
	mesh.outer_radius = 1.75
	dust.mesh = mesh
	dust.position.y = 0.05
	var material := _flat(Color(0.3, 0.4, 0.6))
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color.a = 0.35
	dust.material_override = material
	node.add_child(dust)


func _world_color(world_id: String) -> Color:
	return world_color(world_id)


## Цвет мира выводится из его облика ([PlanetLook]): у каждого мира свой оттенок.
static func world_color(world_id: String) -> Color:
	return PlanetLook.flat_color(world_id)


static func _flat(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = color
	return material


## Материал метки на границе (шторм, призрак хода шторма): полупрозрачный, двусторонний.
## Его же рисует прогрев ([Warmup]).
static func marker_material(color: Color) -> StandardMaterial3D:
	var material := _flat(color)
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return material


func _sync_storms() -> void:
	# Штормы перестраиваются, только когда они сдвинулись: иначе их движение сбивалось бы
	# с каждым новым видом партии.
	var key := JSON.stringify(view["board"].get("storms", []))
	if key == _storms_key and _storms_root.get_child_count() > 0:
		return
	_storms_key = key
	for child in _storms_root.get_children():
		child.free()
	for storm: Dictionary in view["board"].get("storms", []):
		var x := float(storm["x"])
		var y := float(storm["y"])
		var vertical: bool = storm["line"] == "vertical"
		var node := Node3D.new()
		node.name = "Storm_%s_%d_%d" % [storm["line"], int(x), int(y)]
		if vertical:
			node.position = Vector3((x - 0.5) * PITCH, 0.0, y * PITCH)
			node.rotation_degrees.y = 90.0
		else:
			node.position = Vector3(x * PITCH, 0.0, (y - 0.5) * PITCH)
		_storms_root.add_child(node)
		# Модель шторма художника, если она есть, иначе своя «завеса».
		var model := Tokens.storm(TILE)
		if model != null:
			model.name = "Model"
			node.add_child(model)
			StormMotion.attach(node, model, _storm_veil_material)
			continue
		# Объём стены — несколько перекрещенных слоёв с бегущим шумом; ядро ярче.
		for layer in 3:
			var sheet := MeshInstance3D.new()
			sheet.name = "Layer_%d" % layer
			var quad := QuadMesh.new()
			quad.size = Vector2(TILE, 3.6 - layer * 0.5)
			sheet.mesh = quad
			sheet.position = Vector3(0, 1.8 - layer * 0.1, (layer - 1) * 0.22)
			sheet.material_override = _storm_core_material if layer == 1 else _storm_material
			sheet.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			node.add_child(sheet)
		var core := MeshInstance3D.new()
		core.name = "Core"
		var cross := QuadMesh.new()
		cross.size = Vector2(TILE * 0.96, 2.6)
		core.mesh = cross
		core.position.y = 1.4
		core.rotation_degrees.x = 70.0
		core.material_override = _storm_material
		core.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		node.add_child(core)


func _sync_areas() -> void:
	plates.refresh()
	var objectives := {}
	for token: Dictionary in view.get("objectives", []):
		objectives[int(token["area"])] = int(token["owner"])
	for info: Dictionary in view.get("areas", []):
		var id := int(info["area"])
		var node: Node3D = _areas.get(id)
		if node == null or not is_world(id):
			continue
		var owners: Array = info["owners"]
		var ring := node.get_node("Owner") as MeshInstance3D
		ring.visible = not owners.is_empty()
		var color := Color.WHITE
		if owners.size() == 1:
			color = faction_color(int(owners[0]))
		ring.material_override = _flat(color)
		var objective := node.get_node("Objective") as Node3D
		objective.visible = objectives.has(id)
		if objective.visible:
			Tokens.paint_objective(objective, faction_color(objectives[id]).lightened(0.25),
				_faction_of(objectives[id]))


func _sync_orders() -> void:
	var active: Variant = view.get("active_order")
	for id: int in _systems:
		var system_node: Node3D = _systems[id]
		# Система исполняемого приказа отмечена цветом его владельца.
		var spot := system_node.get_node("OrderSpot") as MeshInstance3D
		var color := SPOT_COLOR
		if active is Dictionary and int(active["system"]) == id:
			color = faction_color(int(active["seat"])).darkened(0.2)
		(spot.material_override as StandardMaterial3D).albedo_color = color
		spot.set_meta("color", color)
	# Стопки перестраиваются, только когда они изменились: вид партии приходит после каждого
	# события, а новые жетоны и надписи — это новые узлы и материалы для видеокарты.
	var key := JSON.stringify([view.get("order_stacks", []), active])
	if key == _orders_key:
		_refresh_faces()
		return
	_orders_key = key
	for id: int in _systems:
		for child in (_systems[id] as Node3D).get_node("Orders").get_children():
			child.free()
	for stack: Dictionary in view.get("order_stacks", []):
		var system_node: Node3D = _systems.get(int(stack["system"]))
		if system_node == null:
			continue
		var orders := system_node.get_node("Orders")
		var tokens: Array = stack["tokens"]
		for index in tokens.size():
			var token: Dictionary = tokens[index]
			var kind: Variant = token.get("kind")
			# Жетон в стопке лежит лицом вниз: рубашка со знаком фракции ([Tokens]).
			var disc := Tokens.order_back(_faction_of(int(token["owner"])), faction_color(int(token["owner"])),
				String(kind) if kind != null else "")
			disc.name = "Token_%d" % index
			disc.position.y = Tokens.ORDER_BASE + Tokens.ORDER_STEP * index
			orders.add_child(disc)
			if kind != null:
				var label := Label3D.new()
				label.name = "Face"
				label.text = tr("order." + String(token["kind"]))
				label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
				label.fixed_size = true
				label.pixel_size = 0.00045
				label.font_size = 28
				label.outline_size = 12
				label.modulate = HIGHLIGHT_COLOR
				label.no_depth_test = true
				label.position.y = Tokens.ORDER_THICKNESS + 0.7
				label.visible = _face_systems.has(int(stack["system"])) \
					or (_hover.get("type") == "stack" and int(_hover["id"]) == int(stack["system"]))
				disc.add_child(label)
	_refresh_faces()


## Знак фракции на жетоне приказа: цвет — не единственный признак владельца.
static func token_mark(faction: String, color: Color) -> MeshInstance3D:
	var mark := Tokens.faction_mark(faction, color)
	mark.position.y = 0.08
	return mark


## Идентификатор фракции места (пусто, если такого места нет).
func faction_of(seat: int) -> String:
	return _faction_of(seat)


func _faction_of(seat: int) -> String:
	var players: Array = view.get("players", [])
	if seat < 0 or seat >= players.size():
		return ""
	return String(players[seat]["faction"])


func _sync_pieces(instant: bool) -> void:
	var by_area := {}
	for unit: Dictionary in view.get("units", []):
		var area := int(unit["area"])
		if not by_area.has(area):
			by_area[area] = []
		by_area[area].append(unit)
	var seen := {}
	for area: int in by_area:
		var list: Array = by_area[area]
		var world := is_world(area)
		for index in list.size():
			var unit: Dictionary = list[index]
			var id := int(unit["id"])
			seen[id] = true
			var node: Node3D = _units.get(id)
			var fresh := false
			if node == null or node.get_meta("kind") != unit["kind"] \
					or node.get_meta("owner") != int(unit["owner"]):
				if node != null:
					node.free()
				node = Models.unit(id, String(unit["kind"]), String(unit["class"]),
					faction_color(int(unit["owner"])))
				node.set_meta("kind", unit["kind"])
				node.set_meta("owner", int(unit["owner"]))
				_pieces_root.add_child(node)
				_units[id] = node
				fresh = true
			node.set_meta("area", area)
			_place_piece(node, area, index, list.size(), false, instant or fresh, staged_units.get(id))
			node.scale = Vector3.ONE * (SURFACE_SCALE if world and not staged_units.has(id) else PIECE_SCALE)
			Models.set_routed(node.get_node("Model") as Node3D, bool(unit["routed"]), String(unit["class"]) == "ship",
				not fresh)
			node.visible = staged_units.has(id) or is_area_shown(area)
	for id: int in _units.keys():
		if not seen.has(id):
			(_units[id] as Node3D).queue_free()
			_units.erase(id)

	var structures_by_area := {}
	for structure: Dictionary in view.get("structures", []):
		var area := int(structure["area"])
		if not structures_by_area.has(area):
			structures_by_area[area] = []
		structures_by_area[area].append(structure)
	var structures_seen := {}
	for area: int in structures_by_area:
		var list: Array = structures_by_area[area]
		for index in list.size():
			var structure: Dictionary = list[index]
			var id := int(structure["id"])
			structures_seen[id] = true
			var node: Node3D = _structures.get(id)
			var fresh := false
			if node == null or node.get_meta("owner") != int(structure["owner"]):
				if node != null:
					node.free()
				node = Models.structure(id, String(structure["kind"]),
					faction_color(int(structure["owner"])), _faction_of(int(structure["owner"])))
				node.set_meta("owner", int(structure["owner"]))
				_pieces_root.add_child(node)
				_structures[id] = node
				fresh = true
			node.set_meta("area", area)
			# Постройки стоят у полюса мира, несколько — кругом.
			_place_piece(node, area, index, list.size(), true, instant or fresh, staged_structures.get(id))
			node.scale = Vector3.ONE * (SURFACE_SCALE if not staged_structures.has(id) else PIECE_SCALE)
			node.visible = staged_structures.has(id) or is_area_shown(area)
	for id: int in _structures.keys():
		if not structures_seen.has(id):
			(_structures[id] as Node3D).queue_free()
			_structures.erase(id)


## Поставить фигуру на её место: на поверхность мира (дальше она следует за вращением
## в [method _process]), в строй пустоты или на постановку (`staged` — точка карты).
func _place_piece(node: Node3D, area: int, index: int, count: int, structure: bool, instant: bool,
		staged: Variant) -> void:
	if staged != null:
		node.remove_meta("surface")
		node.remove_meta("hover_base")
		_place(node, staged, instant)
		return
	if is_world(area):
		var local := surface_local(area, index, count, structure)
		node.set_meta("surface", local)
		node.remove_meta("hover_base")
		if not instant and node.is_inside_tree():
			_blend_to_surface(node)
		else:
			_settle(node)
			_follow(node)
		return
	node.remove_meta("surface")
	var point := slot_position(area, index, count)
	node.set_meta("hover_base", point)
	node.rotation = Vector3.ZERO
	_place(node, point, instant)


## Плавный переход на место на вращающейся поверхности: цель пересчитывается каждый кадр.
func _blend_to_surface(node: Node3D) -> void:
	var start := node.transform
	var serial := int(node.get_meta("transit", 0)) + 1
	node.set_meta("transit", serial)
	var tween := node.create_tween()
	node.set_meta("move_tween", tween)
	tween.set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
	tween.tween_method(func(t: float) -> void:
		if not node.has_meta("surface") or int(node.get_meta("transit", 0)) != serial:
			return
		var target := _surface_transform(node)
		var basis := start.basis.orthonormalized().slerp(target.basis.orthonormalized(), t)
		node.transform = Transform3D(basis.scaled(node.scale), start.origin.lerp(target.origin, t)),
		0.0, 1.0, 0.35)
	tween.tween_callback(func() -> void:
		if int(node.get_meta("transit", 0)) == serial:
			node.set_meta("transit", 0))


func _surface_transform(node: Node3D) -> Transform3D:
	return surface_global(int(node.get_meta("area", -1)), node.get_meta("surface"))


## Фигура на поверхности мира следует за его вращением.
func _follow(node: Node3D) -> void:
	if not node.has_meta("surface") or int(node.get_meta("transit", 0)) != 0:
		return
	var target := _surface_transform(node)
	node.transform = Transform3D(target.basis.scaled(node.scale), target.origin)


## Где фигура стоит в покое: на поверхности мира (с учётом вращения) или в строю пустоты.
func rest_transform(node: Node3D) -> Transform3D:
	if node.has_meta("surface"):
		var target := _surface_transform(node)
		return Transform3D(target.basis.scaled(node.scale), target.origin)
	if node.has_meta("hover_base"):
		return Transform3D(node.transform.basis, node.get_meta("hover_base"))
	return node.transform


## Придержать фигуру для анимации: карта перестаёт ставить её на место сама. Возвращает
## метку, по которой [method release_piece] отпускает её (если её не перехватили).
func hold_piece(node: Node3D) -> int:
	var serial := int(node.get_meta("transit", 0)) + 1
	node.set_meta("transit", serial)
	return serial


func release_piece(node: Node3D, serial: int) -> void:
	if is_instance_valid(node) and int(node.get_meta("transit", 0)) == serial:
		node.set_meta("transit", 0)


## Фигура встаёт на место сразу: переезд, начатый раньше, обрывается.
func _settle(node: Node3D) -> void:
	if node.has_meta("move_tween"):
		var tween: Variant = node.get_meta("move_tween")
		if tween is Tween and (tween as Tween).is_valid():
			(tween as Tween).kill()
		node.remove_meta("move_tween")
	node.set_meta("transit", 0)


func _place(node: Node3D, target: Vector3, instant: bool) -> void:
	if instant or node.position.distance_to(target) < 0.01:
		_settle(node)
		node.position = target
		return
	var serial := int(node.get_meta("transit", 0)) + 1
	node.set_meta("transit", serial)
	var tween := node.create_tween()
	node.set_meta("move_tween", tween)
	tween.tween_property(node, "position", target, 0.3)
	tween.tween_callback(func() -> void:
		if int(node.get_meta("transit", 0)) == serial:
			node.set_meta("transit", 0))


func unit_node(id: int) -> Node3D:
	return _units.get(id)


func structure_node(id: int) -> Node3D:
	return _structures.get(id)


func area_node(id: int) -> Node3D:
	return _areas.get(id)


func system_node(id: int) -> Node3D:
	return _systems.get(id)


# --- Видимая часть карты -------------------------------------------------------------------

## Показать только эти системы, а в них, если `areas` не пуст, только эти области.
## Стопки приказов и штормы при этом прячутся: на постановке боя они не нужны.
func set_focus(systems: Array, areas: Array = []) -> void:
	_focus_systems = systems.duplicate()
	_focus_areas = areas.duplicate()
	_apply_focus()


## Снова показать всю карту.
func clear_focus() -> void:
	set_focus([], [])


func has_focus() -> bool:
	return not _focus_systems.is_empty()


## Видна ли область при текущем фокусе.
func is_area_shown(area: int) -> bool:
	if _focus_systems.is_empty():
		return true
	if not _focus_areas.is_empty():
		return _focus_areas.has(area)
	var areas: Array = view.get("board", {}).get("areas", [])
	return area >= 0 and area < areas.size() and _focus_systems.has(int(areas[area]["system"]))


func _apply_focus() -> void:
	var focused := not _focus_systems.is_empty()
	for id: int in _systems:
		var node: Node3D = _systems[id]
		node.visible = not focused or _focus_systems.has(id)
		for part in ["OrderSpot", "Orders"]:
			(node.get_node(part) as Node3D).visible = not focused
	for id: int in _areas:
		(_areas[id] as Node3D).visible = is_area_shown(id)
	_storms_root.visible = not focused or _focus_areas.is_empty()
	_refresh_summaries()
	for id: int in _units:
		var node: Node3D = _units[id]
		node.visible = staged_units.has(id) or is_area_shown(int(node.get_meta("area", -1)))
	for id: int in _structures:
		var node: Node3D = _structures[id]
		node.visible = staged_structures.has(id) or is_area_shown(int(node.get_meta("area", -1)))


## Поставить фигуру на постановку боя (или снять, если `point == null`) и передвинуть её.
func stage_unit(id: int, point: Variant, duration := 0.4) -> void:
	if point == null:
		staged_units.erase(id)
	else:
		staged_units[id] = point
	var node: Node3D = _units.get(id)
	if node == null:
		return
	if point != null:
		node.remove_meta("surface")
		node.remove_meta("hover_base")
		node.scale = Vector3.ONE * PIECE_SCALE
		node.visible = true
		_tween_to(node, point, duration)


func stage_structure(id: int, point: Variant, duration := 0.4) -> void:
	if point == null:
		staged_structures.erase(id)
	else:
		staged_structures[id] = point
	var node: Node3D = _structures.get(id)
	if node != null and point != null:
		node.remove_meta("surface")
		node.visible = true
		_tween_to(node, point, duration)


## Снять всю постановку: фигуры вернутся в слоты при следующей сверке с видом партии.
func unstage_all() -> void:
	staged_units.clear()
	staged_structures.clear()


func _tween_to(node: Node3D, point: Vector3, duration: float) -> void:
	if duration <= 0.0 or not node.is_inside_tree():
		node.position = point
		return
	var tween := node.create_tween()
	tween.set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
	tween.tween_property(node, "position", point, duration)


## Узнать или сбросить, что отряд дрогнул, не дожидаясь вида партии (показ события).
func show_routed(id: int, routed: bool) -> void:
	var node: Node3D = _units.get(id)
	if node != null:
		var unit_class := String(names.unit_info(id).get("class", "ground")) if names != null else "ground"
		Models.set_routed(node.get_node("Model") as Node3D, routed, unit_class == "ship")


# --- Подсветка, метки и показ событий ------------------------------------------------------

## Подсветить системы, области, отряды и стопки приказов, сняв прежнюю подсветку:
## `{"systems": [], "areas": [], "units": [], "stacks": []}`. Стиль — ключ `STYLE_COLORS`.
func highlight(refs: Dictionary, style := "option") -> void:
	clear_highlight()
	add_highlight(refs, style)


## Добавить подсветку к уже показанной. Область, подсвеченная дважды, берёт последний стиль.
func add_highlight(refs: Dictionary, style := "option") -> void:
	var color: Color = STYLE_COLORS.get(style, HIGHLIGHT_COLOR)
	highlights_added.emit(refs, color)
	# Мир, на котором что-то выбирают, перестаёт вращаться.
	for area: int in refs.get("areas", []):
		_held_areas[area] = true
	for unit: int in refs.get("units", []):
		var node: Node3D = _units.get(unit)
		if node != null:
			_held_areas[int(node.get_meta("area", -1))] = true
	for system: int in refs.get("systems", []):
		for info: Dictionary in view["board"]["areas"]:
			if int(info["system"]) == system:
				_show_highlight(_areas.get(int(info["id"])), color)
	for area: int in refs.get("areas", []):
		_show_highlight(_areas.get(area), color)
	for unit: int in refs.get("units", []):
		var node: Node3D = _units.get(unit)
		if node != null:
			var ring := node.get_node("Highlight") as MeshInstance3D
			var material := ring.material_override as StandardMaterial3D
			if material != null:
				material.albedo_color = color
			ring.visible = true
			_highlighted.append(ring)
	for structure: int in refs.get("structures", []):
		var node: Node3D = _structures.get(structure)
		if node != null:
			var ring := node.get_node("Highlight") as MeshInstance3D
			(ring.material_override as StandardMaterial3D).albedo_color = color
			ring.visible = true
			_highlighted.append(ring)
	for system: int in refs.get("stacks", []):
		var node: Node3D = _systems.get(system)
		if node != null:
			var ring := node.get_node("StackRing") as MeshInstance3D
			(ring.material_override as StandardMaterial3D).albedo_color = color
			ring.visible = true
			_highlighted.append(ring)


func clear_highlight() -> void:
	for node: Node3D in _highlighted:
		if is_instance_valid(node):
			node.visible = false
	_highlighted.clear()
	_glows.clear()
	_held_areas.clear()
	highlights_cleared.emit()


func _show_highlight(area_node_value: Node3D, color: Color) -> Node3D:
	if area_node_value == null:
		return null
	var glow := area_node_value.get_node("Highlight") as MeshInstance3D
	(glow.material_override as StandardMaterial3D).albedo_color = Color(color, 0.3)
	glow.visible = true
	_highlighted.append(glow)
	if not _glows.has(glow):
		_glows.append(glow)
	return glow


## Показывать лица своих верхних приказов в этих системах постоянно. В остальных
## системах лицо видно, пока мышь над стопкой.
func show_faces(systems: Array) -> void:
	_face_systems = systems.duplicate()
	_refresh_faces()


func _refresh_faces() -> void:
	_faces_shown.clear()
	for id: int in _systems:
		var hovered: bool = _hover.get("type") == "stack" and int(_hover["id"]) == id
		for token in (_systems[id] as Node3D).get_node("Orders").get_children():
			var face := token.get_node_or_null("Face") as Label3D
			if face != null:
				face.visible = _face_systems.has(id) or hovered
				if face.visible:
					_faces_shown[id] = true
	_refresh_summaries()


## Плашки областей видны в стратегическом масштабе, кроме систем, где показано лицо
## приказа: иначе надпись приказа ложится на плашку.
func _refresh_summaries() -> void:
	plates.place()


## Нужны ли плашки вообще: не крупный план, не строгий фокус боя, карта видна.
func plates_wanted() -> bool:
	return _summaries_far and _focus_areas.is_empty() and is_visible_in_tree()


## Нужна ли плашка этой области: область видна, лица приказа в её системе нет.
func plate_wanted(area: int) -> bool:
	var areas: Array = view.get("board", {}).get("areas", [])
	return area < areas.size() and is_area_shown(area) and not _faces_shown.has(int(areas[area]["system"]))


## Метка на границе систем (например, куда встанет шторм). По метке можно щёлкнуть:
## придёт `target_clicked` с `{"type": "marker", "id": key}`.
func add_border_marker(key: String, border: Dictionary, color: Color, ghost := true) -> void:
	var line := String(border["line"])
	var x := float(border["x"])
	var y := float(border["y"])
	var node := MeshInstance3D.new()
	node.name = "Marker_" + key.validate_node_name()
	var box := BoxMesh.new()
	var half := Vector3.ZERO
	if line == "vertical":
		box.size = Vector3(0.7, 3.4, TILE * 0.96)
		node.position = Vector3((x - 0.5) * PITCH, 1.7, y * PITCH)
		half = Vector3(0, 0, TILE / 2)
	else:
		box.size = Vector3(TILE * 0.96, 3.4, 0.7)
		node.position = Vector3(x * PITCH, 1.7, (y - 0.5) * PITCH)
		half = Vector3(TILE / 2, 0, 0)
	node.mesh = box
	var rest := Color(color, 0.35 if ghost else 0.6)
	node.material_override = marker_material(rest)
	add_child(node)
	_markers[key] = {"node": node, "a": node.position - half, "b": node.position + half, "color": rest}


func clear_markers() -> void:
	for marker: Dictionary in _markers.values():
		(marker["node"] as Node3D).queue_free()
	_markers.clear()
	for node: Node3D in _cell_nodes:
		if is_instance_valid(node):
			node.queue_free()
	_cell_nodes.clear()
	_cells.clear()
	_cell_marks.clear()
	_hover_marker = ""


## Метка под мышью: она ярче остальных и цвета выбора, чтобы было видно, что выберет
## щелчок. Пустой ключ — мышь ушла с меток.
func hover_marker(key: String) -> void:
	if key == _hover_marker:
		return
	_paint_marker(_hover_marker, false)
	_hover_marker = key if _markers.has(key) or _cell_marks.has(key) else ""
	_paint_marker(_hover_marker, true)


## Метка под мышью (ключ) или пустая строка.
func hovered_marker() -> String:
	return _hover_marker


## Ключи меток на границах (для тестов).
func marker_keys() -> Array:
	return _markers.keys()


## Цвет метки на границе сейчас (для тестов).
func marker_color(key: String) -> Color:
	if not _markers.has(key):
		return Color.TRANSPARENT
	return ((_markers[key]["node"] as MeshInstance3D).material_override as StandardMaterial3D).albedo_color


func _paint_marker(key: String, hovered: bool) -> void:
	if _markers.has(key):
		var marker: Dictionary = _markers[key]
		var node := marker["node"] as MeshInstance3D
		if is_instance_valid(node):
			var rest: Color = marker["color"]
			(node.material_override as StandardMaterial3D).albedo_color = \
				Color(STYLE_COLORS["selected"], 0.85) if hovered else rest
			node.scale = Vector3.ONE * (1.06 if hovered else 1.0)
	elif _cell_marks.has(key):
		var node := _cell_marks[key] as MeshInstance3D
		if is_instance_valid(node):
			var rest: Color = node.get_meta("color")
			var color: Color = STYLE_COLORS["selected"] if hovered else rest
			# Наведённая клетка не «дышит» вместе с остальными, а горит ровно.
			if hovered:
				_glows.erase(node)
			elif not _glows.has(node):
				_glows.append(node)
			(node.material_override as StandardMaterial3D).albedo_color = Color(color, 0.45 if hovered else 0.16)
			for edge: MeshInstance3D in node.get_children():
				(edge.material_override as StandardMaterial3D).albedo_color = Color(color, 0.95 if hovered else 0.85)


## Центр клетки поля (`x`, `y` как у систем в виде партии).
static func cell_center(cell: Vector2i) -> Vector3:
	return Vector3(float(cell.x) * PITCH, 0.0, float(cell.y) * PITCH)


## Призрак системы в пустой клетке поля: туда можно положить систему. Щелчок по клетке
## приходит как `{"type": "marker", "id": key}`.
func add_cell_marker(key: String, cell: Vector2i, color: Color) -> void:
	var node := MeshInstance3D.new()
	node.name = "Cell_" + key.validate_node_name()
	var box := BoxMesh.new()
	box.size = Vector3(TILE - 0.6, 0.08, TILE - 0.6)
	node.mesh = box
	var material := _flat(Color(color, 0.16))
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	node.material_override = material
	node.position = cell_center(cell) + Vector3(0, -0.05, 0)
	add_child(node)
	# Рамка: четыре тонких бруска по краям, чтобы клетку было видно на обзоре.
	for side in 4:
		var edge := MeshInstance3D.new()
		var edge_box := BoxMesh.new()
		edge_box.size = Vector3(TILE - 0.6, 0.12, 0.18) if side % 2 == 0 else Vector3(0.18, 0.12, TILE - 0.6)
		edge.mesh = edge_box
		edge.material_override = _flat(Color(color, 0.85))
		var half := (TILE - 0.6) / 2.0
		edge.position = [Vector3(0, 0.05, -half), Vector3(half, 0.05, 0), Vector3(0, 0.05, half),
			Vector3(-half, 0.05, 0)][side]
		node.add_child(edge)
	node.set_meta("color", color)
	_cells[key] = cell
	_cell_nodes.append(node)
	_cell_marks[key] = node
	_glows.append(node)


## Предпросмотр системы в клетке: как она ляжет при выбранных стороне и повороте.
## `layout` — области по четвертям (`{"nw": AreaDef, ...}` из запроса ядра). Миры выглядят
## как на поле (тот же облик планеты), над каждой областью — такая же плашка со значками
## вместимости, дохода, ресурса и места для цели ([method AreaPlates.set_preview]).
func show_tile_preview(cell: Vector2i, layout: Dictionary) -> void:
	clear_tile_preview()
	_tile_preview = Node3D.new()
	_tile_preview.name = "TilePreview"
	_tile_preview.position = cell_center(cell)
	add_child(_tile_preview)
	var previews := []
	for quadrant: String in QUADRANT_OFFSETS:
		var def: Dictionary = layout.get(quadrant, {})
		var offset: Vector2 = QUADRANT_OFFSETS[quadrant] * (TILE / 4.0)
		var part := Node3D.new()
		part.name = "Quadrant_" + quadrant
		part.position = Vector3(offset.x, 0.0, offset.y)
		_tile_preview.add_child(part)
		var plate := MeshInstance3D.new()
		plate.name = "Plate"
		var plate_mesh := BoxMesh.new()
		plate_mesh.size = Vector3(TILE / 2 - 0.25, 0.1, TILE / 2 - 0.25)
		plate.mesh = plate_mesh
		var world: bool = def.get("kind", "") == "world"
		var material := _flat(Color(0.35, 0.4, 0.55, 0.45) if world else Color(0.15, 0.2, 0.35, 0.3))
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		plate.material_override = material
		part.add_child(plate)
		var point := _tile_preview.position + part.position
		if not world:
			_build_void(part)
			previews.append({"key": quadrant, "def": def, "point": point + Vector3(0, AreaPlates.VOID_LIFT, 0),
				"capacity": void_capacity()})
			continue
		var radius := radius_for_capacity(int(def.get("capacity", 1)))
		build_planet(part, String(def["id"]), radius)
		previews.append({"key": quadrant, "def": def,
			"point": point + Vector3(0, radius * 2.0 + 0.1 + AreaPlates.WORLD_LIFT, 0)})
	plates.set_preview(previews)


func clear_tile_preview() -> void:
	if _tile_preview != null and is_instance_valid(_tile_preview):
		_tile_preview.queue_free()
	_tile_preview = null
	plates.set_preview([])


## Короткие надписи над областями (например, сколько ещё помещается): область → текст.
func set_badges(badges: Dictionary, color := HIGHLIGHT_COLOR) -> void:
	clear_badges()
	for area: int in badges:
		if not _areas.has(area):
			continue
		var label := Label3D.new()
		label.name = "Badge_%d" % area
		label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		label.fixed_size = true
		label.pixel_size = 0.0005
		label.font_size = 30
		label.outline_size = 10
		label.no_depth_test = true
		label.modulate = color
		label.text = String(badges[area])
		label.position = area_center(area) + Vector3(TILE / 4.0 - 0.8, 0.6, TILE / 4.0 - 0.6)
		add_child(label)
		_badges[area] = label


func clear_badges() -> void:
	for label: Label3D in _badges.values():
		if is_instance_valid(label):
			label.queue_free()
	_badges.clear()


## Показать прямоугольник поля целиком, если он сейчас не весь в кадре: камера отъезжает
## к его середине, не меняя поворота. Если всё видно, камера стоит.
func frame_rect(rect: AABB) -> void:
	var camera := rig.camera
	if camera == null or not camera.is_inside_tree():
		return
	rig.extend_bounds(rect)
	# Верхняя полоса и нижние панели закрывают края экрана: поле должно поместиться между ними.
	var screen := get_viewport().get_visible_rect().grow_individual(-60.0, -70.0, -60.0, -230.0)
	var corners := [rect.position, rect.position + Vector3(rect.size.x, 0, 0),
		rect.position + Vector3(0, 0, rect.size.z), rect.end]
	var visible_all := true
	for corner: Vector3 in corners:
		if camera.is_position_behind(corner) or not screen.has_point(camera.unproject_position(corner)):
			visible_all = false
			break
	if not visible_all:
		var fitted := rig.fit(rect)
		rig.focus(fitted["target"], maxf(float(fitted["distance"]), 30.0))


## Прямоугольник поля из клеток (систем и пустых клеток), в метрах карты.
static func cells_rect(cells: Array) -> AABB:
	var rect := AABB()
	for index in cells.size():
		var center := cell_center(cells[index])
		var tile := AABB(center - Vector3(TILE / 2, 0, TILE / 2), Vector3(TILE, 0, TILE))
		rect = tile if index == 0 else rect.merge(tile)
	return rect


## Стрелки предпросмотра перемещения: пары `[откуда, куда]` в координатах карты.
func set_arrows(pairs: Array, color: Color) -> void:
	clear_arrows()
	for pair: Array in pairs:
		var from: Vector3 = pair[0] + Vector3(0, 1.4, 0)
		var to: Vector3 = pair[1] + Vector3(0, 1.4, 0)
		var length := from.distance_to(to)
		if length < 0.3:
			continue
		var arrow := MeshInstance3D.new()
		arrow.name = "Arrow"
		var box := BoxMesh.new()
		box.size = Vector3(0.18, 0.18, length - 0.4)
		arrow.mesh = box
		arrow.material_override = _flat(color)
		add_child(arrow)
		arrow.look_at_from_position((from + to) / 2.0, to, Vector3.UP)
		var head := MeshInstance3D.new()
		var cone := CylinderMesh.new()
		cone.top_radius = 0.0
		cone.bottom_radius = 0.4
		cone.height = 0.8
		head.mesh = cone
		head.material_override = arrow.material_override
		head.position = Vector3(0, 0, -length / 2.0 + 0.2)
		head.rotation_degrees.x = -90.0
		arrow.add_child(head)
		_arrows.append(arrow)


func clear_arrows() -> void:
	for arrow: Node3D in _arrows:
		if is_instance_valid(arrow):
			arrow.queue_free()
	_arrows.clear()


## Всплывающая надпись над точкой: что получено или куда ушло. Тает за `duration` секунд.
func float_text(point: Vector3, text: String, color: Color, duration := 1.4) -> void:
	var label := Label3D.new()
	label.text = text
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.fixed_size = true
	label.pixel_size = 0.0005
	label.font_size = 34
	label.outline_size = 12
	label.no_depth_test = true
	label.modulate = color
	label.position = point + Vector3(0, 2.5, 0)
	add_child(label)
	var tween := label.create_tween()
	tween.set_parallel(true)
	tween.tween_property(label, "position:y", label.position.y + 2.0, duration)
	tween.tween_property(label, "modulate:a", 0.0, duration).set_delay(duration * 0.4)
	tween.chain().tween_callback(label.queue_free)


## Если ни одна из точек не видна, навести камеру на все сразу.
func reveal_points(points: Array) -> void:
	var camera := rig.camera
	if points.is_empty() or camera == null or not camera.is_inside_tree():
		return
	var screen := get_viewport().get_visible_rect().grow_individual(-60.0, -70.0, -60.0, -230.0)
	var rect := AABB(points[0], Vector3.ZERO)
	for point: Vector3 in points:
		if not camera.is_position_behind(point) and screen.has_point(camera.unproject_position(point)):
			return
		rect = rect.expand(point)
	rect = rect.grow(TILE / 4)
	rig.focus(rect.get_center(), maxf(rig.distance_for(rect), rig.distance))


## Навести камеру на точку, только если её сейчас не видно: камера не прыгает зря.
func ensure_visible(point: Vector3) -> void:
	var camera := rig.camera
	if camera == null or not camera.is_inside_tree():
		return
	var rect := get_viewport().get_visible_rect().grow(-80.0)
	if camera.is_position_behind(point) or not rect.has_point(camera.unproject_position(point)):
		rig.focus(point)


## Показать событие: вспышка там, где оно случилось, и переезд отряда. Состояние карты
## от этого не меняется: его задаёт следующий вид партии.
func present_event(event: Dictionary, duration: float, instant: bool) -> void:
	if instant or view.is_empty():
		return
	var kind := String(event.get("event", ""))
	# Перелёты, появление и гибель фигур показывает [MapAnimator]; здесь — вспышка места.
	if kind == "unit_moved":
		_pulse_area(int(event["to"]), duration)
		return
	if event.has("area") and typeof(event["area"]) == TYPE_FLOAT:
		_pulse_area(int(event["area"]), duration)
	elif event.has("target") and typeof(event["target"]) == TYPE_FLOAT:
		_pulse_area(int(event["target"]), duration)
	elif event.has("system"):
		_pulse_system(int(event["system"]), duration)


## Ненадолго подсветить системы, области и отряды (наведение на строку журнала).
func flash(refs: Dictionary, seconds := 1.2) -> void:
	for area: int in refs.get("areas", []):
		_pulse_area(area, seconds)
	for system: int in refs.get("systems", []):
		_pulse_system(system, seconds)
	for unit: int in refs.get("units", []):
		var node: Node3D = _units.get(unit)
		if node == null:
			continue
		var ring := node.get_node("Highlight") as MeshInstance3D
		if ring.visible:
			continue
		(ring.material_override as StandardMaterial3D).albedo_color = STYLE_COLORS["source"]
		ring.visible = true
		_pulses.append([ring, seconds])


## Середина границы систем (для подсказок о шторме).
func border_center(border: Dictionary) -> Vector3:
	var x := float(border["x"])
	var y := float(border["y"])
	if String(border["line"]) == "vertical":
		return Vector3((x - 0.5) * PITCH, 0.0, y * PITCH)
	return Vector3(x * PITCH, 0.0, (y - 0.5) * PITCH)


func _pulse_area(area: int, duration: float) -> void:
	var node: Node3D = _areas.get(area)
	if node == null:
		return
	var glow := node.get_node("Highlight") as MeshInstance3D
	if glow.visible:
		return
	(glow.material_override as StandardMaterial3D).albedo_color = Color(PULSE_COLOR, 0.35)
	glow.visible = true
	_pulses.append([glow, maxf(duration, 0.2)])


func _pulse_system(system: int, duration: float) -> void:
	var node: Node3D = _systems.get(system)
	if node == null:
		return
	var spot := node.get_node("OrderSpot") as MeshInstance3D
	var material := spot.material_override as StandardMaterial3D
	material.albedo_color = PULSE_COLOR
	_pulses.append([spot, maxf(duration, 0.2)])


func _process(delta: float) -> void:
	_time += delta
	_spin_worlds(delta)
	# Подсветка выбора дышит, чтобы её было видно на тёмных плитах.
	var alpha := 0.26 + 0.12 * sin(_time * 4.0)
	for glow: MeshInstance3D in _glows:
		if is_instance_valid(glow):
			(glow.material_override as StandardMaterial3D).albedo_color.a = alpha
	for pulse: Array in _pulses.duplicate():
		pulse[1] -= delta
		if pulse[1] <= 0.0:
			_pulses.erase(pulse)
			# Поле перестраивается, пока игроки собирают его: узел мог уже исчезнуть.
			if not is_instance_valid(pulse[0]):
				continue
			var node := pulse[0] as MeshInstance3D
			if node.name == "OrderSpot":
				(node.material_override as StandardMaterial3D).albedo_color = node.get_meta("color", SPOT_COLOR)
			elif not _highlighted.has(node):
				node.visible = false


## Миры медленно вращаются; под мышью и пока на мире что-то выбирают — плавно стоят.
## Фигуры на поверхности следуют за сферой, корабли в пустоте чуть покачиваются.
func _spin_worlds(delta: float) -> void:
	var hovered := int(_hover.get("area", -1))
	for area: int in _spin:
		var world := world_node(area)
		if world == null:
			continue
		var want := 0.0 if not spin_enabled or area == hovered or _held_areas.has(area) else 1.0
		var factor := move_toward(float(_spin[area]), want, delta * 1.5)
		_spin[area] = factor
		world.rotation.y = fmod(world.rotation.y + delta * SPIN_SPEED * factor, TAU)
		_seat_objective(area)
	for node: Node3D in _units.values():
		if node.has_meta("surface"):
			_follow(node)
		elif node.has_meta("hover_base") and int(node.get_meta("transit", 0)) == 0:
			var base: Vector3 = node.get_meta("hover_base")
			node.position = base + Vector3(0, sin(_time * 0.9 + float(node.get_instance_id() % 97)) * 0.07, 0)
	for node: Node3D in _structures.values():
		if node.has_meta("surface"):
			_follow(node)


## Повернуть все миры на угол (для тестов и снимков: показать фигуры в другом месте).
func spin_all(angle: float) -> void:
	for area: int in _spin:
		var world := world_node(area)
		if world != null:
			world.rotation.y = fmod(world.rotation.y + angle, TAU)
	for node: Node3D in _units.values():
		_follow(node)
	for node: Node3D in _structures.values():
		_follow(node)


func _on_zoom_changed(distance: float) -> void:
	# Плашки нужны в стратегическом масштабе; на крупном плане они мешают.
	_summaries_far = distance > AreaPlates.NEAR_DISTANCE
	_refresh_summaries()


# --- Мышь ----------------------------------------------------------------------------------

func _unhandled_input(event: InputEvent) -> void:
	if view.is_empty():
		return
	if event is InputEventMouseMotion:
		var target := target_at((event as InputEventMouseMotion).position)
		if target != _hover:
			var old_area := int(_hover.get("area", -1))
			_hover = target
			hover_marker(String(target["id"]) if target.get("type", "") == "marker" else "")
			_refresh_faces()
			target_hovered.emit(target)
			if int(target.get("area", -1)) != old_area:
				area_hovered.emit(int(target.get("area", -1)))
		return
	if not (event is InputEventMouseButton):
		return
	var button := event as InputEventMouseButton
	if button.button_index != MOUSE_BUTTON_LEFT:
		return
	if button.pressed and button.double_click:
		var area := int(target_at(button.position).get("area", -1))
		if area >= 0:
			rig.focus(area_center(area), 12.0)
	elif not button.pressed and not rig.is_dragging():
		var target := target_at(button.position)
		if target.is_empty():
			return
		target_clicked.emit(target)
		if target["type"] == "area":
			area_clicked.emit(int(target["id"]))


## Что под точкой экрана: метка, фигура, стопка приказов или область (по порядку).
func target_at(point: Vector2) -> Dictionary:
	var camera := rig.camera
	var area := _area_at(point)
	if extra_picker.is_valid():
		var extra: Dictionary = extra_picker.call(point)
		if not extra.is_empty():
			if not extra.has("area"):
				extra["area"] = area
			return extra
	if exclusive_picker:
		return {}
	var best := {}
	var best_distance := INF
	for key: String in _markers:
		var marker: Dictionary = _markers[key]
		if camera.is_position_behind(marker["a"]) or camera.is_position_behind(marker["b"]):
			continue
		var a := camera.unproject_position(marker["a"])
		var b := camera.unproject_position(marker["b"])
		var distance := point.distance_to(Geometry2D.get_closest_point_to_segment(point, a, b))
		if distance < PICK_RADIUS_MARKER and distance < best_distance:
			best = {"type": "marker", "id": key, "area": area}
			best_distance = distance
	if not best.is_empty():
		return best
	if not _cells.is_empty():
		var ground: Variant = _ground_at(point)
		if ground != null:
			for key: String in _cells:
				var center := cell_center(_cells[key])
				var local: Vector3 = (ground as Vector3) - center
				if absf(local.x) < TILE / 2 and absf(local.z) < TILE / 2:
					return {"type": "marker", "id": key, "area": area}
	for id: int in _units:
		var node: Node3D = _units[id]
		if not node.visible:
			continue
		var anchor := node.get_node_or_null("Anchor_Center") as Node3D
		var at := anchor.global_position if anchor != null else node.global_position
		if camera.is_position_behind(at):
			continue
		# Фигура на обратной стороне вращающегося мира не видна и не выбирается.
		if node.has_meta("surface"):
			var up := node.global_transform.basis.y.normalized()
			if up.dot(camera.global_position - node.global_position) < 0.0:
				continue
		var distance := point.distance_to(camera.unproject_position(at))
		if distance < PICK_RADIUS_UNIT and distance < best_distance:
			best = {"type": "unit", "id": id, "area": int(node.get_meta("area", area))}
			best_distance = distance
	for id: int in _systems:
		if has_focus():
			break
		var at := system_center(id) + Vector3(0, 0.3, 0)
		if camera.is_position_behind(at):
			continue
		var distance := point.distance_to(camera.unproject_position(at))
		if distance < PICK_RADIUS_STACK and distance < best_distance:
			best = {"type": "stack", "id": id, "area": area}
			best_distance = distance
	if not best.is_empty():
		return best
	if area >= 0:
		return {"type": "area", "id": area, "area": area}
	return {}


## Точка плоскости поля под точкой экрана или `null`.
func _ground_at(point: Vector2) -> Variant:
	var camera := rig.camera
	var plane := Plane(Vector3.UP, 0.0)
	return plane.intersects_ray(camera.project_ray_origin(point), camera.project_ray_normal(point))


func _area_at(point: Vector2) -> int:
	var camera := rig.camera
	var from := camera.project_ray_origin(point)
	var query := PhysicsRayQueryParameters3D.create(from, from + camera.project_ray_normal(point) * 1000.0)
	query.collide_with_areas = true
	query.collide_with_bodies = false
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	if hit.is_empty():
		return -1
	var collider := hit["collider"] as Node
	if collider == null:
		return -1
	var area := int(collider.get_meta("area", -1))
	return area if is_area_shown(area) else -1
