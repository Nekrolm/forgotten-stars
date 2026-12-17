class_name CameraRig
extends Node3D
## Камера карты: вращение вокруг точки, приближение от обзора сектора до крупного плана,
## сдвиг и наведение на систему или область.
##
## Узел стоит в точке, на которую смотрит камера; камера — дочерний узел на расстоянии
## `distance`. Положение плавно догоняет желаемое, поэтому наведение ([method focus])
## годится и для перелёта камеры к месту боя (часть 3 этапа M2).
##
## Мышь: правая кнопка — поворот, средняя кнопка или перетаскивание левой — сдвиг,
## колесо — приближение. Клавиатура (переназначается в настройках, [Settings]): WASD или
## стрелки — сдвиг, Q/E — поворот, R/F или +/- — приближение, Home — обзор всего сектора;
## по желанию — сдвиг мышью у края экрана. Чувствительность — из настроек.

## Расстояние камеры изменилось: карта прячет или показывает подписи по масштабу.
signal zoom_changed(distance: float)
## Щелчок правой кнопкой без поворота камеры: интерфейс отменяет текущий выбор.
signal right_clicked

## Наклон камеры в обзоре сектора.
const OVERVIEW_PITCH := 55.0
## Края экрана, занятые интерфейсом (слева, сверху, справа, снизу), в точках экрана:
## верхняя полоса и нижние панели. Обзор умещает поле между ними.
const SAFE_MARGINS := [40.0, 60.0, 40.0, 236.0]

@export var min_distance := 3.0
@export var max_distance := 130.0
@export var min_pitch := 20.0
@export var max_pitch := 85.0
@export var rotate_speed := 0.3
@export var key_rotate_speed := 90.0
@export var key_pan_speed := 1.2
@export var smoothing := 10.0

var yaw := 0.0
var pitch := 55.0
var distance := 40.0
## Границы, в которых может стоять точка взгляда.
var bounds := AABB(Vector3(-50, 0, -50), Vector3(100, 0, 100))
## Обзор всего сектора: точка и расстояние для Home.
var overview_target := Vector3.ZERO
var overview_distance := 40.0

var _overview_rect := AABB()
var _target := Vector3.ZERO
var _yaw := 0.0
var _pitch := 55.0
var _distance := 40.0
var _dragging_rotate := false
var _dragging_pan := false
var _left_down := false
var _left_moved := 0.0
var _right_moved := 0.0
var _last_distance := -1.0

@onready var camera: Camera3D = $Camera


func _ready() -> void:
	_target = position
	_apply(1.0)


## Навести камеру на точку. `new_distance < 0` — не менять расстояние.
func focus(point: Vector3, new_distance := -1.0, instant := false) -> void:
	_target = _clamp_target(point)
	if new_distance > 0.0:
		_distance = clampf(new_distance, min_distance, max_distance)
	if instant:
		position = _target
		distance = _distance
		_apply(1.0)


## Навести камеру на точку с заданными расстоянием, поворотом и наклоном: так камера
## переносит игрока на постановку боя.
func frame(point: Vector3, new_distance: float, new_yaw: float, new_pitch: float, instant := false) -> void:
	_yaw = new_yaw
	_pitch = clampf(new_pitch, min_pitch, max_pitch)
	focus(point, new_distance, instant)
	if instant:
		yaw = _yaw
		pitch = _pitch
		_apply(1.0)


## Куда смотрит камера сейчас (желаемое положение): чтобы вернуть её после боя.
func snapshot() -> Dictionary:
	return {"target": _target, "distance": _distance, "yaw": _yaw, "pitch": _pitch}


func restore(state: Dictionary, instant := false) -> void:
	if state.is_empty():
		return
	frame(state["target"], state["distance"], state["yaw"], state["pitch"], instant)


## Показать весь сектор.
func overview(instant := false) -> void:
	_yaw = 0.0
	_pitch = OVERVIEW_PITCH
	if _overview_rect.size != Vector3.ZERO:
		# Окно могло изменить размер: обзор считается заново.
		var view := fit(_overview_rect)
		overview_target = view["target"]
		overview_distance = view["distance"]
	focus(overview_target, overview_distance, instant)
	if instant:
		yaw = _yaw
		pitch = _pitch
		_apply(1.0)


## Задать сектор: прямоугольник поля на плоскости XZ. Обзор показывает его целиком между
## верхней полосой и нижними панелями.
func set_bounds(rect: AABB) -> void:
	_overview_rect = rect
	var view := fit(rect)
	overview_target = view["target"]
	overview_distance = view["distance"]
	bounds = rect.grow(4.0).expand(overview_target)


## Расширить границы точки взгляда, не меняя обзора (поле, которое ещё собирают).
func extend_bounds(rect: AABB) -> void:
	bounds = bounds.merge(rect.grow(4.0))


## Расстояние, с которого прямоугольник поля виден целиком.
func distance_for(rect: AABB) -> float:
	return fit(rect)["distance"]


## Точка взгляда и расстояние, с которых прямоугольник поля целиком помещается на экране
## между панелями интерфейса ([constant SAFE_MARGINS]) при наклоне обзора и повороте 0.
## `height` — высота того, что стоит на поле: верх планет тоже должен попасть в кадр.
func fit(rect: AABB, height := 4.5) -> Dictionary:
	var screen := Vector2(1600, 900)
	if is_inside_tree():
		screen = get_viewport().get_visible_rect().size
	var fov := camera.fov if camera != null else 40.0
	var tan_y := tan(deg_to_rad(fov) / 2.0)
	var tan_x := tan_y * screen.x / maxf(screen.y, 1.0)
	var safe := Rect2(
		-1.0 + 2.0 * SAFE_MARGINS[0] / screen.x, -1.0 + 2.0 * SAFE_MARGINS[3] / screen.y,
		2.0 - 2.0 * (SAFE_MARGINS[0] + SAFE_MARGINS[2]) / screen.x,
		2.0 - 2.0 * (SAFE_MARGINS[1] + SAFE_MARGINS[3]) / screen.y)
	var tilt := deg_to_rad(OVERVIEW_PITCH)
	var target := rect.get_center()
	var low := min_distance
	var high := max_distance
	var box := Rect2()
	for step in 18:
		var middle := (low + high) / 2.0
		# Сдвиг точки взгляда ставит поле в середину свободной части экрана.
		for pass_index in 6:
			box = _projection(rect, target, middle, tilt, tan_x, tan_y, height)
			var shift := box.get_center() - safe.get_center()
			target.x += shift.x * middle * tan_x
			target.z -= shift.y * middle * tan_y / sin(tilt)
		box = _projection(rect, target, middle, tilt, tan_x, tan_y, height)
		if box.size.x <= safe.size.x and box.size.y <= safe.size.y:
			high = middle
		else:
			low = middle
	for pass_index in 6:
		box = _projection(rect, target, high, tilt, tan_x, tan_y, height)
		var shift := box.get_center() - safe.get_center()
		target.x += shift.x * high * tan_x
		target.z -= shift.y * high * tan_y / sin(tilt)
	return {"target": Vector3(target.x, 0.0, target.z), "distance": high}


## Рамка прямоугольника поля на экране (в долях от -1 до 1, y вверх) для камеры на
## расстоянии `at` от точки `target`.
static func _projection(
		rect: AABB, target: Vector3, at: float, tilt: float, tan_x: float, tan_y: float,
		height: float) -> Rect2:
	var box := Rect2()
	var first := true
	for x: float in [rect.position.x, rect.end.x]:
		for z: float in [rect.position.z, rect.end.z]:
			for y: float in [0.0, height]:
				var point := Vector3(x, y, z) - target
				var depth := maxf(at - point.y * sin(tilt) - point.z * cos(tilt), 0.01)
				var spot := Vector2(
					point.x / (depth * tan_x),
					(point.y * cos(tilt) - point.z * sin(tilt)) / (depth * tan_y))
				box = Rect2(spot, Vector2.ZERO) if first else box.expand(spot)
				first = false
	return box


## Крупный ли сейчас план: подписи миров на нём не нужны.
func is_close() -> bool:
	return distance < 16.0


func _clamp_target(point: Vector3) -> Vector3:
	return Vector3(
		clampf(point.x, bounds.position.x, bounds.end.x),
		0.0,
		clampf(point.z, bounds.position.z, bounds.end.z))


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		var button := event as InputEventMouseButton
		match button.button_index:
			MOUSE_BUTTON_RIGHT:
				_dragging_rotate = button.pressed
				if button.pressed:
					_right_moved = 0.0
				elif _right_moved <= 6.0:
					right_clicked.emit()
			MOUSE_BUTTON_MIDDLE:
				_dragging_pan = button.pressed
			MOUSE_BUTTON_LEFT:
				_left_down = button.pressed
				if button.pressed:
					_left_moved = 0.0
			MOUSE_BUTTON_WHEEL_UP:
				if button.pressed:
					_distance = clampf(_distance * 0.88, min_distance, max_distance)
			MOUSE_BUTTON_WHEEL_DOWN:
				if button.pressed:
					_distance = clampf(_distance / 0.88, min_distance, max_distance)
	elif event is InputEventMouseMotion:
		var motion := event as InputEventMouseMotion
		if _dragging_rotate:
			_right_moved += motion.relative.length()
			_yaw -= motion.relative.x * rotate_speed * sensitivity()
			_pitch = clampf(_pitch + motion.relative.y * rotate_speed * sensitivity(), min_pitch, max_pitch)
		elif _dragging_pan or (_left_down and _left_moved > 6.0):
			_pan_pixels(motion.relative)
		if _left_down:
			_left_moved += motion.relative.length()
	elif event is InputEventKey and event.pressed and not event.echo:
		if event.is_action("camera_overview") or (not InputMap.has_action("camera_overview")
				and (event as InputEventKey).keycode == KEY_HOME):
			overview()


## Последнее нажатие левой кнопки сдвинуло камеру: отпускание не считается щелчком.
func is_dragging() -> bool:
	return _left_moved > 6.0


func _pan_pixels(relative: Vector2) -> void:
	var scale := _distance / 600.0
	_pan(Vector2(-relative.x, -relative.y) * scale)


## Сдвиг в плоскости поля относительно поворота камеры: x — вправо, y — вперёд.
func _pan(amount: Vector2) -> void:
	var right := Vector3.RIGHT.rotated(Vector3.UP, deg_to_rad(_yaw))
	var forward := Vector3.FORWARD.rotated(Vector3.UP, deg_to_rad(_yaw))
	_target = _clamp_target(_target + right * amount.x - forward * amount.y)


## Действие клавиатуры нажато (действия заводит [Settings]; без них — клавиши по умолчанию).
static func _action(action: String) -> bool:
	if InputMap.has_action(action):
		return Input.is_action_pressed(action)
	for key: Key in Settings.ACTIONS[action]:
		if key != KEY_NONE and Input.is_key_pressed(key):
			return true
	return false


## Чувствительность из настроек (множитель скоростей поворота и сдвига).
static func sensitivity() -> float:
	return clampf(float(Settings.value("controls", "camera_sensitivity")), 0.3, 3.0)


func _process(delta: float) -> void:
	var pan := Vector2.ZERO
	if _action("camera_left"):
		pan.x -= 1.0
	if _action("camera_right"):
		pan.x += 1.0
	if _action("camera_forward"):
		pan.y -= 1.0
	if _action("camera_back"):
		pan.y += 1.0
	var keyboard := get_viewport().gui_get_focus_owner() == null
	if pan == Vector2.ZERO and bool(Settings.value("controls", "edge_scroll")) and edge_scroll_allowed():
		pan = _edge_pan()
	if pan != Vector2.ZERO and keyboard:
		_pan(pan * key_pan_speed * sensitivity() * _distance * delta)
	if _action("camera_rotate_left"):
		_yaw += key_rotate_speed * sensitivity() * delta
	if _action("camera_rotate_right"):
		_yaw -= key_rotate_speed * sensitivity() * delta
	if _action("camera_zoom_in") or Input.is_key_pressed(KEY_KP_ADD):
		_distance = clampf(_distance * (1.0 - delta * 1.5), min_distance, max_distance)
	if _action("camera_zoom_out") or Input.is_key_pressed(KEY_KP_SUBTRACT):
		_distance = clampf(_distance * (1.0 + delta * 1.5), min_distance, max_distance)
	_apply(1.0 - exp(-smoothing * delta))


## Сдвиг у края экрана: мышь у края окна двигает камеру в ту сторону.
func _edge_pan() -> Vector2:
	var rect := get_viewport().get_visible_rect()
	var mouse := get_viewport().get_mouse_position()
	if not rect.has_point(mouse):
		return Vector2.ZERO
	var margin := 10.0
	var pan := Vector2.ZERO
	if mouse.x < margin:
		pan.x -= 1.0
	elif mouse.x > rect.size.x - margin:
		pan.x += 1.0
	if mouse.y < margin:
		pan.y -= 1.0
	elif mouse.y > rect.size.y - margin:
		pan.y += 1.0
	return pan


## Камера у края двигается, только когда окно в фокусе и камера текущая.
func edge_scroll_allowed() -> bool:
	return camera != null and camera.current and not Presentation.is_headless() \
		and DisplayServer.window_is_focused()


func _apply(weight: float) -> void:
	position = position.lerp(_target, weight)
	yaw = lerpf(yaw, _yaw, weight)
	pitch = lerpf(pitch, _pitch, weight)
	distance = lerpf(distance, _distance, weight)
	rotation_degrees = Vector3(-pitch, yaw, 0.0)
	if camera != null:
		camera.position = Vector3(0, 0, distance)
	if absf(distance - _last_distance) > 0.05:
		_last_distance = distance
		zoom_changed.emit(distance)
