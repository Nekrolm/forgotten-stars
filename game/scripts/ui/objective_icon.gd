class_name ObjectiveIcon
extends Control
## Значок цели фракции: рамка прицела из четырёх уголков, а в ней знак фракции, чья это
## цель ([FactionMark]). Рамка та же, что у общего значка цели (`resources/objective`,
## место для цели и счётчик целей), только там в середине точка. Так цели разных фракций
## различаются формой знака, а не одним цветом.

## Уголок рамки в квадрате −0,5…0,5, ось Y вверх (как в `tools/assets/symbols.py`).
const CORNER := [Vector2(-0.47, 0.47), Vector2(-0.17, 0.47), Vector2(-0.17, 0.36),
	Vector2(-0.36, 0.36), Vector2(-0.36, 0.17), Vector2(-0.47, 0.17)]
## Доля стороны значка, которую занимает знак фракции.
const MARK_SHARE := 0.68

var faction := ""
var color := Color.WHITE


static func make(faction_id: String, size_px: float, tint: Color) -> ObjectiveIcon:
	var icon := ObjectiveIcon.new()
	icon.faction = faction_id
	icon.color = tint
	icon.custom_minimum_size = Vector2(size_px, size_px)
	icon.size = Vector2(size_px, size_px)
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	icon.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return icon


func _draw() -> void:
	var side := minf(size.x, size.y)
	var centre := size / 2.0
	for flip: Vector2 in [Vector2(1, 1), Vector2(-1, 1), Vector2(-1, -1), Vector2(1, -1)]:
		var points := PackedVector2Array()
		for point: Vector2 in CORNER:
			points.append(centre + Vector2(point.x * flip.x, -point.y * flip.y) * side * 0.94)
		draw_colored_polygon(points, color)
	var shape := FactionMark.outline_points(faction)
	var mark := side * MARK_SHARE
	for index in shape.size():
		shape[index] = centre + (shape[index] - Vector2(0.5, 0.5)) * mark
	draw_colored_polygon(shape, color)
	# Те же внутренние детали, что у знака фракции: по ним знак узнаётся и в одном цвете.
	var dark := Color(0.04, 0.05, 0.08, color.a)
	match FactionMark.SHAPES.get(faction, ""):
		"ring":
			draw_circle(centre, mark * 0.2, dark)
		"cog":
			draw_circle(centre, mark * 0.14, dark)
		"shield":
			draw_line(centre + Vector2(0, -0.28) * mark, centre + Vector2(0, 0.24) * mark, dark,
				maxf(1.0, mark / 9.0))
