class_name TileMini
extends Control
## Маленький рисунок стороны системы для руки систем при подготовке поля: четыре четверти,
## как они лягут на поле. Мир — портрет планеты ([PlanetSwatch], тот же облик, что на
## карте) и поверх него те же значки, что на плашке области ([AreaPlates]) и в легенде:
## вместимость и доход с числами, значок ресурса, бледный значок места для цели. Пустота —
## кольцо пыли и вместимость посередине.
##
## Данные четверти для тестов — мета `data` у её узла `Quadrant_<nw|ne|se|sw>`:
## `{"kind", "capacity", "materiel", "asset", "objective"}`.

const QUADRANTS := {"nw": Vector2(0, 0), "ne": Vector2(1, 0), "se": Vector2(1, 1), "sw": Vector2(0, 1)}
const WORLD_COLOR := Color(0.13, 0.14, 0.19)
const VOID_COLOR := Color(0.04, 0.05, 0.1)
const DUST_COLOR := Color(0.3, 0.4, 0.6, 0.6)
const NUMBER_COLOR := Color(1.0, 0.97, 0.88)
const BACKING := Color(0.03, 0.04, 0.07, 0.72)

## Области по четвертям: `{"nw": AreaDef, "ne": ..., "se": ..., "sw": ...}`.
var layout: Dictionary = {}
## Вместимость пустоты: в описании области её нет.
var void_capacity := 0


static func make(side_layout: Dictionary, side := 108.0, capacity_of_void := 0) -> TileMini:
	var mini := TileMini.new()
	mini.custom_minimum_size = Vector2(side, side)
	mini.size = Vector2(side, side)
	mini.mouse_filter = Control.MOUSE_FILTER_IGNORE
	mini.layout = side_layout
	mini.void_capacity = capacity_of_void
	mini._rebuild()
	return mini


## Узел четверти (`nw`, `ne`, `se`, `sw`) или `null`.
func quadrant(key: String) -> Control:
	return get_node_or_null("Quadrant_" + key) as Control


func _rebuild() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var half := custom_minimum_size.x / 2.0
	for key: String in QUADRANTS:
		var def: Dictionary = layout.get(key, {})
		var world: bool = def.get("kind", "") == "world"
		var capacity := int(def.get("capacity", 0)) if world else void_capacity
		var cell := Control.new()
		cell.name = "Quadrant_" + key
		cell.mouse_filter = Control.MOUSE_FILTER_IGNORE
		cell.clip_contents = true
		cell.position = (QUADRANTS[key] * half + Vector2(1, 1)).round()
		cell.size = Vector2(half - 2, half - 2)
		cell.set_meta("data", {
			"kind": String(def.get("kind", "void")),
			"capacity": capacity,
			"materiel": int(def.get("materiel", 0)),
			"asset": String(def["asset"]) if def.get("asset") != null else "",
			"objective": world and bool(def.get("objective", true)),
		})
		var back := ColorRect.new()
		back.color = WORLD_COLOR if world else VOID_COLOR
		back.mouse_filter = Control.MOUSE_FILTER_IGNORE
		back.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		cell.add_child(back)
		if world:
			# Портрет планеты во всю четверть: крупнее у вместительного мира, как на поле.
			var swatch := PlanetSwatch.make(String(def["id"]), cell.size.x)
			swatch.name = "Planet"
			swatch.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
			swatch.pivot_offset = cell.size / 2.0
			swatch.scale = Vector2.ONE * (0.82 + 0.1 * float(capacity))
			cell.add_child(swatch)
		else:
			back.draw.connect(_draw_dust.bind(back))
		var holder := CenterContainer.new()
		holder.mouse_filter = Control.MOUSE_FILTER_IGNORE
		holder.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		cell.add_child(holder)
		var plate := PanelContainer.new()
		plate.name = "Plate"
		plate.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var style := StyleBoxFlat.new()
		style.bg_color = BACKING
		style.set_corner_radius_all(3)
		style.content_margin_left = 2.0
		style.content_margin_right = 2.0
		style.content_margin_top = 0.0
		style.content_margin_bottom = 1.0
		plate.add_theme_stylebox_override("panel", style)
		holder.add_child(plate)
		var grid := GridContainer.new()
		grid.name = "Icons"
		grid.columns = 2
		grid.mouse_filter = Control.MOUSE_FILTER_IGNORE
		grid.add_theme_constant_override("h_separation", 3)
		grid.add_theme_constant_override("v_separation", 0)
		plate.add_child(grid)
		grid.add_child(_stat("capacity", str(capacity)))
		if not world:
			grid.columns = 1
		else:
			_fill_world(grid, def)
		add_child(cell)


func _fill_world(grid: GridContainer, def: Dictionary) -> void:
	var icon := _icon_size()
	if int(def.get("materiel", 0)) > 0:
		grid.add_child(_stat("materiel", "+%d" % int(def["materiel"])))
	else:
		grid.add_child(_gap())
	if def.get("asset") != null:
		var asset := String(def["asset"])
		var mark := Icons.resource(asset, icon, Glyph.COLORS.get(asset, Color.WHITE))
		mark.name = "Asset"
		mark.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		grid.add_child(mark)
	elif bool(def.get("objective", true)):
		grid.add_child(_gap())
	if bool(def.get("objective", true)):
		var slot := Icons.resource("objective", icon, Color(0.8, 0.8, 0.8, 0.7))
		slot.name = "ObjectiveSlot"
		slot.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		grid.add_child(slot)


func _gap() -> Control:
	var gap := Control.new()
	gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return gap


func _icon_size() -> float:
	return clampf(roundf(custom_minimum_size.x * 0.115), 10.0, 18.0)


func _stat(kind: String, text: String) -> Control:
	var item := HBoxContainer.new()
	item.name = kind.capitalize()
	item.mouse_filter = Control.MOUSE_FILTER_IGNORE
	item.alignment = BoxContainer.ALIGNMENT_CENTER
	item.add_theme_constant_override("separation", 1)
	item.add_child(Icons.resource(kind, _icon_size(), Glyph.COLORS.get(kind, Color.WHITE)))
	var number := Label.new()
	number.name = "Value"
	number.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	number.mouse_filter = Control.MOUSE_FILTER_IGNORE
	number.text = text
	number.add_theme_font_size_override("font_size", int(_icon_size()))
	number.add_theme_color_override("font_color", NUMBER_COLOR)
	item.add_child(number)
	return item


func _draw_dust(back: Control) -> void:
	back.draw_arc(back.size / 2.0, minf(back.size.x, back.size.y) * 0.42, 0.0, TAU, 24, DUST_COLOR, 1.0)
