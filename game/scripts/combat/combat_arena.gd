class_name CombatArena
extends Node3D
## Арена боя: куда переносится камера, когда начинается бой. На мире — плоское поле на его
## поверхности с рельефом, траншеями, руинами и бастионом как частью окружения; в пустоте —
## корабли среди звёзд на фоне миров этой системы.
##
## Арена ничего не решает: состав сторон, состояния отрядов, кубики и жетоны приходят
## из вида партии и событий ([CombatStage] переводит их в вызовы [method sync],
## [method set_routed], [method destroy] и т. п.). Анимации только показывают переход:
## [method sync] с `instant = true` сразу даёт верную картину.
##
## Узлы: `Camera`, `Sun`, `Terrain` (на мире), `Props/*` (камни, руины, траншеи, фон),
## `Fort_<id>/*` (стены, башни и главная башня бастиона), `Figures/Unit_<id>`,
## `Figures/Token_<seat>_<id>`, `Figures/Bastion_<id>` — обёртки с `Member_<n>` (фигуры
## отряда), `Highlight`, `Anchor_Center`, `Anchor_Top`; `DiceTray`; `Fx` ([ArenaFx]).
## Ось X — от левой стороны к правой, камера смотрит вдоль −Z.

## Высота наземной фигуры на арене по уровню отряда, метры: модели приводятся к ней,
## поэтому любой файл модели встаёт в сопоставимом масштабе.
const GROUND_HEIGHTS := [1.75, 2.2, 3.5, 5.4]
## Длина корабля на арене по уровню.
const SHIP_LENGTHS := [2.6, 3.0, 4.6, 5.8]
## Сколько фигур показывает наземный отряд по уровню (отделение, расчёт, одна машина).
const SQUAD := [3, 2, 1, 1]
## Ширина колонны строя по уровню (наземные и корабли).
const GROUND_WIDTH := [3.3, 3.6, 4.6, 6.0]
## Доля ширины колонны, длиннее которой наземная модель не бывает.
const FIT_IN_COLUMN := 0.9
const SHIP_WIDTH := [3.4, 3.6, 5.0, 6.0]
const FRONT := 5.6
const WALL_X := 4.4
const PER_COLUMN := 4
const GROUND_ROWS := [1.8, -2.2, -6.2, -10.2]
const SHIP_ROWS := [3.0, -2.0, -7.0, -12.0]
const TRAY_POSITION := Vector3(0, 0.15, 4.6)
const TRAY_SCALE := 1.55
const GROUND_CAMERA := Vector3(0, 7.6, 18.0)
const GROUND_LOOK := Vector3(0, 1.2, -2.5)
const VOID_CAMERA := Vector3(0, 8.0, 22.5)
const VOID_LOOK := Vector3(0, 2.6, -3.0)
const PLANET_SKY := preload("res://shaders/planet_sky.gdshader")
## Высота главной башни бастиона на арене и построек на фоне.
const KEEP_HEIGHT := 5.5
const BACKGROUND_HEIGHTS := {"city": 14.0, "factory": 9.0}

var on_world := true
var world_id := ""
var seats: Array = [-1, -1]
var colors: Array = [Color.WHITE, Color.WHITE]
## Фракции сторон: по ним ищутся свои модели построек (`structures/<faction>/<kind>`).
var factions: Array = ["", ""]
var low := false
var camera: Camera3D
var tray: DiceTray
var fx: ArenaFx
var terrain: ArenaTerrain
## Бой решён: огонь стихает.
var ceasefire := false

var _figures: Dictionary = {}
var _forts: Dictionary = {}
var _levels: Dictionary = {}
var _figures_root: Node3D
var _props_root: Node3D
var _rng := RandomNumberGenerator.new()
var _time := 0.0
var _fire_timer := 0.0
var _fire_boost := 0.0
var _orbit := Vector2.ZERO
var _orbit_target := Vector2.ZERO
var _zoom := 1.0
var _dragging := false
var _wreck_count := 0
var _highlight_keys: Array = []


func _init() -> void:
	name = "Arena"
	top_level = true


## Построить арену. `spec`: `on_world`, `world_id` (мир боя или пусто), `seats` (места
## слева и справа), `colors` (цвета сторон), `structures` (постройки в области:
## `{"id", "kind", "owner"}`), `backdrop` (миры системы для фона пустоты), `levels`
## (вид отряда → уровень), `factions` (фракции сторон, необязательно).
func build(spec: Dictionary) -> void:
	low = Presentation.is_low()
	on_world = bool(spec.get("on_world", true))
	world_id = String(spec.get("world_id", ""))
	seats = spec.get("seats", [-1, -1]).duplicate()
	colors = spec.get("colors", [Color.WHITE, Color.WHITE]).duplicate()
	factions = spec.get("factions", ["", ""]).duplicate()
	_levels = spec.get("levels", {})
	for kind: String in _levels:
		Models.levels[kind] = _levels[kind]
	var seed := PlanetLook.seed_of(world_id if not world_id.is_empty() else "void:%s" % spec.get("area", 0))
	_rng.seed = seed
	position = Vector3.ZERO
	_props_root = Node3D.new()
	_props_root.name = "Props"
	add_child(_props_root)
	_figures_root = Node3D.new()
	_figures_root.name = "Figures"
	add_child(_figures_root)
	fx = ArenaFx.new()
	fx.name = "Fx"
	add_child(fx)
	_build_camera()
	if on_world:
		_build_ground(spec)
	else:
		_build_void(spec)
	tray = DiceTray.new()
	tray.name = "DiceTray"
	add_child(tray)
	tray.position = TRAY_POSITION if on_world else TRAY_POSITION + Vector3(0, 1.4, -1.0)
	tray.scale = Vector3.ONE * TRAY_SCALE
	tray.set_side_colors(colors)


func _build_camera() -> void:
	camera = Camera3D.new()
	camera.name = "Camera"
	camera.fov = 46.0
	camera.near = 0.2
	camera.far = 900.0
	add_child(camera)
	_place_camera()


## Камера боя: точка и взгляд; щелчок правой кнопкой и колесо немного поворачивают
## и приближают её, сама она чуть «дышит».
func _place_camera() -> void:
	if camera == null:
		return
	var eye := GROUND_CAMERA if on_world else VOID_CAMERA
	var look := GROUND_LOOK if on_world else VOID_LOOK
	var offset := (eye - look) * _zoom
	var drift := Vector2(sin(_time * 0.21) * 0.025, sin(_time * 0.17) * 0.012) if not low else Vector2.ZERO
	offset = offset.rotated(Vector3.UP, _orbit.x + drift.x)
	var side := offset.cross(Vector3.UP).normalized()
	offset = offset.rotated(side, _orbit.y + drift.y)
	camera.look_at_from_position(look + offset, look, Vector3.UP)


## Точка, где камера стоит в бою, и куда смотрит: для перелёта к арене.
func camera_rest() -> Transform3D:
	var eye := GROUND_CAMERA if on_world else VOID_CAMERA
	var look := GROUND_LOOK if on_world else VOID_LOOK
	return Transform3D.IDENTITY.looking_at(look - eye, Vector3.UP).translated(eye)


## Точка над ареной, откуда камера «опускается» после перехода с карты.
func camera_entry() -> Transform3D:
	var look := GROUND_LOOK if on_world else VOID_LOOK
	var eye := look + (Vector3(0, 70, 26) if on_world else Vector3(-30, 25, 70))
	return Transform3D.IDENTITY.looking_at(look - eye, Vector3.UP).translated(eye)


# --- Земля ---------------------------------------------------------------------------------

func _build_ground(spec: Dictionary) -> void:
	terrain = ArenaTerrain.new(world_id)
	var look := terrain.look
	var ground := MeshInstance3D.new()
	ground.name = "Terrain"
	ground.mesh = terrain.mesh(low)
	ground.material_override = ArenaTerrain.material()
	add_child(ground)
	var environment := Environment.new()
	environment.background_mode = Environment.BG_SKY
	var sky_material := ShaderMaterial.new()
	sky_material.shader = PLANET_SKY
	sky_material.set_shader_parameter("zenith_color", look["zenith"])
	sky_material.set_shader_parameter("horizon_color", look["horizon"])
	sky_material.set_shader_parameter("ground_color", (look["ground"] as Color).darkened(0.3))
	sky_material.set_shader_parameter("sun_color", look["sun"])
	sky_material.set_shader_parameter("moon_color", (look["peak"] as Color).lerp(look["rock"], 0.5))
	sky_material.set_shader_parameter("moon_dir", Vector3(-0.5 + float(_rng.randi() % 10) * 0.08, 0.3, -0.8))
	sky_material.set_shader_parameter("moon_size", 0.06 + float(_rng.randi() % 6) * 0.015)
	var sky := Sky.new()
	sky.sky_material = sky_material
	environment.sky = sky
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	var glare := float(look.get("glare", 0.0))
	environment.ambient_light_color = (look["horizon"] as Color).lerp(Color.WHITE, 0.3).darkened(0.25 * glare)
	environment.ambient_light_energy = 0.38
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	environment.fog_enabled = true
	environment.fog_light_color = (look["horizon"] as Color).darkened(0.1)
	environment.fog_density = 0.0028 * (1.0 - 0.5 * glare)
	environment.fog_sky_affect = 0.0
	environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	environment.glow_enabled = not low
	environment.glow_intensity = 0.5
	camera.environment = environment
	var sun := DirectionalLight3D.new()
	sun.name = "Sun"
	sun.light_color = look["sun"]
	sun.light_energy = 1.05 if look["biome"] != "barren" else 1.3
	# Светлая земля (лёд, песок) иначе слепит: солнце и рассеянный свет слабее.
	var brightness := (look["ground"] as Color).get_luminance()
	sun.light_energy *= clampf(1.3 - brightness, 0.55, 1.0)
	environment.ambient_light_energy *= clampf(1.3 - brightness, 0.6, 1.0)
	sun.shadow_enabled = not low
	sun.directional_shadow_max_distance = 70.0
	add_child(sun)
	# Свет сбоку и чуть из-за камеры: фигуры освещены, солнце на небе — справа.
	sun.rotation_degrees = Vector3(-38, 62, 0)
	sky_material.set_shader_parameter("sun_dir", sun.transform.basis.z)
	_scatter_ground(spec)


## Детали поля: траншеи у строя без бастиона, бастион у владельца, камни, руины, бункеры,
## фон с городом и фабрикой этого мира.
func _scatter_ground(spec: Dictionary) -> void:
	var rock: Color = terrain.look["rock"]
	var forts: Array = []
	var background: Array = []
	for structure: Dictionary in spec.get("structures", []):
		if String(structure["kind"]) == "bastion":
			forts.append(structure)
		else:
			background.append(structure)
	var fortified := [false, false]
	for structure: Dictionary in forts:
		var side := seats.find(int(structure["owner"]))
		if side < 0 or fortified[side]:
			continue
		fortified[side] = true
		_build_fort(structure, side)
	for side in 2:
		if fortified[side]:
			continue
		var direction := -1.0 if side == 0 else 1.0
		for index in 2:
			var trench := _prop("trench_straight", rock)
			_put(trench, Vector3(direction * WALL_X, 0, -6.5 + index * 6.2))
	# Ничья земля между строями: камни и обломки, середина у кубиков свободна.
	for index in (6 if low else 12):
		var at := Vector3(_rng.randf_range(-3.6, 3.6), 0, _rng.randf_range(-13, 1.5))
		var stone := _prop("rock_b" if index % 2 == 0 else "rock_a", rock)
		stone.scale = Vector3.ONE * _rng.randf_range(0.35, 0.7)
		_put(stone, at, _rng.randf() * TAU)
	var ruin := _prop("wall_ruin", rock)
	_put(ruin, Vector3(_rng.randf_range(-2.0, 2.0), 0, -12.5), PI / 2.0 + _rng.randf_range(-0.3, 0.3))
	# Фланги и тыл: крупные камни, руины, бункеры.
	for index in (10 if low else 22):
		var side := -1.0 if index % 2 == 0 else 1.0
		var at := Vector3(side * _rng.randf_range(16.0, 34.0), 0, _rng.randf_range(-24.0, 8.0))
		var stone := _prop("rock_a" if index % 3 else "rock_b", rock)
		stone.scale = Vector3.ONE * _rng.randf_range(0.9, 2.6)
		_put(stone, at, _rng.randf() * TAU)
	for index in 4:
		var side := -1.0 if index % 2 == 0 else 1.0
		var piece := _prop("wall_ruin", rock)
		_put(piece, Vector3(side * _rng.randf_range(14.0, 22.0), 0, _rng.randf_range(-20.0, -10.0)),
			_rng.randf() * TAU)
	for index in 2:
		var side := -1.0 if index == 0 else 1.0
		var bunker := _prop("bunker", rock)
		_put(bunker, Vector3(side * _rng.randf_range(20.0, 24.0), 0, _rng.randf_range(-8.0, 2.0)),
			-side * PI / 2.0)
	# Город и фабрика этого мира — постройки на горизонте за полем боя.
	var x := -18.0
	for structure: Dictionary in background:
		var side := seats.find(int(structure["owner"]))
		var color: Color = colors[side] if side >= 0 else SectorMap.NEUTRAL_COLOR
		var kind := String(structure["kind"])
		var building := _structure_prop(kind, "factory_hall" if kind == "factory" else "city_block",
			BACKGROUND_HEIGHTS.get(kind, 12.0), rock, color, String(factions[side]) if side >= 0 else "")
		building.name = "Structure_%d" % int(structure["id"])
		_put(building, Vector3(x, 0, -34.0 + _rng.randf_range(-4, 2)), _rng.randf_range(-0.3, 0.3))
		if kind == "factory":
			building.set_meta("smoke", true)
		x += 22.0
	if background.is_empty():
		for index in 3:
			var ruin_far := _prop("wall_ruin", rock)
			ruin_far.scale = Vector3.ONE * 2.2
			_put(ruin_far, Vector3(-24.0 + index * 22.0 + _rng.randf_range(-4, 4), 0, -36.0),
				_rng.randf() * TAU)


func _prop(prop: String, tint: Color, faction := Color(0.5, 0.5, 0.5)) -> Node3D:
	var node := ArenaProps.make(prop, _rng, tint, faction)
	_props_root.add_child(node)
	return node


## Постройка на фоне арены. Порядок поиска: деталь арены `arena/<prop>` (если художник
## сделал отдельную), модель постройки фракции `structures/<faction>/<kind>`, общая
## `structures/<kind>` (приводится к высоте `height`), заглушка детали.
func _structure_prop(kind: String, prop: String, height: float, tint: Color, color: Color,
		faction: String) -> Node3D:
	var node: Node3D = null
	if not ArenaProps.has_file(prop, faction):
		var model := Models.structure_file_model(kind, color, faction)
		if model != null:
			_normalize(model, height, true)
			node = Node3D.new()
			node.name = prop
			node.add_child(model)
	if node == null:
		node = ArenaProps.make(prop, _rng, tint, color, faction)
	_props_root.add_child(node)
	return node


## Поставить деталь на землю в точке `at` (высота берётся из рельефа).
func _put(node: Node3D, at: Vector3, yaw := 0.0) -> void:
	var y := terrain.height(at.x, at.z) if terrain != null else at.y
	node.position = Vector3(at.x, y - 0.05, at.z)
	node.rotation.y = yaw


## Укрепления бастиона перед строем владельца: отрезки стены, угловая башня в глубине,
## главная башня за стеной — она и есть бастион в бою (её можно выбрать щелчком).
func _build_fort(structure: Dictionary, side: int) -> void:
	var id := int(structure["id"])
	var color: Color = colors[side]
	var stone: Color = (terrain.look["rock"] as Color).lerp(Color(0.6, 0.58, 0.55), 0.5)
	var direction := -1.0 if side == 0 else 1.0
	var root := Node3D.new()
	root.name = "Fort_%d" % id
	add_child(root)
	var parts: Array = []
	for z: float in [-9.6, -5.6, -1.6]:
		var wall := ArenaProps.make("wall_segment", _rng, stone, color, String(factions[side]))
		root.add_child(wall)
		_put(wall, Vector3(direction * WALL_X, 0, z))
		parts.append(wall)
	for z: float in [-12.6]:
		var tower := ArenaProps.make("tower", _rng, stone, color, String(factions[side]))
		root.add_child(tower)
		_put(tower, Vector3(direction * WALL_X, 0, z))
		parts.append(tower)
	# Главная башня: модель постройки `bastion` (своя у фракции или общая), если художник
	# её сделал, иначе своя деталь арены.
	var keep := Models.structure_file_model("bastion", color, String(factions[side]))
	if keep != null:
		_normalize(keep, KEEP_HEIGHT, true)
	else:
		keep = ArenaProps.make("keep", _rng, stone, color, String(factions[side]))
	var figure := _wrap("Bastion_%d" % id, [keep], 2.6, KEEP_HEIGHT)
	figure.set_meta("kind", "bastion")
	figure.set_meta("id", id)
	figure.set_meta("side", side)
	figure.set_meta("height", KEEP_HEIGHT)
	_figures_root.add_child(figure)
	# Главная башня — за стеной, в глубине поля: не закрывает строй от камеры.
	var keep_at := Vector3(direction * (WALL_X + 1.2), 0, -15.5)
	figure.position = Vector3(keep_at.x, terrain.height(keep_at.x, keep_at.z), keep_at.z)
	figure.rotation.y = -direction * PI / 2.0
	_figures["bastion:%d" % id] = figure
	_forts[id] = {"root": root, "parts": parts, "figure": figure}


## Захват бастиона: флаги и полосы перекрашиваются в цвет нового владельца.
func capture(structure: int, color: Color, instant := false) -> void:
	var fort: Dictionary = _forts.get(structure, {})
	if fort.is_empty():
		return
	for node: Node3D in fort["parts"] + [fort["figure"]]:
		_recolor(node, color)
	if not instant:
		var figure: Node3D = fort["figure"]
		fx.shockwave(figure.position, 6.0, color.lightened(0.3), 0.8)
		fx.pillar(figure.position, 9.0, color.lightened(0.4), 0.9)


func _recolor(root: Node, color: Color) -> void:
	Models.paint(root, color)


## Бастион разрушен: стены оседают и темнеют, главная башня рушится в груду камня.
func destroy_bastion(structure: int, instant := false) -> void:
	var fort: Dictionary = _forts.get(structure, {})
	if fort.is_empty():
		return
	_forts.erase(structure)
	_figures.erase("bastion:%d" % structure)
	var figure: Node3D = fort["figure"]
	figure.name = "Ruin_%d" % structure
	var parts: Array = fort["parts"] + [figure]
	for node: Node3D in parts:
		_char(node)
		var target_rotation := node.rotation + Vector3(_rng.randf_range(-0.25, 0.25), 0, _rng.randf_range(-0.3, 0.3))
		var target_scale := Vector3(node.scale.x, node.scale.y * 0.45, node.scale.z)
		if instant or not is_inside_tree():
			node.rotation = target_rotation
			node.scale = target_scale
		else:
			var tween := node.create_tween().set_parallel(true)
			tween.tween_property(node, "rotation", target_rotation, 0.6)
			tween.tween_property(node, "scale", target_scale, 0.6).set_ease(Tween.EASE_IN)
			fx.explosion(node.position + Vector3(0, 2.0, 0), 1.6)


# --- Пустота -------------------------------------------------------------------------------

func _build_void(spec: Dictionary) -> void:
	var environment := Environment.new()
	environment.background_mode = Environment.BG_SKY
	environment.sky = SectorMap.space_sky(0.55)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.4, 0.45, 0.6)
	environment.ambient_light_energy = 0.5
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	environment.glow_enabled = not low
	environment.glow_intensity = 0.6
	camera.environment = environment
	var sun := DirectionalLight3D.new()
	sun.name = "Sun"
	sun.light_color = Color(1.0, 0.95, 0.88)
	sun.light_energy = 1.3
	add_child(sun)
	sun.rotation_degrees = Vector3(-30, 135, 0)
	# Миры этой системы висят на фоне — далеко и выше строя, чтобы не заслонять бой.
	var backdrop: Array = spec.get("backdrop", [])
	var places := [Vector3(-110, 30, -260), Vector3(130, 52, -320), Vector3(-210, 70, -360)]
	for index in mini(backdrop.size(), places.size()):
		var world := String(backdrop[index])
		var sphere := MeshInstance3D.new()
		sphere.name = "Backdrop_" + world
		var mesh := SphereMesh.new()
		var radius := 16.0 - index * 4.0
		mesh.radius = radius
		mesh.height = radius * 2.0
		mesh.radial_segments = 48
		mesh.rings = 24
		sphere.mesh = mesh
		sphere.material_override = PlanetLook.material(world)
		sphere.position = places[index]
		sphere.rotation.y = float(PlanetLook.seed_of(world) % 628) / 100.0
		add_child(sphere)
	# Пояс обломков позади строя и по бокам.
	for index in (12 if low else 30):
		var asteroid := _prop("asteroid", Color(0.32, 0.3, 0.29))
		var side := -1.0 if index % 2 == 0 else 1.0
		asteroid.position = Vector3(side * _rng.randf_range(16.0, 60.0), _rng.randf_range(-10.0, 16.0),
			_rng.randf_range(-70.0, -22.0))
		asteroid.scale = Vector3.ONE * _rng.randf_range(0.4, 2.0)
		asteroid.rotation = Vector3(_rng.randf() * TAU, _rng.randf() * TAU, 0)
		asteroid.set_meta("spin", Vector3(_rng.randf_range(-0.2, 0.2), _rng.randf_range(-0.2, 0.2), 0))


# --- Фигуры --------------------------------------------------------------------------------

## Сверить фигуры с тем, что показано: `members` — по сторонам списки
## `{"key", "kind", "class", "routed", "token"}` (ключ `unit:<id>` или `token:<seat>:<id>`).
## Новые фигуры входят (жетоны маршем с тыла, отряды — сверху или из прыжка), пропавшие
## уходят в тыл; с `instant` всё сразу на местах.
func sync(members: Array, instant: bool) -> void:
	var seen := {}
	for side in 2:
		var list: Array = members[side].duplicate()
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
			var la := _level_of(a)
			var lb := _level_of(b)
			if la != lb:
				return la < lb
			return String(a["key"]) < String(b["key"]))
		var slots := _slots(side, list)
		for index in list.size():
			var member: Dictionary = list[index]
			var key := String(member["key"])
			seen[key] = true
			var figure: Node3D = _figures.get(key)
			var fresh := figure == null
			if fresh:
				figure = _make_figure(member, side)
			var rest: Vector3 = slots[index]
			figure.set_meta("rest", rest)
			figure.set_meta("side", side)
			set_routed(key, bool(member.get("routed", false)), not instant and not fresh)
			if fresh and not instant and is_inside_tree() and not low:
				_enter(figure, rest + _routed_offset(figure), bool(member.get("token", false)))
			elif fresh or instant:
				figure.position = rest + _routed_offset(figure)
			else:
				_move(figure, rest)
	for key: String in _figures.keys():
		if key.begins_with("bastion:") or seen.has(key):
			continue
		leave(key, instant)


func _level_of(member: Dictionary) -> int:
	if member.get("token", false):
		return 0
	return int(_levels.get(String(member["kind"]), 1))


## Места строя стороны: колонны по [constant PER_COLUMN], ширина колонны — по самому
## крупному отряду в ней; первая колонна ближе к середине.
func _slots(side: int, list: Array) -> Array:
	var direction := -1.0 if side == 0 else 1.0
	var widths := SHIP_WIDTH if not on_world else GROUND_WIDTH
	var rows := SHIP_ROWS if not on_world else GROUND_ROWS
	var result: Array = []
	var x := FRONT if on_world else FRONT + 1.5
	var column_start := 0
	while column_start < list.size():
		var column := list.slice(column_start, column_start + PER_COLUMN)
		var width := 0.0
		for member: Dictionary in column:
			width = maxf(width, widths[clampi(_level_of(member), 0, 3)])
		for row in column.size():
			var at := Vector3(direction * (x + width / 2.0), 0, rows[row])
			if on_world:
				at.y = terrain.height(at.x, at.z)
			else:
				at.y = 2.5 + (row % 2) * 2.2 + float(column_start / PER_COLUMN) * 0.8
				at.x += direction * (row % 2) * 1.2
			result.append(at)
		x += width
		column_start += PER_COLUMN
	return result


func _make_figure(member: Dictionary, side: int) -> Node3D:
	var key := String(member["key"])
	var kind := String(member["kind"])
	var unit_class := String(member.get("class", "ground"))
	var ship := unit_class == "ship"
	var level := clampi(_level_of(member), 0, 3)
	var color: Color = colors[side]
	var count: int = 1 if ship else SQUAD[level]
	var height: float = SHIP_LENGTHS[level] if ship else GROUND_HEIGHTS[level]
	var models: Array = []
	for index in count:
		var model := Models.unit_model(kind, unit_class, color)
		_normalize(model, height, not ship, 0.0 if ship else GROUND_WIDTH[level] * FIT_IN_COLUMN)
		Models.play_idle(model, _rng.randi())
		models.append(model)
	var footprint: float = (SHIP_WIDTH[level] * 0.45) if ship else GROUND_WIDTH[level] * 0.42
	var figure_height := height if not ship else height * 0.35
	var node_name := "Unit_" + key.get_slice(":", 1)
	if key.begins_with("token:"):
		node_name = "Token_%s_%s" % [key.get_slice(":", 1), key.get_slice(":", 2)]
	var figure := _wrap(node_name, models, footprint, figure_height)
	# Отделение: фигуры треугольником, первая впереди.
	var offsets := [Vector3.ZERO]
	if count == 2:
		offsets = [Vector3(0, 0, -0.45), Vector3(-0.55, 0, 0.5)]
	elif count == 3:
		offsets = [Vector3(0.5, 0, 0), Vector3(-0.45, 0, -0.75), Vector3(-0.45, 0, 0.75)]
	for index in count:
		var model: Node3D = models[index]
		model.position += offsets[index] * (footprint / 1.1)
		model.set_meta("base", model.position)
		model.set_meta("phase", _rng.randf() * TAU)
	figure.rotation.y = -PI / 2.0 if side == 0 else PI / 2.0
	figure.set_meta("kind", "token" if member.get("token", false) else "unit")
	figure.set_meta("key", key)
	figure.set_meta("ship", ship)
	figure.set_meta("height", figure_height)
	figure.set_meta("phase", _rng.randf() * TAU)
	if key.begins_with("unit:"):
		figure.set_meta("id", int(key.get_slice(":", 1)))
	else:
		figure.set_meta("seat", int(key.get_slice(":", 1)))
		figure.set_meta("id", int(key.get_slice(":", 2)))
		_add_token_base(figure, color, footprint)
	_figures_root.add_child(figure)
	_figures[key] = figure
	return figure


## Привести модель к высоте (наземные) или длине (корабли) и поставить на землю.
## Размер модели — подсказка `Anchor_Scale` или габариты ([method Models.size_for_fit]).
## `max_length` (если больше нуля) — предел длины в плане: длинная машина, чья подсказка
## задаёт высоту, не вылезает из своей колонны строя.
static func _normalize(model: Node3D, size: float, ground: bool, max_length := 0.0) -> void:
	var box := Models.measure(model)
	var measured := Models.size_for_fit(model, not ground)
	var factor := size / maxf(measured, 0.01)
	if max_length > 0.0:
		factor = minf(factor, max_length / maxf(maxf(box.size.x, box.size.z), 0.01))
	model.scale = Vector3.ONE * factor
	model.position = Vector3(0, -box.position.y * factor if ground else 0.0, 0)


## Обёртка фигуры арены: модели `Member_<n>`, кольцо `Highlight`, точки привязки.
func _wrap(node_name: String, models: Array, footprint: float, height: float) -> Node3D:
	var figure := Node3D.new()
	figure.name = node_name
	for index in models.size():
		var model: Node3D = models[index]
		model.name = "Member_%d" % index
		figure.add_child(model)
	var ring := MeshInstance3D.new()
	ring.name = "Highlight"
	var torus := TorusMesh.new()
	torus.inner_radius = footprint * 0.92
	torus.outer_radius = footprint
	torus.rings = 32
	torus.ring_segments = 4
	ring.mesh = torus
	ring.position.y = 0.08
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = SectorMap.HIGHLIGHT_COLOR
	material.no_depth_test = true
	material.render_priority = 2
	ring.material_override = material
	ring.visible = false
	figure.add_child(ring)
	var center := Marker3D.new()
	center.name = "Anchor_Center"
	center.position.y = height * 0.5
	figure.add_child(center)
	var top := Marker3D.new()
	top.name = "Anchor_Top"
	top.position.y = height + 0.4
	figure.add_child(top)
	figure.set_meta("footprint", footprint)
	return figure


## Жетон подкрепления отличается от отряда подставкой цвета стороны: моделью жетона
## `tokens/asset_reinforcement` или диском.
func _add_token_base(figure: Node3D, color: Color, footprint: float) -> void:
	var disc := Tokens.asset("reinforcement", footprint * 1.8, color)
	disc.name = "TokenBase"
	figure.add_child(disc)


## Вход новой фигуры: жетоны маршем с тыла, корабли — выходом из прыжка, отряды —
## высадкой сверху.
func _enter(figure: Node3D, rest: Vector3, token: bool) -> void:
	var side := int(figure.get_meta("side"))
	var direction := -1.0 if side == 0 else 1.0
	var ship: bool = figure.get_meta("ship")
	var start := rest
	if token or ship:
		start = rest + Vector3(direction * (18.0 if ship else 12.0), 0, 0)
	else:
		start = rest + Vector3(0, 14.0, 0)
	figure.position = start
	var tween := _tween(figure)
	tween.tween_property(figure, "position", rest, 0.9 if token else 0.6) \
		.set_trans(Tween.TRANS_SINE if token else Tween.TRANS_QUAD).set_ease(Tween.EASE_OUT if ship else Tween.EASE_IN_OUT)
	if not token and not ship:
		tween.tween_callback(func() -> void:
			fx.puff(rest, Color(0.4, 0.36, 0.3, 0.7), 2.0, 0.5, 0.8)
			fx.shockwave(rest, 2.2, Color(1, 0.9, 0.7, 0.8), 0.4))
	if ship:
		fx.beam(start + Vector3(direction * 6.0, 0, 0), start, colors[side].lightened(0.5), 2.0)


func _move(figure: Node3D, rest: Vector3) -> void:
	if figure.position.distance_to(rest) < 0.05 and not figure.get_meta("routed", false):
		return
	var target := rest + _routed_offset(figure)
	if not is_inside_tree() or low:
		figure.position = target
		return
	var tween := _tween(figure)
	tween.tween_property(figure, "position", target, 0.4).set_trans(Tween.TRANS_SINE)


## Твин движения фигуры: пока он идёт, покачивание корабля не мешает.
func _tween(figure: Node3D) -> Tween:
	var serial := int(figure.get_meta("tweening", 0)) + 1
	figure.set_meta("tweening", serial)
	var tween := figure.create_tween()
	tween.finished.connect(func() -> void:
		if is_instance_valid(figure) and int(figure.get_meta("tweening", 0)) == serial:
			figure.set_meta("tweening", 0))
	return tween


func _routed_offset(figure: Node3D) -> Vector3:
	if not figure.get_meta("routed", false):
		return Vector3.ZERO
	var side := int(figure.get_meta("side", 0))
	var direction := -1.0 if side == 0 else 1.0
	return Vector3(direction * 1.4, 0, 0) if not figure.get_meta("ship") else Vector3(direction * 2.5, -0.8, 0)


## Дрогнул или снова в строю: фигуры отходят назад и оседают (корабль кренится
## и проседает), полупрозрачны; при сборе встают и возвращаются.
func set_routed(key: String, routed: bool, animate := true) -> void:
	var figure: Node3D = _figures.get(key)
	if figure == null or key.begins_with("bastion:"):
		return
	var was: bool = figure.get_meta("routed", false)
	figure.set_meta("routed", routed)
	var ship: bool = figure.get_meta("ship")
	var rest: Vector3 = figure.get_meta("rest", figure.position)
	var target := rest + _routed_offset(figure)
	var tilt := Vector3.ZERO
	if routed:
		tilt = Vector3(0, 0, deg_to_rad(35.0)) if ship else Vector3(deg_to_rad(-55.0), 0, 0)
	var members := _members(figure)
	if was == routed:
		return
	# Своя анимация бегства заменяет наклон; при сборе снова идёт ожидание.
	var tilts: Array = []
	for model: Node3D in members:
		var animated := Models.play_once(model, "rout") if routed else false
		if not routed:
			Models.resume_idle(model)
		tilts.append(Vector3.ZERO if animated else tilt)
	if not animate or not is_inside_tree() or low:
		figure.position = target
		for index in members.size():
			var model: Node3D = members[index]
			model.rotation = tilts[index]
			_set_dim(model, routed)
		return
	var tween := _tween(figure).set_parallel(true)
	tween.tween_property(figure, "position", target, 0.5).set_trans(Tween.TRANS_SINE)
	for index in members.size():
		var model: Node3D = members[index]
		tween.tween_property(model, "rotation", tilts[index], 0.45).set_trans(Tween.TRANS_BACK)
		_set_dim(model, routed)
	var at := figure.position + Vector3(0, float(figure.get_meta("height")) * 0.6, 0)
	if routed:
		fx.puff(at, Color(0.3, 0.3, 0.32, 0.7), 1.6, 1.0, 1.0)
		fx.float_text(at + Vector3(0, 1.0, 0), "↯", Color(1.0, 0.7, 0.4))
	else:
		fx.pillar(figure.position, float(figure.get_meta("height")) * 2.0 + 2.0, Color(1.0, 0.9, 0.5, 0.6))
		fx.shockwave(figure.position, float(figure.get_meta("footprint")) * 2.0, Color(1.0, 0.9, 0.5), 0.5)


func _members(figure: Node3D) -> Array:
	var result: Array = []
	for child in figure.get_children():
		if child.name.begins_with("Member_"):
			result.append(child)
	return result


func _set_dim(model: Node3D, dim: bool) -> void:
	for node in model.find_children("*", "MeshInstance3D", true, false):
		(node as GeometryInstance3D).transparency = 0.4 if dim else 0.0


## Попадание по участнику боя: вспышки на нём, встряска и «−N».
func hit(key: String, damage: int, instant := false) -> void:
	var figure: Node3D = _figures.get(key)
	if figure == null or instant:
		return
	var height := float(figure.get_meta("height"))
	var center := figure.position + Vector3(0, height * 0.5, 0)
	for index in 3:
		var offset := Vector3(_rng.randf_range(-1, 1), _rng.randf_range(-0.3, 0.5), _rng.randf_range(-1, 1)) \
			* float(figure.get_meta("footprint"))
		fx.impact(center + offset, Color(1.0, 0.55, 0.3), on_world)
	fx.float_text(figure.position + Vector3(0, height + 1.0, 0), "−%d" % damage, Color(1.0, 0.45, 0.35))
	if not low and is_inside_tree():
		var base := figure.position
		var tween := _tween(figure)
		for step in 3:
			tween.tween_property(figure, "position", base + Vector3(_rng.randf_range(-0.15, 0.15), 0, _rng.randf_range(-0.15, 0.15)), 0.04)
		tween.tween_property(figure, "position", base, 0.05)


## Отряд или жетон уничтожен: взрыв, на месте остаётся остов (на земле — с воронкой,
## в космосе — дрейфующие обломки).
func destroy(key: String, instant := false) -> void:
	var figure: Node3D = _figures.get(key)
	if figure == null:
		return
	_figures.erase(key)
	_wreck_count += 1
	figure.name = "Wreck_%d" % _wreck_count
	figure.set_meta("wreck", true)
	(figure.get_node("Highlight") as Node3D).visible = false
	var ship: bool = figure.get_meta("ship")
	var height := float(figure.get_meta("height"))
	if not instant:
		fx.explosion(figure.position + Vector3(0, height * 0.4, 0), clampf(height * 0.6, 0.8, 3.0), not ship)
	for model: Node3D in _members(figure):
		_char(model)
		_set_dim(model, false)
		# Своя анимация гибели заменяет опрокидывание остова.
		if Models.play_once(model, "death"):
			continue
		Models.stop_animation(model)
		model.rotation = Vector3(_rng.randf_range(-0.5, 0.5), _rng.randf() * TAU, _rng.randf_range(0.6, 1.4)) \
			if not ship else Vector3(_rng.randf_range(-0.8, 0.8), 0, _rng.randf_range(-1.2, 1.2))
		model.scale *= Vector3(1.0, 0.6, 1.0) if not ship else Vector3.ONE * 0.85
	if not ship and on_world:
		var crater := MeshInstance3D.new()
		crater.name = "Crater"
		var disc := CylinderMesh.new()
		disc.top_radius = float(figure.get_meta("footprint")) * 1.1
		disc.bottom_radius = disc.top_radius
		disc.height = 0.03
		crater.mesh = disc
		crater.material_override = ArenaFx.smoke_material(Color(0.06, 0.05, 0.05, 0.85))
		crater.position.y = 0.04
		figure.add_child(crater)
	if ship:
		figure.set_meta("drift", Vector3(_rng.randf_range(-0.4, 0.4), -0.25, _rng.randf_range(-0.6, -0.2)))


## Обгоревший остов: все сетки темнеют.
func _char(root: Node) -> void:
	var dark := ArenaProps._mat(Color(0.07, 0.065, 0.06), 1.0)
	for node in root.find_children("*", "MeshInstance3D", true, false):
		var mesh_instance := node as MeshInstance3D
		if mesh_instance.name == "Highlight":
			continue
		mesh_instance.material_override = dark
	if root is MeshInstance3D:
		(root as MeshInstance3D).material_override = dark


## Фигура уходит с арены (отступление, вывод из боя, ушла из вида): бежит в тыл и тает.
func leave(key: String, instant := false) -> void:
	var figure: Node3D = _figures.get(key)
	if figure == null:
		return
	_figures.erase(key)
	if instant or not is_inside_tree() or low:
		figure.queue_free()
		return
	var side := int(figure.get_meta("side", 0))
	var direction := -1.0 if side == 0 else 1.0
	var tween := figure.create_tween().set_parallel(true)
	tween.tween_property(figure, "position", figure.position + Vector3(direction * 20.0, 0, -4.0), 1.2) \
		.set_ease(Tween.EASE_IN)
	for model: Node3D in _members(figure):
		_set_dim(model, true)
	tween.chain().tween_callback(figure.queue_free)


func figure(key: String) -> Node3D:
	return _figures.get(key)


func figure_keys() -> Array:
	return _figures.keys()


## Удар способности карты: волна по строю стороны.
func cue_side(side: int, color: Color) -> void:
	if side < 0 or not is_inside_tree():
		return
	var direction := -1.0 if side == 0 else 1.0
	var center := Vector3(direction * (FRONT + 4.0), 0.2 if on_world else 3.0, -3.0)
	fx.shockwave(center, 9.0, color.lightened(0.4), 0.8)
	for key: String in _figures:
		var figure: Node3D = _figures[key]
		if int(figure.get_meta("side", -1)) == side and not figure.get_meta("routed", false):
			fx.pillar(figure.position, float(figure.get_meta("height")) + 2.0, Color(color.lightened(0.5), 0.5), 0.5)


## Шквал огня на короткое время (раунд исполнения, подсчёт урона).
func volley(seconds := 1.2) -> void:
	_fire_boost = maxf(_fire_boost, seconds)


# --- Подсветка и мышь ----------------------------------------------------------------------

## Подсветить фигуры по ссылкам карты: `{"units": [...], "structures": [...]}`.
func highlight(refs: Dictionary, color: Color) -> void:
	for unit: int in refs.get("units", []):
		_show_ring("unit:%d" % unit, color)
	for structure: int in refs.get("structures", []):
		_show_ring("bastion:%d" % structure, color)


func highlight_tokens(list: Array, color: Color) -> void:
	for item: Array in list:
		_show_ring("token:%d:%d" % [int(item[0]), int(item[1])], color)


func _show_ring(key: String, color: Color) -> void:
	var figure: Node3D = _figures.get(key)
	if figure == null:
		return
	var ring := figure.get_node("Highlight") as MeshInstance3D
	(ring.material_override as StandardMaterial3D).albedo_color = color
	ring.visible = true
	if not _highlight_keys.has(key):
		_highlight_keys.append(key)


## Снять подсветку отрядов и бастиона (`tokens = true` — и жетонов).
func clear_highlight(tokens := false) -> void:
	for key: String in _highlight_keys.duplicate():
		if key.begins_with("token:") != tokens:
			continue
		var figure: Node3D = _figures.get(key)
		if figure != null:
			(figure.get_node("Highlight") as Node3D).visible = false
		_highlight_keys.erase(key)


func is_highlighted(key: String) -> bool:
	var figure: Node3D = _figures.get(key)
	return figure != null and (figure.get_node("Highlight") as Node3D).visible


## Что под точкой экрана: кубик, жетон подкрепления, отряд или бастион.
func pick(point: Vector2) -> Dictionary:
	if camera == null:
		return {}
	var die := tray.die_at(point, camera, 30.0)
	if not die.is_empty():
		return {"type": "die", "side": int(die["side"]), "index": int(die["index"]), "face": die["face"]}
	var best := {}
	var best_distance := INF
	for key: String in _figures:
		var figure: Node3D = _figures[key]
		if not figure.is_visible_in_tree():
			continue
		var anchor := (figure.get_node("Anchor_Center") as Node3D).global_position
		if camera.is_position_behind(anchor):
			continue
		var screen := camera.unproject_position(anchor)
		var edge := camera.unproject_position(anchor + camera.global_transform.basis.x * float(figure.get_meta("footprint")))
		var radius := maxf(screen.distance_to(edge) * 1.1, 16.0)
		var distance := point.distance_to(screen)
		if distance < radius and distance < best_distance:
			best_distance = distance
			best = _target_of(figure)
	return best


func _target_of(figure: Node3D) -> Dictionary:
	match String(figure.get_meta("kind")):
		"unit":
			return {"type": "unit", "id": int(figure.get_meta("id"))}
		"token":
			return {"type": "token", "seat": int(figure.get_meta("seat")), "id": int(figure.get_meta("id"))}
		"bastion":
			return {"type": "structure", "id": int(figure.get_meta("id"))}
	return {}


## Точка экрана над фигурой (для тестов и подсказок).
func screen_point(key: String) -> Vector2:
	var figure: Node3D = _figures.get(key)
	if figure == null or camera == null:
		return Vector2(-1, -1)
	return camera.unproject_position((figure.get_node("Anchor_Center") as Node3D).global_position)


func _unhandled_input(event: InputEvent) -> void:
	if not is_visible_in_tree() or camera == null or not camera.current:
		return
	if event is InputEventMouseButton:
		var button := event as InputEventMouseButton
		match button.button_index:
			MOUSE_BUTTON_RIGHT:
				_dragging = button.pressed
			MOUSE_BUTTON_WHEEL_UP:
				_zoom = clampf(_zoom * 0.92, 0.7, 1.25)
			MOUSE_BUTTON_WHEEL_DOWN:
				_zoom = clampf(_zoom / 0.92, 0.7, 1.25)
	elif event is InputEventMouseMotion and _dragging:
		var motion := (event as InputEventMouseMotion).relative
		_orbit_target.x = clampf(_orbit_target.x - motion.x * 0.004, -0.7, 0.7)
		_orbit_target.y = clampf(_orbit_target.y - motion.y * 0.003, -0.25, 0.35)


# --- Жизнь арены ---------------------------------------------------------------------------

func _process(delta: float) -> void:
	_time += delta
	_orbit = _orbit.lerp(_orbit_target, 1.0 - exp(-6.0 * delta))
	_place_camera()
	if low:
		return
	for key: String in _figures:
		_idle(_figures[key], delta)
	for child in _figures_root.get_children():
		if child.has_meta("drift"):
			var node := child as Node3D
			node.position += (node.get_meta("drift") as Vector3) * delta
			node.rotation.z += delta * 0.15
	for child in _props_root.get_children():
		if child.has_meta("spin"):
			(child as Node3D).rotation += (child.get_meta("spin") as Vector3) * delta
		elif child.has_meta("smoke") and _rng.randf() < delta * 1.2:
			fx.puff((child as Node3D).position + Vector3(_rng.randf_range(-3, 5), 10.0, -2.5),
				Color(0.25, 0.24, 0.24, 0.5), 3.0, 4.0, 3.0)
	_fire(delta)


## Покачивание: пехота «дышит», корабли дрейфуют, машины чуть пружинят.
func _idle(figure: Node3D, _delta: float) -> void:
	var phase := float(figure.get_meta("phase", 0.0))
	if figure.get_meta("ship", false):
		var rest: Vector3 = figure.get_meta("rest", figure.position) + _routed_offset(figure)
		if int(figure.get_meta("tweening", 0)) != 0:
			return
		figure.position = figure.position.lerp(rest + Vector3(sin(_time * 0.3 + phase) * 0.35,
			sin(_time * 0.5 + phase) * 0.3, cos(_time * 0.37 + phase) * 0.3), 0.05)
		return
	for model: Node3D in _members(figure):
		if model.has_meta("animated"):
			continue
		var base: Vector3 = model.get_meta("base", Vector3.ZERO)
		var model_phase := float(model.get_meta("phase", 0.0))
		var bob := sin(_time * 2.4 + model_phase) * 0.025 * float(figure.get_meta("height"))
		model.position = model.position.lerp(base + Vector3(0, bob, 0), 0.3)


## Непрерывная перестрелка: случайный стрелок одной стороны бьёт по случайной фигуре
## другой; часть выстрелов уходит мимо в землю. Шквал — чаще.
func _fire(delta: float) -> void:
	if ceasefire:
		return
	_fire_boost = maxf(_fire_boost - delta, 0.0)
	_fire_timer -= delta * (3.0 if _fire_boost > 0.0 else 1.0)
	if _fire_timer > 0.0:
		return
	_fire_timer = _rng.randf_range(0.08, 0.22)
	var sides: Array = [[], []]
	for key: String in _figures:
		var figure: Node3D = _figures[key]
		var side := int(figure.get_meta("side", -1))
		if side >= 0 and not figure.get_meta("routed", false):
			sides[side].append(figure)
	var shooter_side := _rng.randi() % 2
	if sides[shooter_side].is_empty():
		shooter_side = 1 - shooter_side
	if sides[shooter_side].is_empty():
		return
	var shooter: Node3D = sides[shooter_side][_rng.randi() % sides[shooter_side].size()]
	var targets: Array = sides[1 - shooter_side]
	var direction := 1.0 if shooter_side == 0 else -1.0
	var height := float(shooter.get_meta("height"))
	var members := _members(shooter)
	var from := shooter.position + Vector3(direction * float(shooter.get_meta("footprint")) * 0.6, height * 0.62, 0)
	if not members.is_empty() and String(shooter.get_meta("kind")) != "bastion":
		var member: Node3D = members[_rng.randi() % members.size()]
		from = shooter.to_global(member.position) + Vector3(direction * 0.45, height * 0.6, 0)
		_recoil(member, direction)
	var to: Vector3
	if targets.is_empty() or _rng.randf() < 0.3:
		to = Vector3(direction * _rng.randf_range(2.0, 12.0), 0, _rng.randf_range(-9.0, 2.0))
		to.y = terrain.height(to.x, to.z) if on_world else _rng.randf_range(0.0, 6.0)
	else:
		var target: Node3D = targets[_rng.randi() % targets.size()]
		var footprint := float(target.get_meta("footprint"))
		to = target.position + Vector3(_rng.randf_range(-footprint, footprint),
			float(target.get_meta("height")) * _rng.randf_range(0.1, 0.8), _rng.randf_range(-footprint, footprint))
	var color: Color = (colors[shooter_side] as Color).lerp(Color(1.0, 0.85, 0.5), 0.55)
	fx.muzzle(from, color, 0.3 + height * 0.06)
	if not on_world and height > 2.0 and _rng.randf() < 0.35:
		fx.beam(from, to, (colors[shooter_side] as Color).lightened(0.4), 1.4)
	else:
		fx.tracer(from, to, color, on_world, 55.0 if on_world else 80.0)


## Отдача: фигура смотрит вдоль −Z обёртки, толчок — назад по +Z; покачивание вернёт её.
## У модели со своей анимацией атаки вместо толчка играет `attack`.
func _recoil(member: Node3D, _direction: float) -> void:
	if Models.play_once(member, "attack", false):
		return
	if member.has_meta("animated"):
		return
	var base: Vector3 = member.get_meta("base", member.position)
	member.position = base + Vector3(0, 0, 0.14)
