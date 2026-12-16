class_name VersusScene
extends CanvasLayer
## Заставка перед боем «один против другого»: эмблемы двух фракций друг против друга,
## названия и роли сторон, кубики начального броска обеих сторон бросаются одновременно,
## ложатся гранями, которые выпали в ядре, и переносятся под эмблемы своих сторон. Затем
## сигнал [signal finished] — постановка переносит камеру к месту боя.
##
## Своя трёхмерная сцена в `SubViewport` (отдельный мир): эмблемы `EmblemLeft` и
## `EmblemRight`, кубики `Dice/Die_<side>_<n>`, камера `Camera`. Слева всегда сторона,
## которая слева и на арене (человек, если участвует).
##
## Заставка ничего не решает: грани приходят из событий `dice_rolled`. Скорость показа
## задаёт очередь ([member speed]); щелчок по заставке или кнопка в углу просят пропустить
## ([signal skip_requested]), [method abort] обрывает её сразу.

signal finished
signal skip_requested

## Длительности частей при скорости 1, секунды.
const INTRO := 0.7
const TUMBLE := 0.95
const SETTLE := 0.25
const CARRY := 0.5
const HOLD := 0.55
const OUTRO := 0.3
## Насколько крупнее кубик в заставке, чем в лотке.
const DIE_SCALE := 1.35

## Множитель скорости (скорость очереди показа).
var speed := 1.0
## Что сейчас идёт: `""` (не идёт), `intro`, `waiting`, `thrown`, `under`, `done`.
var phase := ""
var _dice: Array = [[], []]
var _faces: Array = [[], []]
var _loaded: Array = [false, false]
var _tween: Tween
var _rng := RandomNumberGenerator.new()
var _info: Dictionary = {}

@onready var _stage: Node3D = $View/Viewport/Stage
@onready var _camera: Camera3D = $View/Viewport/Stage/Camera
@onready var _anchors: Array = [$View/Viewport/Stage/EmblemLeft, $View/Viewport/Stage/EmblemRight]
@onready var _lights: Array = [$View/Viewport/Stage/LightLeft, $View/Viewport/Stage/LightRight]
@onready var _dice_root: Node3D = $View/Viewport/Stage/Dice
@onready var _overlay: Control = $Overlay
@onready var _names: Array = [$Overlay/NameLeft, $Overlay/NameRight]
@onready var _roles: Array = [$Overlay/RoleLeft, $Overlay/RoleRight]
@onready var _view: SubViewportContainer = $View


func _ready() -> void:
	visible = false
	_rng.seed = 11
	_camera.look_at_from_position(Vector3(0, 2.4, 8.8), Vector3(0, 0.45, 0), Vector3.UP)
	for side in 2:
		var anchor: Node3D = _anchors[side]
		anchor.rotation = Vector3(0, (0.42 if side == 0 else -0.42), 0)
	var floor_node := $View/Viewport/Stage/Floor as MeshInstance3D
	var plane := PlaneMesh.new()
	plane.size = Vector2(40, 20)
	floor_node.mesh = plane
	# Косая черта света между эмблемами: «против».
	var slash := MeshInstance3D.new()
	slash.name = "Slash"
	var box := BoxMesh.new()
	box.size = Vector3(0.08, 3.8, 0.08)
	slash.mesh = box
	slash.material_override = ArenaFx.glow(Color(1.0, 0.85, 0.55, 0.9))
	slash.position = Vector3(0, 1.4, -0.6)
	slash.rotation.z = -0.38
	_stage.add_child(slash)
	_overlay.gui_input.connect(_on_overlay_input)
	($Overlay/Skip as Button).pressed.connect(func() -> void: skip_requested.emit())
	($Overlay/Skip as Button).tooltip_text = tr("ui.skip_tip")
	for label: Label in _names:
		label.add_theme_font_size_override("font_size", 34)
		label.add_theme_constant_override("outline_size", 8)
		label.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.8))
	for label: Label in _roles:
		label.add_theme_font_size_override("font_size", 18)
		label.add_theme_color_override("font_color", Color(0.75, 0.78, 0.86))


func is_playing() -> bool:
	return not phase.is_empty() and phase != "done"


## Начать заставку. `info`: `factions` (две фракции слева и справа), `colors`, `names`
## (названия сторон), `roles` (`attacker` или `defender`).
func begin(info: Dictionary, play_speed := 1.0) -> void:
	abort()
	_info = info
	speed = maxf(play_speed, 0.1)
	_faces = [[], []]
	_loaded = [false, false]
	for side in 2:
		var anchor: Node3D = _anchors[side]
		for child in anchor.get_children():
			child.queue_free()
		var color: Color = info["colors"][side]
		var emblem := Emblems.make(String(info["factions"][side]), color)
		emblem.name = "Emblem"
		anchor.add_child(emblem)
		(_lights[side] as OmniLight3D).light_color = color.lightened(0.2)
		var name_label: Label = _names[side]
		name_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		name_label.text = String(info["names"][side])
		name_label.add_theme_color_override("font_color", color.lightened(0.45))
		var role_label: Label = _roles[side]
		role_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		role_label.text = tr("ui.role_" + String(info["roles"][side]))
	for child in _dice_root.get_children():
		child.queue_free()
	_dice = [[], []]
	visible = true
	_view.modulate.a = 1.0
	_overlay.modulate.a = 0.0
	phase = "intro"
	_layout_labels()
	# Эмблемы въезжают с краёв, надписи проявляются.
	_tween = create_tween().set_parallel(true)
	_tween.set_speed_scale(speed)
	for side in 2:
		var anchor: Node3D = _anchors[side]
		var rest := Vector3(-3.2 if side == 0 else 3.2, 1.55, 0)
		anchor.position = rest + Vector3((-1 if side == 0 else 1) * 6.0, 0, 0)
		_tween.tween_property(anchor, "position", rest, INTRO).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	_tween.tween_property(_overlay, "modulate:a", 1.0, INTRO * 0.8).set_delay(INTRO * 0.3)
	_tween.chain().tween_callback(func() -> void:
		if phase == "intro":
			phase = "waiting"
			_maybe_throw())


## Кубики стороны после броска в ядре: держатся «в руке» внизу у края, пока не придут
## кубики второй стороны; тогда обе стороны бросают одновременно.
func load_dice(side: int, faces: Array) -> void:
	if not is_playing() or side < 0 or side > 1:
		return
	_faces[side] = faces.duplicate()
	_loaded[side] = true
	for index in faces.size():
		var die := DiceTray.make_die()
		die.name = "Die_%d_%d" % [side, index]
		die.scale = Vector3.ONE * DIE_SCALE
		_dice_root.add_child(die)
		die.position = _hand_point(side, index)
		(die.get_node("Body") as Node3D).rotation = Vector3(_rng.randf() * TAU, _rng.randf() * TAU, 0)
		_dice[side].append(die)
	if _loaded[0] and _loaded[1]:
		_maybe_throw()


## Бросить то, что есть, не дожидаясь второй стороны (у неё нет кубиков или пришло
## другое событие).
func throw_now() -> void:
	if phase == "intro" or phase == "waiting":
		_loaded = [true, true]
		if phase == "waiting":
			_maybe_throw()


## Сколько ещё (при скорости 1) займёт заставка после броска.
static func throw_duration() -> float:
	return TUMBLE + SETTLE + CARRY + HOLD


func _maybe_throw() -> void:
	if phase != "waiting" or not (_loaded[0] and _loaded[1]):
		return
	phase = "thrown"
	if _tween != null:
		_tween.kill()
	_tween = create_tween().set_parallel(true)
	_tween.set_speed_scale(speed)
	var finals: Array = [[], []]
	for side in 2:
		for index in _dice[side].size():
			var die: Node3D = _dice[side][index]
			var body := die.get_node("Body") as Node3D
			var target := DiceTray.face_rotation(String(_faces[side][index]), _rng)
			var land := Vector3((-1.0 if side == 0 else 1.0) * _rng.randf_range(0.5, 2.6),
				-0.95 + DiceTray.DIE_SIZE * DIE_SCALE / 2.0, _rng.randf_range(0.4, 2.4))
			var start := die.position
			finals[side].append(target)
			var throw := DiceTray.tumble(die, body, target, land, start, TUMBLE, _rng)
			throw.set_speed_scale(speed)
	# Кубики ложатся, затем переносятся под эмблемы и поворачиваются к зрителю.
	_tween.tween_interval(TUMBLE + SETTLE)
	_tween.chain().tween_callback(func() -> void: phase = "under")
	_tween.set_parallel(true)
	for side in 2:
		for index in _dice[side].size():
			var die: Node3D = _dice[side][index]
			var body := die.get_node("Body") as Node3D
			var presented := Quaternion(Vector3.RIGHT, deg_to_rad(52.0)) * (finals[side][index] as Quaternion)
			_tween.tween_property(die, "position", under_point(side, index, _dice[side].size()), CARRY) \
				.set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
			_tween.tween_property(body, "quaternion", presented, CARRY)
	_tween.chain().tween_interval(HOLD)
	_tween.chain().tween_callback(_finish)


func _finish() -> void:
	phase = "done"
	finished.emit()
	var fade := create_tween().set_parallel(true)
	fade.set_speed_scale(speed)
	fade.tween_property(_view, "modulate:a", 0.0, OUTRO)
	fade.tween_property(_overlay, "modulate:a", 0.0, OUTRO)
	fade.chain().tween_callback(func() -> void:
		if phase == "done":
			_hide())


## Оборвать заставку сразу (пропуск, продолжение из сохранения, выход из боя).
func abort() -> void:
	if _tween != null:
		_tween.kill()
		_tween = null
	var was := is_playing()
	_hide()
	if was:
		finished.emit()


func _hide() -> void:
	phase = ""
	visible = false
	for child in _dice_root.get_children():
		child.queue_free()
	_dice = [[], []]


## Где кубик стороны ждёт броска: внизу у её края.
func _hand_point(side: int, index: int) -> Vector3:
	var direction := -1.0 if side == 0 else 1.0
	return Vector3(direction * (4.6 + (index % 4) * 0.25), 0.2 + index * 0.06, 3.2 - (index / 4) * 0.4)


## Место кубика под эмблемой стороны: ряды по четыре.
static func under_point(side: int, index: int, count: int) -> Vector3:
	var direction := -1.0 if side == 0 else 1.0
	var per_row := mini(count, 4)
	var row := index / 4
	var column := index % 4
	var step := 0.74
	var x := direction * 3.2 + (column - (per_row - 1) / 2.0) * step
	return Vector3(x, -0.35 - row * 0.62, 1.1 + row * 0.5)


## Кубики стороны (для тестов): узлы и грани.
func dice(side: int) -> Array:
	return _dice[side]


func faces(side: int) -> Array:
	return _faces[side]


func _layout_labels() -> void:
	var size := _view.size if _view.size.x > 0 else get_viewport().get_visible_rect().size
	for side in 2:
		var top := Vector3(-3.2 if side == 0 else 3.2, 3.15, 0)
		var point := _camera.unproject_position(top) if _camera.is_inside_tree() \
			else Vector2(size.x * (0.27 if side == 0 else 0.73), size.y * 0.15)
		var name_label: Label = _names[side]
		var role_label: Label = _roles[side]
		name_label.size = Vector2(440, 44)
		role_label.size = Vector2(440, 28)
		name_label.position = point - Vector2(220, 86)
		role_label.position = point - Vector2(220, 44)


func _process(_delta: float) -> void:
	if visible:
		_layout_labels()
		for side in 2:
			var emblem := (_anchors[side] as Node3D).get_node_or_null("Emblem") as Node3D
			if emblem != null:
				emblem.rotation.y = sin(Time.get_ticks_msec() * 0.001 * 0.8 + side * 1.7) * 0.12
		for side in 2:
			if phase == "waiting" or phase == "intro":
				for die: Node3D in _dice[side]:
					(die.get_node("Body") as Node3D).rotate_y(0.04)


func _on_overlay_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and (event as InputEventMouseButton).pressed:
		skip_requested.emit()
		_overlay.accept_event()
