class_name UpgradeChip
extends PanelContainer
## Маленькая карточка улучшения приказа: название; применённое в этом раунде — тусклое
## с отметкой. Полный текст — в подсказке. Стоит в заголовке полосы режима того приказа,
## к которому относится улучшение, и в панели фракции.

const COLOR := Color(0.45, 0.85, 0.75)

var upgrade := ""


static func make(upgrade_id: String, names: Names, used := false) -> UpgradeChip:
	var chip := UpgradeChip.new()
	chip.upgrade = upgrade_id
	var text := "%s\n%s" % [names.order_upgrade(upgrade_id),
		TranslationServer.translate("order_upgrade_text." + upgrade_id)]
	if used:
		text += "\n\n" + TranslationServer.translate("ui.upgrade_used")
	chip.tooltip_text = text
	chip.mouse_filter = Control.MOUSE_FILTER_PASS
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.07, 0.14, 0.14, 0.95)
	style.border_color = COLOR.darkened(0.5) if used else COLOR
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.set_content_margin_all(4)
	chip.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 4)
	var order := String((CardFace.catalog["upgrade"] as Dictionary).get(upgrade_id, {}).get("order", ""))
	if not order.is_empty() and not used:
		row.add_child(Icons.order(order, 13.0, COLOR))
	var title := Label.new()
	title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	title.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title.text = ("✓ " if used else "") + names.order_upgrade(upgrade_id)
	title.add_theme_font_size_override("font_size", 12)
	title.add_theme_color_override("font_color", Color(0.55, 0.6, 0.62) if used else Color(0.85, 1.0, 0.95))
	row.add_child(title)
	chip.add_child(row)
	chip.set_meta("used", used)
	return chip


## Наведение: карта улучшения целиком, под ней — отметка «применено в этом раунде».
func _make_custom_tooltip(for_text: String) -> Object:
	if for_text.is_empty():
		return null
	var box := VBoxContainer.new()
	var face := CardFace.of("upgrade", upgrade, CardFace.Layout.FULL)
	face.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(face)
	if get_meta("used", false):
		var label := Label.new()
		label.text = TranslationServer.translate("ui.upgrade_used")
		label.add_theme_color_override("font_color", Color(0.6, 0.65, 0.7))
		box.add_child(label)
	return box
