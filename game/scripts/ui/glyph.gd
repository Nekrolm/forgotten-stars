class_name Glyph
extends Control
## Простой значок из фигур, пока художник не положил картинку: жетоны ресурсов, отряды, постройки,
## цель, вместимость, доход. Форма задаётся видом (`kind`), цвет — цветом фракции или
## своим цветом вида.
##
## Виды: `forge`, `cache`, `reinforcement`, `any` (жетоны и значки ресурсов мира),
## `ground`, `ship` (отряды), `bastion`, `city`, `factory` (постройки), `objective`,
## `capacity`, `materiel`, `command`, `income`, `orders`, `worlds`, `upgrade` (счётчики
## панелей), `dot` (метка цвета), виды приказов (`advance`, `deploy`, `dominate`, `strategize`). Обычно значок берут через [Icons]:
## там картинка художника заменяет заглушку.

const COLORS := {
	"forge": Color(0.95, 0.55, 0.25),
	"cache": Color(0.55, 0.85, 0.45),
	"reinforcement": Color(0.45, 0.7, 1.0),
	"any": Color(0.95, 0.9, 0.55),
	"objective": Color(1.0, 0.85, 0.3),
	"capacity": Color(0.8, 0.84, 0.92),
	"materiel": Color(0.95, 0.8, 0.35),
	"command": Color(0.8, 0.84, 0.92),
	"income": Color(0.95, 0.8, 0.35),
	"orders": Color(0.8, 0.84, 0.92),
	"worlds": Color(0.55, 0.8, 0.95),
	"upgrade": Color(1.0, 0.85, 0.4),
	"strength": Color(1.0, 0.62, 0.42),
	"health": Color(0.95, 0.5, 0.55),
	"control": Color(0.8, 0.84, 0.92),
	"storm": Color(0.72, 0.58, 1.0),
}

@export var kind := "capacity":
	set(value):
		kind = value
		queue_redraw()
@export var color := Color(0, 0, 0, 0):
	set(value):
		color = value
		queue_redraw()


static func make(glyph_kind: String, glyph_size := 16.0, tint := Color(0, 0, 0, 0)) -> Glyph:
	var glyph := Glyph.new()
	glyph.kind = glyph_kind
	glyph.color = tint
	glyph.custom_minimum_size = Vector2(glyph_size, glyph_size)
	glyph.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return glyph


func _tint() -> Color:
	return color if color.a > 0.0 else COLORS.get(kind, Color(0.85, 0.87, 0.92))


func _draw() -> void:
	var side := minf(size.x, size.y)
	var c := size / 2.0
	var r := side * 0.45
	var tint := _tint()
	var dark := tint.darkened(0.55)
	match kind:
		"forge":
			# Наковальня: широкая плита на узкой ножке.
			draw_rect(Rect2(c + Vector2(-r, -r * 0.45), Vector2(r * 2.0, r * 0.55)), tint)
			draw_rect(Rect2(c + Vector2(-r * 0.3, 0.0), Vector2(r * 0.6, r * 0.55)), tint)
			draw_rect(Rect2(c + Vector2(-r * 0.7, r * 0.5), Vector2(r * 1.4, r * 0.35)), tint)
		"cache":
			# Ящик: ромб с поясом.
			var box := PackedVector2Array([c + Vector2(0, -r), c + Vector2(r, 0), c + Vector2(0, r),
				c + Vector2(-r, 0)])
			draw_colored_polygon(box, tint)
			draw_line(c + Vector2(-r * 0.5, -r * 0.5), c + Vector2(r * 0.5, r * 0.5), dark, 1.5)
		"reinforcement":
			# Плюс в круге.
			draw_circle(c, r, tint)
			draw_rect(Rect2(c + Vector2(-r * 0.55, -r * 0.14), Vector2(r * 1.1, r * 0.28)), dark)
			draw_rect(Rect2(c + Vector2(-r * 0.14, -r * 0.55), Vector2(r * 0.28, r * 1.1)), dark)
		"any":
			# Звезда: жетон на выбор.
			var points := PackedVector2Array()
			for i in 10:
				var radius := r if i % 2 == 0 else r * 0.45
				var angle := -PI / 2.0 + TAU * float(i) / 10.0
				points.append(c + Vector2(cos(angle), sin(angle)) * radius)
			draw_colored_polygon(points, tint)
		"ground":
			# Пешка: голова и основание.
			draw_circle(c + Vector2(0, -r * 0.45), r * 0.38, tint)
			draw_colored_polygon(PackedVector2Array([c + Vector2(-r * 0.6, r), c + Vector2(r * 0.6, r),
				c + Vector2(r * 0.25, -r * 0.1), c + Vector2(-r * 0.25, -r * 0.1)]), tint)
		"ship":
			# Корабль: стрелка носом вверх.
			draw_colored_polygon(PackedVector2Array([c + Vector2(0, -r), c + Vector2(r * 0.8, r),
				c + Vector2(0, r * 0.45), c + Vector2(-r * 0.8, r)]), tint)
		"bastion":
			# Башня с зубцами.
			draw_rect(Rect2(c + Vector2(-r * 0.7, -r * 0.4), Vector2(r * 1.4, r * 1.4)), tint)
			for i in 3:
				draw_rect(Rect2(c + Vector2(-r * 0.7 + i * r * 0.55, -r * 0.8), Vector2(r * 0.3, r * 0.45)), tint)
		"city":
			# Дом: крыша и стены.
			draw_colored_polygon(PackedVector2Array([c + Vector2(-r, -r * 0.05), c + Vector2(0, -r),
				c + Vector2(r, -r * 0.05)]), tint)
			draw_rect(Rect2(c + Vector2(-r * 0.75, -r * 0.05), Vector2(r * 1.5, r)), tint)
		"factory":
			# Цех: пилообразная крыша и труба.
			draw_rect(Rect2(c + Vector2(-r, 0.0), Vector2(r * 2.0, r)), tint)
			draw_colored_polygon(PackedVector2Array([c + Vector2(-r, 0), c + Vector2(-r, -r * 0.5),
				c + Vector2(0, 0), c + Vector2(0, -r * 0.5), c + Vector2(r, 0)]), tint)
			draw_rect(Rect2(c + Vector2(r * 0.55, -r), Vector2(r * 0.3, r)), tint)
		"advance", "deploy", "dominate", "strategize":
			# Виды приказов: те же значки, что на жетонах ([OrderToken]).
			var origin := c - Vector2(side, side) * 0.5
			for polygon: PackedVector2Array in OrderToken.symbol(kind):
				var points := PackedVector2Array()
				for point in polygon:
					points.append(origin + point * side)
				draw_colored_polygon(points, tint)
		"command":
			# Командование: три шеврона-ступени.
			for i in 3:
				var y := c.y + r * 0.55 - i * r * 0.55
				draw_polyline(PackedVector2Array([Vector2(c.x - r * 0.8, y + r * 0.3), Vector2(c.x, y - r * 0.1),
					Vector2(c.x + r * 0.8, y + r * 0.3)]), tint, maxf(1.5, side / 9.0))
		"income":
			# Доход: монета со стрелкой вверх.
			draw_circle(c + Vector2(-r * 0.15, r * 0.15), r * 0.7, tint)
			draw_circle(c + Vector2(-r * 0.15, r * 0.15), r * 0.38, dark)
			draw_colored_polygon(PackedVector2Array([c + Vector2(r * 0.6, -r), c + Vector2(r, -r * 0.45),
				c + Vector2(r * 0.2, -r * 0.45)]), tint)
		"objective":
			# Цель: рамка прицела с точкой, как маркер на карте (там в рамке знак фракции).
			for flip: Vector2 in [Vector2(1, 1), Vector2(-1, 1), Vector2(-1, -1), Vector2(1, -1)]:
				var corner := PackedVector2Array()
				for point: Vector2 in ObjectiveIcon.CORNER:
					corner.append(c + Vector2(point.x * flip.x, -point.y * flip.y) * r * 2.0)
				draw_colored_polygon(corner, tint)
			draw_circle(c, r * 0.28, tint)
		"dot":
			# Метка цвета: круг с тёмной каймой.
			draw_circle(c, r * 0.75, dark)
			draw_circle(c, r * 0.6, tint)
		"materiel":
			# Снабжение: монета.
			draw_circle(c, r * 0.9, tint)
			draw_circle(c, r * 0.5, dark)
		"orders":
			# Приказы: стопка из трёх жетонов.
			for i in 3:
				var y := c.y + r * 0.55 - i * r * 0.5
				draw_rect(Rect2(Vector2(c.x - r * 0.85, y - r * 0.18), Vector2(r * 1.7, r * 0.36)), tint)
				draw_rect(Rect2(Vector2(c.x - r * 0.85, y - r * 0.18), Vector2(r * 1.7, r * 0.36)), dark, false, 1.0)
		"worlds":
			# Миры: шар с кольцом.
			draw_circle(c, r * 0.62, tint)
			draw_arc(c, r * 0.95, -0.35, PI + 0.35, 20, tint, maxf(1.2, side / 12.0))
		"upgrade":
			# Улучшение: треугольник вершиной вверх.
			draw_colored_polygon(PackedVector2Array([c + Vector2(0, -r), c + Vector2(r * 0.9, r * 0.7),
				c + Vector2(-r * 0.9, r * 0.7)]), tint)
		_:
			# Вместимость: квадрат-рамка.
			draw_rect(Rect2(c - Vector2(r, r) * 0.85, Vector2(r, r) * 1.7), tint, false, 2.0)
