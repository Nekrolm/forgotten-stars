class_name FactionMark
extends Control
## Знак фракции: своя форма у каждой фракции, чтобы фракции различались не только цветом
## (подсказка для нарушений цветового зрения). Стражи — щит, Хор — кольцо с ядром,
## Наследие — ромб-осколок, кланы — шестерня. Рисуется в интерфейсе (полоса игроков,
## бой, итог партии) и маленькой фигуркой на жетонах приказов ([method mesh]).

const SHAPES := {"wardens": "shield", "choir": "ring", "remnant": "shard", "clans": "cog"}

var faction := ""
var color := Color.WHITE
var outline := true


static func make(faction_id: String, size_px := 16.0, tint := Color(-1, 0, 0)) -> FactionMark:
	var mark := FactionMark.new()
	mark.faction = faction_id
	mark.color = tint if tint.r >= 0.0 else SectorMap.FACTION_COLORS.get(faction_id, Color.WHITE)
	mark.custom_minimum_size = Vector2(size_px, size_px)
	mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	mark.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return mark


## Точки формы в квадрате 0..1.
static func outline_points(faction_id: String) -> PackedVector2Array:
	var points := PackedVector2Array()
	match SHAPES.get(faction_id, ""):
		"shield":
			points = PackedVector2Array([Vector2(0.12, 0.08), Vector2(0.88, 0.08), Vector2(0.88, 0.5),
				Vector2(0.5, 0.94), Vector2(0.12, 0.5)])
		"shard":
			points = PackedVector2Array([Vector2(0.5, 0.02), Vector2(0.86, 0.5), Vector2(0.5, 0.98),
				Vector2(0.14, 0.5)])
		"cog":
			for index in 16:
				var angle := TAU * index / 16.0 - PI / 2.0
				var radius := 0.48 if index % 2 == 0 else 0.34
				points.append(Vector2(0.5, 0.5) + Vector2(cos(angle), sin(angle)) * radius)
		_:
			for index in 24:
				var angle := TAU * index / 24.0
				points.append(Vector2(0.5, 0.5) + Vector2(cos(angle), sin(angle)) * 0.46)
	return points


func _draw() -> void:
	var side := minf(size.x, size.y)
	var offset := (size - Vector2(side, side)) / 2.0
	var points := outline_points(faction)
	for index in points.size():
		points[index] = offset + points[index] * side
	draw_colored_polygon(points, color)
	if outline:
		var closed := points.duplicate()
		closed.append(points[0])
		draw_polyline(closed, color.lightened(0.55), maxf(1.0, side / 14.0), true)
	match SHAPES.get(faction, ""):
		"ring":
			draw_circle(offset + Vector2(side, side) / 2.0, side * 0.2, color.darkened(0.55))
			draw_circle(offset + Vector2(side, side) / 2.0, side * 0.11, color.lightened(0.6))
		"cog":
			draw_circle(offset + Vector2(side, side) / 2.0, side * 0.13, color.darkened(0.55))
		"shield":
			draw_line(offset + Vector2(0.5, 0.2) * side, offset + Vector2(0.5, 0.75) * side,
				color.lightened(0.6), maxf(1.0, side / 10.0))


## Маленькая объёмная фигурка знака: плоская призма по контуру (для жетонов приказов).
static func mesh(faction_id: String, radius: float, height: float) -> Mesh:
	var points := outline_points(faction_id)
	var polygon := PackedVector2Array()
	for point in points:
		polygon.append((Vector2(point.x, 1.0 - point.y) - Vector2(0.5, 0.5)) * radius * 2.0)
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var indices := Geometry2D.triangulate_polygon(polygon)
	# Верх.
	st.set_normal(Vector3.UP)
	for index in indices:
		var p := polygon[index]
		st.add_vertex(Vector3(p.x, height, -p.y))
	# Бока.
	for index in polygon.size():
		var a := polygon[index]
		var b := polygon[(index + 1) % polygon.size()]
		var normal := Vector3(b.y - a.y, 0, b.x - a.x).normalized()
		st.set_normal(normal)
		for v in [Vector3(a.x, 0, -a.y), Vector3(b.x, 0, -b.y), Vector3(b.x, height, -b.y),
				Vector3(a.x, 0, -a.y), Vector3(b.x, height, -b.y), Vector3(a.x, height, -a.y)]:
			st.add_vertex(v)
	return st.commit()


static var _textures: Dictionary = {}


## Знак картинкой (для значков кнопок и списков): форма цветом фракции со светлым краем.
static func texture(faction_id: String, size_px := 18) -> Texture2D:
	var key := "%s:%d" % [faction_id, size_px]
	if _textures.has(key):
		return _textures[key]
	var color: Color = SectorMap.FACTION_COLORS.get(faction_id, Color.WHITE)
	var edge := color.lightened(0.55)
	var points := outline_points(faction_id)
	var inner := PackedVector2Array()
	var centre := Vector2(0.5, 0.5)
	for point in points:
		inner.append(centre + (point - centre) * 0.78)
	var image := Image.create(size_px, size_px, false, Image.FORMAT_RGBA8)
	var samples := 3
	for y in size_px:
		for x in size_px:
			var outer_hits := 0
			var inner_hits := 0
			for sy in samples:
				for sx in samples:
					var p := Vector2((x + (sx + 0.5) / samples) / size_px, (y + (sy + 0.5) / samples) / size_px)
					if Geometry2D.is_point_in_polygon(p, points):
						outer_hits += 1
						if Geometry2D.is_point_in_polygon(p, inner):
							inner_hits += 1
			var total := float(samples * samples)
			if outer_hits == 0:
				continue
			var fill := color.lerp(edge, 1.0 - inner_hits / maxf(outer_hits, 1.0))
			image.set_pixel(x, y, Color(fill, outer_hits / total))
	var result := ImageTexture.create_from_image(image)
	_textures[key] = result
	return result
