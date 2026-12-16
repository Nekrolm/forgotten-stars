class_name PlanetTip
extends PanelContainer
## Окошко-подсказка над миром под мышью: название, вместимость, доход и значок ресурса,
## владелец, цель, отряды и постройки значками по владельцам. Только то, что открыто
## в виде партии. Значки — простые фигуры ([Glyph]); картинки появятся позже.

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
	column.add_theme_constant_override("separation", 4)
	add_child(column)
	var title := _label(names.area(world_area), 16, Color(0.96, 0.92, 0.8))
	if owners.size() == 1:
		title.add_theme_color_override("font_color", _color(view, int(owners[0])).lightened(0.45))
	column.add_child(title)

	var stats := HBoxContainer.new()
	stats.mouse_filter = Control.MOUSE_FILTER_IGNORE
	stats.add_theme_constant_override("separation", 6)
	_stat(stats, "capacity", str(int(info["capacity"])))
	if int(def.get("materiel", 0)) > 0:
		_stat(stats, "materiel", "+%d" % int(def["materiel"]))
	if def.get("asset") != null:
		stats.add_child(Glyph.make(String(def["asset"]), 16.0))
	column.add_child(stats)

	var owner_text := tr("ui.uncontrolled")
	var owner_color := DIM
	if owners.size() > 1:
		owner_text = tr("ui.contested")
		owner_color = Color(1.0, 0.75, 0.6)
	elif owners.size() == 1:
		owner_text = names.seat(int(owners[0]))
		owner_color = _color(view, int(owners[0])).lightened(0.45)
	column.add_child(_label(owner_text, 13, owner_color))

	for token: Dictionary in view.get("objectives", []):
		if int(token["area"]) == world_area:
			var row := HBoxContainer.new()
			row.mouse_filter = Control.MOUSE_FILTER_IGNORE
			row.add_theme_constant_override("separation", 4)
			var seat := int(token["owner"])
			row.add_child(Glyph.make("objective", 14.0, _color(view, seat).lightened(0.3)))
			row.add_child(_label(Texts.fmt("ui.objective_of", {"who": names.faction(seat)}), 13, DIM))
			column.add_child(row)

	# Отряды и постройки по владельцам: значок, число; дрогнувшие отдельно и тускло.
	var pieces := {}
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) != world_area:
			continue
		var key := "%d|%s|%s" % [int(unit["owner"]), unit["class"], unit["routed"]]
		if not pieces.has(key):
			pieces[key] = {"owner": int(unit["owner"]), "glyph": String(unit["class"]), "count": 0,
				"routed": bool(unit["routed"]), "kinds": []}
		pieces[key]["count"] += 1
		var kind := names.unit_kind(String(unit["kind"]))
		if not pieces[key]["kinds"].has(kind):
			pieces[key]["kinds"].append(kind)
	for structure: Dictionary in view.get("structures", []):
		if int(structure["area"]) != world_area:
			continue
		var key := "%d|%s" % [int(structure["owner"]), structure["kind"]]
		if not pieces.has(key):
			pieces[key] = {"owner": int(structure["owner"]), "glyph": String(structure["kind"]),
				"count": 0, "routed": false, "kinds": [tr("structure." + String(structure["kind"]))]}
		pieces[key]["count"] += 1
	if not pieces.is_empty():
		var row := HFlowContainer.new()
		row.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_theme_constant_override("h_separation", 8)
		row.custom_minimum_size.x = 150
		for key: String in pieces:
			var piece: Dictionary = pieces[key]
			var color := _color(view, int(piece["owner"])).lightened(0.25)
			if piece["routed"]:
				color = Color(color, 0.45)
			var item := HBoxContainer.new()
			item.mouse_filter = Control.MOUSE_FILTER_IGNORE
			item.add_theme_constant_override("separation", 1)
			item.add_child(Glyph.make(String(piece["glyph"]), 16.0, color))
			if int(piece["count"]) > 1:
				item.add_child(_label("×%d" % int(piece["count"]), 12, DIM))
			row.add_child(item)
		column.add_child(row)
	visible = true
	reset_size()
	follow_mouse()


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
	row.add_child(Glyph.make(glyph, 15.0))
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
