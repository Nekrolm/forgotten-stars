class_name OrderToken
extends Control
## Жетон приказа в интерфейсе: диск цвета фракции с кромкой и значком вида приказа —
## тот же жетон, что лежит на карте ([Tokens]). Рубашка (`kind` пустой) — знак фракции.
## Без диска (`plain`) рисуется только значок: так он стоит в строках и подсказках.
##
## Значки видов (контуры в квадрате 0..1, ось Y вниз): наступление — стрела вверх,
## развёртывание — стрела вниз на черту, господство — корона, стратегия — четырёхлучевая
## звезда-компас. Картинка художника `icons/orders/<kind>` (те же знаки, что на жетонах
## карты) заменяет нарисованный значок ([Icons]) и красится его цветом.

const KINDS := ["advance", "deploy", "dominate", "strategize"]
const SYMBOL_COLOR := Color(0.97, 0.93, 0.82)

var kind := ""
var faction := ""
var color := Color(0.5, 0.5, 0.6)
var plain := false

static var _textures: Dictionary = {}


## Жетон для интерфейса. `faction_id` даёт цвет диска и знак рубашки.
static func make(order_kind: String, faction_id: String, size_px := 28.0, is_plain := false) -> Control:
	var picture := Icons.texture("orders", order_kind) if not order_kind.is_empty() else null
	var token := OrderToken.new()
	token.kind = order_kind
	token.faction = faction_id
	token.color = SectorMap.FACTION_COLORS.get(faction_id, Color(0.5, 0.5, 0.6))
	token.plain = is_plain
	token.custom_minimum_size = Vector2(size_px, size_px)
	token.mouse_filter = Control.MOUSE_FILTER_IGNORE
	token.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	if picture != null:
		var rect := TextureRect.new()
		rect.texture = picture
		rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		rect.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		var inset := 0.0 if is_plain else size_px * 0.2
		rect.offset_left = inset
		rect.offset_top = inset
		rect.offset_right = -inset
		rect.offset_bottom = -inset
		rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
		# Светлая картинка красится так же, как нарисованный знак.
		rect.modulate = SYMBOL_COLOR if not is_plain or order_kind.is_empty() \
			or token.color == Color(0.5, 0.5, 0.6) else token.color
		token.add_child(rect)
		token.set_meta("picture", true)
	return token


## Контуры значка вида приказа в квадрате 0..1.
static func symbol(order_kind: String) -> Array:
	match order_kind:
		"advance":
			return [PackedVector2Array([Vector2(0.5, 0.1), Vector2(0.86, 0.5), Vector2(0.64, 0.5),
				Vector2(0.64, 0.9), Vector2(0.36, 0.9), Vector2(0.36, 0.5), Vector2(0.14, 0.5)])]
		"deploy":
			return [PackedVector2Array([Vector2(0.38, 0.08), Vector2(0.62, 0.08), Vector2(0.62, 0.4),
				Vector2(0.82, 0.4), Vector2(0.5, 0.72), Vector2(0.18, 0.4), Vector2(0.38, 0.4)]),
				PackedVector2Array([Vector2(0.14, 0.8), Vector2(0.86, 0.8), Vector2(0.86, 0.92),
				Vector2(0.14, 0.92)])]
		"dominate":
			return [PackedVector2Array([Vector2(0.12, 0.8), Vector2(0.12, 0.3), Vector2(0.32, 0.52),
				Vector2(0.5, 0.18), Vector2(0.68, 0.52), Vector2(0.88, 0.3), Vector2(0.88, 0.8)])]
		"strategize":
			var points := PackedVector2Array()
			for index in 8:
				var angle := -PI / 2.0 + TAU * index / 8.0
				var radius := 0.42 if index % 2 == 0 else 0.13
				points.append(Vector2(0.5, 0.5) + Vector2(cos(angle), sin(angle)) * radius)
			return [points]
	return []


func _draw() -> void:
	var side := minf(size.x, size.y)
	var offset := (size - Vector2(side, side)) / 2.0
	var centre := offset + Vector2(side, side) / 2.0
	if not plain:
		draw_circle(centre, side * 0.5, color.darkened(0.5))
		draw_circle(centre, side * 0.44, color.darkened(0.15))
		draw_arc(centre, side * 0.47, 0.0, TAU, 32, color.lightened(0.35), maxf(1.0, side / 16.0), true)
	if has_meta("picture"):
		return
	if kind.is_empty():
		var points := FactionMark.outline_points(faction)
		var inner := offset + Vector2(side, side) * 0.25
		for index in points.size():
			points[index] = inner + points[index] * side * 0.5
		draw_colored_polygon(points, color.lightened(0.55))
		return
	var scale := side * (1.0 if plain else 0.56)
	var origin := centre - Vector2(scale, scale) / 2.0
	var tint := SYMBOL_COLOR if not plain else (color if color != Color(0.5, 0.5, 0.6) else SYMBOL_COLOR)
	for polygon: PackedVector2Array in symbol(kind):
		var points := PackedVector2Array()
		for point in polygon:
			points.append(origin + point * scale)
		draw_colored_polygon(points, tint)


## Значок вида приказа картинкой (для `Button.icon`): файл художника или нарисованный.
## Файл художника светлый и идёт как есть (кнопка красит значок своим цветом), `tint`
## нужен только нарисованному.
static func texture(order_kind: String, size_px := 20, tint := SYMBOL_COLOR) -> Texture2D:
	var picture := Icons.texture("orders", order_kind)
	if picture != null:
		return picture
	var key := "%s:%d:%s" % [order_kind, size_px, tint.to_html()]
	if _textures.has(key):
		return _textures[key]
	var polygons := symbol(order_kind)
	var image := Image.create(size_px, size_px, false, Image.FORMAT_RGBA8)
	var samples := 3
	for y in size_px:
		for x in size_px:
			var hits := 0
			for sy in samples:
				for sx in samples:
					var p := Vector2((x + (sx + 0.5) / samples) / size_px, (y + (sy + 0.5) / samples) / size_px)
					for polygon: PackedVector2Array in polygons:
						if Geometry2D.is_point_in_polygon(p, polygon):
							hits += 1
							break
			if hits > 0:
				image.set_pixel(x, y, Color(tint, float(hits) / (samples * samples)))
	var result := ImageTexture.create_from_image(image)
	_textures[key] = result
	return result
