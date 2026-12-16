class_name Models
extends RefCounted
## Модели отрядов и построек: заглушки из примитивов или готовые модели glTF.
##
## Соглашение (подробно в `docs/client.md`, «Модели и точки привязки» и «Файлы художника»):
## - модель вида `kind` ищется в `res://assets/models/units/<kind>.glb` (или `.gltf`,
##   `.tscn`), постройка — в `structures/<faction>/<kind>`, затем в `structures/<kind>`;
##   если файла нет, строится заглушка ([Assets] ищет файлы);
## - начало координат модели — центр основания, ось +Y вверх, нос смотрит в −Z, масштаб
##   в метрах карты (наземный отряд около 0,6, корабль около 1,2); узел `Anchor_Scale`
##   задаёт номинальный размер (см. [method nominal_size]);
## - материалы `faction*` получают цвет фракции (`faction_dark*`, `faction_light*` — его
##   оттенки), `glow*` — насыщенное свечение фракции, остальные остаются как есть
##   ([method paint]);
## - анимации `idle` (по кругу), `attack`, `rout`, `death` в `AnimationPlayer` модели
##   проигрываются, если они есть ([method play_idle], [method play_once]);
## - точки привязки `Anchor_Top` (над моделью: подписи, значки) и `Anchor_Center` (центр:
##   попадания, выделение) можно положить в модель; если их нет, берутся из таблицы ниже.
##
## Код карты работает только с обёрткой `Unit_<id>` / `Structure_<id>` и её узлами
## `Model`, `Anchor_Top`, `Anchor_Center`, `Highlight`, поэтому замена заглушки на модель
## кода не требует.

const UNIT_DIR := "res://assets/models/units/"
const STRUCTURE_DIR := "res://assets/models/structures/"
const EXTENSIONS := ["glb", "gltf", "tscn"]
## Узел-подсказка масштаба: его локальная Y — номинальная высота (наземные) или длина
## вдоль Z (корабли).
const SCALE_ANCHOR := "Anchor_Scale"
## Номинальный размер на карте по уровню отряда, если модель дала подсказку масштаба:
## высота наземных и длина кораблей (метры карты, см. `docs/art.md`).
const BOARD_HEIGHTS := [0.55, 0.75, 0.75, 1.35]
const BOARD_SHIP_LENGTHS := [0.95, 0.95, 1.5, 1.5]
## Наибольшая длина наземной модели в плане на карте.
const BOARD_GROUND_LENGTH := 1.0
## Доля длины в плане, которая считается «высотой» низкой длинной машины без подсказки.
const LONG_MACHINE_BLEND := 0.75
## Имена анимаций, которые проигрывает игра.
const ANIMATIONS := ["idle", "attack", "rout", "death"]
## Оттенки цвета фракции: `faction_dark*` и `faction_light*`.
const SHADE_DARK := 0.35
const SHADE_LIGHT := 0.35
## Насыщенность свечения не ниже этой: свет фракции не уходит в белый.
const GLOW_SATURATION := 0.75
## Сила свечения, если материал её не задал.
const GLOW_ENERGY := 2.5

## Заглушки отрядов: части из примитивов. Каждая часть: форма, размер, положение, поворот
## в градусах, материал (`faction`, `trim`, `glow`). Высота верхней точки — `top`.
const UNIT_SHAPES := {
	# Стражи: высокие, угловатые, с «фонарями».
	"watcher": {"top": 0.6, "parts": [
		["capsule", Vector3(0.14, 0.5, 0.14), Vector3(0, 0.25, 0), Vector3.ZERO, "faction"],
		["sphere", Vector3(0.09, 0.09, 0.09), Vector3(0, 0.52, -0.06), Vector3.ZERO, "glow"],
	]},
	"plated_guard": {"top": 0.72, "parts": [
		["box", Vector3(0.36, 0.55, 0.26), Vector3(0, 0.28, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.2, 0.16, 0.2), Vector3(0, 0.63, 0), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.07, 0.07, 0.07), Vector3(0, 0.63, -0.1), Vector3.ZERO, "glow"],
	]},
	"siege_ark": {"top": 0.75, "parts": [
		["box", Vector3(0.6, 0.35, 0.85), Vector3(0, 0.2, 0), Vector3.ZERO, "faction"],
		["cylinder", Vector3(0.18, 0.3, 0.18), Vector3(0, 0.52, 0.05), Vector3.ZERO, "trim"],
		["cylinder", Vector3(0.05, 0.5, 0.05), Vector3(0, 0.55, -0.3), Vector3(90, 0, 0), "trim"],
	]},
	"lantern_colossus": {"top": 1.25, "parts": [
		["cylinder", Vector3(0.22, 0.9, 0.22), Vector3(0, 0.45, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.6, 0.14, 0.24), Vector3(0, 0.85, 0), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.17, 0.17, 0.17), Vector3(0, 1.08, 0), Vector3.ZERO, "glow"],
	]},
	"lantern_frigate": {"top": 0.4, "parts": [
		["prism", Vector3(0.36, 0.9, 0.2), Vector3(0, 0.2, 0), Vector3(-90, 0, 0), "faction"],
		["sphere", Vector3(0.08, 0.08, 0.08), Vector3(0, 0.32, 0.2), Vector3.ZERO, "glow"],
	]},
	"beacon_ship": {"top": 0.9, "parts": [
		["box", Vector3(0.4, 0.25, 1.4), Vector3(0, 0.18, 0), Vector3.ZERO, "faction"],
		["cylinder", Vector3(0.1, 0.6, 0.1), Vector3(0, 0.55, 0.3), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.12, 0.12, 0.12), Vector3(0, 0.88, 0.3), Vector3.ZERO, "glow"],
	]},
	# Хор: округлые, «живые» формы, кольца-резонаторы.
	"novice": {"top": 0.45, "parts": [
		["cone", Vector3(0.18, 0.38, 0.18), Vector3(0, 0.19, 0), Vector3.ZERO, "faction"],
		["sphere", Vector3(0.1, 0.1, 0.1), Vector3(0, 0.42, 0), Vector3.ZERO, "trim"],
	]},
	"blade_cantor": {"top": 0.75, "parts": [
		["cone", Vector3(0.2, 0.55, 0.2), Vector3(0, 0.28, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.04, 0.5, 0.04), Vector3(0.2, 0.4, 0), Vector3(0, 0, 20), "trim"],
		["sphere", Vector3(0.11, 0.11, 0.11), Vector3(0, 0.64, 0), Vector3.ZERO, "trim"],
	]},
	"bone_reaper": {"top": 0.8, "parts": [
		["capsule", Vector3(0.22, 0.8, 0.22), Vector3(0, 0.3, 0), Vector3(90, 0, 0), "faction"],
		["torus", Vector3(0.3, 0.06, 0.3), Vector3(0, 0.55, 0), Vector3(90, 0, 0), "trim"],
		["cone", Vector3(0.06, 0.3, 0.06), Vector3(0, 0.6, -0.3), Vector3(-60, 0, 0), "trim"],
	]},
	"rift_voice": {"top": 1.3, "parts": [
		["cone", Vector3(0.32, 1.0, 0.32), Vector3(0, 0.5, 0), Vector3.ZERO, "faction"],
		["torus", Vector3(0.42, 0.07, 0.42), Vector3(0, 0.95, 0), Vector3.ZERO, "glow"],
		["sphere", Vector3(0.14, 0.14, 0.14), Vector3(0, 1.15, 0), Vector3.ZERO, "trim"],
	]},
	"herald_corvette": {"top": 0.45, "parts": [
		["capsule", Vector3(0.16, 0.8, 0.16), Vector3(0, 0.2, 0), Vector3(90, 0, 0), "faction"],
		["torus", Vector3(0.2, 0.04, 0.2), Vector3(0, 0.2, 0.25), Vector3(90, 0, 0), "glow"],
	]},
	"cathedral_cruiser": {"top": 1.0, "parts": [
		["box", Vector3(0.5, 0.3, 1.5), Vector3(0, 0.2, 0), Vector3.ZERO, "faction"],
		["cone", Vector3(0.1, 0.6, 0.1), Vector3(0, 0.6, -0.4), Vector3.ZERO, "trim"],
		["cone", Vector3(0.12, 0.75, 0.12), Vector3(0, 0.65, 0.05), Vector3.ZERO, "trim"],
		["cone", Vector3(0.1, 0.6, 0.1), Vector3(0, 0.6, 0.5), Vector3.ZERO, "trim"],
	]},
	# Вид без своей заглушки: по классу и уровню (пехота, тяжёлая пехота, машина, шагоход;
	# лёгкий и тяжёлый корабль).
	"_ground": {"top": 0.55, "parts": [
		["capsule", Vector3(0.18, 0.5, 0.18), Vector3(0, 0.25, 0), Vector3.ZERO, "faction"],
	]},
	"_ground_0": {"top": 0.5, "parts": [
		["capsule", Vector3(0.11, 0.36, 0.11), Vector3(0, 0.2, 0), Vector3.ZERO, "faction"],
		["sphere", Vector3(0.075, 0.075, 0.075), Vector3(0, 0.44, 0), Vector3.ZERO, "trim"],
		["box", Vector3(0.04, 0.04, 0.3), Vector3(0.1, 0.27, -0.1), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.03, 0.03, 0.03), Vector3(0, 0.45, -0.07), Vector3.ZERO, "glow"],
	]},
	"_ground_1": {"top": 0.62, "parts": [
		["box", Vector3(0.3, 0.34, 0.2), Vector3(0, 0.33, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.22, 0.18, 0.16), Vector3(0, 0.08, 0), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.08, 0.08, 0.08), Vector3(0, 0.56, 0), Vector3.ZERO, "trim"],
		["box", Vector3(0.12, 0.1, 0.14), Vector3(0.2, 0.47, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.12, 0.1, 0.14), Vector3(-0.2, 0.47, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.06, 0.06, 0.38), Vector3(0.16, 0.34, -0.14), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.035, 0.035, 0.035), Vector3(0, 0.57, -0.07), Vector3.ZERO, "glow"],
	]},
	"_ground_2": {"top": 0.5, "parts": [
		["box", Vector3(0.5, 0.2, 0.8), Vector3(0, 0.18, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.14, 0.16, 0.86), Vector3(0.3, 0.09, 0), Vector3.ZERO, "trim"],
		["box", Vector3(0.14, 0.16, 0.86), Vector3(-0.3, 0.09, 0), Vector3.ZERO, "trim"],
		["cylinder", Vector3(0.17, 0.14, 0.17), Vector3(0, 0.35, 0.05), Vector3.ZERO, "faction"],
		["cylinder", Vector3(0.04, 0.5, 0.04), Vector3(0, 0.36, -0.28), Vector3(90, 0, 0), "trim"],
		["sphere", Vector3(0.04, 0.04, 0.04), Vector3(0, 0.44, 0.05), Vector3.ZERO, "glow"],
	]},
	"_ground_3": {"top": 1.1, "parts": [
		["cylinder", Vector3(0.07, 0.6, 0.07), Vector3(0.16, 0.3, 0.05), Vector3(8, 0, 0), "trim"],
		["cylinder", Vector3(0.07, 0.6, 0.07), Vector3(-0.16, 0.3, -0.05), Vector3(-8, 0, 0), "trim"],
		["box", Vector3(0.5, 0.32, 0.36), Vector3(0, 0.75, 0), Vector3.ZERO, "faction"],
		["sphere", Vector3(0.12, 0.1, 0.12), Vector3(0, 0.95, -0.08), Vector3.ZERO, "trim"],
		["box", Vector3(0.1, 0.1, 0.45), Vector3(0.32, 0.72, -0.16), Vector3.ZERO, "trim"],
		["box", Vector3(0.1, 0.1, 0.45), Vector3(-0.32, 0.72, -0.16), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.05, 0.05, 0.05), Vector3(0, 0.96, -0.19), Vector3.ZERO, "glow"],
	]},
	"_ship": {"top": 0.4, "parts": [
		["prism", Vector3(0.4, 1.0, 0.22), Vector3(0, 0.2, 0), Vector3(-90, 0, 0), "faction"],
	]},
	"_ship_0": {"top": 0.35, "parts": [
		["prism", Vector3(0.36, 0.9, 0.16), Vector3(0, 0.2, 0), Vector3(-90, 0, 0), "faction"],
		["box", Vector3(0.5, 0.04, 0.22), Vector3(0, 0.18, 0.18), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.06, 0.06, 0.06), Vector3(0, 0.2, 0.46), Vector3.ZERO, "glow"],
	]},
	"_ship_2": {"top": 0.6, "parts": [
		["box", Vector3(0.36, 0.22, 1.3), Vector3(0, 0.2, 0), Vector3.ZERO, "faction"],
		["prism", Vector3(0.36, 0.4, 0.22), Vector3(0, 0.2, -0.85), Vector3(-90, 0, 0), "faction"],
		["box", Vector3(0.16, 0.22, 0.3), Vector3(0, 0.4, 0.3), Vector3.ZERO, "trim"],
		["box", Vector3(0.12, 0.12, 0.9), Vector3(0.28, 0.16, 0.1), Vector3.ZERO, "trim"],
		["box", Vector3(0.12, 0.12, 0.9), Vector3(-0.28, 0.16, 0.1), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.08, 0.08, 0.08), Vector3(0.12, 0.2, 0.66), Vector3.ZERO, "glow"],
		["sphere", Vector3(0.08, 0.08, 0.08), Vector3(-0.12, 0.2, 0.66), Vector3.ZERO, "glow"],
	]},
}

const STRUCTURE_SHAPES := {
	"bastion": {"top": 0.6, "parts": [
		["cylinder", Vector3(0.28, 0.45, 0.28), Vector3(0, 0.22, 0), Vector3.ZERO, "trim"],
		["box", Vector3(0.12, 0.14, 0.12), Vector3(0.18, 0.5, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.12, 0.14, 0.12), Vector3(-0.18, 0.5, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.12, 0.14, 0.12), Vector3(0, 0.5, 0.18), Vector3.ZERO, "faction"],
		["box", Vector3(0.12, 0.14, 0.12), Vector3(0, 0.5, -0.18), Vector3.ZERO, "faction"],
	]},
	"city": {"top": 0.6, "parts": [
		["box", Vector3(0.18, 0.5, 0.18), Vector3(0, 0.25, 0), Vector3.ZERO, "faction"],
		["box", Vector3(0.16, 0.32, 0.16), Vector3(0.2, 0.16, 0.08), Vector3.ZERO, "trim"],
		["box", Vector3(0.14, 0.24, 0.14), Vector3(-0.16, 0.12, -0.12), Vector3.ZERO, "trim"],
		["sphere", Vector3(0.05, 0.05, 0.05), Vector3(0, 0.54, 0), Vector3.ZERO, "glow"],
	]},
	"factory": {"top": 0.65, "parts": [
		["box", Vector3(0.45, 0.24, 0.3), Vector3(0, 0.12, 0), Vector3.ZERO, "faction"],
		["cylinder", Vector3(0.06, 0.45, 0.06), Vector3(0.14, 0.4, 0.05), Vector3.ZERO, "trim"],
		["cylinder", Vector3(0.06, 0.35, 0.06), Vector3(-0.06, 0.35, 0.05), Vector3.ZERO, "trim"],
	]},
}

static var _trim: StandardMaterial3D
## Уровни видов отрядов из данных игры: по ним вид без своей заглушки получает общую
## заглушку своего уровня, а модель с подсказкой масштаба — свой размер на карте.
## Заполняет [method set_levels].
static var levels: Dictionary = {}
## Классы видов отрядов (`ground`, `ship`) из данных игры.
static var classes: Dictionary = {}


## Запомнить уровни и классы отрядов из `StarsSession.content()`.
static func set_levels(content: Dictionary) -> void:
	for faction: Dictionary in content.get("factions", []):
		for unit: Dictionary in faction.get("unit", []):
			levels[String(unit["id"])] = int(unit.get("level", 1))
			classes[String(unit["id"])] = String(unit.get("class", "ground"))


## Заглушка вида: своя, иначе общая по классу и уровню.
static func _spec(kind: String, unit_class: String) -> Dictionary:
	if UNIT_SHAPES.has(kind):
		return UNIT_SHAPES[kind]
	var ship := unit_class == "ship"
	var level := int(levels.get(kind, -1))
	if level >= 0:
		var key := ("_ship_%d" % (0 if level < 2 else 2)) if ship else "_ground_%d" % clampi(level, 0, 3)
		return UNIT_SHAPES[key]
	return UNIT_SHAPES["_ship" if ship else "_ground"]


## Обёртка отряда: `Unit_<id>` с моделью, точками привязки и кольцом выделения.
static func unit(id: int, kind: String, unit_class: String, color: Color) -> Node3D:
	var spec := _spec(kind, unit_class)
	var model := _load_or_build(_unit_paths(kind), spec)
	_fit_board(model, kind, unit_class == "ship")
	var wrapper := _wrap("Unit_%d" % id, model, spec, color, 0.32)
	play_idle(model, id)
	return wrapper


## Обёртка постройки: `Structure_<id>`. Модель ищется сначала своя у фракции
## (`structures/<faction>/<kind>`), затем общая (`structures/<kind>`), затем заглушка.
static func structure(id: int, kind: String, color: Color, faction := "") -> Node3D:
	var spec: Dictionary = STRUCTURE_SHAPES.get(kind, STRUCTURE_SHAPES["city"])
	var model := _load_or_build(structure_paths(kind, faction), spec)
	var wrapper := _wrap("Structure_%d" % id, model, spec, color, 0.3)
	play_idle(model, id)
	return wrapper


## Только модель отряда (без обёртки), уже перекрашенная: для арены боя, где у отряда
## своя обёртка и бывает несколько фигур.
static func unit_model(kind: String, unit_class: String, color: Color) -> Node3D:
	var spec := _spec(kind, unit_class)
	var model := _load_or_build(_unit_paths(kind), spec)
	paint(model, color)
	return model


## Только модель постройки, если для неё есть файл (своя у фракции или общая), иначе `null`.
static func structure_file_model(kind: String, color: Color, faction := "") -> Node3D:
	var model := Assets.instantiate(structure_paths(kind, faction))
	if model != null:
		paint(model, color)
	return model


## Пути поиска модели постройки по порядку: своя у фракции, общая.
static func structure_paths(kind: String, faction := "") -> Array:
	var result: Array = []
	if not faction.is_empty():
		result.append("models/structures/%s/%s" % [faction, kind])
	result.append("models/structures/" + kind)
	return result


static func _unit_paths(kind: String) -> Array:
	return ["models/units/" + kind]


## Есть ли у вида отряда свой файл модели.
static func has_unit_file(kind: String) -> bool:
	return not Assets.find("models/units/" + kind, Assets.SCENE_EXTENSIONS).is_empty()


## Габариты модели в её собственных координатах (по всем видимым сеткам).
static func measure(root: Node3D) -> AABB:
	var result := AABB()
	var first := true
	for node in root.find_children("*", "VisualInstance3D", true, false):
		var box := _to_root(root, node as Node3D) * (node as VisualInstance3D).get_aabb()
		result = box if first else result.merge(box)
		first = false
	return result


## Преобразование узла в координаты корня модели (без масштаба самого корня).
static func _to_root(root: Node3D, node: Node3D) -> Transform3D:
	var transform := Transform3D.IDENTITY
	var current: Node = node
	while current != null and current != root:
		transform = (current as Node3D).transform * transform
		current = current.get_parent()
	return transform


## Номинальный размер модели из подсказки `Anchor_Scale`: высота наземной модели или
## длина корабля вдоль Z (локальная Y узла). Без подсказки — `-1`.
static func nominal_size(model: Node3D) -> float:
	var anchor := model.find_child(SCALE_ANCHOR, true, false) as Node3D
	if anchor == null:
		return -1.0
	var y := _to_root(model, anchor).origin.y
	return y if y > 0.001 else -1.0


## Размер модели для приведения к общему: подсказка `Anchor_Scale`, иначе по габаритам.
## У наземных без подсказки — высота, но не меньше трёх четвертей длины в плане: низкая
## длинная машина не раздувается до высоты шагохода. У кораблей — длина.
static func size_for_fit(model: Node3D, ship: bool) -> float:
	var nominal := nominal_size(model)
	if nominal > 0.0:
		return nominal
	var box := measure(model)
	if ship:
		return maxf(box.size.z, box.size.x)
	return maxf(box.size.y, LONG_MACHINE_BLEND * maxf(box.size.x, box.size.z))


## На карте модель берётся в своём масштабе (метры карты). Только модель с подсказкой
## `Anchor_Scale` приводится к номинальному размеру своего уровня ([constant BOARD_HEIGHTS],
## [constant BOARD_SHIP_LENGTHS]), наземная — не длиннее [constant BOARD_GROUND_LENGTH].
static func _fit_board(model: Node3D, kind: String, ship: bool) -> void:
	var nominal := nominal_size(model)
	if nominal <= 0.0 or not levels.has(kind):
		return
	var level := clampi(int(levels[kind]), 0, 3)
	var target: float = BOARD_SHIP_LENGTHS[level] if ship else BOARD_HEIGHTS[level]
	var factor := target / nominal
	if not ship:
		# Подсказка наземной модели — высота; длинная низкая машина при этом не длиннее
		# [constant BOARD_GROUND_LENGTH] (как в `docs/art.md`).
		var box := measure(model)
		factor = minf(factor, BOARD_GROUND_LENGTH / maxf(maxf(box.size.x, box.size.z), 0.01))
	model.scale = Vector3.ONE * factor


static func _load_or_build(candidates: Array, spec: Dictionary) -> Node3D:
	var model := Assets.instantiate(candidates)
	return model if model != null else _build(spec)


# --- Анимации ------------------------------------------------------------------------------

## Проигрыватель анимаций модели, если в нём есть хоть одна из [constant ANIMATIONS].
static func animation_player(model: Node) -> AnimationPlayer:
	for node in model.find_children("*", "AnimationPlayer", true, false):
		var player := node as AnimationPlayer
		for animation: String in ANIMATIONS:
			if player.has_animation(animation):
				return player
	return null


## Запустить анимацию ожидания `idle` по кругу с разным началом у каждого экземпляра
## (`salt` — номер фигуры или любое число). Без анимации ничего не делает и возвращает
## `false`: тогда работает процедурное покачивание.
static func play_idle(model: Node, salt: int = 0) -> bool:
	var player := animation_player(model)
	if player == null or not player.has_animation("idle"):
		return false
	var animation := player.get_animation("idle")
	animation.loop_mode = Animation.LOOP_LINEAR
	player.play("idle")
	var length := animation.length
	if length > 0.0:
		# Сдвиг начала по номеру: фигуры отделения и соседние отряды не качаются в такт.
		var offset := fposmod(float(hash(salt) % 10007) * 0.6180339, 1.0) * length
		player.seek(offset, true)
	model.set_meta("animated", true)
	return true


## Проиграть разовую анимацию (`attack`, `rout`, `death`), если она есть; после неё
## (кроме `rout` и `death`, которые замирают на последнем кадре) — снова `idle`.
## `restart = false` — не начинать заново, если она уже идёт.
static func play_once(model: Node, animation_name: String, restart := true) -> bool:
	var player := animation_player(model)
	if player == null or not player.has_animation(animation_name):
		return false
	if not restart and player.is_playing() and player.current_animation == animation_name:
		return true
	var animation := player.get_animation(animation_name)
	animation.loop_mode = Animation.LOOP_NONE
	player.play(animation_name)
	if animation_name == "attack" and player.has_animation("idle"):
		player.queue("idle")
	return true


## Длина анимации модели или `0`, если её нет.
static func animation_length(model: Node, animation_name: String) -> float:
	var player := animation_player(model)
	if player == null or not player.has_animation(animation_name):
		return 0.0
	return player.get_animation(animation_name).length


## Показать на модели отряда, что он дрогнул (`routed`) или собрался. Своя анимация
## `rout` заменяет процедурный наклон (наземный ложится набок, корабль кренится):
## одно не накладывается на другое. Дрогнувший в обоих случаях полупрозрачен — это
## признак состояния, а не движение. `animate = false` — сразу конечная поза (отряд
## появился уже дрогнувшим). Повторный вызов с тем же состоянием ничего не делает.
static func set_routed(model: Node3D, routed: bool, ship: bool, animate := true) -> void:
	if model.has_meta("routed") and bool(model.get_meta("routed")) == routed:
		return
	var was: bool = model.get_meta("routed", false)
	model.set_meta("routed", routed)
	var clip := false
	if routed:
		clip = play_once(model, "rout")
		if clip and not animate:
			var player := animation_player(model)
			player.seek(player.get_animation("rout").length, true)
	elif was:
		resume_idle(model)
	if routed and not clip:
		model.rotation_degrees = Vector3(0, 0, 45) if ship else Vector3(0, 0, 80)
	else:
		model.rotation_degrees = Vector3.ZERO
	for mesh_instance in model.find_children("*", "MeshInstance3D", true, false):
		(mesh_instance as GeometryInstance3D).transparency = 0.45 if routed else 0.0


## Вернуть анимацию ожидания (отряд собрался после бегства).
static func resume_idle(model: Node) -> void:
	var player := animation_player(model)
	if player != null and player.has_animation("idle"):
		player.play("idle")


## Остановить анимации модели (остов без своей анимации гибели).
static func stop_animation(model: Node) -> void:
	var player := animation_player(model)
	if player != null:
		player.stop()


static func _build(spec: Dictionary) -> Node3D:
	var root := Node3D.new()
	for part: Array in spec["parts"]:
		var mesh_instance := MeshInstance3D.new()
		mesh_instance.mesh = _mesh(String(part[0]), part[1])
		mesh_instance.position = part[2]
		mesh_instance.rotation_degrees = part[3]
		var slot := String(part[4])
		mesh_instance.set_surface_override_material(0, _material(Color.WHITE, 0.3, 0.5, slot))
		root.add_child(mesh_instance)
	return root


static func _mesh(shape: String, size: Vector3) -> Mesh:
	match shape:
		"box":
			var box := BoxMesh.new()
			box.size = size
			return box
		"sphere":
			var sphere := SphereMesh.new()
			sphere.radius = size.x
			sphere.height = size.y * 2.0
			sphere.radial_segments = 16
			sphere.rings = 8
			return sphere
		"capsule":
			var capsule := CapsuleMesh.new()
			capsule.radius = size.x
			capsule.height = maxf(size.y, size.x * 2.0)
			capsule.radial_segments = 12
			capsule.rings = 4
			return capsule
		"cylinder", "cone":
			var cylinder := CylinderMesh.new()
			cylinder.bottom_radius = size.x
			cylinder.top_radius = 0.0 if shape == "cone" else size.x
			cylinder.height = size.y
			cylinder.radial_segments = 12
			return cylinder
		"prism":
			var prism := PrismMesh.new()
			prism.size = size
			return prism
		"torus":
			var torus := TorusMesh.new()
			torus.outer_radius = size.x
			torus.inner_radius = maxf(size.x - size.y, 0.01)
			torus.rings = 16
			torus.ring_segments = 8
			return torus
	return BoxMesh.new()


static func _material(color: Color, metallic: float, roughness: float, slot: String) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.resource_name = slot
	material.albedo_color = color
	material.metallic = metallic
	material.roughness = roughness
	return material


## Оттенок цвета фракции для материала `slot`: `faction_dark*` темнее, `faction_light*`
## светлее, остальные `faction*` — сам цвет.
static func faction_shade(color: Color, slot: String) -> Color:
	if slot.begins_with("faction_dark"):
		return color.darkened(SHADE_DARK)
	if slot.begins_with("faction_light"):
		return color.lightened(SHADE_LIGHT)
	return color


## Цвет свечения фракции: тот же тон, насыщенный и яркий (не белёсый).
static func glow_color(color: Color) -> Color:
	return Color.from_hsv(color.h, maxf(color.s, GLOW_SATURATION), 1.0)


## Перекрасить поверхности модели по соглашению об именах материалов:
## - `faction*` — меняется только цвет альбедо (с оттенками `faction_dark*`,
##   `faction_light*`); шероховатость, металличность, карта нормалей и прочее остаются;
## - `glow*` — свечение насыщенным цветом фракции; сила свечения материала сохраняется,
##   если она задана;
## - `trim*` у заглушек — общий металл.
## Материал, назначенный на весь узел (`material_override`), перекрашивается там же.
static func paint(root: Node, color: Color) -> void:
	if _trim == null:
		_trim = _material(Color(0.62, 0.6, 0.56), 0.6, 0.45, "trim")
	var nodes := root.find_children("*", "MeshInstance3D", true, false)
	if root is MeshInstance3D:
		nodes.append(root)
	for node in nodes:
		var mesh_instance := node as MeshInstance3D
		if mesh_instance.mesh == null:
			continue
		if mesh_instance.material_override != null:
			var painted := _painted_material(mesh_instance.material_override, color)
			if painted != null:
				mesh_instance.material_override = painted
			continue
		for surface in mesh_instance.mesh.get_surface_count():
			var material := mesh_instance.get_active_material(surface)
			var painted := _painted_material(material, color)
			if painted != null:
				mesh_instance.set_surface_override_material(surface, painted)


## Перекрашенная копия материала или `null`, если материал не перекрашивается.
static func _painted_material(material: Material, color: Color) -> Material:
	if material == null:
		return null
	var slot := material.resource_name
	var is_faction := slot.begins_with("faction")
	var is_glow := slot.begins_with("glow")
	if slot.begins_with("trim"):
		if material is StandardMaterial3D and material.albedo_color == Color.WHITE:
			return _trim
		return null
	if not is_faction and not is_glow:
		return null
	# Копия хранится в самом исходном материале: экземпляры одной модели делят её,
	# а уходит она вместе с исходным материалом.
	var key := "painted_" + color.to_html()
	if material.has_meta(key):
		return material.get_meta(key)
	var result: BaseMaterial3D
	if material is BaseMaterial3D:
		result = material.duplicate() as BaseMaterial3D
		for meta: StringName in result.get_meta_list():
			if String(meta).begins_with("painted_"):
				result.remove_meta(meta)
	else:
		# Материал шейдера по соглашению не перекрашивается: ставится ровный.
		result = _material(Color.WHITE, 0.25, 0.55, slot)
	if is_faction:
		result.albedo_color = faction_shade(color, slot)
	else:
		var glow := glow_color(color)
		var energy := result.emission_energy_multiplier if result.emission_enabled \
			and not is_equal_approx(result.emission_energy_multiplier, 1.0) else GLOW_ENERGY
		result.albedo_color = glow.darkened(0.15)
		result.emission_enabled = true
		result.emission = glow
		result.emission_energy_multiplier = energy
	material.set_meta(key, result)
	return result


static func _wrap(node_name: String, model: Node3D, spec: Dictionary, color: Color,
		ring_radius: float) -> Node3D:
	var wrapper := Node3D.new()
	wrapper.name = node_name
	model.name = "Model"
	wrapper.add_child(model)
	paint(model, color)
	var top := float(spec.get("top", 0.6))
	for anchor_name: String in ["Anchor_Top", "Anchor_Center"]:
		var anchor := Marker3D.new()
		anchor.name = anchor_name
		var inner := model.find_child(anchor_name, true, false) as Node3D
		if inner != null:
			anchor.position = model.transform * _to_root(model, inner).origin
		else:
			anchor.position = Vector3(0, top + 0.15 if anchor_name == "Anchor_Top" else top * 0.5, 0)
		wrapper.add_child(anchor)
	var ring := MeshInstance3D.new()
	ring.name = "Highlight"
	var torus := TorusMesh.new()
	torus.outer_radius = ring_radius + 0.06
	torus.inner_radius = ring_radius
	ring.mesh = torus
	ring.position.y = 0.02
	var ring_material := StandardMaterial3D.new()
	ring_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	ring_material.albedo_color = Color(1.0, 0.85, 0.3)
	ring.material_override = ring_material
	ring.visible = false
	wrapper.add_child(ring)
	return wrapper
