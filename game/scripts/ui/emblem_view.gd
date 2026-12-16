class_name EmblemView
extends SubViewportContainer
## Объёмная эмблема фракции в двумерном интерфейсе (итог партии): та же эмблема, что
## в заставке перед боем ([Emblems]: модель художника, картинка или заглушка), в своём
## маленьком мире со светом. Эмблема медленно покачивается; анимация модели `idle` идёт.

## Наибольший угол покачивания, радианы.
const SWAY := 0.35

var _pivot: Node3D
var _time := 0.0


static func make(faction: String, color: Color, size_px := 96.0) -> EmblemView:
	var view := EmblemView.new()
	view.name = "Emblem_" + faction
	view.stretch = true
	view.custom_minimum_size = Vector2(size_px, size_px)
	view.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var viewport := SubViewport.new()
	viewport.name = "Viewport"
	viewport.own_world_3d = true
	viewport.transparent_bg = true
	viewport.msaa_3d = Viewport.MSAA_4X
	view.add_child(viewport)
	var camera := Camera3D.new()
	camera.name = "Camera"
	camera.fov = 30.0
	camera.position = Vector3(0, 0, 4.9)
	viewport.add_child(camera)
	var key := DirectionalLight3D.new()
	key.rotation_degrees = Vector3(-30, 25, 0)
	viewport.add_child(key)
	var fill := OmniLight3D.new()
	fill.position = Vector3(-2.5, 1.5, 3.0)
	fill.light_color = color.lightened(0.3)
	fill.omni_range = 8.0
	viewport.add_child(fill)
	var environment := WorldEnvironment.new()
	environment.environment = Environment.new()
	environment.environment.background_mode = Environment.BG_CLEAR_COLOR
	environment.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.environment.ambient_light_color = Color(0.55, 0.57, 0.62)
	viewport.add_child(environment)
	view._pivot = Node3D.new()
	view._pivot.name = "Pivot"
	viewport.add_child(view._pivot)
	view._pivot.add_child(Emblems.make(faction, color))
	return view


func _process(delta: float) -> void:
	_time += delta
	if _pivot != null:
		_pivot.rotation.y = sin(_time * 0.8) * SWAY
