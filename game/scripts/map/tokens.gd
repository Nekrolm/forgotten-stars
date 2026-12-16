class_name Tokens
extends RefCounted
## Жетоны на карте и на арене: приказы, ресурсы, маркер цели, шторм. Модель берётся из
## файла художника, а без файла строится заглушка (см. `docs/client.md`, «Файлы художника»).
##
## Пути (без расширения, относительно `res://assets/`):
## - `models/tokens/order_<kind>` — жетон приказа (`advance`, `deploy`, `dominate`,
##   `strategize`): лицо со значком смотрит в +Y, верх рисунка в −Z, снизу общая рубашка;
## - `models/tokens/order_back` — рубашка отдельно (жетон, лежащий лицом вниз): её верх
##   (+Y) — рубашка. Без неё лежащий жетон — модель приказа, перевёрнутая на пол-оборота
##   вокруг оси Z;
## - `models/tokens/asset_<kind>` — жетоны ресурсов (`forge`, `cache`, `reinforcement`):
##   нейтральные плитки, +Y вверх;
## - `models/tokens/objective` — маркер цели над миром: плоский клин, +Y вверх, остриё
##   в +Z (к зрителю); приводится к размеру по наибольшему габариту и ставится центром;
## - `models/tokens/storm` — шторм на границе систем: гряда вдоль оси X длиной в сторону
##   клетки (12 м карты, [constant SectorMap.TILE]), основание на y = 0, клип `idle` по кругу;
##   модель другой длины приводится к стороне клетки. Необязательно; не перекрашивается.
## Начало координат жетона — центр его нижней грани; модель любого размера приводится
## к диаметру [constant ORDER_DIAMETER] (1,2 м карты) по габаритам, толщина при этом около
## [constant ORDER_THICKNESS]. Материалы `faction*` и `glow*` перекрашиваются, как у
## отрядов ([Models]). На рубашку игра кладёт знак фракции ([FactionMark]) в центр верхней
## грани.

const DIR := "models/tokens/"
const ORDER_KINDS := ["advance", "deploy", "dominate", "strategize"]
const ASSET_KINDS := ["forge", "cache", "reinforcement"]
const ORDER_DIAMETER := 1.2
const ORDER_THICKNESS := 0.16
## Наибольшая высота шторма на карте (как у завесы-заглушки).
const STORM_HEIGHT := 3.6
## Цвета жетонов ресурсов-заглушек.
const ASSET_COLORS := {
	"forge": Color(0.95, 0.55, 0.25),
	"cache": Color(0.55, 0.85, 0.45),
	"reinforcement": Color(0.45, 0.7, 1.0),
}

static var _mark_meshes: Dictionary = {}
static var _mark_materials: Dictionary = {}


## Жетон приказа лицом вниз (так он лежит в стопке): рубашка и знак фракции сверху.
## `kind` нужен, только если отдельной рубашки нет и берётся перевёрнутая модель приказа.
## Узлы: `Body` (модель или диск), `Mark` (знак фракции).
static func order_back(faction: String, color: Color, kind := "") -> Node3D:
	var root := Node3D.new()
	var body := Assets.instantiate(DIR + "order_back")
	var flipped := false
	if body == null and not kind.is_empty():
		body = Assets.instantiate(DIR + "order_" + kind)
		flipped = body != null
	var top := ORDER_THICKNESS
	if body != null:
		top = _fit_order(body)
		if flipped:
			# Перевёрнутая модель (пол-оборота вокруг Z, как у художника): лицо вниз,
			# рубашка вверх, низ на y = 0.
			body.rotation.z = PI
			body.position.y += top
		Models.paint(body, color.darkened(0.15))
	else:
		body = _disc(color.darkened(0.15))
	body.name = "Body"
	root.add_child(body)
	var mark := faction_mark(faction, color.darkened(0.15))
	mark.position.y = top
	root.add_child(mark)
	return root


## Жетон приказа лицом вверх (раскрытый приказ): значок вида сверху. Без модели —
## диск с надписью-заглушкой не строится, возвращается `null`: показ обходится рубашкой.
static func order_face(kind: String, color: Color) -> Node3D:
	var body := Assets.instantiate(DIR + "order_" + kind)
	if body == null:
		return null
	_fit_order(body)
	Models.paint(body, color.darkened(0.15))
	return body


## Есть ли модель лица приказа этого вида.
static func has_order_face(kind: String) -> bool:
	return not Assets.find(DIR + "order_" + kind, Assets.SCENE_EXTENSIONS).is_empty()


## Жетон ресурса (`forge`, `cache`, `reinforcement`) диаметром `diameter`, лицом вверх.
## Цвет `tint` нужен для материалов `faction*` (подкрепление на арене — цвет стороны).
static func asset(kind: String, diameter: float, tint := Color(0.5, 0.5, 0.5)) -> Node3D:
	var model := Assets.instantiate(DIR + "asset_" + kind)
	if model != null:
		var box := Models.measure(model)
		var factor := diameter / maxf(maxf(box.size.x, box.size.z), 0.01)
		model.scale = Vector3.ONE * factor
		model.position.y = -box.position.y * factor
		Models.paint(model, tint)
		model.set_meta("from_file", true)
		return model
	var disc := MeshInstance3D.new()
	var mesh := CylinderMesh.new()
	mesh.top_radius = diameter * 0.47
	mesh.bottom_radius = diameter * 0.5
	mesh.height = minf(diameter * 0.1, 0.08)
	disc.mesh = mesh
	disc.position.y = mesh.height / 2.0
	var material := StandardMaterial3D.new()
	material.albedo_color = ASSET_COLORS.get(kind, tint) if kind != "reinforcement" else tint.darkened(0.35)
	material.emission_enabled = true
	material.emission = material.albedo_color * 0.4
	disc.material_override = material
	return disc


## Маркер цели над миром размером `height` (наибольший габарит) цвета `color`: модель
## или перевёрнутая пирамидка. Узел с дочерним `Marker`.
static func objective(height: float, color: Color) -> Node3D:
	var root := Node3D.new()
	var model := Assets.instantiate(DIR + "objective")
	if model != null:
		var box := Models.measure(model)
		# Плоский клин художника меряется по наибольшему габариту, а не по высоте:
		# иначе тонкая метка раздувается в несколько раз.
		var factor := height / maxf(maxf(box.size.x, box.size.y), maxf(box.size.z, 0.01))
		model.scale = Vector3.ONE * factor
		model.position = -box.get_center() * factor
		model.set_meta("from_file", true)
		Models.play_idle(model)
	else:
		var mesh_instance := MeshInstance3D.new()
		var prism := PrismMesh.new()
		prism.size = Vector3(0.55, 0.6, 0.55) * (height / 0.6)
		mesh_instance.mesh = prism
		mesh_instance.rotation_degrees.x = 180.0
		var material := StandardMaterial3D.new()
		material.resource_name = "faction"
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		mesh_instance.material_override = material
		model = mesh_instance
	model.name = "Marker"
	root.add_child(model)
	paint_objective(root, color)
	return root


## Перекрасить маркер цели в цвет владельца цели.
static func paint_objective(root: Node3D, color: Color) -> void:
	Models.paint(root, color)


## Модель шторма длиной `length` вдоль X или `null`, если файла нет. Модель художника уже
## длиной в сторону клетки (множитель около 1); модель другой длины растягивается, высота
## и толщина растут вместе с длиной, пока высота не дойдёт до [constant STORM_HEIGHT].
static func storm(length: float) -> Node3D:
	var model := Assets.instantiate(DIR + "storm")
	if model == null:
		return null
	var box := Models.measure(model)
	var factor := length / maxf(box.size.x, 0.01)
	# Вдоль границы — на всю длину, но не выше [constant STORM_HEIGHT]: короткая модель,
	# растянутая на сторону системы, иначе встаёт стеной выше миров.
	var across := minf(factor, STORM_HEIGHT / maxf(box.size.y, 0.01))
	model.scale = Vector3(factor, across, across)
	model.position.y = -box.position.y * across
	Models.play_idle(model)
	return model


## Знак фракции на жетоне: цвет — не единственный признак владельца.
static func faction_mark(faction: String, color: Color) -> MeshInstance3D:
	var mark := MeshInstance3D.new()
	mark.name = "Mark"
	if not _mark_meshes.has(faction):
		_mark_meshes[faction] = FactionMark.mesh(faction, 0.3, 0.04)
	mark.mesh = _mark_meshes[faction]
	# Один материал на цвет: жетоны стопок перестраиваются, а новый материал — это работа
	# для видеокарты.
	var key := color.to_html()
	if not _mark_materials.has(key):
		var material := StandardMaterial3D.new()
		material.albedo_color = color.lightened(0.55)
		material.cull_mode = BaseMaterial3D.CULL_DISABLED
		material.metallic = 0.3
		_mark_materials[key] = material
	mark.material_override = _mark_materials[key]
	return mark


## Привести модель жетона приказа к диаметру и поставить на y = 0. Возвращает высоту верха.
static func _fit_order(body: Node3D) -> float:
	var box := Models.measure(body)
	var factor := ORDER_DIAMETER / maxf(maxf(box.size.x, box.size.z), 0.01)
	body.scale = Vector3.ONE * factor
	body.position.y = -box.position.y * factor
	return box.size.y * factor


static func _disc(color: Color) -> MeshInstance3D:
	var disc := MeshInstance3D.new()
	var mesh := CylinderMesh.new()
	mesh.top_radius = ORDER_DIAMETER * 0.46
	mesh.bottom_radius = ORDER_DIAMETER * 0.5
	mesh.height = ORDER_THICKNESS
	disc.mesh = mesh
	disc.position.y = ORDER_THICKNESS / 2.0
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.metallic = 0.4
	disc.material_override = material
	return disc
