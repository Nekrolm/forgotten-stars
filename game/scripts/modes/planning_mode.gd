extends InteractionMode
## Планирование (`place_order`): лоток своих жетонов приказов по видам с остатком,
## выбор вида подсвечивает системы, куда его можно положить, щелчок по системе кладёт
## приказ лицом вниз. Клавиши 1–4 выбирают вид.

const KINDS := ["advance", "deploy", "dominate", "strategize"]

var _kind := ""
var _buttons: Dictionary = {}


func mode_name() -> String:
	return "planning"


func reset() -> void:
	_kind = ""
	_buttons.clear()


func show() -> void:
	open_bar()
	var hand: Dictionary = own_player().get("own_orders_in_hand", {})
	var available := _available_kinds()
	_buttons.clear()
	for kind: String in KINDS:
		var count := int(hand.get(kind, 0))
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		ModeBar.style_toggle(button)
		button.text = "%s  ×%d" % [ctx.names.order(kind), count]
		button.icon = OrderToken.texture(kind, 22)
		button.expand_icon = false
		button.custom_minimum_size = Vector2(150, 40)
		var usable := available.has(kind)
		button.disabled = not usable
		button.set_meta("disabled_by_mode", not usable)
		button.tooltip_text = tr("order_text." + kind) if usable else tr("ui.no_tokens_left")
		button.pressed.connect(func() -> void: select_kind(kind))
		# По виду приказа обучение находит кнопку совета.
		button.set_meta("order_kind", kind)
		ctx.bar.content().add_child(button)
		_buttons[kind] = button
	if not available.has(_kind):
		_kind = ""
	if _kind.is_empty() and available.size() == 1:
		_kind = available[0]
	_refresh()


func _available_kinds() -> Array:
	var result := []
	for option: Dictionary in options():
		var kind := String(option["kind"])
		if not result.has(kind):
			result.append(kind)
	return result


## Выбрать вид приказа в лотке.
func select_kind(kind: String) -> void:
	if not is_ready() or not _available_kinds().has(kind):
		return
	_kind = kind
	_refresh()


func _refresh() -> void:
	for kind: String in _buttons:
		(_buttons[kind] as Button).set_pressed_no_signal(kind == _kind)
	ctx.map.clear_highlight()
	if _kind.is_empty():
		ctx.bar.set_info(tr("ui.pick_order_kind"))
		return
	var systems := _systems_for(_kind)
	ctx.map.highlight({"systems": systems, "stacks": systems})
	ctx.bar.set_info(tr("ui.pick_system"))


func _systems_for(kind: String) -> Array:
	var result := []
	for option: Dictionary in options():
		if String(option["kind"]) == kind:
			result.append(int(option["system"]))
	return result


func cancel() -> bool:
	if _kind.is_empty():
		return false
	_kind = ""
	_refresh()
	return true


func pick_area(area: int) -> void:
	pick_stack(area_system(area))


func pick_stack(system: int) -> void:
	if _kind.is_empty():
		ctx.bar.set_info(tr("ui.pick_order_kind_first"))
		return
	var index := find_option({"command": "place_order", "system": system, "kind": _kind})
	if index >= 0:
		submit(index)


func hover_text(target: Dictionary) -> String:
	if _kind.is_empty() or target.is_empty():
		return ""
	var system := int(target["id"]) if target["type"] == "stack" else area_system(int(target.get("area", -1)))
	if system < 0 or not _systems_for(_kind).has(system):
		return ""
	return Texts.fmt("ui.place_here", {"order": ctx.names.order(_kind), "system": ctx.names.system(system)})


func mode_targets() -> Array:
	var result := button_targets()
	if not _kind.is_empty():
		for system: int in _systems_for(_kind):
			result.append({"type": "stack", "id": system})
	return result


func handle_key(keycode: int) -> bool:
	var index := keycode - KEY_1
	if index >= 0 and index < KINDS.size():
		select_kind(KINDS[index])
		return true
	return false
