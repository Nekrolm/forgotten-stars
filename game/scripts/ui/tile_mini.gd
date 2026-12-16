class_name TileMini
extends Control
## Маленький рисунок стороны системы: четыре четверти, миры — кружки своего цвета
## (размер по вместимости), пустоты — тёмные. Для руки систем при подготовке поля.

## Области по четвертям: `{"nw": AreaDef, "ne": ..., "se": ..., "sw": ...}`.
var layout: Dictionary = {}:
	set(value):
		layout = value
		queue_redraw()


static func make(side_layout: Dictionary, side := 44.0) -> TileMini:
	var mini := TileMini.new()
	mini.layout = side_layout
	mini.custom_minimum_size = Vector2(side, side)
	mini.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return mini


func _draw() -> void:
	var side := minf(size.x, size.y)
	var origin := (size - Vector2(side, side)) / 2.0
	var half := side / 2.0
	var cells := {"nw": Vector2(0, 0), "ne": Vector2(1, 0), "se": Vector2(1, 1), "sw": Vector2(0, 1)}
	for quadrant: String in cells:
		var rect := Rect2(origin + cells[quadrant] * half + Vector2(1, 1), Vector2(half - 2, half - 2))
		var def: Dictionary = layout.get(quadrant, {})
		if def.get("kind", "") == "world":
			draw_rect(rect, Color(0.16, 0.17, 0.22))
			var radius := half * (0.18 + 0.05 * float(def.get("capacity", 1)))
			draw_circle(rect.get_center(), radius, SectorMap.world_color(String(def["id"])).lightened(0.15))
		else:
			draw_rect(rect, Color(0.05, 0.07, 0.13))
			draw_arc(rect.get_center(), half * 0.28, 0.0, TAU, 16, Color(0.3, 0.4, 0.6, 0.6), 1.0)
