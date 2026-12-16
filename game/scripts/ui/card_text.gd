class_name CardText
extends RefCounted
## Текст карты со значками вместо слов. В коротких текстах карт (таблица
## `combat_card_short`) значки граней пишутся метками `[offence]`, `[defence]`, `[morale]`:
## вместо метки стоит значок грани ([Icons]). Короткий текст показывается только так.
##
## Полный текст боевой карты делится на две части: общая способность и способность отряда
## через ` / `. Часть отряда начинается с перечня отрядов до двоеточия («Дозорные или
## Фонарный фрегат: …»); карта показывает вместо перечня значки отрядов. Формат проверяет
## тест текстов (`tests/texts.gd`).

const MARKS := ["offence", "defence", "morale"]
const SEPARATOR := " / "


## Метки значков в тексте по порядку.
static func marks(text: String) -> Array:
	var result: Array = []
	var regex := RegEx.create_from_string("\\[([a-z_]+)\\]")
	for found in regex.search_all(text):
		result.append(found.get_string(1))
	return result


## Заполнить `label` текстом с метками: значки размером `icon_size`.
static func fill(label: RichTextLabel, text: String, icon_size: int) -> void:
	label.clear()
	var rest := text
	while not rest.is_empty():
		var start := rest.find("[")
		var finish := rest.find("]", start) if start >= 0 else -1
		if start < 0 or finish < 0:
			label.add_text(rest)
			break
		var mark := rest.substr(start + 1, finish - start - 1)
		if not MARKS.has(mark):
			label.add_text(rest.substr(0, finish + 1))
			rest = rest.substr(finish + 1)
			continue
		label.add_text(rest.substr(0, start))
		label.add_image(face_texture(mark), icon_size, icon_size, face_tint(mark), INLINE_ALIGNMENT_CENTER)
		rest = rest.substr(finish + 1)


## Картинка значка грани: файл художника (`icons/faces/<face>`) или значок с кубика.
static func face_texture(face: String) -> Texture2D:
	var picture := Icons.texture("faces", face)
	return picture if picture != null else DiceTray.face_texture(face)


## Цвет, которым рисуется [method face_texture]: светлый файл художника красится цветом
## грани, значок с кубика уже цветной.
static func face_tint(face: String) -> Color:
	return Icons.face_color(face) if Icons.texture("faces", face) != null else Color.WHITE


## Части полного текста боевой карты: `{"general": текст, "units": перечень, "unit": текст}`
## (пустые строки, если части нет). `has_unit` — есть ли у карты способность отряда.
static func split(text: String, has_general: bool, has_unit: bool) -> Dictionary:
	var result := {"general": "", "units": "", "unit": ""}
	var unit_part := ""
	if has_general and has_unit:
		var at := text.find(SEPARATOR)
		if at < 0:
			result["general"] = text
			return result
		result["general"] = text.substr(0, at)
		unit_part = text.substr(at + SEPARATOR.length())
	elif has_unit:
		unit_part = text
	else:
		result["general"] = text
		return result
	var colon := unit_part.find(": ")
	if colon < 0:
		result["unit"] = unit_part
	else:
		result["units"] = unit_part.substr(0, colon)
		result["unit"] = unit_part.substr(colon + 2)
		# Первая буква способности после перечня — заглавная.
		result["unit"] = String(result["unit"]).left(1).to_upper() + String(result["unit"]).substr(1)
	return result
