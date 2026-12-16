class_name SchemeChip
extends Control
## Замысел в игре маленькой картой: уменьшенное лицо карты ([CardFace] вида `MINI`:
## название, картинка, вид карты); наведение показывает карту целиком с текстом. Стоит
## в своей панели, в панели фракции (сводка и колоды, у соперника тоже: замысел в игре
## открыт), на полосе раскрытия и на шаге событий, когда новый замысел вытеснит прежний.

## Масштаб карты: в узкой панели и на полосе (`compact`) и в панели фракции.
const COMPACT_SCALE := 0.5
const SCALE := 0.72

var card := ""


static func make(card_id: String, _names: Names = null, compact := false) -> SchemeChip:
	var chip := SchemeChip.new()
	chip.name = "Scheme"
	chip.card = card_id
	chip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var face := CardFace.shown("event", card_id, CardFace.Layout.MINI)
	var holder := CardFace.shrink(face, COMPACT_SCALE if compact else SCALE)
	chip.custom_minimum_size = holder.custom_minimum_size
	chip.add_child(holder)
	return chip


## Лицо карты замысла.
func face() -> CardFace:
	return CardFace.face_of(get_child(0)) if get_child_count() > 0 else null
