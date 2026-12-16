class_name AreaPlates
extends CanvasLayer
## Подложки областей на карте: над каждым миром и над каждой пустотой — тёмная
## полупрозрачная плашка с названием мира, вместимостью, доходом, значком ресурса и целями
## (цвет цели — цвет её владельца). Значки крупные: их видно и на обзоре всего сектора.
## Что значат значки, говорит постоянная легенда ([MapLegend]).
##
## Плашки — обычные элементы интерфейса на своём слое под интерфейсом партии ([Hud]):
## каждый кадр они встают над точкой области на экране. Мышь сквозь них проходит, поэтому
## щелчки по карте они не перехватывают. Плашка мира стоит выше его фигур (над полюсом с
## постройками и над маркером цели); у пустоты маленькая плашка вместимости лежит в
## северо-западном углу области, в стороне от строя кораблей. Ближние к камере рисуются поверх
## дальних, а плашка, чью точку заслоняет мир ближе к камере, прячется. Значки лежат сеткой в два столбца (вместимость и доход, ниже ресурс и цели),
## чтобы плашка была не шире области. Издалека (дальше [constant COMPACT_DISTANCE]) плашка
## сжимается: без названия и чуть меньше — так на обзоре большого поля соседние плашки не
## налезают друг на друга; название остаётся в окошке при наведении, а плашки пустот (там
## всегда одна и та же вместимость) прячутся. На крупном плане, в
## фокусе боя и в системе, где показано лицо приказа, плашки спрятаны.
##
## Всё берётся из вида партии: описание области (`board.areas[i].def`), вместимость
## (`areas[i].capacity`), жетоны целей (`objectives`). Данные плашки для тестов — мета
## `data` у плашки: `{"name", "capacity", "materiel", "asset", "objectives": [места]}`.

## Слой: выше карты, ниже интерфейса партии (у [Hud] слой 1).
const LAYER := 0
## Ближе этого расстояния камеры плашки не нужны: всё видно на самих мирах.
const NEAR_DISTANCE := 9.0
## Высота точки плашки над вершиной мира и над пустотой, метры карты.
const WORLD_LIFT := 1.55
## Угол пустоты, где лежит её плашка: доля половины стороны области к западу и к северу
## (дальний от обычной камеры край: ближний заслоняют миры соседней системы).
const VOID_CORNER := Vector2(-0.86, -0.86)
const ICON_SIZE := 24.0
const NAME_SIZE := 15
const NUMBER_SIZE := 17
## Дальше этого расстояния камеры плашки сжаты: без названия, в масштабе [constant COMPACT_SCALE].
const COMPACT_DISTANCE := 72.0
const COMPACT_SCALE := 0.86
## Ещё дальше (за обзором самого большого поля) плашки уменьшаются вместе с картой, но не
## больше чем на пятую часть.
const FAR_DISTANCE := 100.0
## Плашка пустоты (только вместимость) мельче и тусклее плашек миров.
const VOID_SCALE := 0.8
const BACKGROUND := Color(0.03, 0.04, 0.07, 0.78)
const BORDER := Color(0.42, 0.47, 0.6, 0.55)
const NAME_COLOR := Color(0.93, 0.94, 0.97)

var map: SectorMap
## Область → плашка (`PanelContainer`).
var _plates: Dictionary = {}
## Область → точка плашки в координатах карты.
var _anchors: Dictionary = {}


func _init() -> void:
	name = "Plates"
	layer = LAYER


## Плашка области или `null`.
func plate(area: int) -> Control:
	return _plates.get(area)


func plates() -> Dictionary:
	return _plates


## Построить плашки заново (поле построено или выросло).
func rebuild() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	_plates.clear()
	_anchors.clear()
	if map == null or map.view.is_empty():
		return
	for area: Dictionary in map.view["board"]["areas"]:
		var id := int(area["id"])
		var world: bool = area["def"]["kind"] == "world"
		var point := map.area_center(id)
		if world:
			point.y = map.world_radius(id) * 2.0 + 0.1 + WORLD_LIFT
		else:
			var half := SectorMap.TILE / 4.0
			point += Vector3(VOID_CORNER.x * half, 0.05, VOID_CORNER.y * half)
		_anchors[id] = point
		var panel := PanelContainer.new()
		panel.name = "Plate_%d" % id
		panel.set_meta("world", world)
		panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
		panel.add_theme_stylebox_override("panel", _style(world))
		var column := VBoxContainer.new()
		column.name = "Column"
		column.mouse_filter = Control.MOUSE_FILTER_IGNORE
		column.add_theme_constant_override("separation", 0)
		column.alignment = BoxContainer.ALIGNMENT_CENTER
		panel.add_child(column)
		add_child(panel)
		_plates[id] = panel
	refresh()


## Обновить содержимое по текущему виду партии: владелец, вместимость, цели.
func refresh() -> void:
	if map == null or map.view.is_empty():
		return
	var objectives := {}
	for token: Dictionary in map.view.get("objectives", []):
		(objectives.get_or_add(int(token["area"]), []) as Array).append(int(token["owner"]))
	var infos: Array = map.view.get("areas", [])
	var setup: bool = map.view.get("setup") != null
	for area: Dictionary in map.view["board"]["areas"]:
		var id := int(area["id"])
		var panel: PanelContainer = _plates.get(id)
		if panel == null:
			continue
		var def: Dictionary = area["def"]
		var world: bool = def["kind"] == "world"
		var info: Dictionary = infos[id] if id < infos.size() else {}
		var owners: Array = info.get("owners", [])
		var data := {
			"name": map.names.area(id) if world and map.names != null else "",
			"capacity": int(info.get("capacity", def.get("capacity", 0))),
			"materiel": int(def.get("materiel", 0)),
			"asset": String(def["asset"]) if def.get("asset") != null else "",
			"objectives": objectives.get(id, []),
			"owner": int(owners[0]) if owners.size() == 1 else -1,
		}
		if JSON.stringify(data) == JSON.stringify(panel.get_meta("data", {})):
			continue
		panel.set_meta("data", data)
		var column := panel.get_node("Column") as VBoxContainer
		for child in column.get_children():
			column.remove_child(child)
			child.queue_free()
		if world:
			var title := _label(String(data["name"]), NAME_SIZE, NAME_COLOR)
			title.name = "Name"
			if int(data["owner"]) >= 0:
				title.add_theme_color_override("font_color", map.faction_color(int(data["owner"])).lightened(0.5))
			title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			column.add_child(title)
		var row := GridContainer.new()
		row.name = "Icons"
		row.columns = 2
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		row.add_theme_constant_override("h_separation", 6)
		row.add_theme_constant_override("v_separation", 1)
		column.add_child(row)
		_stat(row, "capacity", str(int(data["capacity"])))
		if int(data["materiel"]) > 0:
			_stat(row, "materiel", "+%d" % int(data["materiel"]))
		if not String(data["asset"]).is_empty():
			var asset := String(data["asset"])
			var icon := Icons.resource(asset, ICON_SIZE, Glyph.COLORS.get(asset, Color.WHITE))
			icon.name = "Asset"
			row.add_child(icon)
		for seat: int in data["objectives"]:
			var mark := Icons.resource("objective", ICON_SIZE, map.faction_color(seat).lightened(0.3))
			mark.name = "Objective"
			row.add_child(mark)
		# Пока поле собирают, видно, на каких мирах есть место для цели.
		if setup and world and bool(def.get("objective", true)) and (data["objectives"] as Array).is_empty():
			var slot := Icons.resource("objective", ICON_SIZE, Color(0.75, 0.75, 0.75, 0.45))
			slot.name = "ObjectiveSlot"
			row.add_child(slot)
		panel.reset_size()


func _stat(row: Container, kind: String, text: String) -> void:
	var item := HBoxContainer.new()
	item.name = kind.capitalize()
	item.mouse_filter = Control.MOUSE_FILTER_IGNORE
	item.add_theme_constant_override("separation", 2)
	item.add_child(Icons.resource(kind, ICON_SIZE, Glyph.COLORS.get(kind, Color.WHITE)))
	var number := _label(text, NUMBER_SIZE, Color(1.0, 0.97, 0.88))
	number.name = "Value"
	item.add_child(number)
	row.add_child(item)


func _process(_delta: float) -> void:
	place()


## Поставить плашки над их областями на экране.
func place() -> void:
	if map == null or _plates.is_empty():
		return
	var camera := map.rig.camera if map.rig != null else null
	if camera == null or not camera.is_inside_tree():
		return
	var shown_all := map.plates_wanted()
	var screen := get_viewport().get_visible_rect()
	var compact := is_compact(map.rig.distance)
	var spheres := _spheres()
	var eye := camera.global_position
	for id: int in _plates:
		var panel: Control = _plates[id]
		var point: Vector3 = _anchors[id]
		var world: bool = panel.get_meta("world", true)
		var visible_now := shown_all and map.plate_wanted(id) and not camera.is_position_behind(point) \
			and (world or not compact) and not _occluded(eye, point, spheres, id)
		if visible_now:
			var title := panel.get_node_or_null("Column/Name") as Control
			if title != null:
				title.visible = not compact
			var factor := (COMPACT_SCALE * clampf(FAR_DISTANCE / map.rig.distance, 0.8, 1.0) if compact else 1.0) \
				* (1.0 if world else VOID_SCALE)
			var at := camera.unproject_position(point)
			var size := panel.get_combined_minimum_size()
			panel.size = size
			panel.scale = Vector2.ONE * factor
			# Плашка мира стоит над точкой, плашка пустоты — центром на точке.
			var lift := size.y if world else size.y / 2.0
			panel.position = (at - Vector2(size.x / 2.0, lift) * factor).round()
			visible_now = screen.grow(40.0).has_point(at)
			# Ближние к камере (ниже на экране) рисуются поверх дальних.
			panel.z_index = clampi(int(at.y), -4000, 4000)
		panel.visible = visible_now


## Миры поля как шары: `[область, центр, радиус]` в координатах карты.
func _spheres() -> Array:
	var result := []
	for id: int in _plates:
		var sphere := map.world_node(id)
		if sphere != null and sphere.is_visible_in_tree():
			result.append([id, sphere.global_position, map.world_radius(id)])
	return result


## Заслоняет ли точку `point` от глаза какой-нибудь мир, кроме своего.
static func _occluded(eye: Vector3, point: Vector3, spheres: Array, own: int) -> bool:
	var ray := point - eye
	var length := ray.length()
	if length <= 0.0:
		return false
	var direction := ray / length
	for sphere: Array in spheres:
		if int(sphere[0]) == own:
			continue
		var to_center: Vector3 = sphere[1] - eye
		var along := to_center.dot(direction)
		if along <= 0.0 or along >= length:
			continue
		var radius := float(sphere[2])
		if to_center.length_squared() - along * along < radius * radius:
			return true
	return false


## Сжаты ли плашки на расстоянии камеры `distance`.
static func is_compact(distance: float) -> bool:
	return distance > COMPACT_DISTANCE


func _style(world: bool) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = BACKGROUND if world else Color(BACKGROUND, 0.6)
	style.border_color = BORDER
	style.set_border_width_all(1)
	style.set_corner_radius_all(5)
	style.content_margin_left = 6.0
	style.content_margin_right = 6.0
	style.content_margin_top = 2.0
	style.content_margin_bottom = 3.0
	return style


func _label(text: String, font_size: int, color: Color) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	label.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.9))
	label.add_theme_constant_override("outline_size", 3)
	return label
