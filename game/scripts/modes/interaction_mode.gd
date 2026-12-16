class_name InteractionMode
extends RefCounted
## Режим взаимодействия: интерфейс на карте для одного вида решения или семьи видов.
##
## Режим получает запрос ядра с перечисленными вариантами ([method begin]), подсвечивает
## на карте то, что можно выбрать, заполняет полосу режима и в конце отправляет ровно
## один из перечисленных вариантов ([method submit]). Допустимость он не выводит сам:
## всё, что можно выбрать, берётся из вариантов запроса.
##
## Если одному жесту игрока нужно несколько решений ядра подряд (например, перевести два
## выбранных отряда в одну область), режим запоминает план ([method submit_plan]) и отвечает
## на следующие запросы сам, пока план совпадает с вариантами. Если очередного шага плана
## среди вариантов нет, план отбрасывается и режим снова ждёт игрока.
##
## Щелчки по карте приходят в [method pick]: область, отряд, стопка приказов или метка.
## Те же методы вызывают тесты, чтобы сыграть партию «щелчками» без мыши.

var ctx: ModeContext
var request: Dictionary = {}
var view: Dictionary = {}

var _plan: Array = []
var _waiting := false


func setup(context: ModeContext) -> void:
	ctx = context


## Короткое имя режима: для тестов и отладки.
func mode_name() -> String:
	return "mode"


## Новый запрос этому режиму.
func begin(new_request: Dictionary, new_view: Dictionary) -> void:
	request = new_request
	view = new_view
	_waiting = false
	while not _plan.is_empty():
		var index := find_option(_plan.pop_front())
		if index >= 0:
			_waiting = true
			_continue_plan.call_deferred(index)
			return
	_plan.clear()
	show()


func _continue_plan(index: int) -> void:
	if not ctx.choose.call(index):
		_waiting = false
		_plan.clear()
		show()


## Показать запрос: полоса режима и подсветка. Переопределяется режимом.
func show() -> void:
	pass


## Ответ отправлен, запрос закрыт. Полоса остаётся, но неактивна до следующего запроса.
func suspend() -> void:
	_clear_map()
	ctx.bar.set_enabled(false)


## Режим больше не нужен: другой режим, ход соперника или конец партии.
func finish() -> void:
	_plan.clear()
	_waiting = false
	request = {}
	reset()
	_clear_map()
	ctx.map.show_faces([])
	ctx.bar.close()


## Сбросить выбор игрока. Переопределяется режимом.
func reset() -> void:
	pass


## Esc или правая кнопка: отменить текущий выбор (не отправленный ответ). `true`, если
## было что отменять.
func cancel() -> bool:
	return false


## Готов ли режим принимать щелчки: есть запрос, и ответ на него ещё не отправлен.
func is_ready() -> bool:
	return not _waiting and not request.is_empty()


## Щелчок по карте: `{"type": "area"|"unit"|"stack"|"marker"|"die"|"token"|"structure", "id"}`.
func pick(target: Dictionary) -> void:
	if not is_ready() or target.is_empty():
		return
	match String(target.get("type", "")):
		"area":
			pick_area(int(target["id"]))
		"unit":
			pick_unit(int(target["id"]))
		"stack":
			pick_stack(int(target["id"]))
		"marker":
			pick_marker(String(target["id"]))
		"die":
			pick_die(target)
		"token":
			pick_token(int(target["seat"]), int(target["id"]))
		"structure":
			pick_structure(int(target["id"]))


func pick_area(_area: int) -> void:
	pass


## По умолчанию щелчок по отряду — щелчок по его области.
func pick_unit(unit: int) -> void:
	var area := unit_area(unit)
	if area >= 0:
		pick_area(area)


func pick_stack(_system: int) -> void:
	pass


func pick_marker(_key: String) -> void:
	pass


## Щелчок по кубику на постановке боя: `{"seat", "index", "face"}`.
func pick_die(_target: Dictionary) -> void:
	pass


## Щелчок по жетону подкрепления на постановке боя.
func pick_token(_seat: int, _id: int) -> void:
	pass


## Щелчок по постройке (бастиону на постановке боя).
func pick_structure(_id: int) -> void:
	pass


## Клавиша, которую режим понимает (кроме Esc). `true`, если обработана.
func handle_key(_keycode: int) -> bool:
	return false


## Короткая подсказка к объекту под мышью или пустая строка (тогда подсказка общая).
func hover_text(_target: Dictionary) -> String:
	return ""


## Что сейчас можно выбрать щелчком: цели на карте (`{"type", "id"}`) и кнопки
## (`{"type": "button", "button"}`). Нужен тестам, которые играют через режимы.
func targets() -> Array:
	return []


# --- Ответ ---------------------------------------------------------------------------------

func options() -> Array:
	return request.get("options", [])


## Номер варианта, равного команде, или -1. Числа сравниваются по значению: в JSON они
## приходят дробными.
func find_option(command: Dictionary) -> int:
	var list := options()
	for index in list.size():
		if same(list[index], command):
			return index
	return -1


static func same(a: Variant, b: Variant) -> bool:
	var numbers := [TYPE_INT, TYPE_FLOAT]
	if typeof(a) in numbers and typeof(b) in numbers:
		return float(a) == float(b)
	if a is Dictionary and b is Dictionary:
		if a.size() != b.size():
			return false
		for key: Variant in a:
			if not b.has(key) or not same(a[key], b[key]):
				return false
		return true
	if a is Array and b is Array:
		if a.size() != b.size():
			return false
		for i in a.size():
			if not same(a[i], b[i]):
				return false
		return true
	return typeof(a) == typeof(b) and a == b


## Номера вариантов, для которых условие истинно.
func option_indices(condition: Callable) -> Array[int]:
	var result: Array[int] = []
	var list := options()
	for index in list.size():
		if condition.call(list[index]):
			result.append(index)
	return result


## Номер варианта с командой `command` (например, `done`) или -1.
func command_index(command: String) -> int:
	var list := options()
	for index in list.size():
		if String(list[index].get("command", "")) == command:
			return index
	return -1


## Отправить вариант с этим номером.
func submit(index: int) -> void:
	if not is_ready() or index < 0 or index >= options().size():
		return
	_waiting = true
	if not ctx.choose.call(index):
		_waiting = false


## Отправить первую команду сейчас, остальные — на следующие запросы этого режима.
func submit_plan(commands: Array) -> void:
	if commands.is_empty():
		return
	var index := find_option(commands[0])
	if index < 0:
		return
	_plan = commands.slice(1)
	submit(index)


# --- Вид партии ----------------------------------------------------------------------------

func human() -> int:
	return int(view.get("viewer", -1))


func unit_data(unit: int) -> Dictionary:
	for item: Dictionary in view.get("units", []):
		if int(item["id"]) == unit:
			return item
	return {}


func unit_area(unit: int) -> int:
	return int(unit_data(unit).get("area", -1))


func area_system(area: int) -> int:
	var areas: Array = view["board"]["areas"]
	return int(areas[area]["system"]) if area >= 0 and area < areas.size() else -1


## Есть ли в области чужие отряды или постройки (по виду партии).
func has_foreign(area: int) -> bool:
	for seat in view["areas"][area]["owners"]:
		if int(seat) != human():
			return true
	return false


func own_player() -> Dictionary:
	return view["players"][human()]


# --- Полоса и карта ------------------------------------------------------------------------

## Открыть полосу с заголовком запроса.
func open_bar(title := "") -> void:
	ctx.bar.open(title if not title.is_empty() else ctx.labels.decision_title(request),
		ctx.labels.decision_tooltip(request))


## Свои улучшения приказа этого вида в заголовке полосы: какие есть и какие уже
## применены в этом раунде. Улучшения удара относятся к наступлению.
func add_upgrade_chips(order: String) -> void:
	for owned: Dictionary in own_player().get("order_upgrades", []):
		var id := String(owned["upgrade"])
		var data := ctx.order_upgrade(id)
		if String(data.get("order", "")) == order:
			ctx.bar.add_chip(UpgradeChip.make(id, ctx.names, bool(owned.get("used", false))))


## Кнопка «Начать приказ заново», если ядро разрешает.
func add_restart_action() -> void:
	if ctx.client.can_restart_order:
		var button := ctx.bar.add_action(tr("ui.restart_order"), tr("ui.restart_order_tip"),
			func() -> void:
				if is_ready():
					_waiting = true
					ctx.restart_order.call())
		button.set_meta("restart", true)


## Кнопка для варианта: подпись по `Labels`, нажатие отправляет вариант.
func add_option_action(index: int, text := "", tooltip := "") -> Button:
	var option: Dictionary = options()[index]
	var label := text if not text.is_empty() else ctx.labels.option_label(option, request, view)
	var button := ctx.bar.add_action(label, tooltip, func() -> void: submit(index))
	# По номеру варианта обучение находит кнопку совета.
	button.set_meta("option", index)
	return button


## Активные кнопки полосы как цели для тестов (без «начать заново»).
func button_targets() -> Array:
	var result := []
	for button in ctx.bar.find_children("*", "BaseButton", true, false):
		var base := button as BaseButton
		if base.is_visible_in_tree() and not base.disabled and not base.get_meta("restart", false) \
				and not base.is_queued_for_deletion():
			result.append({"type": "button", "button": base})
	return result


func _clear_map() -> void:
	ctx.map.clear_highlight()
	ctx.map.clear_markers()
	ctx.map.clear_arrows()
	ctx.map.clear_badges()
	ctx.map.clear_tile_preview()
