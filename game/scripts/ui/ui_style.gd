class_name UiStyle
extends RefCounted
## Общие шрифты и цвета интерфейса, которых нет в теме (`scenes/ui/theme.tres`).
## Шрифт один — встроенный шрифт Godot; заголовки — его утолщённый вариант.

const ACCENT := Color(0.86, 0.72, 0.42)
const TEXT := Color(0.9, 0.91, 0.95)
const DIM := Color(0.62, 0.65, 0.74)

static var _title: FontVariation


## Шрифт заголовков: встроенный шрифт с утолщением.
static func title_font() -> Font:
	if _title == null:
		_title = FontVariation.new()
		_title.base_font = ThemeDB.fallback_font
		_title.variation_embolden = 0.55
	return _title
