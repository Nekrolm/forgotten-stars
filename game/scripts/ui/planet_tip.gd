class_name PlanetTip
extends PanelContainer
## Окошко-подсказка над миром под мышью: портрет мира, название, вместимость, доход и значок
## ресурса, владелец, цель, отряды и постройки значками по владельцам. Только то, что
## открыто в виде партии. Значки — картинки из `res://assets/icons/` или заглушки ([Icons]).

const OFFSET := Vector2(22, 18)
const DIM := Color(0.68, 0.72, 0.8)

var area := -1


func _ready() -> void:
	visible = false
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.05, 0.06, 0.09, 0.94)
	style.border_color = Color(0.3, 0.34, 0.44)
	style.set_border_width_all(1)
	style.set_corner_radius_all(5)
	style.set_content_margin_all(8)
	add_theme_stylebox_override("panel", style)


## Показать окошко для мира `world_area` по виду партии.
func show_world(world_area: int, view: Dictionary, names: Names) -> void:
	area = world_area
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var def: Dictionary = names.area_data(world_area).get("def", {})
	var info: Dictionary = view["areas"][world_area]
	var owners: Array = info["owners"]
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_theme_constant_override("separation", 5)
	add_child(column)

	# Шапка: портрет мира, название, вместимость, доход и ресурс.
	var header := HBoxContainer.new()
	header.mouse_filter = Control.MOUSE_FILTER_IGNORE
	header.add_theme_constant_override("separation", 8)
	header.add_child(PlanetSwatch.make(names.world_id(world_area), 40.0))
	var head := VBoxContainer.new()
	head.mouse_filter = Control.MOUSE_FILTER_IGNORE
	head.add_theme_constant_override("separation", 1)
	var title := _label(names.area(world_area), 16, Color(0.96, 0.92, 0.8))
	if owners.size() == 1:
		title.add_theme_color_override("font_color", _color(view, int(owners[0])).lightened(0.45))
	head.add_child(title)
	var stats := HBoxContainer.new()
	stats.mouse_filter = Control.MOUSE_FILTER_IGNORE
	stats.add_theme_constant_override("separation", 5)
	_stat(stats, "capacity", str(int(info["capacity"])))
	if int(def.get("materiel", 0)) > 0:
		_stat(stats, "materiel", "+%d" % int(def["materiel"]))
	if def.get("asset") != null:
		stats.add_child(Icons.make("resources", String(def["asset"]), String(def["asset"]), 16.0))
	head.add_child(stats)
	header.add_child(head)
	column.add_child(header)

	# Владелец: цветная метка фракции и имя.
	var owner_row := HBoxContainer.new()
	owner_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	owner_row.add_theme_constant_override("separation", 5)
	var owner_text := tr("ui.uncontrolled")
	var owner_color := DIM
	if owners.size() > 1:
		owner_text = tr("ui.contested")
		owner_color = Color(1.0, 0.75, 0.6)
		for seat: int in owners:
			owner_row.add_child(_swatch(_color(view, seat)))
	elif owners.size() == 1:
		owner_text = names.seat(int(owners[0]))
		owner_color = _color(view, int(owners[0])).lightened(0.45)
		owner_row.add_child(_swatch(_color(view, int(owners[0]))))
	owner_row.add_child(_label(owner_text, 13, owner_color))
	column.add_child(owner_row)

	for token: Dictionary in view.get("objectives", []):
		if int(token["area"]) == world_area:
			var row := HBoxContainer.new()
			row.mouse_filter = Control.MOUSE_FILTER_IGNORE
			row.add_theme_constant_override("separation", 4)
			var seat := int(token["owner"])
			row.add_child(Icons.resource("objective", 14.0, _color(view, seat).lightened(0.3)))
			row.add_child(_label(Texts.fmt("ui.objective_of", {"who": names.faction(seat)}), 13, DIM))
			column.add_child(row)

	# Силы на мире по владельцам: строка на владельца с полоской его цвета, в ней значки
	# видов отрядов (крупнее — выше уровень) с числом, дрогнувшие тускло, затем постройки.
	var forces := {}
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) != world_area:
			continue
		var seat := int(unit["owner"])
		var list: Array = forces.get_or_add(seat, [])
		var key := "unit|%s|%s" % [unit["kind"], unit["routed"]]
		var entry := _entry(list, key)
		if entry.is_empty():
			var kind := String(unit["kind"])
			entry = {"key": key, "category": "units", "name": kind, "glyph": String(unit["class"]),
				"level": int(Models.levels.get(kind, 1)), "routed": bool(unit["routed"]), "count": 0}
			list.append(entry)
		entry["count"] = int(entry["count"]) + 1
	for structure: Dictionary in view.get("structures", []):
		if int(structure["area"]) != world_area:
			continue
		var seat := int(structure["owner"])
		var list: Array = forces.get_or_add(seat, [])
		var kind := String(structure["kind"])
		var key := "structure|" + kind
		var entry := _entry(list, key)
		if entry.is_empty():
			entry = {"key": key, "category": "structures", "name": kind, "glyph": kind, "level": 1,
				"routed": false, "count": 0}
			list.append(entry)
		entry["count"] = int(entry["count"]) + 1
	for seat: int in forces:
		var color := _color(view, seat)
		var row := HBoxContainer.new()
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_theme_constant_override("separation", 7)
		var bar := ColorRect.new()
		bar.color = color
		bar.custom_minimum_size = Vector2(3, 22)
		bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(bar)
		for entry: Dictionary in forces[seat]:
			var tint := color.lightened(0.3)
			if entry["routed"]:
				tint = Color(tint.darkened(0.2), 0.45)
			var item := HBoxContainer.new()
			item.mouse_filter = Control.MOUSE_FILTER_IGNORE
			item.add_theme_constant_override("separation", 1)
			var icon_size := 15.0 + 2.5 * float(entry["level"])
			item.add_child(Icons.make(String(entry["category"]), String(entry["name"]), String(entry["glyph"]),
				icon_size, tint))
			if int(entry["count"]) > 1:
				item.add_child(_label("×%d" % int(entry["count"]), 12, DIM))
			row.add_child(item)
		column.add_child(row)
	visible = true
	reset_size()
	follow_mouse()


static func _entry(list: Array, key: String) -> Dictionary:
	for entry: Dictionary in list:
		if entry["key"] == key:
			return entry
	return {}


## Цветная метка фракции.
static func _swatch(color: Color) -> Control:
	return Glyph.make("dot", 13.0, color.lightened(0.15))


func hide_tip() -> void:
	visible = false
	area = -1


## Окошко рядом с мышью, не выходя за край экрана.
func follow_mouse() -> void:
	if not visible:
		return
	var screen := get_viewport().get_visible_rect().size
	var mouse := get_viewport().get_mouse_position()
	var at := mouse + OFFSET
	if at.x + size.x > screen.x - 8:
		at.x = mouse.x - size.x - OFFSET.x
	if at.y + size.y > screen.y - 8:
		at.y = mouse.y - size.y - 8
	position = at.round()


func _process(_delta: float) -> void:
	follow_mouse()


func _stat(row: HBoxContainer, glyph: String, text: String) -> void:
	row.add_child(Icons.resource(glyph, 15.0))
	row.add_child(_label(text, 14, Color(0.9, 0.92, 0.96)))


func _label(text: String, font_size: int, color: Color) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	return label


static func _color(view: Dictionary, seat: int) -> Color:
	var players: Array = view.get("players", [])
	if seat < 0 or seat >= players.size():
		return SectorMap.NEUTRAL_COLOR
	return SectorMap.FACTION_COLORS.get(String(players[seat]["faction"]), SectorMap.NEUTRAL_COLOR)
