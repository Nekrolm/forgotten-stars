class_name SchemeChip
extends PanelContainer
## Маленькая карточка замысла: название, значок окна; наведение показывает карту целиком
## ([CardFace]). Стоит в своей панели, в панели соперника и на полосе, когда замысел можно
## применить.

const COLOR := Color(0.75, 0.6, 1.0)

var card := ""


static func make(card_id: String, names: Names, compact := false) -> SchemeChip:
	var chip := SchemeChip.new()
	chip.card = card_id
	chip.tooltip_text = "%s\n%s" % [names.event_card(card_id), TranslationServer.translate("event_text." + card_id)]
	chip.mouse_filter = Control.MOUSE_FILTER_PASS
	var faction := String((CardFace.catalog["event"] as Dictionary).get(card_id, {}).get("faction", ""))
	var color: Color = SectorMap.FACTION_COLORS.get(faction, COLOR)
	var style := StyleBoxFlat.new()
	style.bg_color = CardFace.PAPER
	style.border_color = color
	style.set_border_width_all(1)
	style.border_width_left = 3
	style.set_corner_radius_all(4)
	style.set_content_margin_all(4 if compact else 6)
	chip.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 5)
	var mark := Label.new()
	mark.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	mark.text = "◆"
	mark.add_theme_color_override("font_color", COLOR)
	mark.add_theme_font_size_override("font_size", 12 if compact else 14)
	row.add_child(mark)
	var title := Label.new()
	title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	title.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title.text = names.event_card(card_id)
	if compact:
		# В узкой панели игрока длинное название обрезается, полное — на карте в подсказке.
		title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		title.custom_minimum_size = Vector2(minf(title.get_theme_font("font").get_string_size(
			title.text, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x + 2.0, 150.0), 0)
	title.add_theme_font_size_override("font_size", 12 if compact else 14)
	title.add_theme_color_override("font_color", Color(0.92, 0.88, 1.0))
	row.add_child(title)
	chip.add_child(row)
	return chip


## Наведение: карта замысла целиком.
func _make_custom_tooltip(for_text: String) -> Object:
	if for_text.is_empty():
		return null
	var face := CardFace.of("event", card, CardFace.Layout.FULL)
	face.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return face
