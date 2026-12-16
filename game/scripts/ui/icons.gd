class_name Icons
extends RefCounted
## Значки интерфейса: картинка из `res://assets/icons/<раздел>/<имя>.png` (или `.svg`,
## `.webp`), если художник её положил, иначе нарисованная заглушка [Glyph].
##
## Разделы: `units/<вид отряда>`, `structures/<вид постройки>`, `resources/<ресурс>`
## (`capacity`, `materiel`, `forge`, `cache`, `reinforcement`, `any`). Картинка квадратная,
## на прозрачном фоне, светлая: интерфейс красит её цветом фракции через `modulate`.

const ROOT := "res://assets/icons/"
const EXTENSIONS := ["png", "svg", "webp"]

static var _cache: Dictionary = {}


## Картинка значка или `null`, если файла нет.
static func texture(category: String, icon_name: String) -> Texture2D:
	var key := category + "/" + icon_name
	if _cache.has(key):
		return _cache[key]
	var found: Texture2D = null
	for extension: String in EXTENSIONS:
		var path := "%s%s.%s" % [ROOT, key, extension]
		if ResourceLoader.exists(path):
			found = load(path) as Texture2D
			if found != null:
				break
	_cache[key] = found
	return found


## Значок: картинка, а без неё — заглушка `glyph`, окрашенная в `tint`.
static func make(category: String, icon_name: String, glyph: String, size: float,
		tint := Color(0, 0, 0, 0)) -> Control:
	var picture := texture(category, icon_name)
	if picture == null:
		return Glyph.make(glyph, size, tint)
	var rect := TextureRect.new()
	rect.texture = picture
	rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rect.custom_minimum_size = Vector2(size, size)
	rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if tint.a > 0.0:
		rect.modulate = tint
	return rect
