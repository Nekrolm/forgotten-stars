class_name FaceIcon
extends Control
## Значок грани кубика или боевого жетона: атака — красный меч, защита — синий щит,
## боевой дух — золотая птица. Силуэты — [constant FaceShapes.POLYGONS], те же, что в файлах
## художника и на трёхмерных кубиках ([DiceTray]), чтобы значки читались одинаково на столе
## и в интерфейсе.

const COLORS := {
	"offence": Color(0.92, 0.32, 0.22),
	"defence": Color(0.32, 0.56, 0.96),
	"morale": Color(0.96, 0.8, 0.3),
}

@export var face := "offence":
	set(value):
		face = value
		queue_redraw()
## Жетон рисуется обведённым кругом, кубик — квадратом со скруглением.
@export var token := false:
	set(value):
		token = value
		queue_redraw()
## Рисовать ли сам знак (без него — только кружок жетона под картинкой [Icons]).
var symbol := true:
	set(value):
		symbol = value
		queue_redraw()


static func make(face_name: String, size := 16.0, is_token := false) -> FaceIcon:
	var icon := FaceIcon.new()
	icon.face = face_name
	icon.token = is_token
	icon.custom_minimum_size = Vector2(size, size)
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return icon


func _draw() -> void:
	var side := minf(size.x, size.y)
	var center := size / 2.0
	var color: Color = COLORS.get(face, Color.WHITE)
	if token:
		draw_circle(center, side * 0.5, Color(0.12, 0.13, 0.17))
		draw_arc(center, side * 0.5 - 1.0, 0.0, TAU, 20, color.darkened(0.2), 1.5)
	if not symbol:
		return
	# Сторона квадрата, в который вписан силуэт.
	var extent := side * (0.68 if token else 0.96)
	var origin := center - Vector2.ONE * extent / 2.0
	for polygon: Array in FaceShapes.POLYGONS.get(face, []):
		var points := PackedVector2Array()
		for point: Vector2 in polygon:
			points.append(origin + point * extent)
		draw_colored_polygon(points, color)
		# Сглаженный контур: без него мелкий значок рисуется ступеньками.
		points.append(points[0])
		draw_polyline(points, color, 1.0, true)
