class_name Icons
extends RefCounted
## Значки интерфейса: картинка из `res://assets/icons/<раздел>/<имя>.png` (или `.svg`,
## `.webp`), если художник её положил, иначе нарисованная заглушка ([Glyph], [FaceIcon]).
## Все места интерфейса, где рисуется значок, берут его здесь.
##
## Разделы:
## - `units/<вид отряда>` (заглушка — пешка или корабль по классу);
## - `structures/<вид постройки>` (`bastion`, `city`, `factory`);
## - `resources/<ресурс>` (`capacity`, `materiel`, `forge`, `cache`, `reinforcement`,
##   `any`, `objective`, `command`, `income`);
## - `orders/<вид приказа>` (`advance`, `deploy`, `dominate`, `strategize`);
## - `faces/<грань>` (`offence`, `defence`, `morale`) — значки кубиков и жетонов боя.
## Картинка квадратная, на прозрачном фоне. Значки отрядов, построек, ресурсов и приказов
## светлые: интерфейс красит их через `modulate` (цветом фракции или своим цветом вида).
## Значки граней цветные (как на кубиках) и не перекрашиваются.

const ROOT := "res://assets/icons/"
const EXTENSIONS := ["png", "svg", "webp"]
const CATEGORIES := ["units", "structures", "resources", "orders", "faces"]

static var _cache: Dictionary = {}


## Забыть найденные картинки (тесты подменяют корни [Assets]).
static func clear_cache() -> void:
	_cache.clear()


## Картинка значка или `null`, если файла нет.
static func texture(category: String, icon_name: String) -> Texture2D:
	var key := category + "/" + icon_name
	if _cache.has(key):
		return _cache[key]
	var found := Assets.texture("icons/" + key)
	_cache[key] = found
	return found


## Значок: картинка, а без неё — заглушка `glyph`, окрашенная в `tint`.
static func make(category: String, icon_name: String, glyph: String, size: float,
		tint := Color(0, 0, 0, 0)) -> Control:
	var picture := texture(category, icon_name)
	if picture == null:
		return Glyph.make(glyph, size, tint)
	return _rect(picture, size, tint)


## Значок грани кубика или боевого жетона (`token` — в кружке жетона).
static func face(face_name: String, size := 16.0, token := false) -> Control:
	var picture := texture("faces", face_name)
	if picture == null:
		return FaceIcon.make(face_name, size, token)
	return _rect(picture, size)


## Значок вида отряда; заглушка — по классу (`ground`, `ship`).
static func unit(kind: String, unit_class: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	return make("units", kind, "ship" if unit_class == "ship" else "ground", size, tint)


static func structure(kind: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	return make("structures", kind, kind, size, tint)


## Значок ресурса и счётчика (снабжение, жетоны, цель, вместимость, доход, командование).
static func resource(resource_name: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	var glyph := resource_name if resource_name != "capacity" else "capacity"
	return make("resources", resource_name, glyph, size, tint)


## Значок вида приказа.
static func order(kind: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	return make("orders", kind, kind, size, tint)


static func _rect(picture: Texture2D, size: float, tint := Color(0, 0, 0, 0)) -> TextureRect:
	var rect := TextureRect.new()
	rect.texture = picture
	rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rect.custom_minimum_size = Vector2(size, size)
	rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if tint.a > 0.0:
		rect.modulate = tint
	return rect
