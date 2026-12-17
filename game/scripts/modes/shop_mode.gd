extends InteractionMode
## Лавка улучшений (`buy_upgrades`): приказ стратегии или карта события.
##
## Слева — своя боевая колода уменьшенными картами (лицо с картинкой, «×2» — копии; наведение
## показывает карту целиком): она же служит выбором замены. Посередине —
## боевые улучшения, справа — улучшения приказов: карточки с ценой и требованием уровня
## командования, у улучшения приказа ещё приказ, к которому оно относится. Недоступное
## серое, подсказка коротко говорит почему (причину называет ядро). Щелчок по боевому
## улучшению подсвечивает в колоде карты, которые оно может заменить, щелчок по карте
## колоды покупает; улучшение приказа покупается сразу. То, что уже в колоде, в лавке
## не повторяется: оно видно в колоде слева.

const DIM := Color(0.66, 0.7, 0.78)
## Масштаб карт колоды и витрины (от размера `MINI`): лавка помещается в полосу режима.
const DECK_SCALE := 0.72
const OFFER_SCALE := 0.86
## Карт колоды в строке.
const DECK_COLUMNS := 3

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
	ctx.bar.add_counters([
		["materiel", int(player["materiel"]), tr("ui.materiel")],
		["command", int(player["command_level"]), tr("ui.command_level")],
	])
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
	column.name = "Deck"
	column.add_theme_constant_override("separation", 4)
	column.add_child(_caption(Texts.fmt("ui.shop_deck", {"count": int(player["combat_deck_size"])})))
	var grid := GridContainer.new()
	grid.columns = DECK_COLUMNS
	grid.add_theme_constant_override("h_separation", 5)
	grid.add_theme_constant_override("v_separation", 5)
	for entry: Dictionary in player.get("combat_cards", []):
		var card := String(entry["card"])
		# Цена купленной карты в колоде уже не важна.
		var item := _content_card(card).merged({"id": card})
		item.erase("cost")
		var face := CardFace.combat(item, CardFace.Layout.MINI)
		face.mouse_filter = Control.MOUSE_FILTER_PASS
		face.pressed.connect(func() -> void: replace(card))
		grid.add_child(CardFace.shrink(face, DECK_SCALE, int(entry["count"])))
		_deck_buttons[card] = face
	column.add_child(grid)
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
		grid.add_child(CardFace.shrink(_tile(offer, combat), OFFER_SCALE))
	column.add_child(grid)
	return column


func _caption(text: String) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_font_size_override("font_size", 13)
	label.add_theme_color_override("font_color", DIM)
	return label


## Карточка улучшения ([CardFace]): название, значки (у боевой карты) или приказ, цена
## (из витрины ядра, со всеми скидками) и уровень. Недоступное притушено, причина —
## под увеличенной картой в подсказке.
func _tile(offer: Dictionary, combat: bool) -> CardFace:
	var id := String(offer["id"])
	var item: Dictionary = (_content_card(id) if combat else _content_upgrade(id)).duplicate()
	item["id"] = id
	item["cost"] = int(offer["cost"])
	item["level"] = int(offer["level"])
	var face := CardFace.combat(item, CardFace.Layout.MINI) if combat \
		else CardFace.order_upgrade(item, CardFace.Layout.MINI)
	face.toggle_mode = true
	var reason: Variant = offer.get("unavailable")
	var available := reason == null and _has_purchase(id, combat)
	face.disabled = not available
	face.set_meta("disabled_by_mode", not available)
	face.mouse_filter = Control.MOUSE_FILTER_PASS
	if not available:
		face.modulate = Color(0.62, 0.62, 0.66, 0.8)
	if reason != null:
		face.note = tr("unavailable." + String(reason))
	face.pressed.connect(func() -> void:
		if combat:
			select_card(id)
		else:
			buy_order(id))
	_tiles[id] = face
	return face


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
	# Карты колоды: пока улучшение не выбрано, все обычные; после выбора те, что можно
	# заменить, в золотой рамке, остальные притушены.
	var replacements := _replacements(_card)
	for card: String in _deck_buttons:
		var face := _deck_buttons[card] as CardFace
		var usable := replacements.has(card)
		face.disabled = not usable
		face.set_meta("disabled_by_mode", not usable)
		face.mark(usable)
		face.modulate = Color(0.6, 0.6, 0.64, 0.85) if not _card.is_empty() and not usable else Color.WHITE
	if not _card.is_empty():
		ctx.bar.set_info(Texts.fmt("ui.shop_pick_replace", {"card": ctx.names.combat_card(_card)}))


func cancel() -> bool:
	if _card.is_empty():
		return false
	_card = ""
	_refresh()
	show()
	return true


func mode_targets() -> Array:
	return button_targets()
