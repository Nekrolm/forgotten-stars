class_name Warmup
extends Node3D
## Прогрев перед партией: всё, что появляется на экране впервые посреди игры (вспышки
## и дым боя, кубики и боевые жетоны, дрогнувшие полупрозрачные отряды, надписи над картой,
## метки шторма), рисуется один раз в первые кадры партии, а картинки карт фракций партии
## грузятся в фоне.
##
## Зачем. Видеокарте для каждого нового сочетания материала и прохода отрисовки нужен
## собранный шейдер и конвейер. В Forward+ сборка того, что впервые встретилось посреди
## боя, останавливает кадр (на программном Vulkan до секунд, см. `tests/frame_timing.gd`).
## Кроме того, шейдер материала живёт, пока жив хоть один материал с теми же свойствами:
## вспышка, которая создаёт свой материал и исчезает, заставляла собирать шейдер заново
## при каждом появлении. Прогрев держит по образцу каждого такого материала до конца партии
## (узлы спрятаны), поэтому шейдеры собираются один раз.
##
## Образцы строятся теми же функциями, что и настоящие эффекты ([ArenaFx], [DiceTray],
## [MapAnimator], [SectorMap], [Tokens], [Models]), поэтому новые свойства материала там
## сами попадают в прогрев. Образцы крошечные и стоят прямо перед камерой карты: их не
## видно, но видеокарта их рисует. Через [constant FRAMES] кадров они прячутся.
## Без графики прогрев только запускает фоновую загрузку картинок карт.

## Сколько кадров образцы остаются видимыми.
const FRAMES := 3
## Размер образца и расстояние до камеры.
const SAMPLE_SCALE := 0.002
const DISTANCE := 2.0

## Выключить прогрев (замер «до» в `tests/frame_timing.gd`).
static var disabled := false
## Строить образцы и без графики (тест `tests/perf.gd` проверяет их состав).
static var force := false

var _frames_left := 0
var _samples: Array[Node3D] = []


## Прогреть всё для партии `view` (фракции игроков) с данными игры `content`. Узел
## становится ребёнком камеры карты.
static func start(camera: Camera3D, view: Dictionary, content: Dictionary) -> Warmup:
	var warmup := Warmup.new()
	warmup.name = "Warmup"
	var factions: Array = []
	for player: Dictionary in view.get("players", []):
		factions.append(String(player["faction"]))
	CardArt.preload_cards(card_ids(content, factions))
	if disabled or (Presentation.is_headless() and not force) or camera == null:
		return warmup
	camera.add_child(warmup)
	warmup.position = Vector3(0, 0, -DISTANCE)
	warmup._build(factions, content)
	warmup._frames_left = FRAMES
	return warmup


## Идентификаторы карт фракций партии (боевые карты, события, улучшения приказов).
static func card_ids(content: Dictionary, factions: Array) -> Array:
	var result: Array = []
	for list: String in ["combat_cards", "event_cards", "order_upgrades"]:
		for item: Dictionary in content.get(list, []):
			var owner := String(item.get("faction", ""))
			if owner.is_empty() or factions.has(owner):
				result.append(String(item["id"]))
	return result


## Образцы прогрева (для тестов).
func samples() -> Array[Node3D]:
	return _samples


## Ещё рисуются ли образцы.
func is_warming() -> bool:
	return _frames_left > 0


func _process(_delta: float) -> void:
	if _frames_left <= 0:
		return
	_frames_left -= 1
	if _frames_left == 0:
		for sample in _samples:
			sample.visible = false


func _add(sample: Node3D, kind := "") -> void:
	# Образцы стоят рядом, чтобы все попали в кадр; размер — доли миллиметра на экране.
	var index := _samples.size()
	sample.name = "Sample_%d" % index
	sample.set_meta("sample", kind)
	sample.position = Vector3((index % 12 - 6) * 0.01, (floori(index / 12.0) - 2) * 0.01, 0)
	sample.scale = Vector3.ONE * SAMPLE_SCALE
	add_child(sample)
	_samples.append(sample)


func _mesh(mesh: Mesh, material: Material) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	return node


func _build(factions: Array, content: Dictionary) -> void:
	var colors: Array = []
	for index in factions.size():
		colors.append(SectorMap.FACTION_COLORS.get(factions[index], Color(0.6, 0.6, 0.7)))
	# Отряды и постройки фракций: обычные и дрогнувшие (полупрозрачные — свой проход).
	for faction: Dictionary in content.get("factions", []):
		var index := factions.find(String(faction["id"]))
		if index < 0:
			continue
		var color: Color = colors[index]
		for unit: Dictionary in faction.get("unit", []):
			var kind := String(unit["id"])
			var unit_class := String(unit.get("class", "ground"))
			_add(Models.unit(-1, kind, unit_class, color), "unit")
			var routed := Models.unit(-1, kind, unit_class, color)
			Models.set_routed(routed.get_node("Model") as Node3D, true, unit_class == "ship", false)
			_add(routed, "routed")
		for kind: String in (faction.get("structure_costs", {}) as Dictionary):
			_add(Models.structure(-1, kind, color, String(faction["id"])))
		_add(Tokens.order_back(String(faction["id"]), color))
	# Жетоны ресурсов и цель.
	for kind: String in ["forge", "cache", "reinforcement"]:
		_add(Tokens.asset(kind, 1.0, Color(0.5, 0.5, 0.5)))
	_add(Tokens.objective(1.0, Color(0.8, 0.8, 0.8)))
	# Кубик, боевые жетоны граней, вспышка лотка.
	_add(DiceTray.make_die())
	for face: String in FaceIcon.COLORS:
		_add(DiceTray.make_chip(face), "chip")
	_add(_mesh(ArenaFx._mesh("ring"), DiceTray.flash_material(Color.WHITE)))
	# Эффекты боя: вспышки (складывающиеся и обычные), дым, остов; с прозрачностью узла.
	for kind: String in ["sphere", "tracer", "beam", "ring", "chunk", "disc"]:
		_add(_mesh(ArenaFx._mesh(kind), ArenaFx.glow(Color.WHITE, true)))
	_add(_mesh(ArenaFx._mesh("sphere"), ArenaFx.glow(Color.WHITE, false)))
	var smoke := _mesh(ArenaFx._mesh("sphere"), ArenaFx.smoke_material(Color(0.3, 0.3, 0.3, 0.7)))
	smoke.transparency = 0.5
	_add(smoke)
	_add(_mesh(ArenaFx._mesh("chunk"), ArenaProps._mat(Color(0.07, 0.065, 0.06), 1.0)))
	# Вспышки карты и метки на границах.
	_add(_mesh(ArenaFx._mesh("ring"), MapAnimator.glow_material(Color.WHITE)))
	_add(_mesh(ArenaFx._mesh("tracer"), SectorMap.marker_material(Color.WHITE)))
	# Надписи над картой и над ареной (у всех одни и те же флаги).
	var label := Label3D.new()
	label.text = "0"
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.fixed_size = true
	label.pixel_size = 0.00001
	label.no_depth_test = true
	_add(label, "label")
