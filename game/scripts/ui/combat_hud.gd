class_name CombatHud
extends Control
## Интерфейс боя поверх постановки ([CombatStage]): заголовок с областью и раундами,
## панели сторон (суммы атаки, защиты и боевого духа с расшифровкой по наведению, карты
## на столе, рубашки карт соперника и его выбор), своя рука внизу и итог боя.
##
## Всё берётся из вида партии (`combat` и `orbital_strike`) и из событий; интерфейс
## ничего не считает. Выбор карты, кнопку отступления и щелчки по картам подключает
## режим боя ([InteractionMode]).

## Мышь над кнопкой отступления: области, куда отступили бы свои (пусто — мышь ушла).
signal retreat_hovered(areas: Array)
## Нажата своя карта на руке.
signal card_pressed(card: String)

const FACES := ["offence", "defence", "morale"]
const SOURCES := ["dice", "tokens", "cards", "units", "reinforcements", "bastion"]
const HAND_BOTTOM := 34.0
const DIM := Color(0.62, 0.66, 0.74)
const HAND_SIZE: Vector2 = CardFace.COMBAT_HAND_SIZE
## Насколько рука может уменьшиться, чтобы встать между своей панелью и журналом.
const HAND_MIN_SCALE := 0.8

## Сколько места по краям занято другими панелями (журнал справа).
var reserve_left := 0.0
var reserve_right := 0.0
var names: Names
var content: Dictionary = {}
## Места слева и справа; человек, если участвует, слева.
var seats: Array = [-1, -1]
var attacker := -1
var human := -1
var kind := ""
var area := -1

var _view: Dictionary = {}
var _revealed: Array = [[], []]
var _hand_enabled := false
var _has_outcome := false
var _round := 0
var _retreat: Button

@onready var _header: Control = %Header
@onready var _title: Label = %Title
@onready var _rounds: HBoxContainer = %Rounds
@onready var _sides: Array = [%LeftSide, %RightSide]
@onready var _hand: HBoxContainer = %Hand
@onready var _outcome: Control = %Outcome
@onready var _outcome_title: Label = %OutcomeTitle
@onready var _outcome_text: Label = %OutcomeText


func _ready() -> void:
	visible = false
	get_viewport().size_changed.connect(_fit_hand)
	_hand.minimum_size_changed.connect(func() -> void: _fit_hand.call_deferred())


## Открыть интерфейс боя (`combat`) или удара (`strike`).
func open(stage_kind: String, stage_area: int, stage_seats: Array, attacker_seat: int,
		human_seat: int, with_names: Names, game_content: Dictionary) -> void:
	kind = stage_kind
	area = stage_area
	seats = stage_seats.duplicate()
	attacker = attacker_seat
	human = human_seat
	names = with_names
	content = game_content
	_revealed = [[], []]
	_round = 0
	_hand_enabled = false
	_has_outcome = false
	_outcome.visible = false
	_hand.visible = true
	_view = {}
	visible = true
	if kind == "strike":
		_title.text = Texts.fmt("ui.strike_title", {"area": names.area(area)})
	else:
		_title.text = Texts.fmt("ui.combat_title", {"area": names.area(area)})
	# Бой двух других игроков человек только смотрит.
	if not seats.has(human):
		_title.text += " · " + tr("ui.combat_spectating")
	_build_rounds()
	for index in 2:
		_clear(_sides[index])
		(_sides[index] as Control).visible = seats[index] >= 0
		# Пока очередь показа не дошла до вида партии с боем, панели не пустые: сторона,
		# её роль и знак — из события начала боя.
		if seats[index] >= 0 and kind == "combat":
			_build_preview(index)
	_clear(_hand)


func _build_preview(index: int) -> void:
	var panel: PanelContainer = _sides[index]
	var seat := int(seats[index])
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 6)
	panel.add_child(column)
	column.add_child(_side_header(seat, "attacker" if seat == attacker else "defender"))
	var totals := HBoxContainer.new()
	totals.add_theme_constant_override("separation", 14)
	for face: String in FACES:
		var chip := HBoxContainer.new()
		chip.add_theme_constant_override("separation", 4)
		chip.add_child(Icons.face(face, 18.0))
		var dash := _label("·", 18)
		dash.modulate = DIM
		chip.add_child(dash)
		totals.add_child(chip)
	column.add_child(totals)
	panel.reset_size.call_deferred()


## Заголовок стороны: знак фракции, имя цветом фракции, роль.
func _side_header(seat: int, role: String) -> HBoxContainer:
	var header := HBoxContainer.new()
	header.add_theme_constant_override("separation", 6)
	header.add_child(FactionMark.make(_faction(seat), 18.0))
	var name_label := _label(names.faction(seat), 17)
	name_label.modulate = SectorMap.FACTION_COLORS.get(_faction(seat), Color.WHITE).lightened(0.4)
	name_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(name_label)
	var role_label := _label(tr("ui.role_" + role), 13)
	role_label.modulate = DIM
	header.add_child(role_label)
	return header


func close() -> void:
	visible = false
	_outcome.visible = false
	_clear(_hand)
	_view = {}


func is_open() -> bool:
	return visible


# --- Вид партии ----------------------------------------------------------------------------

## Перестроить по виду партии. Без боя и удара в виде ничего не меняется.
func update(view: Dictionary) -> void:
	if not visible:
		return
	_view = view
	var combat: Variant = view.get("combat")
	if combat is Dictionary and kind == "combat":
		_revealed = [[], []]
		set_round(int(combat["round"]))
		for role: String in ["attacker", "defender"]:
			var side: Dictionary = combat[role]
			var index := seats.find(int(side["seat"]))
			if index >= 0:
				_build_side(index, side, role)
		_build_hand(combat)
		return
	var strike: Variant = view.get("orbital_strike")
	if strike is Dictionary:
		_build_strike_side(strike)


func _build_side(index: int, side: Dictionary, role: String) -> void:
	var panel: PanelContainer = _sides[index]
	_clear(panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 6)
	panel.add_child(column)
	var seat := int(side["seat"])
	column.add_child(_side_header(seat, role))

	var totals := HBoxContainer.new()
	totals.add_theme_constant_override("separation", 14)
	for face: String in FACES:
		totals.add_child(_total_chip(face, int(side[face]), side.get(face + "_sources", {})))
	column.add_child(totals)

	# Рука соперника: только рубашки и отметка выбора; подсмотренная карта — лицом.
	if seat != human:
		var backs := HBoxContainer.new()
		backs.add_theme_constant_override("separation", 3)
		var count := int(side["hand_size"])
		for i in count:
			var back := CardFace.card_back(_faction(seat))
			back.tooltip_text = tr("ui.card_back_tip")
			backs.add_child(back)
		if bool(side["card_chosen"]):
			var chosen := CardFace.card_back(_faction(seat), true)
			chosen.tooltip_text = tr("ui.card_chosen_tip")
			backs.add_child(chosen)
			var chosen_label := _label(tr("ui.card_chosen"), 12)
			chosen_label.modulate = CardFace.CHOSEN_COLOR
			backs.add_child(chosen_label)
		if backs.get_child_count() > 0:
			column.add_child(backs)
		var seen: Variant = side.get("seen_card")
		if seen != null:
			var seen_row := HBoxContainer.new()
			seen_row.add_child(_label(tr("ui.card_seen"), 12))
			seen_row.add_child(CardFace.combat(_card(String(seen)), CardFace.Layout.CHIP))
			column.add_child(seen_row)
	elif bool(side["card_chosen"]) and side.get("own_chosen_card") != null:
		var mine := _label(Texts.fmt("ui.card_mine_chosen",
			{"card": names.combat_card(String(side["own_chosen_card"]))}), 12)
		mine.modulate = CardFace.CHOSEN_COLOR
		column.add_child(mine)

	var played: Array = side.get("played", [])
	if not played.is_empty():
		column.add_child(_table(played.map(func(item: Dictionary) -> String: return String(item["card"]))))
	if seat == human and kind == "combat":
		column.add_child(_retreat_button(side.get("retreat")))
	panel.reset_size.call_deferred()


func _table(cards: Array) -> GridContainer:
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 6)
	grid.add_theme_constant_override("v_separation", 6)
	for card: String in cards:
		grid.add_child(CardFace.combat(_card(card), CardFace.Layout.CHIP))
	return grid


## Сумма значка с расшифровкой по источникам в подсказке.
func _total_chip(face: String, value: int, sources: Dictionary) -> Control:
	var chip := HBoxContainer.new()
	chip.add_theme_constant_override("separation", 4)
	chip.mouse_filter = Control.MOUSE_FILTER_STOP
	chip.add_child(Icons.face(face, 18.0))
	chip.add_child(_label(str(value), 18))
	var parts: Array[String] = []
	for source: String in SOURCES:
		var amount := int(sources.get(source, 0))
		if amount > 0:
			parts.append(Texts.fmt("ui.source_" + source, {"count": amount}))
	var tip := "%s %d" % [tr("face." + face).capitalize(), value]
	if not parts.is_empty():
		tip += "\n" + " · ".join(parts)
	chip.tooltip_text = tip
	return chip


## Кнопка отступления: активна, если отступить есть куда (наведение подсвечивает
## области), иначе неактивна, а подсказка коротко говорит почему.
func _retreat_button(retreat: Variant) -> Button:
	var button := Button.new()
	button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	button.text = tr("ui.retreat")
	button.focus_mode = Control.FOCUS_NONE
	var areas: Array = []
	if retreat is Dictionary:
		areas = (retreat["to"] as Array).map(func(value: Variant) -> int: return int(value))
	if areas.is_empty():
		button.disabled = true
		var reason := "no_units"
		if retreat is Dictionary and retreat.get("blocked") != null:
			reason = String(retreat["blocked"])
		button.tooltip_text = tr("retreat_blocked." + reason)
	else:
		var places: Array[String] = []
		for value: int in areas:
			places.append(names.area(value))
		button.tooltip_text = Texts.fmt("ui.retreat_tip", {"areas": ", ".join(places)})
		button.mouse_entered.connect(func() -> void: retreat_hovered.emit(areas))
		button.mouse_exited.connect(func() -> void: retreat_hovered.emit([]))
		# Отступают не по желанию: кнопка только показывает, куда. Нажатие тоже показывает.
		button.pressed.connect(func() -> void: retreat_hovered.emit(areas))
	button.set_meta("areas", areas)
	_retreat = button
	return button


func retreat_button() -> Button:
	return _retreat if is_instance_valid(_retreat) else null


func _build_strike_side(strike: Dictionary) -> void:
	strike_info(int(strike["seat"]), (strike["ships"] as Array).size(),
		(strike["dice"]["dice"] as Array).size())


## Сторона удара: кто бьёт, сколько кораблей и (после броска) кубиков. Удар бота часто
## целиком умещается в одну пачку событий, поэтому сведения берутся и из событий.
func strike_info(seat: int, ships: int, dice := -1) -> void:
	var panel: PanelContainer = _sides[0]
	_clear(panel)
	panel.visible = true
	(_sides[1] as Control).visible = false
	var column := VBoxContainer.new()
	panel.add_child(column)
	var name_label := _label(names.faction(seat), 17)
	name_label.modulate = SectorMap.FACTION_COLORS.get(_faction(seat), Color.WHITE).lightened(0.4)
	column.add_child(name_label)
	var text := Texts.fmt("ui.strike_ships", {"count": ships, "dice": dice}) if dice >= 0 \
		else Texts.fmt("ui.strike_ships_only", {"count": ships})
	var info := _label(text, 13)
	info.modulate = DIM
	column.add_child(info)
	panel.reset_size.call_deferred()


# --- Рука ----------------------------------------------------------------------------------

func _build_hand(combat: Dictionary) -> void:
	_clear(_hand)
	var mine: Dictionary = {}
	for role: String in ["attacker", "defender"]:
		if int(combat[role]["seat"]) == human:
			mine = combat[role]
	if mine.is_empty() or mine.get("hand") == null:
		return
	var chosen: Variant = mine.get("own_chosen_card")
	for card: String in mine["hand"]:
		var tile := CardFace.combat(_card(card), CardFace.Layout.HAND)
		tile.disabled = not _hand_enabled
		tile.pressed.connect(func() -> void: card_pressed.emit(card))
		_hand.add_child(tile)
	if chosen != null:
		var tile := CardFace.combat(_card(String(chosen)), CardFace.Layout.HAND)
		tile.chosen = true
		tile.mark(true)
		tile.disabled = true
		_hand.add_child(tile)
	_fit_hand.call_deferred()


## Можно ли сейчас выбрать карту с руки.
func set_hand_enabled(enabled: bool) -> void:
	_hand_enabled = enabled
	for tile: CardFace in hand_buttons(true):
		tile.disabled = not enabled or tile.chosen
		tile.mark(tile.chosen)


## Карты на руке (без выбранной), как кнопки.
func hand_buttons(all := false) -> Array:
	var result := []
	for child in _hand.get_children():
		if child is CardFace and not child.is_queued_for_deletion() and (all or not child.chosen):
			result.append(child)
	return result


## Высота руки с отступом снизу: полоса режима встаёт над ней.
func hand_height() -> float:
	if not visible or not _hand.visible or _hand.get_child_count() == 0:
		return 0.0
	return (HAND_SIZE.y + HAND_BOTTOM) * _hand.scale.y + 10.0


func _fit_hand() -> void:
	var screen := get_viewport().get_visible_rect().size
	var width := _hand.get_combined_minimum_size().x
	var left := reserve_left
	var right := screen.x - reserve_right
	# Рука не налезает на свою панель и журнал: если места мало, карты чуть мельче
	# (наведение всё равно показывает увеличенную карту); совсем мало — на всю ширину.
	var fit := clampf((right - left) / maxf(width, 1.0), HAND_MIN_SCALE, 1.0)
	if right - left < width * fit:
		left = 0.0
		right = screen.x
		fit = clampf(screen.x / maxf(width, 1.0), HAND_MIN_SCALE, 1.0)
	_hand.size = _hand.get_combined_minimum_size()
	_hand.scale = Vector2.ONE * fit
	_hand.position = Vector2(roundf(left + (right - left - width * fit) / 2.0),
		screen.y - (HAND_SIZE.y + HAND_BOTTOM) * fit)


## Пока открыта карта вокруг боя, рука и итог боя убираются, чтобы не закрывать области.
func set_map_open(open: bool) -> void:
	_hand.visible = not open
	_outcome.visible = not open and _has_outcome


func refit() -> void:
	_fit_hand()


# --- События -------------------------------------------------------------------------------

## Заставка перед боем и перелёт камеры: интерфейс боя ждёт и проявляется после них.
func set_intro(active: bool) -> void:
	if active:
		modulate.a = 0.0
		return
	var tween := create_tween()
	tween.tween_property(self, "modulate:a", 1.0, 0.3)


## Карта раскрыта: она ложится на стол стороны сразу, до вида партии. С анимацией —
## карта вылетает (своя из руки снизу, чужая сверху), переворачивается и ложится на стол.
func reveal_card(seat: int, card: String, animate := false) -> void:
	var index := seats.find(seat)
	if index < 0 or not visible:
		return
	_revealed[index].append(card)
	var panel: PanelContainer = _sides[index]
	if panel.get_child_count() == 0:
		return
	var column := panel.get_child(0) as VBoxContainer
	var tile := CardFace.combat(_card(card), CardFace.Layout.CHIP)
	tile.mark(true)
	var grid: GridContainer = null
	for child in column.get_children():
		if child is GridContainer:
			grid = child
	if grid == null:
		grid = _table([])
		var at := column.get_child_count()
		if seat == human and retreat_button() != null:
			at -= 1
		column.add_child(grid)
		column.move_child(grid, at)
	grid.add_child(tile)
	if animate and is_inside_tree() and not Presentation.is_headless():
		_fly_card(tile, card, seat == human)


## Полёт карты на стол: рубашкой вверх, на середине пути переворот лицом.
func _fly_card(tile: CardFace, card: String, own: bool) -> void:
	tile.modulate.a = 0.0
	var waiting: WeakRef = weakref(tile)
	await get_tree().process_frame
	if waiting.get_ref() == null:
		return
	var screen := get_viewport().get_visible_rect().size
	var start := Vector2(screen.x / 2.0 - HAND_SIZE.x / 2.0,
		screen.y - HAND_SIZE.y - HAND_BOTTOM if own else 60.0)
	var flyer := CardFace.combat(_card(card), CardFace.Layout.HAND)
	flyer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	flyer.size = HAND_SIZE
	flyer.pivot_offset = HAND_SIZE / 2.0
	flyer.position = start
	flyer.top_level = true
	add_child(flyer)
	var back := CardFace.card_back(_faction(human if own else _other(human)), true, HAND_SIZE)
	back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	back.custom_minimum_size = HAND_SIZE
	back.size = HAND_SIZE
	flyer.add_child(back)
	var target := tile.global_position
	var target_scale := tile.size / HAND_SIZE
	var tween := flyer.create_tween()
	tween.tween_property(flyer, "position", (start + target) / 2.0 - Vector2(0, 40), 0.25).set_ease(Tween.EASE_OUT)
	tween.parallel().tween_property(flyer, "scale", Vector2(0.0, 1.1), 0.25)
	tween.tween_callback(back.queue_free)
	tween.tween_property(flyer, "scale", Vector2(1.1, 1.1), 0.2)
	tween.tween_interval(0.15)
	tween.tween_property(flyer, "position", target - (HAND_SIZE - tile.size) / 2.0, 0.3).set_trans(Tween.TRANS_SINE)
	tween.parallel().tween_property(flyer, "scale", target_scale, 0.3)
	# Плитка на столе могла уйти (вид партии перестроил панель): держим её слабой ссылкой.
	var tile_ref: WeakRef = weakref(tile)
	tween.tween_callback(func() -> void:
		var placed := tile_ref.get_ref() as CardFace
		if placed != null:
			placed.modulate.a = 1.0
		flyer.queue_free())


## Карта сброшена со стола: её плитка улетает вверх и тает (вид партии затем уберёт её).
func discard_card(seat: int, card: String) -> void:
	var index := seats.find(seat)
	if index < 0 or not visible:
		return
	var panel: PanelContainer = _sides[index]
	for tile in panel.find_children("*", "CardFace", true, false):
		var card_tile := tile as CardFace
		if card_tile.card == card and not card_tile.back and card_tile.modulate.a > 0.5:
			var tween := card_tile.create_tween().set_parallel(true)
			tween.tween_property(card_tile, "modulate:a", 0.15, 0.4)
			tween.tween_property(card_tile, "position:y", card_tile.position.y - 18.0, 0.4)
			return


func set_round(round_number: int) -> void:
	_round = round_number
	_build_rounds()


func _build_rounds() -> void:
	_clear(_rounds)
	if kind != "combat":
		return
	for index in 4:
		var label := _label(tr("ui.round_prep") if index == 0 else str(index), 15)
		if index == _round:
			label.modulate = CardFace.CHOSEN_COLOR
		elif index < _round:
			label.modulate = Color(0.45, 0.48, 0.55)
		else:
			label.modulate = DIM
		label.tooltip_text = tr("ui.round_tip")
		label.mouse_filter = Control.MOUSE_FILTER_PASS
		_rounds.add_child(label)


## Итог боя: победа или поражение (или кто победил, если человек не участвует) и как.
func show_outcome(outcome: Dictionary) -> void:
	if not outcome.has("winner"):
		return
	var winner := int(outcome["winner"])
	if seats.has(human):
		_outcome_title.text = tr("ui.combat_won") if winner == human else tr("ui.combat_lost")
	else:
		_outcome_title.text = Texts.fmt("ui.combat_winner", {"who": names.seat(winner)})
	var by := String(outcome.get("by", ""))
	var text := tr("victory." + by)
	if by == "morale" and outcome.has("attacker_morale"):
		text += " · " + Texts.fmt("ui.morale_score", {
			"attacker": names.faction(attacker), "a": int(outcome["attacker_morale"]),
			"defender": names.faction(_other(attacker)), "d": int(outcome["defender_morale"])})
	_outcome_text.text = text
	_has_outcome = true
	_outcome.visible = not _map_hidden()


## Подсказка внутри боя: короткая надпись в итоговой плашке (например, итог удара).
func show_note(title: String, text: String) -> void:
	_outcome_title.text = title
	_outcome_text.text = text
	_has_outcome = true
	_outcome.visible = not _map_hidden()


# --- Помощники -----------------------------------------------------------------------------

func _map_hidden() -> bool:
	return not _hand.visible

func _other(seat: int) -> int:
	for value: int in seats:
		if value != seat:
			return value
	return -1


func _faction(seat: int) -> String:
	var players: Array = _view.get("players", [])
	if seat >= 0 and seat < players.size():
		return String(players[seat]["faction"])
	return String(names.factions[seat]) if seat >= 0 and seat < names.factions.size() else ""


func _card(id: String) -> Dictionary:
	for item: Dictionary in content.get("combat_cards", []):
		if String(item["id"]) == id:
			return item
	return {"id": id}


func _label(text: String, font_size: int) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	return label


func _clear(container: Node) -> void:
	for child in container.get_children():
		container.remove_child(child)
		child.queue_free()
