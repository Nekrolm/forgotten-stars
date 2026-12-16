class_name CardArt
extends Control
## Картинка карты. Если художник положил `res://assets/cards/<card_id>.png` (`.svg`,
## `.webp`), показывается она (обрезается по рамке с сохранением пропорций). Иначе рисуется
## заглушка: отвлечённый узор в палитре фракции, одинаковый для одной и той же карты
## (зерно — хэш идентификатора карты). Мотив свой у каждой фракции: у Стражей лучи маяка
## и стрельчатые арки, у Хора круги звука, у Наследия осколки, у кланов плиты и балки.

const PALETTES := {
	"wardens": [Color(0.06, 0.08, 0.2), Color(0.25, 0.4, 0.95), Color(0.93, 0.9, 0.8), Color(0.85, 0.68, 0.32)],
	"choir": [Color(0.12, 0.04, 0.06), Color(0.7, 0.1, 0.22), Color(0.88, 0.82, 0.68), Color(0.72, 0.52, 0.22)],
	"remnant": [Color(0.03, 0.1, 0.1), Color(0.45, 0.92, 0.72), Color(0.86, 0.9, 0.95), Color(0.12, 0.16, 0.2)],
	"clans": [Color(0.12, 0.08, 0.04), Color(1.0, 0.78, 0.2), Color(0.6, 0.3, 0.14), Color(0.35, 0.36, 0.38)],
}
const NEUTRAL := [Color(0.07, 0.08, 0.12), Color(0.5, 0.55, 0.7), Color(0.85, 0.87, 0.92), Color(0.4, 0.42, 0.5)]

var card := ""
var faction := ""
var _seed := 0

## Загруженные картинки карт по пути файла: картинка декодируется один раз за партию, а не
## при каждой новой карточке (рука боя и лавка перестраиваются часто).
static var _textures: Dictionary = {}
## Пути, которые грузятся в фоне ([method preload_cards]).
static var _loading: Dictionary = {}


## Картинка карты: файл художника или узор-заглушка.
static func make(card_id: String, faction_id: String, art_size: Vector2) -> Control:
	var picture := texture_for(card_id)
	if picture != null:
		var rect := TextureRect.new()
		rect.texture = picture
		rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
		rect.custom_minimum_size = art_size
		rect.clip_contents = true
		rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
		return rect
	var art := CardArt.new()
	art.card = card_id
	art.faction = faction_id
	art._seed = hash(card_id)
	art.custom_minimum_size = art_size
	art.clip_contents = true
	art.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return art


## Файл картинки карты или `null`.
static func texture_for(card_id: String) -> Texture2D:
	var path := Assets.find("cards/" + card_id, Assets.IMAGE_EXTENSIONS)
	# Вне проекта (корни тестов) картинки не импортированы и не запоминаются.
	if not path.begins_with("res://"):
		return Assets.texture("cards/" + card_id)
	if _textures.has(path):
		return _textures[path]
	var texture: Texture2D
	if _loading.has(path):
		# Фоновая загрузка ещё идёт — дождаться её (обычно она уже закончилась).
		texture = ResourceLoader.load_threaded_get(path) as Texture2D
		_loading.erase(path)
	else:
		texture = load(path) as Texture2D
	_textures[path] = texture
	return texture


## Начать фоновую загрузку картинок этих карт (в начале партии): к первому показу карты
## картинка уже готова.
static func preload_cards(card_ids: Array) -> void:
	for card_id: String in card_ids:
		var path := Assets.find("cards/" + card_id, Assets.IMAGE_EXTENSIONS)
		if not path.begins_with("res://") or _textures.has(path) or _loading.has(path):
			continue
		if ResourceLoader.load_threaded_request(path, "Texture2D") == OK:
			_loading[path] = true


## Сколько картинок карт уже в памяти (для тестов).
static func cached_count() -> int:
	return _textures.size()


## Готова ли картинка карты без ожидания: в памяти или загружена в фоне.
static func is_ready(card_id: String) -> bool:
	var path := Assets.find("cards/" + card_id, Assets.IMAGE_EXTENSIONS)
	if _textures.has(path):
		return true
	return _loading.has(path) and ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_LOADED


func _draw() -> void:
	var palette: Array = PALETTES.get(faction, NEUTRAL)
	var rng := RandomNumberGenerator.new()
	rng.seed = _seed
	var w := size.x
	var h := size.y
	# Картинка могла уступить всё место тексту: рисовать нечего.
	if w < 4.0 or h < 4.0:
		return
	var base: Color = palette[0]
	var main: Color = palette[1]
	var light: Color = palette[2]
	var accent: Color = palette[3]
	# Фон: вертикальный переход от тёмного к чуть подсвеченному.
	var bands := 8
	for index in bands:
		var t := float(index) / bands
		draw_rect(Rect2(0, h * t, w, h / bands + 1.0), base.lerp(main.darkened(0.55), t * 0.8))
	match faction:
		"wardens":
			_wardens(rng, w, h, main, light, accent)
		"choir":
			_choir(rng, w, h, main, light, accent)
		"remnant":
			_remnant(rng, w, h, main, light, accent)
		"clans":
			_clans(rng, w, h, main, light, accent)
		_:
			_choir(rng, w, h, main, light, accent)
	# Виньетка по краям: картинка не спорит с текстом карты.
	for index in 4:
		var inset := float(index) * 2.0
		draw_rect(Rect2(inset, inset, w - inset * 2.0, h - inset * 2.0), Color(0, 0, 0, 0.12), false, 2.0)


## Стражи: луч маяка из точки, стрельчатые арки на горизонте.
func _wardens(rng: RandomNumberGenerator, w: float, h: float, main: Color, light: Color, accent: Color) -> void:
	var source := Vector2(rng.randf_range(0.2, 0.8) * w, rng.randf_range(0.15, 0.4) * h)
	var spread := rng.randf_range(0.25, 0.6)
	var direction := rng.randf_range(0.3, 2.8)
	for index in 3:
		var a := direction - spread / 2.0 + spread * index / 2.0
		var far := source + Vector2(cos(a), sin(a)) * (w + h)
		var side := Vector2(-sin(a), cos(a)) * (w * 0.06 * (index + 1))
		draw_colored_polygon(PackedVector2Array([source, far + side, far - side]), Color(light, 0.08 + 0.04 * index))
	var arches := rng.randi_range(3, 5)
	for index in arches:
		var x := (index + 0.5) / arches * w + rng.randf_range(-4, 4)
		var width := w / arches * rng.randf_range(0.45, 0.7)
		var top := h * rng.randf_range(0.45, 0.7)
		_arch(Vector2(x, h + 2.0), width, h - top, main.darkened(0.25))
		_arch(Vector2(x, h + 2.0), width * 0.5, (h - top) * 0.7, Color(accent, 0.5))
	draw_circle(source, h * 0.08, light)
	draw_circle(source, h * 0.14, Color(light, 0.25))


func _arch(base: Vector2, width: float, height: float, color: Color) -> void:
	var points := PackedVector2Array([base + Vector2(-width / 2.0, 0), base + Vector2(-width / 2.0, -height * 0.55)])
	for index in 9:
		var t := float(index) / 8.0
		var x := lerpf(-width / 2.0, width / 2.0, t)
		var y := -height * 0.55 - (1.0 - absf(t * 2.0 - 1.0) ** 1.6) * height * 0.45
		points.append(base + Vector2(x, y))
	points.append(base + Vector2(width / 2.0, 0))
	draw_colored_polygon(points, color)


## Хор: круги звука от раструба, рёбра.
func _choir(rng: RandomNumberGenerator, w: float, h: float, main: Color, light: Color, accent: Color) -> void:
	var centre := Vector2(rng.randf_range(0.25, 0.75) * w, rng.randf_range(0.35, 0.75) * h)
	var rings := rng.randi_range(4, 7)
	for index in rings:
		var radius := (index + 1) * (w / rings) * 0.55
		draw_arc(centre, radius, 0.0, TAU, 48, Color(main.lightened(0.2), 0.55 - index * 0.06), maxf(1.0, h / 40.0), true)
	for index in rng.randi_range(4, 7):
		var x := rng.randf_range(0.0, w)
		draw_line(Vector2(x, h), Vector2(x + rng.randf_range(-12, 12), h * rng.randf_range(0.4, 0.8)),
			Color(light, 0.35), maxf(1.0, w / 60.0))
	draw_circle(centre, h * 0.11, accent)
	draw_circle(centre, h * 0.06, Color(0.08, 0.03, 0.03))
	draw_circle(centre, h * 0.025, light)


## Наследие: парящие осколки и обруч света.
func _remnant(rng: RandomNumberGenerator, w: float, h: float, main: Color, light: Color, accent: Color) -> void:
	var centre := Vector2(rng.randf_range(0.3, 0.7) * w, rng.randf_range(0.35, 0.65) * h)
	draw_arc(centre, h * 0.32, 0.0, TAU, 48, Color(main, 0.7), maxf(1.0, h / 30.0), true)
	for index in rng.randi_range(5, 9):
		var at := Vector2(rng.randf_range(0.05, 0.95) * w, rng.randf_range(0.1, 0.9) * h)
		var length := rng.randf_range(0.12, 0.3) * h
		var width := length * rng.randf_range(0.2, 0.4)
		var angle := rng.randf_range(-0.6, 0.6)
		var along := Vector2(sin(angle), -cos(angle))
		var across := Vector2(cos(angle), sin(angle))
		var shard := PackedVector2Array([at - along * length, at + across * width, at + along * length * 0.6,
			at - across * width])
		draw_colored_polygon(shard, Color(light if index % 3 else main, 0.55 + rng.randf() * 0.3))
		draw_polyline(shard + PackedVector2Array([shard[0]]), Color(accent, 0.6), 1.0, true)
	draw_circle(centre, h * 0.07, light)


## Кланы: наваренные плиты, балка, сигнальная полоса.
func _clans(rng: RandomNumberGenerator, w: float, h: float, main: Color, light: Color, accent: Color) -> void:
	for index in rng.randi_range(5, 8):
		var at := Vector2(rng.randf_range(-0.1, 0.9) * w, rng.randf_range(0.2, 0.9) * h)
		var plate := Vector2(rng.randf_range(0.15, 0.4) * w, rng.randf_range(0.15, 0.35) * h)
		var color := accent.darkened(rng.randf() * 0.4) if index % 2 else light.darkened(0.2 + rng.randf() * 0.3)
		draw_rect(Rect2(at, plate), color)
		draw_rect(Rect2(at, plate), color.darkened(0.5), false, 1.0)
	var y := rng.randf_range(0.25, 0.55) * h
	draw_line(Vector2(0, y), Vector2(w, y + rng.randf_range(-h * 0.2, h * 0.2)), accent.darkened(0.4), h * 0.08)
	# Сигнальная полоса: косые жёлтые и тёмные клетки.
	var stripe := h * 0.12
	var top := h - stripe
	var step := stripe * 1.2
	var x := -stripe
	var index := 0
	while x < w + stripe:
		draw_colored_polygon(PackedVector2Array([Vector2(x, h), Vector2(x + step, h), Vector2(x + step + stripe, top),
			Vector2(x + stripe, top)]), main if index % 2 == 0 else Color(0.08, 0.07, 0.06))
		x += step
		index += 1
