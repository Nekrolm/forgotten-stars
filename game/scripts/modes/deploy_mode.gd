extends InteractionMode
## Развёртывание: покупка отрядов (`deploy_units`), затем постройки (`deploy_structure`).
##
## Витрина показывает всё, что ядро перечислило в запросе: отряды или постройки с ценой
## (со скидкой тайника или замысла, когда переключатель включён: цену называет ядро).
## Недоступный товар серый, подсказка коротко говорит почему (причину называет ядро).
## Выбор товара подсвечивает области, куда его можно поставить; щелчок по области
## покупает. Переключатель тайника виден, только если тайник можно потратить; так же
## переключатель скидки замысла. Если способность разрешает постройку раньше отрядов, на
## витрине отрядов есть и кнопки построек. На кнопке товара — значок (у отряда с уровнем). Остаток предела развёртывания и запасы видны,
## пока открыта витрина.

const STRUCTURES := ["bastion", "city", "factory"]
## Размер значка товара на кнопке витрины.
const ITEM_ICON := 30.0

var _item := ""
var _use_cache := false
var _use_scheme := false
var _buttons: Dictionary = {}


func mode_name() -> String:
	return "deploy"


func reset() -> void:
	_item = ""
	_use_cache = false
	_use_scheme = false
	_buttons.clear()


func _structures() -> bool:
	return String(request.get("decision", "")) == "deploy_structure"


func _item_of(option: Dictionary) -> String:
	match String(option.get("command", "")):
		"buy_unit":
			return String(option["unit"])
		"buy_structure":
			return String(option["structure"])
	return ""


## Значок товара витрины: отряд с уровнем или постройка, цветом своей фракции.
func _item_icon(item: String) -> Control:
	var tint: Color = SectorMap.FACTION_COLORS.get(String(own_player()["faction"]), Color.WHITE).lightened(0.35)
	if item in STRUCTURES:
		return Icons.structure(item, ITEM_ICON, tint)
	return Icons.unit(item, String(Models.classes.get(item, "ground")), ITEM_ICON, tint)


func _item_name(item: String) -> String:
	return tr("structure." + item) if item in STRUCTURES else ctx.names.unit_kind(item)


func show() -> void:
	open_bar()
	add_upgrade_chips("deploy")
	ctx.map.ensure_visible(ctx.map.system_center(int(request["system"])))
	var player := own_player()
	var assets: Dictionary = player["assets"]
	ctx.bar.add_counters([
		["materiel", int(player["materiel"]), tr("ui.materiel")],
		["cache", int(assets["cache"]), tr("asset.cache")],
		["forge", int(assets["forge"]), tr("asset.forge")],
	])
	var any_cache := options().any(func(option: Dictionary) -> bool: return option.get("cache", false))
	if not any_cache:
		_use_cache = false
	else:
		var toggle := CheckButton.new()
		toggle.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		toggle.text = tr("ui.use_cache")
		toggle.tooltip_text = tr("ui.use_cache_tip")
		toggle.button_pressed = _use_cache
		toggle.pressed.connect(func() -> void: set_cache(not _use_cache))
		ctx.bar.content().add_child(toggle)
	var any_scheme := options().any(func(option: Dictionary) -> bool: return option.get("scheme", false))
	if not any_scheme:
		_use_scheme = false
	else:
		var scheme_toggle := CheckButton.new()
		scheme_toggle.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		scheme_toggle.text = tr("ui.use_scheme_discount")
		scheme_toggle.button_pressed = _use_scheme
		scheme_toggle.pressed.connect(func() -> void: set_scheme(not _use_scheme))
		ctx.bar.content().add_child(scheme_toggle)
	_buttons.clear()
	for offer: Dictionary in request.get("offers", []):
		var item := String(offer["structure"] if _structures() else offer["unit"])
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		ModeBar.style_toggle(button)
		button.custom_minimum_size = Vector2(118, 48)
		var available := offer.get("unavailable") == null
		button.disabled = not available
		button.set_meta("disabled_by_mode", not available)
		button.set_meta("offer", offer)
		button.tooltip_text = _offer_tooltip(item, offer)
		button.pressed.connect(func() -> void: select_item(item))
		Icons.put_in_button(button, _item_icon(item), ITEM_ICON)
		ctx.bar.content().add_child(button)
		_buttons[item] = button
	if not _structures():
		# Постройка раньше отрядов: витрина построек не пришла, цену называет подпись варианта.
		for item: String in _available_items():
			if not item in STRUCTURES or _buttons.has(item):
				continue
			var early := Button.new()
			early.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			ModeBar.style_toggle(early)
			early.custom_minimum_size = Vector2(118, 48)
			early.tooltip_text = _item_name(item)
			early.pressed.connect(func() -> void: select_item(item))
			Icons.put_in_button(early, _item_icon(item), ITEM_ICON)
			ctx.bar.content().add_child(early)
			_buttons[item] = early
	if not _available_items().has(_item):
		_item = ""
	var done := command_index("done")
	if done >= 0:
		if _structures():
			add_option_action(done, tr("ui.no_structure"), "")
		else:
			add_option_action(done, tr("ui.deploy_done"), tr("ui.deploy_done_tip"))
	add_undo_action()
	add_restart_action()
	_refresh()


func _offer_tooltip(item: String, offer: Dictionary) -> String:
	var lines: Array[String] = [_item_name(item)]
	if not _structures():
		var needs := Texts.fmt("ui.offer_level", {"level": int(offer["command"])})
		if offer.get("forge", false):
			needs += ", " + tr("ui.offer_forge")
		lines.append(needs)
	if offer.get("unavailable") != null:
		lines.append(tr("unavailable." + String(offer["unavailable"])))
	return "\n".join(lines)


func _available_items() -> Array:
	var result := []
	for option: Dictionary in options():
		var item := _item_of(option)
		if not item.is_empty() and not result.has(item):
			result.append(item)
	return result


## Варианты покупки выбранного товара с учётом тайника: если с выбранным способом
## оплаты вариантов нет, годится любой.
func _item_options(item: String) -> Array:
	var all := options().filter(func(option: Dictionary) -> bool: return _item_of(option) == item)
	var preferred := all.filter(func(option: Dictionary) -> bool:
		return bool(option.get("cache", false)) == _use_cache \
			and bool(option.get("scheme", false)) == _use_scheme)
	return preferred if not preferred.is_empty() else all


## Цена на кнопке: со скидками тайника и замысла, если они включены (цены считает ядро).
func _price_text(offer: Dictionary) -> String:
	var cost := int(offer["cost"])
	var paid: Variant = null
	if _use_scheme and offer.get("scheme_cost") != null:
		paid = offer.get("scheme_cache_cost") if _use_cache and offer.get("scheme_cache_cost") != null \
			else offer["scheme_cost"]
	elif _use_cache and offer.get("cache_cost") != null:
		paid = offer["cache_cost"]
	if paid != null and int(paid) != cost:
		return "%d → %d" % [cost, int(paid)]
	return str(cost)


func select_item(item: String) -> void:
	if not is_ready() or not _available_items().has(item):
		return
	_item = item
	_refresh()


func set_cache(enabled: bool) -> void:
	if not is_ready():
		return
	_use_cache = enabled
	_refresh()


func set_scheme(enabled: bool) -> void:
	if not is_ready():
		return
	_use_scheme = enabled
	_refresh()


func _refresh() -> void:
	for item: String in _buttons:
		var button := _buttons[item] as Button
		button.set_pressed_no_signal(item == _item)
		if not button.has_meta("offer"):
			button.text = _item_name(item)
			continue
		button.text = "%s\n%s" % [_item_name(item), Texts.fmt("ui.price", {"cost": _price_text(button.get_meta("offer"))})]
	ctx.map.clear_highlight()
	if _item.is_empty():
		return
	var areas := []
	for option: Dictionary in _item_options(_item):
		if not areas.has(int(option["area"])):
			areas.append(int(option["area"]))
	ctx.map.highlight({"areas": areas})


func pick_area(area: int) -> void:
	if _item.is_empty():
		var items := []
		for option: Dictionary in options():
			if option.has("area") and int(option["area"]) == area and not items.has(_item_of(option)):
				items.append(_item_of(option))
		if items.size() == 1:
			_item = items[0]
		else:
			ctx.bar.set_info(tr("ui.pick_item_first"))
			return
	for option: Dictionary in _item_options(_item):
		if int(option["area"]) == area:
			submit(find_option(option))
			return


func cancel() -> bool:
	if _item.is_empty():
		return false
	_item = ""
	_refresh()
	return true


func hover_text(target: Dictionary) -> String:
	if _item.is_empty() or target.is_empty():
		return ""
	var area := int(target.get("area", -1))
	for option: Dictionary in _item_options(_item):
		if int(option["area"]) == area:
			return Texts.fmt("ui.buy_here", {"item": _item_name(_item), "area": ctx.names.area(area)})
	return ""


func mode_targets() -> Array:
	var result := button_targets()
	if not _item.is_empty():
		for option: Dictionary in _item_options(_item):
			result.append({"type": "area", "id": int(option["area"])})
	return result
