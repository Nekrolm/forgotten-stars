class_name MapLegend
extends PanelContainer
## Постоянная легенда карты в левом верхнем углу: что значат значки на плашках областей
## ([AreaPlates]) — вместимость, доход, жетоны ресурсов мира, цель. Значок и одно-два слова;
## подробности — в подсказке строки и в справочнике. Строка шторма видна, только когда
## на поле есть штормы ([method show_storms]). Легенду можно свернуть до заголовка;
## по умолчанию она развёрнута. На постановке боя карты нет, и легенда прячется.

## Строки легенды: значок ресурса и ключ подписи. Вместимость и доход — числа на плашке,
## остальное — значки без чисел.
const ROWS := [
	["capacity", "rules.icon_name_capacity", "rules.icon_capacity"],
	["materiel", "ui.legend_income", "rules.icon_materiel"],
	["forge", "rules.icon_name_forge", "rules.icon_forge"],
	["cache", "rules.icon_name_cache", "rules.icon_cache"],
	["reinforcement", "rules.icon_name_reinforcement", "rules.icon_reinforcement"],
	["any", "ui.legend_any", "rules.icon_any"],
	["objective", "rules.icon_name_objective", "rules.icon_objective"],
	["storm", "rules.icon_name_storm", "rules.icon_storm"],
]
const ICON_SIZE := 18.0

var _rows: VBoxContainer
var _toggle: Button


func _ready() -> void:
	name = "Legend"
	mouse_filter = Control.MOUSE_FILTER_STOP
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.04, 0.05, 0.08, 0.82)
	style.border_color = Color(0.25, 0.29, 0.38)
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.content_margin_left = 8.0
	style.content_margin_right = 6.0
	style.content_margin_top = 4.0
	style.content_margin_bottom = 6.0
	add_theme_stylebox_override("panel", style)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 3)
	add_child(column)
	var header := HBoxContainer.new()
	header.add_theme_constant_override("separation", 6)
	var title := Label.new()
	title.name = "Title"
	title.text = "ui.legend_title"
	title.add_theme_font_size_override("font_size", 12)
	title.add_theme_color_override("font_color", Color(0.66, 0.7, 0.78))
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	_toggle = Button.new()
	_toggle.name = "Toggle"
	_toggle.flat = true
	_toggle.focus_mode = Control.FOCUS_NONE
	_toggle.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_toggle.add_theme_font_size_override("font_size", 12)
	_toggle.custom_minimum_size = Vector2(20, 18)
	_toggle.pressed.connect(func() -> void: set_expanded(not is_expanded()))
	header.add_child(_toggle)
	column.add_child(header)
	_rows = VBoxContainer.new()
	_rows.name = "Rows"
	_rows.add_theme_constant_override("separation", 2)
	column.add_child(_rows)
	for row: Array in ROWS:
		var kind := String(row[0])
		var line := HBoxContainer.new()
		line.name = "Row_" + kind
		line.set_meta("kind", kind)
		line.add_theme_constant_override("separation", 6)
		line.mouse_filter = Control.MOUSE_FILTER_PASS
		line.tooltip_text = tr(String(row[2]))
		line.add_child(Icons.resource(kind, ICON_SIZE, Glyph.COLORS.get(kind, Color.WHITE)))
		var word := Label.new()
		word.text = String(row[1])
		word.add_theme_font_size_override("font_size", 13)
		word.add_theme_color_override("font_color", Color(0.86, 0.88, 0.93))
		line.add_child(word)
		_rows.add_child(line)
	set_expanded(true)


func is_expanded() -> bool:
	return _rows.visible


## Развернуть легенду или свернуть до заголовка.
func set_expanded(expanded: bool) -> void:
	_rows.visible = expanded
	_toggle.text = "−" if expanded else "+"
	_toggle.tooltip_text = tr("ui.legend_collapse" if expanded else "ui.legend_expand")
	reset_size()


## Показать строку шторма, если штормы на поле есть.
func show_storms(shown: bool) -> void:
	var line := _rows.get_node_or_null("Row_storm") as Control
	if line != null and line.visible != shown:
		line.visible = shown
		reset_size()


## Виды значков, которые объясняет легенда (видимые строки).
func kinds() -> Array:
	var result := []
	for line: Control in _rows.get_children():
		if line.visible:
			result.append(String(line.get_meta("kind")))
	return result
