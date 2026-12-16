extends InteractionMode
## Лавка улучшений (`buy_upgrades`): приказ стратегии или карта события.
##
## Слева — своя боевая колода по картам: она же служит выбором замены. Посередине —
## боевые улучшения, справа — улучшения приказов: карточки с ценой и требованием уровня
## командования, у улучшения приказа ещё приказ, к которому оно относится. Недоступное
## серое, подсказка коротко говорит почему (причину называет ядро). Щелчок по боевому
## улучшению подсвечивает в колоде карты, которые оно может заменить, щелчок по карте
## колоды покупает; улучшение приказа покупается сразу. То, что уже в колоде, в лавке
## не повторяется: оно видно в колоде слева.

const TILE_SIZE := Vector2(124, 62)
const DIM := Color(0.66, 0.7, 0.78)

var _card := ""
var _deck_buttons: Dictionary = {}
var _tiles: Dictionary = {}


func mode_name() -> String:
	return "shop"


func reset() -> void:
	_card = ""
	_deck_buttons.clear()
	_tiles.clear()


func show() -> void:
	open_bar()
	if request.get("system") != null:
		add_upgrade_chips("strategize")
	var player := own_player()
	ctx.bar.set_info(Texts.fmt("ui.shop_info", {"materiel": int(player["materiel"]),
		"level": int(player["command_level"])}))
	_deck_buttons.clear()
	_tiles.clear()
	var row := ctx.bar.content()
	row.add_theme_constant_override("separation", 14)
	row.add_child(_deck_column(player))
	var combat := _combat_offers()
	if not combat.is_empty():
		row.add_child(VSeparator.new())
		row.add_child(_section(tr("ui.shop_combat"), combat, 4, true))
	var orders: Array = request.get("orders", []).filter(func(offer: Dictionary) -> bool:
		return offer.get("unavailable") != "owned")
	if not orders.is_empty():
		row.add_child(VSeparator.new())
		row.add_child(_section(tr("ui.shop_orders"), orders, 2, false))
	if not _replacements(_card).size():
		_card = ""
	var done := command_index("done")
	if done >= 0:
		add_option_action(done, tr("ui.shop_done"), "")
	_refresh()


## Боевые улучшения в лавке без тех, что уже в колоде.
func _combat_offers() -> Array:
	return request.get("combat", []).filter(func(offer: Dictionary) -> bool:
		return offer.get("unavailable") != "owned")


func _deck_column(player: Dictionary) -> Control:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 2)
	column.add_child(_caption(Texts.fmt("ui.shop_deck", {"count": int(player["combat_deck_size"])})))
	for entry: Dictionary in player.get("combat_cards", []):
		var card := String(entry["card"])
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.text = "%d× %s" % [int(entry["count"]), ctx.names.combat_card(card)]
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.add_theme_font_size_override("font_size", 13)
		button.custom_minimum_size = Vector2(176, 24)
		button.clip_text = true
		button.tooltip_text = tr("combat_card_text." + card)
		button.focus_mode = Control.FOCUS_NONE
		button.pressed.connect(func() -> void: replace(card))
		column.add_child(button)
		_deck_buttons[card] = button
	return column


func _section(title: String, offers: Array, columns: int, combat: bool) -> Control:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 4)
	column.add_child(_caption(title))
	var grid := GridContainer.new()
	grid.columns = columns
	grid.add_theme_constant_override("h_separation", 6)
	grid.add_theme_constant_override("v_separation", 6)
	for offer: Dictionary in offers:
		grid.add_child(_tile(offer, combat))
	column.add_child(grid)
	return column


func _caption(text: String) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_font_size_override("font_size", 13)
	label.add_theme_color_override("font_color", DIM)
	return label


## Карточка улучшения: название, значки (у боевой карты) или приказ, цена и уровень.
func _tile(offer: Dictionary, combat: bool) -> Button:
	var id := String(offer["id"])
	var button := Button.new()
	button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	ModeBar.style_toggle(button)
	button.custom_minimum_size = TILE_SIZE
	button.focus_mode = Control.FOCUS_NONE
	var reason: Variant = offer.get("unavailable")
	var available := reason == null and _has_purchase(id, combat)
	button.disabled = not available
	button.set_meta("disabled_by_mode", not available)
	var text := tr("combat_card_text." + id) if combat else tr("order_upgrade_text." + id)
	var name := ctx.names.combat_card(id) if combat else ctx.names.order_upgrade(id)
	button.tooltip_text = "%s\n%s" % [name, text]
	if reason != null:
		button.tooltip_text += "\n\n" + tr("unavailable." + String(reason))
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 5)
	column.add_theme_constant_override("separation", 1)
	var title := Label.new()
	title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	title.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title.text = name
	title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	title.custom_minimum_size.x = TILE_SIZE.x - 12
	title.add_theme_font_size_override("font_size", 13)
	title.add_theme_color_override("font_color", Color(0.96, 0.92, 0.8) if available else DIM)
	column.add_child(title)
	var middle := HBoxContainer.new()
	middle.mouse_filter = Control.MOUSE_FILTER_IGNORE
	middle.add_theme_constant_override("separation", 2)
	if combat:
		var icons: Dictionary = _content_card(id).get("icons", {})
		for face: String in ["offence", "defence", "morale"]:
			for _i in int(icons.get(face, 0)):
				middle.add_child(FaceIcon.make(face, 11.0))
	else:
		var order := Label.new()
		order.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		order.mouse_filter = Control.MOUSE_FILTER_IGNORE
		order.text = ctx.names.order(String(_content_upgrade(id).get("order", "")))
		order.add_theme_font_size_override("font_size", 11)
		order.add_theme_color_override("font_color", DIM)
		middle.add_child(order)
	middle.custom_minimum_size.y = 13
	column.add_child(middle)
	var price := Label.new()
	price.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	price.mouse_filter = Control.MOUSE_FILTER_IGNORE
	price.text = Texts.fmt("ui.shop_price", {"cost": int(offer["cost"]), "level": int(offer["level"])})
	price.add_theme_font_size_override("font_size", 12)
	price.add_theme_color_override("font_color", Color(0.95, 0.8, 0.35) if available else DIM)
	column.add_child(price)
	button.add_child(column)
	button.pressed.connect(func() -> void:
		if combat:
			select_card(id)
		else:
			buy_order(id))
	_tiles[id] = button
	return button


func _has_purchase(id: String, combat: bool) -> bool:
	if combat:
		return not _replacements(id).is_empty()
	return find_option({"command": "buy_order_upgrade", "upgrade": id}) >= 0


## Карты колоды, которые может заменить боевое улучшение `card`.
func _replacements(card: String) -> Array:
	var result := []
	if card.is_empty():
		return result
	for option: Dictionary in options():
		if String(option.get("command", "")) == "buy_combat_upgrade" and String(option["card"]) == card:
			result.append(String(option["replace"]))
	return result


func _content_card(id: String) -> Dictionary:
	for item: Dictionary in ctx.content.get("combat_cards", []):
		if String(item["id"]) == id:
			return item
	return {}


func _content_upgrade(id: String) -> Dictionary:
	for item: Dictionary in ctx.content.get("order_upgrades", []):
		if String(item["id"]) == id:
			return item
	return {}


## Выбрать боевое улучшение: в колоде подсвечиваются карты, которые оно заменит.
func select_card(card: String) -> void:
	if not is_ready():
		return
	var replacements := _replacements(card)
	if replacements.is_empty():
		return
	if replacements.size() == 1:
		submit(find_option({"command": "buy_combat_upgrade", "card": card, "replace": replacements[0]}))
		return
	_card = card
	_refresh()


## Заменить выбранным улучшением пару карт колоды.
func replace(deck_card: String) -> void:
	if not is_ready() or _card.is_empty():
		return
	submit(find_option({"command": "buy_combat_upgrade", "card": _card, "replace": deck_card}))


func buy_order(upgrade: String) -> void:
	if not is_ready():
		return
	submit(find_option({"command": "buy_order_upgrade", "upgrade": upgrade}))


func _refresh() -> void:
	for id: String in _tiles:
		(_tiles[id] as Button).set_pressed_no_signal(id == _card)
	var replacements := _replacements(_card)
	for card: String in _deck_buttons:
		var button := _deck_buttons[card] as Button
		var usable := replacements.has(card)
		button.disabled = not usable
		button.set_meta("disabled_by_mode", not usable)
		button.add_theme_color_override("font_color", ModeBar.SELECTED_COLOR if usable else Color(0.9, 0.92, 0.96))
		button.add_theme_color_override("font_disabled_color", Color(0.85, 0.87, 0.92))
	if not _card.is_empty():
		ctx.bar.set_info(Texts.fmt("ui.shop_pick_replace", {"card": ctx.names.combat_card(_card)}))


func cancel() -> bool:
	if _card.is_empty():
		return false
	_card = ""
	_refresh()
	show()
	return true


func targets() -> Array:
	return button_targets()
