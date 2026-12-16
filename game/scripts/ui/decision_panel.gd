class_name DecisionPanel
extends PanelContainer
## Общая панель решения: заголовок запроса и список его вариантов.
##
## Панель годится для любого вида решения: она показывает ровно те варианты, которые
## перечислило ядро, сгруппированными по смыслу (приказ, вид отряда, отряд, который
## двигается), а общие действия (исполнить, отложить, готово) — кнопками внизу. Наведение
## на вариант подсвечивает на карте то, на что он указывает; щелчок отправляет ответ.
## Части 2 и 3 этапа M2 заменяют её для отдельных видов решений своим интерфейсом
## на карте, а для остальных она остаётся запасным вариантом.
##
## Одинаково подписанные варианты внутри группы (например, два одинаковых отряда в одной
## области) показываются одной кнопкой: она отправляет первый из них.

## Вариант с номером `index` выбран.
signal option_chosen(index: int)
## Наведение на вариант: что подсветить на карте.
signal option_hovered(refs: Dictionary)
signal option_unhovered

## Группы с большим числом вариантов сворачиваются, если групп несколько.
const COLLAPSE_OVER := 6
## Высота списка вариантов, выше которой он прокручивается.
const MAX_LIST_HEIGHT := 460.0

@onready var _title: Label = %Title
@onready var _groups: VBoxContainer = %Groups
@onready var _actions: HBoxContainer = %Actions
@onready var _scroll: ScrollContainer = %Scroll


func _ready() -> void:
	visible = false


## Показать запрос. `labels` переводит варианты в текст и ссылки на карту.
func show_request(request: Dictionary, view: Dictionary, labels: Labels) -> void:
	_clear()
	_title.text = labels.decision_title(request)
	_title.tooltip_text = labels.decision_tooltip(request)
	_title.mouse_filter = Control.MOUSE_FILTER_PASS if not _title.tooltip_text.is_empty() \
		else Control.MOUSE_FILTER_IGNORE

	var options: Array = request.get("options", [])
	var order: Array[String] = []
	var groups := {}
	for index in options.size():
		var option: Dictionary = options[index]
		var group: Array = labels.option_group(option)
		var label := labels.option_label(option, request, view)
		var entry := {
			"index": index,
			"label": label,
			"tooltip": labels.option_tooltip(option),
			"refs": labels.option_refs(option, request, view),
		}
		if String(group[0]).is_empty():
			_actions.add_child(_option_button(entry, true))
			continue
		var title := String(group[1])
		if not groups.has(title):
			groups[title] = []
			order.append(title)
		var duplicate := false
		for other: Dictionary in groups[title]:
			if other["label"] == label:
				duplicate = true
		if not duplicate:
			groups[title].append(entry)

	var collapse := order.size() > 1
	for title: String in order:
		var entries: Array = groups[title]
		var box := VBoxContainer.new()
		box.add_theme_constant_override("separation", 2)
		if order.size() > 1 or title != tr("group.options"):
			var header := Button.new()
			header.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			header.flat = true
			header.toggle_mode = true
			header.alignment = HORIZONTAL_ALIGNMENT_LEFT
			header.add_theme_color_override("font_color", Color(0.75, 0.8, 0.9))
			box.add_child(header)
			var list := VBoxContainer.new()
			list.add_theme_constant_override("separation", 2)
			box.add_child(list)
			for entry: Dictionary in entries:
				list.add_child(_option_button(entry, false))
			var open := not (collapse and entries.size() > COLLAPSE_OVER)
			header.button_pressed = open
			list.visible = open
			_set_header(header, title, entries.size(), open)
			header.toggled.connect(func(pressed: bool) -> void:
				list.visible = pressed
				_set_header(header, title, entries.size(), pressed)
				_fit_list.call_deferred())
		else:
			for entry: Dictionary in entries:
				box.add_child(_option_button(entry, false))
		_groups.add_child(box)
	_actions.visible = _actions.get_child_count() > 0
	_scroll.visible = _groups.get_child_count() > 0
	_scroll.scroll_vertical = 0
	visible = true
	_fit_list.call_deferred()


## Список вариантов занимает столько места, сколько нужно, но не больше предела.
func _fit_list() -> void:
	var height := _groups.get_combined_minimum_size().y
	_scroll.custom_minimum_size.y = minf(height, MAX_LIST_HEIGHT)
	reset_size()


func _set_header(header: Button, title: String, count: int, open: bool) -> void:
	header.text = "%s %s  (%d)" % ["▾" if open else "▸", title, count]


func close() -> void:
	_clear()
	visible = false
	option_unhovered.emit()


func _clear() -> void:
	for child in _groups.get_children():
		_groups.remove_child(child)
		child.queue_free()
	for child in _actions.get_children():
		_actions.remove_child(child)
		child.queue_free()


func _option_button(entry: Dictionary, action: bool) -> Button:
	var button := Button.new()
	button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	button.text = entry["label"]
	button.tooltip_text = entry["tooltip"]
	button.alignment = HORIZONTAL_ALIGNMENT_CENTER if action else HORIZONTAL_ALIGNMENT_LEFT
	button.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	button.custom_minimum_size = Vector2(0, 34 if action else 30)
	if action:
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var index: int = entry["index"]
	var refs: Dictionary = entry["refs"]
	button.pressed.connect(func() -> void: option_chosen.emit(index))
	button.mouse_entered.connect(func() -> void: option_hovered.emit(refs))
	button.mouse_exited.connect(func() -> void: option_unhovered.emit())
	return button
