class_name CardTile
extends Button
## Боевая карта в интерфейсе боя: название, постоянные значки и короткий текст. Полный
## текст карты — во всплывающей подсказке. Рубашка (`back`) — карта соперника на руке:
## лицо не показывается никогда.

const FACE_SIZE := Vector2(150, 126)
const SMALL_SIZE := Vector2(132, 54)
const BACK_SIZE := Vector2(20, 30)
const CHOSEN_COLOR := Color(1.0, 0.85, 0.3)

var card := ""
var back := false
var small := false
var chosen := false


## Карта лицом: `card_data` — запись из `StarsSession.content().combat_cards`.
static func face_up(card_data: Dictionary, compact := false) -> CardTile:
	var tile := CardTile.new()
	tile.card = String(card_data.get("id", ""))
	tile.small = compact
	tile._build(card_data)
	return tile


## Рубашка карты соперника. `is_chosen` — карта выбрана и лежит лицом вниз.
static func card_back(is_chosen := false) -> CardTile:
	var tile := CardTile.new()
	tile.back = true
	tile.chosen = is_chosen
	tile.custom_minimum_size = BACK_SIZE
	tile.focus_mode = Control.FOCUS_NONE
	tile.mouse_filter = Control.MOUSE_FILTER_PASS
	tile.add_theme_stylebox_override("normal", _style(Color(0.22, 0.12, 0.16) if not is_chosen
		else Color(0.3, 0.24, 0.1), CHOSEN_COLOR if is_chosen else Color(0.45, 0.3, 0.35)))
	tile.add_theme_stylebox_override("hover", tile.get_theme_stylebox("normal"))
	tile.add_theme_stylebox_override("disabled", tile.get_theme_stylebox("normal"))
	return tile


func _build(card_data: Dictionary) -> void:
	auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	custom_minimum_size = SMALL_SIZE if small else FACE_SIZE
	focus_mode = Control.FOCUS_NONE
	clip_contents = true
	tooltip_text = tr("combat_card_text." + card)
	var normal := _style(Color(0.1, 0.11, 0.16, 0.97), Color(0.35, 0.38, 0.48))
	add_theme_stylebox_override("normal", normal)
	add_theme_stylebox_override("disabled", normal)
	add_theme_stylebox_override("hover", _style(Color(0.15, 0.16, 0.22, 0.98), CHOSEN_COLOR.darkened(0.2)))
	add_theme_stylebox_override("pressed", _style(Color(0.2, 0.18, 0.1, 0.98), CHOSEN_COLOR))
	add_theme_stylebox_override("focus", StyleBoxEmpty.new())
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 6)
	column.add_theme_constant_override("separation", 3)
	add_child(column)
	var title := Label.new()
	title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	title.text = tr("combat_card." + card)
	title.add_theme_font_size_override("font_size", 13 if small else 14)
	title.add_theme_color_override("font_color", Color(0.96, 0.92, 0.8))
	title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	title.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(title)
	var icons := HBoxContainer.new()
	icons.mouse_filter = Control.MOUSE_FILTER_IGNORE
	icons.add_theme_constant_override("separation", 2)
	var values: Dictionary = card_data.get("icons", {})
	for face: String in ["offence", "defence", "morale"]:
		for _i in int(values.get(face, 0)):
			icons.add_child(FaceIcon.make(face, 13.0))
	column.add_child(icons)
	if small:
		return
	var text := Label.new()
	text.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	text.text = tr("combat_card_short." + card)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.add_theme_font_size_override("font_size", 11)
	text.add_theme_color_override("font_color", Color(0.75, 0.78, 0.86))
	text.size_flags_vertical = Control.SIZE_EXPAND_FILL
	text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(text)


## Выделить карту золотой рамкой: выбрана в этом раунде, только что раскрыта или доступна
## для выбора.
func mark(selected: bool) -> void:
	if back:
		return
	var border := CHOSEN_COLOR if selected else Color(0.35, 0.38, 0.48)
	add_theme_stylebox_override("normal", _style(Color(0.1, 0.11, 0.16, 0.97), border))
	add_theme_stylebox_override("disabled", get_theme_stylebox("normal"))


## Полный текст карты в подсказке переносится по словам.
func _make_custom_tooltip(for_text: String) -> Object:
	if for_text.is_empty():
		return null
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = "%s\n%s" % [tr("combat_card." + card), for_text] if not back else for_text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size = Vector2(320, 0)
	return label


static func _style(background: Color, border: Color) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = background
	style.border_color = border
	style.set_border_width_all(2)
	style.set_corner_radius_all(5)
	style.set_content_margin_all(4)
	return style
