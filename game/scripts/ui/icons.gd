class_name Icons
extends RefCounted
## Значки интерфейса: картинка из `res://assets/icons/<раздел>/<имя>.png` (или `.svg`,
## `.webp`), если художник её положил, иначе нарисованная заглушка ([Glyph], [FaceIcon],
## знак [OrderToken]). Файл всегда важнее заглушки; все места интерфейса, где рисуется
## значок, берут его здесь (или картинку через [method texture]).
##
## Разделы:
## - `units/<вид отряда>` (заглушка — пешка или корабль по классу);
## - `structures/<вид постройки>` (`bastion`, `city`, `factory`);
## - `resources/<ресурс>` (`capacity`, `materiel`, `forge`, `cache`, `reinforcement`,
##   `any`, `objective`, `command`) — [constant RESOURCES];
## - `orders/<вид приказа>` (`advance`, `deploy`, `dominate`, `strategize`);
## - `faces/<грань>` (`offence`, `defence`, `morale`) — значки кубиков и жетонов боя.
## Картинка квадратная, на прозрачном фоне, светлая (белая): интерфейс красит её через
## `modulate` — цветом фракции, своим цветом вида или, у граней, постоянным цветом грани
## ([constant FaceIcon.COLORS], как на кубиках), чтобы атака, защита и дух читались
## одинаково на столе и в интерфейсе.

const CATEGORIES := ["units", "structures", "resources", "orders", "faces"]
## Значки ресурсов и счётчиков, которые просит интерфейс.
const RESOURCES := ["capacity", "materiel", "forge", "cache", "reinforcement", "any", "objective", "command"]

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


## Значок грани кубика или боевого жетона (`token` — в кружке жетона). Картинка
## художника красится постоянным цветом грани ([method face_color]).
static func face(face_name: String, size := 16.0, token := false) -> Control:
	var picture := texture("faces", face_name)
	if picture == null:
		return FaceIcon.make(face_name, size, token)
	if not token:
		return _rect(picture, size, face_color(face_name))
	# Жетон: тот же кружок, что у нарисованного значка, а знак — картинка.
	var holder := FaceIcon.make(face_name, size, true)
	holder.symbol = false
	var rect := _rect(picture, size * 0.62, face_color(face_name))
	rect.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	holder.add_child(rect)
	return holder


## Постоянный цвет грани: им красится картинка значка грани.
static func face_color(face_name: String) -> Color:
	return FaceIcon.COLORS.get(face_name, Color.WHITE)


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
