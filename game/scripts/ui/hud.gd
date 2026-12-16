class_name Hud
extends CanvasLayer
## Интерфейс поверх карты: раунд, фаза, чей ход, первый игрок; компактная своя панель
## (подробности, колоды и справочник фракции — по кнопкам); кнопки соперников (их открытая
## информация); журнал событий; скорость показа; короткие подсказки фазы обновления;
## интерфейс боя; итог партии. Панель решения — отдельная сцена внутри.
##
## Всё показывается по виду партии, который пришёл из очереди показа; сам интерфейс
## ничего не считает.

signal speed_changed(speed: float)
signal skip_pressed
signal overview_pressed
signal menu_pressed
signal new_game_pressed
## Мышь над строкой журнала (пустой словарь — ушла) и щелчок по строке: событие строки.
signal log_hovered(event: Dictionary)
signal log_clicked(event: Dictionary)

const SPEEDS := [1.0, 2.0, 4.0]
const MAX_LOG_ENTRIES := 300
const ROUNDS := 8
## События, которые открывают свёрнутую группу журнала (бой, удар), и которые её закрывают.
const GROUP_START := ["combat_started", "orbital_strike_started"]
const GROUP_END := ["combat_ended", "orbital_strike_ended"]
const LOG_DIM := "#9aa3b5"

@onready var decision_panel: DecisionPanel = %DecisionPanel
@onready var mode_bar: ModeBar = %ModeBar
@onready var combat_hud: CombatHud = %CombatHud
@onready var faction_panel: FactionPanel = %FactionPanel
@onready var planet_tip: PlanetTip = %PlanetTip
@onready var _round: Label = %RoundLabel
@onready var _phase: Label = %PhaseLabel
@onready var _turn: Label = %TurnLabel
@onready var _players: HBoxContainer = %Players
@onready var _faction: Label = %FactionLabel
@onready var _stats: GridContainer = %Stats
@onready var _player_panel: Control = %PlayerPanel
@onready var _scheme_slot: HBoxContainer = %SchemeSlot
@onready var _log_panel: Control = %LogPanel
@onready var _log: RichTextLabel = %Log
@onready var _info: Label = %InfoLabel
@onready var _cue: Label = %Cue
@onready var _toast: Label = %Toast
@onready var _help: Control = %HelpPanel
@onready var _game_over: Control = %GameOver
@onready var _result_title: Label = %ResultTitle
@onready var _result_text: Label = %ResultText
@onready var _standings: GridContainer = %Standings
@onready var _speeds: HBoxContainer = %Speeds

var names: Names
var content: Dictionary = {}
var view: Dictionary = {}

var _toast_time := 0.0
var _cue_time := 0.0
## Журнал: строки и группы. Строка — `{"text", "event", "style"}`; группа (бой, удар) —
## `{"group": true, "title", "event", "summary", "lines": [], "open"}`.
var _entries: Array = []
var _open_group: Dictionary = {}
var _players_key := ""


func _ready() -> void:
	var group := ButtonGroup.new()
	for speed: float in SPEEDS:
		var button := Button.new()
		button.text = "%d×" % int(speed)
		button.toggle_mode = true
		button.button_group = group
		button.button_pressed = speed == 1.0
		button.custom_minimum_size = Vector2(40, 0)
		button.pressed.connect(func() -> void: speed_changed.emit(speed))
		_speeds.add_child(button)
	%SkipButton.pressed.connect(func() -> void: skip_pressed.emit())
	%LogButton.pressed.connect(func() -> void:
		_log_panel.visible = not _log_panel.visible
		_reserve_bar_space())
	%OverviewButton.pressed.connect(func() -> void: overview_pressed.emit())
	%HelpButton.toggled.connect(func(on: bool) -> void: _help.visible = on)
	%MenuButton.pressed.connect(func() -> void: menu_pressed.emit())
	%ResultMenuButton.pressed.connect(func() -> void: menu_pressed.emit())
	%NewGameButton.pressed.connect(func() -> void: new_game_pressed.emit())
	%ResultMapButton.pressed.connect(func() -> void: _game_over.visible = false)
	%DecksButton.pressed.connect(func() -> void: open_faction(names.human, FactionPanel.TAB_DECKS))
	%SheetButton.pressed.connect(func() -> void: open_faction(names.human, FactionPanel.TAB_REFERENCE))
	_log.meta_hover_started.connect(_on_log_hover)
	_log.meta_hover_ended.connect(func(_meta: Variant) -> void: log_hovered.emit({}))
	_log.meta_clicked.connect(_on_log_click)
	_game_over.visible = false
	_game_over.add_theme_stylebox_override("panel", FactionPanel.opaque_style())
	_toast.visible = false
	_info.text = ""
	_reserve_bar_space.call_deferred()
	get_viewport().size_changed.connect(_reserve_bar_space)


## Пересчитать место полосы режима (например, когда рука боя скрыта).
func refit_bars() -> void:
	_reserve_bar_space.call_deferred()


## Полоса режима и рука в бою встают между своей панелью и журналом.
func _reserve_bar_space() -> void:
	var left := _player_panel.get_rect().end.x + 12.0 if _player_panel.visible else 12.0
	var screen := get_viewport().get_visible_rect().size.x
	var right := screen - _log_panel.get_rect().position.x + 12.0 if _log_panel.visible else 12.0
	mode_bar.reserve_left = left
	mode_bar.reserve_right = right
	mode_bar.bottom_margin = ModeBar.BOTTOM_MARGIN
	var height := get_viewport().get_visible_rect().size.y
	var top := height
	for panel: Control in [_player_panel, _log_panel]:
		if panel.visible:
			top = minf(top, panel.get_rect().position.y)
	mode_bar.raised_margin = height - top + 8.0
	if combat_hud.is_open():
		combat_hud.reserve_left = 12.0
		combat_hud.reserve_right = right
		combat_hud.refit()
		var hand := combat_hud.hand_height()
		if hand > 0.0:
			mode_bar.bottom_margin = hand + 6.0
			mode_bar.reserve_left = 12.0
	mode_bar.refit()


## Обновить по виду партии.
func update_view(new_view: Dictionary, with_names: Names) -> void:
	if new_view.is_empty():
		return
	view = new_view
	names = with_names
	_round.text = Texts.fmt("ui.round", {"round": int(view["round"]), "max": ROUNDS})
	_phase.text = tr("phase." + String(view["phase"]))
	var human := int(view["viewer"])
	var waiting: Array[String] = []
	var human_waits := false
	for item: Dictionary in view.get("waiting_for", []):
		var seat := int(item["seat"])
		if seat == human:
			human_waits = true
		elif not names.seat(seat) in waiting:
			waiting.append(names.seat(seat))
	if view.get("finished", false):
		_turn.text = tr("ui.game_over")
	elif human_waits and waiting.is_empty():
		_turn.text = tr("ui.your_move")
	elif waiting.is_empty():
		_turn.text = ""
	else:
		_turn.text = Texts.fmt("ui.waiting_for", {"who": ", ".join(waiting)})
	_update_player(view["players"][human], human)
	_update_players(human)
	faction_panel.refresh(view)
	combat_hud.update(view)
	_reserve_bar_space.call_deferred()


## Своя панель: самое нужное в две колонки, подробности — по кнопкам и подсказкам.
func _update_player(player: Dictionary, human: int) -> void:
	_faction.text = names.faction(human)
	_faction.modulate = SectorMap.FACTION_COLORS.get(String(player["faction"]), Color.WHITE).lightened(0.35)
	for child in _stats.get_children():
		_stats.remove_child(child)
		child.queue_free()
	var assets: Dictionary = player["assets"]
	var orders := str(int(player["orders_in_hand"]))
	var deferred := (player["event_deck_orders"] as Array).size()
	if deferred > 0:
		orders = Texts.fmt("ui.orders_compact", {"hand": int(player["orders_in_hand"]), "deck": deferred})
	var rows := [
		["ui.materiel_short", str(int(player["materiel"])), "ui.materiel"],
		["ui.command_short", str(int(player["command_level"])), "ui.command_level_tip"],
		["asset.forge", str(int(assets["forge"])), "asset_text.forge"],
		["asset.cache", str(int(assets["cache"])), "asset_text.cache"],
		["ui.reinforcement_short", str(int(assets["reinforcement"])), "asset_text.reinforcement"],
		["ui.objectives_short", str(int(player["objectives_collected"])), "ui.objectives"],
		["ui.orders_short", orders, "ui.orders_tip"],
		["ui.worlds", str(int(player["friendly_worlds"])), ""],
	]
	for row: Array in rows:
		_add_stat(tr(String(row[0])), String(row[1]), tr(String(row[2])) if not String(row[2]).is_empty() else "")
	var upgrades: Array = player.get("order_upgrades", [])
	if not upgrades.is_empty():
		var lines: Array[String] = []
		var fresh := 0
		for owned: Dictionary in upgrades:
			var used := bool(owned.get("used", false))
			if not used:
				fresh += 1
			lines.append(("✓ " if used else "▲ ") + names.order_upgrade(String(owned["upgrade"])))
		_add_stat(tr("ui.upgrades_short"), "%d/%d" % [fresh, upgrades.size()], "\n".join(lines))
	for child in _scheme_slot.get_children():
		_scheme_slot.remove_child(child)
		child.queue_free()
	var scheme: Variant = player.get("scheme")
	_scheme_slot.visible = scheme != null
	if scheme != null:
		_scheme_slot.add_child(SchemeChip.make(String(scheme), names, true))


func _add_stat(title: String, value: String, tooltip: String) -> void:
	var name_label := Label.new()
	name_label.text = title
	name_label.modulate = Color(0.72, 0.75, 0.82)
	name_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	name_label.tooltip_text = tooltip
	name_label.mouse_filter = Control.MOUSE_FILTER_PASS
	name_label.add_theme_font_size_override("font_size", 14)
	var value_label := Label.new()
	value_label.text = value
	value_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	value_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	value_label.custom_minimum_size.x = 22
	value_label.add_theme_font_size_override("font_size", 14)
	_stats.add_child(name_label)
	_stats.add_child(value_label)


## Полоса игроков в верхней строке: все места в порядке хода этого раунда (первый игрок
## отмечен звёздочкой), тот, чьего хода ждут, подчёркнут, у кого в игре замысел — ромб.
## Щелчок открывает открытую информацию места: так переключаются между соперниками.
func _update_players(human: int) -> void:
	var waiting := {}
	for item: Dictionary in view.get("waiting_for", []):
		waiting[int(item["seat"])] = true
	var order: Array = view.get("turn_order", [])
	var seats: Array = order.map(func(seat: Variant) -> int: return int(seat))
	# Выбывшие в порядок хода не входят, но остаются в полосе последними.
	for player: Dictionary in view["players"]:
		if not seats.has(int(player["seat"])):
			seats.append(int(player["seat"]))
	var key := ""
	for seat: int in seats:
		var player: Dictionary = view["players"][seat]
		key += "%d:%s:%s:%s:%s;" % [seat, player["faction"], player.get("eliminated", false),
			waiting.has(seat), player.get("scheme")]
	key += str(view.get("first_player"))
	if key == _players_key:
		return
	_players_key = key
	for child in _players.get_children():
		_players.remove_child(child)
		child.queue_free()
	var first := int(view.get("first_player", -1))
	var names_in_order: Array[String] = []
	for seat: int in seats:
		var player: Dictionary = view["players"][seat]
		var faction := String(player["faction"])
		var color: Color = SectorMap.FACTION_COLORS.get(faction, Color.WHITE)
		var eliminated := bool(player.get("eliminated", false))
		var button := Button.new()
		button.name = "Seat_%d" % seat
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.focus_mode = Control.FOCUS_NONE
		var text := tr("faction_short." + faction)
		if seat == first:
			text = "★ " + text
		if player.get("scheme") != null:
			text += " ◆"
		button.text = text
		var tip := names.seat(seat)
		if seat == first:
			tip += "\n" + tr("ui.first_player_mark")
		if player.get("scheme") != null:
			tip += "\n" + Texts.fmt("ui.scheme_of", {"card": names.event_card(String(player["scheme"]))})
		if eliminated:
			tip += "\n" + tr("ui.eliminated")
		button.tooltip_text = tip + "\n" + tr("ui.opponent_tip" if seat != human else "ui.own_panel_tip")
		var font := color.lightened(0.5) if not eliminated else Color(0.45, 0.47, 0.52)
		button.add_theme_color_override("font_color", font)
		button.add_theme_color_override("font_hover_color", font.lightened(0.3))
		var style := StyleBoxFlat.new()
		style.bg_color = Color(color, 0.18 if not eliminated else 0.05)
		style.set_content_margin_all(4)
		style.content_margin_left = 8
		style.content_margin_right = 8
		style.set_corner_radius_all(3)
		if waiting.has(seat):
			style.border_color = color.lightened(0.4)
			style.border_width_bottom = 3
		button.add_theme_stylebox_override("normal", style)
		var hover := style.duplicate() as StyleBoxFlat
		hover.bg_color = Color(color, 0.32)
		button.add_theme_stylebox_override("hover", hover)
		button.add_theme_stylebox_override("pressed", hover)
		button.pressed.connect(func() -> void:
			open_faction(seat, FactionPanel.TAB_OVERVIEW))
		_players.add_child(button)
		names_in_order.append(names.faction(seat))
	_players.tooltip_text = Texts.fmt("ui.turn_order", {"order": " → ".join(names_in_order)})


## Открыть открытую информацию места на вкладке (сводка, колоды, справочник).
func open_faction(seat: int, tab: int) -> void:
	if view.is_empty():
		return
	faction_panel.open(seat, tab, view, names, content)


## Бой идёт: своя панель и строка подсказки не нужны, рука и полоса режима внизу.
func set_combat(active: bool) -> void:
	_player_panel.visible = not active
	_reserve_bar_space.call_deferred()


# --- Журнал --------------------------------------------------------------------------------

## Добавить строку в журнал. Раунд и фаза выделяются; бой и удар собираются в группу,
## которая сворачивается в одну строку, когда бой закончен.
func add_log(line: String, event: Dictionary) -> void:
	var kind := String(event.get("event", ""))
	if line.is_empty() and not (kind in GROUP_END and not _open_group.is_empty()):
		return
	var style := ""
	match kind:
		"round_started", "game_ended":
			style = "round"
		"phase_started":
			style = "phase"
		"player_eliminated":
			style = "alert"
	var entry := {"text": line, "event": event, "style": style}
	if kind in GROUP_START:
		_open_group = {"group": true, "title": line, "event": event, "summary": "", "lines": [],
			"open": true}
		_entries.append(_open_group)
		_append_entry(_entries.size() - 1)
		return
	if not _open_group.is_empty():
		_open_group["lines"].append(entry)
		if kind in ["combat_decided", "orbital_strike_ended"]:
			_open_group["summary"] = line
		if kind in GROUP_END:
			if line.is_empty():
				_open_group["lines"].pop_back()
			_open_group["open"] = false
			_open_group = {}
			_render()
			return
		_log.append_text(_line_text(entry, "%d.%d" % [_entries.size() - 1, _open_group["lines"].size() - 1], true) + "\n")
		return
	_entries.append(entry)
	if _entries.size() > MAX_LOG_ENTRIES:
		_entries = _entries.slice(_entries.size() - MAX_LOG_ENTRIES + 50)
		_render()
		return
	_append_entry(_entries.size() - 1)


func _render() -> void:
	_log.clear()
	for index in _entries.size():
		_append_entry(index)


func _append_entry(index: int) -> void:
	var entry: Dictionary = _entries[index]
	if not entry.get("group", false):
		_log.append_text(_line_text(entry, str(index), false) + "\n")
		return
	var marker := "▾" if entry["open"] else "▸"
	var title := _escape(String(entry["title"]))
	if not String(entry["summary"]).is_empty() and not entry["open"]:
		title += " — " + _escape(String(entry["summary"]))
	_log.append_text("[url=g%d][color=#ff9a7a]%s %s[/color][/url]\n" % [index, marker, title])
	if entry["open"]:
		var lines: Array = entry["lines"]
		for line_index in lines.size():
			_log.append_text(_line_text(lines[line_index], "%d.%d" % [index, line_index], true) + "\n")


func _line_text(entry: Dictionary, id: String, nested: bool) -> String:
	var text := _colour_factions(_escape(String(entry["text"])))
	match String(entry["style"]):
		"round":
			text = "\n[b]%s[/b]" % text
		"phase":
			text = "[color=#9fb4d8]— %s —[/color]" % text
		"alert":
			text = "[color=#ff9a7a]%s[/color]" % text
	if nested:
		text = "   [color=%s][font_size=13]%s[/font_size][/color]" % [LOG_DIM, text]
	return "[url=e%s]%s[/url]" % [id, text]


## Названия фракций в строке журнала — цветом фракции.
func _colour_factions(text: String) -> String:
	if names == null:
		return text
	for seat in names.factions.size():
		var faction := String(names.factions[seat])
		var title := names.faction(seat)
		if title.is_empty() or not text.contains(title):
			continue
		var color: Color = SectorMap.FACTION_COLORS.get(faction, Color.WHITE).lightened(0.45)
		text = text.replace(title, "[color=#%s]%s[/color]" % [color.to_html(false), title])
	return text


static func _escape(text: String) -> String:
	return text.replace("[", "[lb]")


## Событие строки журнала по метке ссылки (`e<n>` или `e<n>.<m>`) или пустой словарь.
func _event_of(meta: String) -> Dictionary:
	if meta.begins_with("g"):
		var group := int(meta.substr(1))
		return _entries[group]["event"] if group < _entries.size() else {}
	if not meta.begins_with("e"):
		return {}
	var parts := meta.substr(1).split(".")
	var index := int(parts[0])
	if index >= _entries.size():
		return {}
	var entry: Dictionary = _entries[index]
	if parts.size() > 1:
		var lines: Array = entry.get("lines", [])
		var line := int(parts[1])
		return lines[line]["event"] if line < lines.size() else {}
	return entry.get("event", {})


func _on_log_hover(meta: Variant) -> void:
	log_hovered.emit(_event_of(String(meta)))


func _on_log_click(meta: Variant) -> void:
	var text := String(meta)
	if text.begins_with("g"):
		var index := int(text.substr(1))
		if index < _entries.size():
			_entries[index]["open"] = not _entries[index]["open"]
			_render()
	log_clicked.emit(_event_of(text))


## Строки журнала: для тестов.
func log_entries() -> Array:
	return _entries


# --- Подсказки -----------------------------------------------------------------------------

func show_info(text: String) -> void:
	_info.text = text


## Окошко над миром под мышью или скрыть (`area < 0`).
func show_planet(area: int) -> void:
	if area < 0 or view.is_empty() or faction_panel.visible or _game_over.visible:
		planet_tip.hide_tip()
		return
	planet_tip.show_world(area, view, names)


func toast(text: String) -> void:
	_toast.text = text
	_toast.visible = true
	_toast_time = 4.0


## Короткая надпись по центру сверху: смена раунда и фазы, доход, первый игрок.
func cue(text: String, seconds := 1.6) -> void:
	_cue.text = text
	_cue.visible = true
	_cue.modulate.a = 1.0
	_cue_time = seconds


func set_thinking(active: bool) -> void:
	%ThinkingLabel.visible = active


## Итог партии: победа, поражение или общая победа, причина и показатели всех мест.
func show_game_over(result: Dictionary, with_names: Names) -> void:
	names = with_names
	var winners: Array = result.get("winners", [])
	var human := names.human
	if winners.size() > 1:
		_result_title.text = tr("ui.shared_victory")
	elif winners.has(float(human)) or winners.has(human):
		_result_title.text = tr("ui.you_won")
	else:
		_result_title.text = tr("ui.you_lost")
	var winner_names: Array[String] = []
	for seat in winners:
		winner_names.append(names.seat(int(seat)))
	_result_text.text = "%s\n%s" % [Texts.fmt("ui.winners", {"who": ", ".join(winner_names)}),
		tr("end_reason." + String(result.get("reason", "")))]
	for child in _standings.get_children():
		_standings.remove_child(child)
		child.queue_free()
	for key: String in ["ui.col_faction", "ui.objectives", "ui.worlds", "ui.col_units", ""]:
		_standing_cell(tr(key) if not key.is_empty() else "", Color(0.66, 0.7, 0.78))
	for standing: Dictionary in result.get("standings", []):
		var seat := int(standing["seat"])
		var color: Color = CardTile.CHOSEN_COLOR if winners.has(float(seat)) or winners.has(seat) \
			else Color(0.9, 0.92, 0.96)
		var faction_color: Color = SectorMap.FACTION_COLORS.get(names.factions[seat] if seat < names.factions.size() else "", Color.WHITE)
		_standing_cell(names.seat(seat), color if color == CardTile.CHOSEN_COLOR else faction_color.lightened(0.5))
		_standing_cell(str(int(standing["objectives"])), color)
		_standing_cell(str(int(standing["worlds"])), color)
		_standing_cell(str(int(standing["units"])), color)
		_standing_cell(tr("ui.eliminated") if standing.get("eliminated", false) else "", Color(1, 0.5, 0.4))
	_game_over.visible = true


func _standing_cell(text: String, color: Color) -> void:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_color_override("font_color", color)
	_standings.add_child(label)


func _process(delta: float) -> void:
	if _toast_time > 0.0:
		_toast_time -= delta
		if _toast_time <= 0.0:
			_toast.visible = false
	if _cue_time > 0.0:
		_cue_time -= delta
		_cue.modulate.a = clampf(_cue_time / 0.4, 0.0, 1.0)
		if _cue_time <= 0.0:
			_cue.visible = false
