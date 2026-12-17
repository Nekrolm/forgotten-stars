class_name PlanetTip
extends PanelContainer
## Окошко-подсказка над областью под мышью: портрет мира, название, вместимость, доход и
## значок ресурса, владелец, цель; ниже раздельно войска (в пустоте — корабли) и постройки,
## значками по владельцам. Только то, что открыто в виде партии. Значки — картинки из
## `res://assets/icons/` или заглушки ([Icons]).

const OFFSET := Vector2(22, 18)
const DIM := Color(0.68, 0.72, 0.8)
## Размер значков отрядов и построек в окошке.
const ICON := 32.0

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


## Показать окошко для области `world_area` (мира или пустоты) по виду партии.
func show_world(world_area: int, view: Dictionary, names: Names) -> void:
	area = world_area
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var def: Dictionary = names.area_data(world_area).get("def", {})
	var world := String(def.get("kind", "")) == "world"
	var info: Dictionary = view["areas"][world_area]
	var owners: Array = info["owners"]
	var column := VBoxContainer.new()
	column.name = "Column"
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_theme_constant_override("separation", 5)
	add_child(column)

	# Шапка: портрет мира, название, вместимость, доход и ресурс.
	var header := HBoxContainer.new()
	header.mouse_filter = Control.MOUSE_FILTER_IGNORE
	header.add_theme_constant_override("separation", 8)
	if world:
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
		var asset := String(def["asset"])
		stats.add_child(Icons.resource(asset, 18.0, Glyph.COLORS.get(asset, Color.WHITE)))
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
	# Знамя контроля: строка о том, кто владеет областью.
	var flag := Icons.resource("control", 15.0, owner_color)
	flag.name = "Control"
	owner_row.add_child(flag)
	owner_row.move_child(flag, 0)
	owner_row.add_child(_label(owner_text, 13, owner_color))
	column.add_child(owner_row)

	for token: Dictionary in view.get("objectives", []):
		if int(token["area"]) == world_area:
			var row := HBoxContainer.new()
			row.mouse_filter = Control.MOUSE_FILTER_IGNORE
			row.add_theme_constant_override("separation", 4)
			var seat := int(token["owner"])
			var players: Array = view.get("players", [])
			var faction := String(players[seat]["faction"]) if seat >= 0 and seat < players.size() else ""
			row.add_child(Icons.objective(faction, 18.0, _color(view, seat).lightened(0.3)))
			row.add_child(_label(Texts.fmt("ui.objective_of", {"who": names.faction(seat)}), 13, DIM))
			column.add_child(row)

	# Силы раздельно: войска (в пустоте — корабли) и постройки. В разделе строка на
	# владельца с полоской его цвета; в строке значки видов с уровнем и числом,
	# дрогнувшие тускло.
	var troops := {}
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) != world_area:
			continue
		var list: Array = troops.get_or_add(int(unit["owner"]), [])
		var kind := String(unit["kind"])
		var key := "%s|%s" % [kind, unit["routed"]]
		var entry := _entry(list, key)
		if entry.is_empty():
			entry = {"key": key, "kind": kind, "class": String(unit["class"]),
				"routed": bool(unit["routed"]), "count": 0}
			list.append(entry)
		entry["count"] = int(entry["count"]) + 1
	var buildings := {}
	for structure: Dictionary in view.get("structures", []):
		if int(structure["area"]) != world_area:
			continue
		var list: Array = buildings.get_or_add(int(structure["owner"]), [])
		var kind := String(structure["kind"])
		var entry := _entry(list, kind)
		if entry.is_empty():
			entry = {"key": kind, "kind": kind, "count": 0}
			list.append(entry)
		entry["count"] = int(entry["count"]) + 1
	if not troops.is_empty():
		column.add_child(_section("Troops", tr("ui.tip_troops" if world else "ui.tip_ships"), troops, view, true))
	if not buildings.is_empty():
		column.add_child(_section("Structures", tr("ui.tip_structures"), buildings, view, false))
	visible = true
	reset_size()
	follow_mouse()


## Раздел окошка: тонкая черта, заголовок и строки по владельцам. Узел `Troops` или
## `Structures`; у каждого значка — мета `kind`.
func _section(node_name: String, heading: String, by_owner: Dictionary, view: Dictionary, units: bool) -> Control:
	var section := VBoxContainer.new()
	section.name = node_name
	section.mouse_filter = Control.MOUSE_FILTER_IGNORE
	section.add_theme_constant_override("separation", 3)
	var line := ColorRect.new()
	line.color = Color(0.3, 0.34, 0.44, 0.8)
	line.custom_minimum_size = Vector2(0, 1)
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	section.add_child(line)
	section.add_child(_label(heading.to_upper(), 11, DIM))
	for seat: int in by_owner:
		var color := _color(view, seat)
		var row := HBoxContainer.new()
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_theme_constant_override("separation", 8)
		var bar := ColorRect.new()
		bar.color = color
		bar.custom_minimum_size = Vector2(3, ICON)
		bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(bar)
		for entry: Dictionary in by_owner[seat]:
			var tint := color.lightened(0.3)
			if entry.get("routed", false):
				tint = Color(tint.darkened(0.2), 0.45)
			var item := HBoxContainer.new()
			item.mouse_filter = Control.MOUSE_FILTER_IGNORE
			item.add_theme_constant_override("separation", 5)
			var kind := String(entry["kind"])
			var icon := Icons.unit(kind, String(entry["class"]), ICON, tint) if units \
				else Icons.structure(kind, ICON, tint)
			icon.set_meta("kind", kind)
			item.add_child(icon)
			if int(entry["count"]) > 1:
				item.add_child(_label("×%d" % int(entry["count"]), 12, DIM))
			row.add_child(item)
		section.add_child(row)
	return section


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
	row.add_child(Icons.resource(glyph, 18.0, Glyph.COLORS.get(glyph, Color.WHITE)))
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
