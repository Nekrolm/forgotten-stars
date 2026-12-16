class_name ModeBar
extends PanelContainer
## Полоса режима взаимодействия внизу экрана: короткий заголовок, строка состояния,
## содержимое режима (жетоны приказов, витрина, карты) и кнопки действий.
##
## Полосу заполняет текущий режим ([InteractionMode]); сама она ничего не решает. Пока
## ответ режима обрабатывается, полоса остаётся на месте, но её кнопки неактивны
## ([method set_enabled]), чтобы она не мигала между шагами одного приказа.

## Отступ от нижнего края экрана: под полосой строка подсказки.
const BOTTOM_MARGIN := 44.0
const SELECTED_COLOR := Color(1.0, 0.85, 0.3)

## Сколько места слева и справа занято другими панелями: полоса встаёт посередине
## между ними (их задаёт интерфейс, например при показе журнала).
var reserve_left := 0.0
var reserve_right := 0.0
## Отступ снизу: в бою полоса встаёт над рукой карт.
var bottom_margin := BOTTOM_MARGIN
## Отступ снизу, если полоса не помещается между краями: тогда она встаёт над панелями.
var raised_margin := BOTTOM_MARGIN

@onready var _title: Label = %Title
@onready var _info: Label = %Info
@onready var _content: HBoxContainer = %Content
@onready var _chips: HBoxContainer = %Chips
@onready var _actions: HBoxContainer = %Actions

var _enabled := true


func _ready() -> void:
	visible = false
	get_viewport().size_changed.connect(_fit)
	minimum_size_changed.connect(func() -> void: _fit.call_deferred())


## Открыть полосу заново: заголовок, подсказка к нему и пустые содержимое и действия.
func open(title: String, tooltip := "") -> void:
	_clear(_content)
	_clear(_actions)
	_clear(_chips)
	_title.text = title
	_title.tooltip_text = tooltip
	_info.text = ""
	_enabled = true
	visible = true
	_fit.call_deferred()


func set_title(title: String) -> void:
	_title.text = title
	_fit.call_deferred()


func set_info(text: String) -> void:
	_info.text = text
	_info.visible = not text.is_empty()
	_fit.call_deferred()


## Запасы в заголовке значками с числами: `[[вид ресурса, число, подсказка], ...]`
## (снабжение, жетоны, уровень командования). Значок — [method Icons.resource].
func add_counters(items: Array) -> void:
	var row := HBoxContainer.new()
	row.name = "Counters"
	row.add_theme_constant_override("separation", 10)
	for item: Array in items:
		var kind := String(item[0])
		var cell := HBoxContainer.new()
		cell.name = "Counter_" + kind
		cell.add_theme_constant_override("separation", 3)
		cell.mouse_filter = Control.MOUSE_FILTER_PASS
		cell.tooltip_text = String(item[2]) if item.size() > 2 else ""
		cell.add_child(Icons.resource(kind, 18.0, Glyph.COLORS.get(kind, Color.WHITE)))
		var value := Label.new()
		value.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		value.text = str(item[1])
		value.mouse_filter = Control.MOUSE_FILTER_PASS
		cell.add_child(value)
		row.add_child(cell)
	add_chip(row)


## Маленькая карточка в заголовке (улучшение приказа, замысел): рядом с названием режима.
func add_chip(chip: Control) -> void:
	_chips.add_child(chip)
	_fit.call_deferred()


func chips() -> Array[Node]:
	return _chips.get_children()


## Контейнер для содержимого режима.
func content() -> HBoxContainer:
	return _content


## Убрать содержимое, не трогая действий.
func clear_content() -> void:
	_clear(_content)
	_fit.call_deferred()


## Кнопка действия. Неактивная кнопка показывает в подсказке, почему.
func add_action(text: String, tooltip: String, action: Callable, disabled := false) -> Button:
	var button := Button.new()
	button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	button.text = text
	button.tooltip_text = tooltip
	button.custom_minimum_size = Vector2(140, 36)
	button.disabled = disabled or not _enabled
	button.set_meta("disabled_by_mode", disabled)
	button.pressed.connect(action)
	_actions.add_child(button)
	_fit.call_deferred()
	return button


func actions() -> Array[Button]:
	var result: Array[Button] = []
	for child in _actions.get_children():
		if child is Button and not child.is_queued_for_deletion():
			result.append(child)
	return result


## Пока ответ обрабатывается, кнопки неактивны.
func set_enabled(enabled: bool) -> void:
	_enabled = enabled
	for container: Control in [_content, _actions]:
		for button in container.find_children("*", "BaseButton", true, false):
			var base := button as BaseButton
			base.disabled = not enabled or bool(base.get_meta("disabled_by_mode", false))


func is_enabled() -> bool:
	return _enabled and visible


func close() -> void:
	_clear(_content)
	_clear(_actions)
	_clear(_chips)
	visible = false


func _clear(container: Control) -> void:
	for child in container.get_children():
		container.remove_child(child)
		child.queue_free()


## Выбранная кнопка-переключатель (вид приказа, товар витрины) обведена золотом.
static func style_toggle(button: BaseButton) -> void:
	button.toggle_mode = true
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.16, 0.15, 0.1, 0.95)
	style.set_border_width_all(2)
	style.border_color = SELECTED_COLOR
	style.set_corner_radius_all(3)
	# Поля как у обычной кнопки: выбранная кнопка не шире обычной и не обрезает текст.
	var normal := button.get_theme_stylebox("normal")
	if normal != null:
		for side in [SIDE_LEFT, SIDE_TOP, SIDE_RIGHT, SIDE_BOTTOM]:
			style.set_content_margin(side, maxf(normal.get_margin(side), 2.0))
	else:
		style.set_content_margin_all(6)
	button.add_theme_stylebox_override("pressed", style)
	button.add_theme_stylebox_override("hover_pressed", style)
	button.add_theme_color_override("font_pressed_color", SELECTED_COLOR)
	button.add_theme_color_override("font_hover_pressed_color", SELECTED_COLOR)


## Полоса внизу между занятыми краями экрана и по размеру содержимого.
func _fit() -> void:
	if not visible:
		return
	# Пустые ряды не занимают места.
	_content.visible = _content.get_child_count() > 0
	_actions.visible = _actions.get_child_count() > 0
	size = get_combined_minimum_size()
	var screen := get_viewport().get_visible_rect().size
	var left := reserve_left
	var right := screen.x - reserve_right
	var margin := bottom_margin
	if right - left < size.x:
		left = 0.0
		right = screen.x
		margin = maxf(bottom_margin, raised_margin)
	position = Vector2(roundf(left + (right - left - size.x) / 2.0), maxf(screen.y - size.y - margin, 56.0))


## Обновить положение после смены занятых краёв.
func refit() -> void:
	_fit()
