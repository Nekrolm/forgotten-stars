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
## Окно настроек закрыто: экран партии перечитывает скорость и паузу ботов.
signal settings_closed
signal new_game_pressed
## Мышь над строкой журнала (пустой словарь — ушла) и щелчок по строке: событие строки.
signal log_hovered(event: Dictionary)
signal log_clicked(event: Dictionary)

const SPEEDS := [1.0, 2.0, 4.0]
const MAX_LOG_ENTRIES := 300
## Свёрнутый журнал: заголовок с кнопкой в правом нижнем углу.
const LOG_FOLDED_SIZE := Vector2(132, 30)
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
var _log_open_offsets := [0.0, 0.0]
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
## Значения строк своей панели по ключу подписи (для анимаций: куда лететь, что тикать).
var _stat_values: Dictionary = {}
var _stats_by_seat: Dictionary = {}
var _fly_layer: Control
var _banner: Control
var settings_panel: SettingsPanel
var rules_reference: RulesReference
var _game_menu: PanelContainer
## Сетевая партия: кто за местами (место → `{"name", "human", "connected", "bot"}`),
## часы хода в верхней строке и окно потерянной связи.
var _presence: Dictionary = {}
var _timer_label: Label
var _net_overlay: PanelContainer
## Легенда карты в левом верхнем углу.
var legend: MapLegend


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
	%LogToggle.pressed.connect(toggle_log)
	_log_open_offsets = [_log_panel.offset_left, _log_panel.offset_top]
	_show_log(true)
	%OverviewButton.pressed.connect(func() -> void: overview_pressed.emit())
	%HelpButton.toggled.connect(func(on: bool) -> void: _help.visible = on)
	%MenuButton.pressed.connect(toggle_game_menu)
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
	_fly_layer = Control.new()
	_fly_layer.name = "FlyLayer"
	_fly_layer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_fly_layer.set_anchors_preset(Control.PRESET_FULL_RECT)
	$Root.add_child(_fly_layer)
	$Root.move_child(_fly_layer, _game_over.get_index())
	legend = MapLegend.new()
	$Root.add_child(legend)
	$Root.move_child(legend, _player_panel.get_index())
	legend.position = Vector2(12, 52)
	_build_game_menu()
	settings_panel = load("res://scenes/ui/settings_panel.tscn").instantiate()
	$Root.add_child(settings_panel)
	settings_panel.closed.connect(func() -> void: settings_closed.emit())
	rules_reference = load("res://scenes/ui/rules_reference.tscn").instantiate()
	$Root.add_child(rules_reference)
	_timer_label = Label.new()
	_timer_label.name = "TimerLabel"
	_timer_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_timer_label.mouse_filter = Control.MOUSE_FILTER_PASS
	_timer_label.visible = false
	var thinking: Control = %ThinkingLabel
	thinking.get_parent().add_child(_timer_label)
	thinking.get_parent().move_child(_timer_label, thinking.get_index() + 1)
	_build_net_overlay()


## Свернуть журнал до заголовка или развернуть: кнопка на самом окне журнала и клавиша.
func toggle_log() -> void:
	_show_log(not is_log_open())


## Развёрнут ли журнал. Свёрнутый остаётся заголовком с кнопкой в углу экрана.
func is_log_open() -> bool:
	return _log.visible


func _show_log(open: bool) -> void:
	_log.visible = open
	%LogToggle.text = "−" if open else "+"
	%LogToggle.tooltip_text = tr("ui.log_collapse" if open else "ui.log_expand")
	_log_panel.offset_left = _log_open_offsets[0] if open else -LOG_FOLDED_SIZE.x - 12.0
	_log_panel.offset_top = _log_open_offsets[1] if open else -LOG_FOLDED_SIZE.y - 12.0
	_reserve_bar_space.call_deferred()


## Пересчитать место полосы режима (например, когда рука боя скрыта).
func refit_bars() -> void:
	_reserve_bar_space.call_deferred()


## Верхняя строка не шире экрана: на узком экране (крупный масштаб интерфейса) сначала
## прячется подпись «Скорость», затем название фазы. Кнопки остаются всегда.
func _fit_top_bar() -> void:
	var row := $Root/TopBar/Pad/Row as HBoxContainer
	var optional: Array[Control] = [row.get_node("SpeedTitle") as Control, _phase]
	for label in optional:
		label.visible = true
	var room := get_viewport().get_visible_rect().size.x - 24.0
	for label in optional:
		if row.get_combined_minimum_size().x <= room:
			break
		label.visible = false


## Полоса режима и рука в бою встают между своей панелью и журналом.
func _reserve_bar_space() -> void:
	_fit_top_bar()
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
	legend.show_storms(not (view.get("board", {}).get("storms", []) as Array).is_empty())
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
	_stat_values.clear()
	var assets: Dictionary = player["assets"]
	var orders := str(int(player["orders_in_hand"]))
	var deferred := (player["event_deck_orders"] as Array).size()
	if deferred > 0:
		orders = Texts.fmt("ui.orders_compact", {"hand": int(player["orders_in_hand"]), "deck": deferred})
	var rows := [
		["ui.materiel_short", str(int(player["materiel"])), "ui.materiel", "materiel"],
		["ui.command_short", str(int(player["command_level"])), "ui.command_level_tip", "command"],
		["asset.forge", str(int(assets["forge"])), "asset_text.forge", "forge"],
		["asset.cache", str(int(assets["cache"])), "asset_text.cache", "cache"],
		["ui.reinforcement_short", str(int(assets["reinforcement"])), "asset_text.reinforcement", "reinforcement"],
		["ui.objectives_short", str(int(player["objectives_collected"])), "ui.objectives", "objective"],
		["ui.orders_short", orders, "ui.orders_tip", "orders"],
		["ui.worlds", str(int(player["friendly_worlds"])), "", "worlds"],
	]
	for row: Array in rows:
		_add_stat(tr(String(row[0])), String(row[1]), tr(String(row[2])) if not String(row[2]).is_empty() else "",
			String(row[3]))
		_stat_values[String(row[0])] = _stats.get_child(_stats.get_child_count() - 1)
	var upgrades: Array = player.get("order_upgrades", [])
	if not upgrades.is_empty():
		var lines: Array[String] = []
		var fresh := 0
		for owned: Dictionary in upgrades:
			var used := bool(owned.get("used", false))
			if not used:
				fresh += 1
			lines.append(("✓ " if used else "▲ ") + names.order_upgrade(String(owned["upgrade"])))
		_add_stat(tr("ui.upgrades_short"), "%d/%d" % [fresh, upgrades.size()], "\n".join(lines), "upgrade")
		_stat_values["ui.upgrades_short"] = _stats.get_child(_stats.get_child_count() - 1)
	for child in _scheme_slot.get_children():
		_scheme_slot.remove_child(child)
		child.queue_free()
	var scheme: Variant = player.get("scheme")
	_scheme_slot.visible = scheme != null
	if scheme != null:
		_scheme_slot.add_child(SchemeChip.make(String(scheme), names, true))


## Строка своей панели: значок, подпись, число (три ячейки сетки).
func _add_stat(title: String, value: String, tooltip: String, icon := "") -> void:
	var glyph := stat_icon(icon, 16.0)
	glyph.name = "Icon_" + icon
	glyph.tooltip_text = tooltip
	glyph.mouse_filter = Control.MOUSE_FILTER_PASS
	_stats.add_child(glyph)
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
	value_label.custom_minimum_size.x = 26
	value_label.add_theme_font_size_override("font_size", 14)
	_stats.add_child(name_label)
	_stats.add_child(value_label)


## Значок счётчика своей панели и панели фракции: ресурсы — значки ресурсов, приказы
## и миры — свои значки (картинка `icons/resources/<вид>`, если художник её положил).
static func stat_icon(kind: String, size: float) -> Control:
	if kind.is_empty():
		var spacer := Control.new()
		spacer.custom_minimum_size = Vector2(size, size)
		return spacer
	return Icons.resource(kind, size, Glyph.COLORS.get(kind, Color(0.8, 0.84, 0.92)))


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
		key += "%d:%s:%s:%s:%s:%s;" % [seat, player["faction"], player.get("eliminated", false),
			waiting.has(seat), player.get("scheme"), _presence.get(seat, {})]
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
		button.icon = FactionMark.texture(faction, 16)
		var tip := names.seat(seat)
		if seat == first:
			tip += "\n" + tr("ui.first_player_mark")
		if player.get("scheme") != null:
			tip += "\n" + Texts.fmt("ui.scheme_of", {"card": names.event_card(String(player["scheme"]))})
		if eliminated:
			tip += "\n" + tr("ui.eliminated")
		var mark := _presence_mark(seat)
		if not mark.is_empty():
			text += " " + String(mark["glyph"])
			tip += "\n" + String(mark["tip"])
			button.text = text
		button.tooltip_text = tip + "\n" + tr("ui.opponent_tip" if seat != human else "ui.own_panel_tip")
		var font := color.lightened(0.5) if not eliminated else Color(0.45, 0.47, 0.52)
		if not mark.is_empty() and mark.get("dim", false):
			font = font.lerp(Color(0.5, 0.52, 0.56), 0.6)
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


## Сетевая партия: кто за местами. Полоса игроков перестраивается с отметками.
func set_presence(presence: Array) -> void:
	_presence = {}
	for item: Dictionary in presence:
		_presence[int(item["seat"])] = item
	_players_key = ""
	if not view.is_empty() and names != null:
		_update_players(names.human)


## Отметка места в полосе игроков: человек на связи — точка, отключился — пустой кружок,
## за человека ходит бот — шестерёнка; у мест ботов отметки нет. Имя — в подсказке.
func _presence_mark(seat: int) -> Dictionary:
	var item: Dictionary = _presence.get(seat, {})
	if item.is_empty() or not item.get("human", false):
		return {}
	var name := String(item.get("name", ""))
	if item.get("bot") != null:
		return {"glyph": "⚙", "dim": true,
			"tip": Texts.fmt("net.tip_bot_plays", {"name": name, "bot": tr("ui.bot_" + String(item["bot"]))})}
	if not item.get("connected", false):
		return {"glyph": "○", "dim": true, "tip": Texts.fmt("net.tip_away", {"name": name})}
	return {"glyph": "●", "tip": Texts.fmt("net.tip_online", {"name": name})}


## Часы хода в верхней строке: только когда они идут. Показываются свои, если ждут
## этого игрока, иначе часы того, кого ждут.
func update_timers(timers: Array, human: int) -> void:
	if _timer_label == null:
		return
	if timers.is_empty():
		_timer_label.visible = false
		return
	var shown: Dictionary = timers[0]
	for item: Dictionary in timers:
		if int(item["seat"]) == human:
			shown = item
	var turn := int(item_ms(shown, "turn_ms") / 1000.0)
	var reserve := int(item_ms(shown, "reserve_ms") / 1000.0)
	var text := "⏱ %d:%02d" % [turn / 60, turn % 60]
	if reserve > 0 or turn == 0:
		text += "  +%d:%02d" % [reserve / 60, reserve % 60]
	_timer_label.text = text
	var own := int(shown["seat"]) == human
	var urgent := own and turn == 0 and reserve < 30
	_timer_label.add_theme_color_override("font_color",
		Color(1.0, 0.55, 0.45) if urgent else (Color(0.95, 0.85, 0.55) if own else Color(0.7, 0.72, 0.78)))
	_timer_label.tooltip_text = Texts.fmt("net.timer_tip", {"who": names.seat(int(shown["seat"]))}) \
		if names != null else ""
	_timer_label.visible = true


static func item_ms(item: Dictionary, key: String) -> float:
	return maxf(float(item.get(key, 0)), 0.0)


## Короткое сообщение сети: надпись сверху и строка журнала.
func net_cue(text: String) -> void:
	cue(text, 2.4)
	_entries.append({"text": text, "event": {}, "style": "net"})
	_render()


## Окно связи: `lost` — идёт переподключение, `back` — убрать, `closed` — партия здесь
## окончена (причина коротко) и кнопка в главное меню.
func show_connection(state: String, reason := "") -> void:
	var label: Label = _net_overlay.get_node("Column/Text")
	var spinner: Label = _net_overlay.get_node("Column/Spinner")
	spinner.text = "• • •"
	match state:
		"lost":
			label.text = tr("net.reconnecting")
			spinner.visible = true
			_net_overlay.visible = true
		"closed":
			var key := "net.closed_" + reason
			label.text = tr(key) if Texts.has(key) else tr("net.closed")
			spinner.visible = false
			_net_overlay.visible = true
		_:
			_net_overlay.visible = false
	_place_net_overlay()


func net_overlay() -> Control:
	return _net_overlay


## Сбой, после которого партию здесь не продолжить (мост не начал партию, ответ ядра
## не разобрать): понятное сообщение без технических подробностей и кнопка в главное меню.
## Подробности пишутся в журнал Godot (`user://logs/godot.log`).
func show_error(text: String) -> void:
	push_error("game error: " + text)
	var label: Label = _net_overlay.get_node("Column/Text")
	label.text = tr("ui.error_title")
	var spinner: Label = _net_overlay.get_node("Column/Spinner")
	spinner.text = Texts.fmt("ui.error_details", {"message": text.left(160),
		"path": ProjectSettings.globalize_path("user://logs")})
	spinner.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	spinner.custom_minimum_size = Vector2(420, 0)
	spinner.visible = true
	_net_overlay.visible = true
	_place_net_overlay()


## Окно по центру экрана. Высота строк с переносом известна только после раскладки
## контейнера, поэтому размер пересчитывается ещё раз на следующем кадре: иначе окно
## остаётся растянутым по первой (неверной) оценке.
func _place_net_overlay(again := true) -> void:
	if not _net_overlay.visible:
		return
	_net_overlay.size = Vector2.ZERO
	_net_overlay.reset_size()
	var screen := get_viewport().get_visible_rect().size
	_net_overlay.position = ((screen - _net_overlay.size) / 2.0).round()
	if again:
		get_tree().process_frame.connect(_place_net_overlay.bind(false), CONNECT_ONE_SHOT)


func is_error_shown() -> bool:
	return _net_overlay.visible and _net_overlay.get_node("Column/Text").text == tr("ui.error_title")


func _build_net_overlay() -> void:
	_net_overlay = PanelContainer.new()
	_net_overlay.name = "NetOverlay"
	_net_overlay.visible = false
	_net_overlay.add_theme_stylebox_override("panel", FactionPanel.opaque_style())
	var column := VBoxContainer.new()
	column.name = "Column"
	column.add_theme_constant_override("separation", 10)
	_net_overlay.add_child(column)
	var text := Label.new()
	text.name = "Text"
	text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	text.custom_minimum_size = Vector2(320, 0)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.add_theme_font_size_override("font_size", 20)
	column.add_child(text)
	var spinner := Label.new()
	spinner.name = "Spinner"
	spinner.text = "• • •"
	spinner.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	spinner.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	spinner.add_theme_color_override("font_color", Color(0.7, 0.72, 0.78))
	column.add_child(spinner)
	var button := Button.new()
	button.name = "MenuButton"
	button.text = "ui.main_menu"
	button.custom_minimum_size = Vector2(220, 40)
	button.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	button.pressed.connect(func() -> void: menu_pressed.emit())
	column.add_child(button)
	$Root.add_child(_net_overlay)


## Открыть открытую информацию места на вкладке (сводка, колоды, справочник).
func open_faction(seat: int, tab: int) -> void:
	if view.is_empty():
		return
	faction_panel.open(seat, tab, view, names, content)


## Бой идёт: своя панель и строка подсказки не нужны, рука и полоса режима внизу.
func set_combat(active: bool) -> void:
	_player_panel.visible = not active
	legend.visible = not active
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
		"net":
			text = "[color=%s]%s[/color]" % [LOG_DIM, text]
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


## Итог партии: знак и имя победителя крупно, победа, поражение или общая победа, причина;
## таблица мест (цели, миры, отряды, выигранные бои, потери) и число сыгранных раундов.
func show_game_over(result: Dictionary, with_names: Names) -> void:
	names = with_names
	var winners: Array = result.get("winners", []).map(func(seat: Variant) -> int: return int(seat))
	var human := names.human
	if winners.size() > 1:
		_result_title.text = tr("ui.shared_victory")
	elif winners.has(human):
		_result_title.text = tr("ui.you_won")
	else:
		_result_title.text = tr("ui.you_lost")
	_result_title.modulate = Color(1.0, 0.88, 0.55) if winners.has(human) else Color(0.85, 0.6, 0.55)
	var emblem: HBoxContainer = %ResultEmblem
	for child in emblem.get_children():
		emblem.remove_child(child)
		child.queue_free()
	for seat: int in winners:
		var faction := _faction_id(seat)
		var box := VBoxContainer.new()
		box.alignment = BoxContainer.ALIGNMENT_CENTER
		# Эмблема победителя — объёмная, как в заставке боя; без графики — плоская метка.
		var color: Color = SectorMap.FACTION_COLORS.get(faction, Color.WHITE)
		var mark: Control = FactionMark.make(faction, 72.0) if Presentation.is_headless() \
			else EmblemView.make(faction, color, 112.0)
		mark.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		box.add_child(mark)
		var label := Label.new()
		label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		label.text = names.seat(seat)
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		label.add_theme_font_size_override("font_size", 20)
		label.add_theme_color_override("font_color", SectorMap.FACTION_COLORS.get(faction, Color.WHITE).lightened(0.45))
		box.add_child(label)
		emblem.add_child(box)
	_result_text.text = "%s · %s" % [tr("end_reason." + String(result.get("reason", ""))),
		Texts.fmt("ui.results_summary", {"rounds": int(result.get("round", view.get("round", 0)))})]
	for child in _standings.get_children():
		_standings.remove_child(child)
		child.queue_free()
	for key: String in ["", "ui.col_faction", "ui.objectives", "ui.worlds", "ui.col_units",
			"ui.col_won", "ui.col_lost"]:
		_standing_cell(tr(key) if not key.is_empty() else "", Color(0.6, 0.65, 0.74), 13)
	# Победители сверху, остальные в порядке мест; кто впереди по очкам, решает ядро
	# (`winners`), клиент сам места не высчитывает.
	var all: Array = result.get("standings", [])
	var rows := all.filter(func(row: Dictionary) -> bool: return winners.has(int(row["seat"])))
	rows.append_array(all.filter(func(row: Dictionary) -> bool: return not winners.has(int(row["seat"]))))
	for standing: Dictionary in rows:
		var seat := int(standing["seat"])
		var faction := _faction_id(seat)
		var winner := winners.has(seat)
		var color := CardFace.CHOSEN_COLOR if winner else Color(0.9, 0.92, 0.96)
		var stats: Dictionary = _stats_by_seat.get(seat, {})
		var holder := CenterContainer.new()
		holder.add_child(FactionMark.make(faction, 20.0))
		_standings.add_child(holder)
		var title := names.seat(seat)
		if standing.get("eliminated", false):
			title += " (%s)" % tr("ui.eliminated")
		_standing_cell(title, SectorMap.FACTION_COLORS.get(faction, Color.WHITE).lightened(0.5))
		_standing_cell(str(int(standing["objectives"])), color)
		_standing_cell(str(int(standing["worlds"])), color)
		_standing_cell(str(int(standing["units"])), color)
		_standing_cell(str(int(stats.get("won", 0))), color)
		_standing_cell(str(int(stats.get("lost", 0))), color)
	_game_over.visible = true
	# По содержимому и ровно по центру экрана: строк в таблице от двух до четырёх.
	_game_over.reset_size()
	_game_over.position = ((get_viewport().get_visible_rect().size - _game_over.size) / 2.0).floor()


func _faction_id(seat: int) -> String:
	return String(names.factions[seat]) if seat >= 0 and seat < names.factions.size() else ""


## Краткая статистика партии по показанным событиям: выигранные бои и потерянные отряды.
## Только счёт для итогового экрана, правил здесь нет.
func track_stats(event: Dictionary) -> void:
	match String(event.get("event", "")):
		"combat_decided":
			_bump(int(event["winner"]), "won")
		"unit_destroyed":
			_bump(int(event["owner"]), "lost")


func _bump(seat: int, key: String) -> void:
	if not _stats_by_seat.has(seat):
		_stats_by_seat[seat] = {}
	_stats_by_seat[seat][key] = int(_stats_by_seat[seat].get(key, 0)) + 1


func _standing_cell(text: String, color: Color, font_size := 16) -> void:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_color_override("font_color", color)
	label.add_theme_font_size_override("font_size", font_size)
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


# --- Анимации поверх интерфейса ------------------------------------------------------------

## Куда в интерфейсе летит то, что получил игрок: строка своей панели (`materiel`,
## `objectives`, `orders`, `forge`, `cache`, `reinforcement`, `upgrades`, `decks`,
## `scheme`) или, для соперника и когда своей панели не видно, его кнопка в полосе игроков.
func fly_target(what: String, seat: int) -> Vector2:
	var human := names.human if names != null else -1
	if seat == human and _player_panel.visible:
		var rows := {"materiel": "ui.materiel_short", "objectives": "ui.objectives_short",
			"orders": "ui.orders_short", "forge": "asset.forge", "cache": "asset.cache",
			"reinforcement": "ui.reinforcement_short", "upgrades": "ui.upgrades_short"}
		var target: Control = null
		if rows.has(what):
			target = _stat_values.get(rows[what])
		elif what == "decks":
			target = %DecksButton
		elif what == "scheme" and _scheme_slot.visible:
			target = _scheme_slot
		if target == null or not is_instance_valid(target):
			target = _player_panel
		return target.get_global_rect().get_center()
	var button := _players.get_node_or_null("Seat_%d" % seat) as Control
	if button != null:
		return button.get_global_rect().get_center()
	return Vector2(get_viewport().get_visible_rect().size.x / 2.0, 30.0)


## Кнопка места в полосе игроков: центр (для перелёта знака первого игрока).
func seat_point(seat: int) -> Vector2:
	var button := _players.get_node_or_null("Seat_%d" % seat) as Control
	return button.get_global_rect().get_center() if button != null else Vector2.ZERO


## Откуда кладёт приказ игрок: свой лоток (полоса режима) или кнопка соперника.
func tray_point(seat: int) -> Vector2:
	var human := names.human if names != null else -1
	if seat == human and mode_bar.visible:
		return mode_bar.get_global_rect().get_center()
	return fly_target("orders", seat)


func fly_layer() -> Control:
	return _fly_layer


## Фишка с надписью летит из точки `from` в точку `to` по дуге и тает у цели.
func fly_chip(from: Vector2, to: Vector2, text: String, color: Color, duration: float,
		faction := "") -> Control:
	var chip := PanelContainer.new()
	chip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := StyleBoxFlat.new()
	style.bg_color = Color(color.darkened(0.55), 0.92)
	style.border_color = color.lightened(0.3)
	style.set_border_width_all(2)
	style.set_corner_radius_all(10)
	style.content_margin_left = 8
	style.content_margin_right = 8
	style.content_margin_top = 2
	style.content_margin_bottom = 2
	chip.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 4)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	chip.add_child(row)
	if not faction.is_empty():
		row.add_child(FactionMark.make(faction, 14.0))
	var label := Label.new()
	label.text = text
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.add_theme_font_size_override("font_size", 15)
	label.add_theme_color_override("font_color", color.lightened(0.6))
	row.add_child(label)
	_fly_layer.add_child(chip)
	chip.reset_size()
	var half := chip.get_combined_minimum_size() / 2.0
	chip.position = from - half
	chip.scale = Vector2.ONE * 0.6
	chip.pivot_offset = half
	var lift := Vector2(0, -minf(120.0, from.distance_to(to) * 0.35))
	var tween := chip.create_tween()
	tween.tween_property(chip, "scale", Vector2.ONE, duration * 0.2).set_trans(Tween.TRANS_BACK)
	tween.parallel().tween_method(func(t: float) -> void:
		var a := from.lerp(from + lift, t)
		var b := (from + lift).lerp(to, t)
		chip.position = a.lerp(b, t) - half, 0.0, 1.0, duration * 0.85) \
		.set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
	tween.tween_property(chip, "modulate:a", 0.0, duration * 0.15)
	tween.tween_callback(chip.queue_free)
	return chip


## Крупная надпись по центру: новый раунд. Появляется, держится и тает.
func banner(title: String, subtitle: String, duration: float) -> void:
	if _banner != null and is_instance_valid(_banner):
		_banner.queue_free()
	var box := VBoxContainer.new()
	box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.alignment = BoxContainer.ALIGNMENT_CENTER
	box.add_theme_constant_override("separation", 2)
	var line_top := ColorRect.new()
	line_top.color = Color(0.92, 0.82, 0.55, 0.7)
	line_top.custom_minimum_size = Vector2(420, 2)
	line_top.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	box.add_child(line_top)
	var label := Label.new()
	label.text = title
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.add_theme_font_size_override("font_size", 46)
	label.add_theme_color_override("font_color", Color(0.96, 0.9, 0.74))
	label.add_theme_constant_override("outline_size", 10)
	label.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.7))
	box.add_child(label)
	if not subtitle.is_empty():
		var sub := Label.new()
		sub.text = subtitle
		sub.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		sub.add_theme_font_size_override("font_size", 18)
		sub.add_theme_color_override("font_color", Color(0.72, 0.78, 0.9))
		sub.add_theme_constant_override("outline_size", 6)
		sub.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.7))
		box.add_child(sub)
	var line_bottom := line_top.duplicate() as ColorRect
	box.add_child(line_bottom)
	_fly_layer.add_child(box)
	box.set_anchors_preset(Control.PRESET_CENTER)
	box.reset_size()
	var screen := get_viewport().get_visible_rect().size
	box.position = Vector2(screen.x / 2.0, screen.y * 0.36) - box.get_combined_minimum_size() / 2.0
	box.pivot_offset = box.get_combined_minimum_size() / 2.0
	box.modulate.a = 0.0
	box.scale = Vector2(1.15, 1.15)
	_banner = box
	var tween := box.create_tween()
	tween.tween_property(box, "modulate:a", 1.0, duration * 0.18)
	tween.parallel().tween_property(box, "scale", Vector2.ONE, duration * 0.25).set_trans(Tween.TRANS_CUBIC) \
		.set_ease(Tween.EASE_OUT)
	tween.tween_interval(duration * 0.55)
	tween.tween_property(box, "modulate:a", 0.0, duration * 0.27)
	tween.tween_callback(box.queue_free)


## Карта крупно по центру (событие, замысел, улучшение): держится и улетает к игроку.
func show_card(title: String, text: String, color: Color, duration: float, to: Vector2) -> Control:
	var card := PanelContainer.new()
	card.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.07, 0.08, 0.12, 0.97)
	style.border_color = color.lightened(0.2)
	style.set_border_width_all(2)
	style.set_corner_radius_all(6)
	style.set_content_margin_all(12)
	card.add_theme_stylebox_override("panel", style)
	card.custom_minimum_size = Vector2(240, 0)
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	card.add_child(column)
	var head := Label.new()
	head.text = title
	head.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	head.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	head.custom_minimum_size.x = 216
	head.add_theme_font_size_override("font_size", 18)
	head.add_theme_color_override("font_color", color.lightened(0.55))
	column.add_child(head)
	if not text.is_empty():
		var body := Label.new()
		body.text = text
		body.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		body.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		body.custom_minimum_size.x = 216
		body.add_theme_font_size_override("font_size", 13)
		body.add_theme_color_override("font_color", Color(0.78, 0.8, 0.86))
		column.add_child(body)
	_fly_layer.add_child(card)
	card.reset_size()
	var screen := get_viewport().get_visible_rect().size
	var size_now := card.get_combined_minimum_size()
	var centre := Vector2(screen.x / 2.0, screen.y * 0.42)
	card.position = centre - size_now / 2.0 + Vector2(0, 40)
	card.pivot_offset = size_now / 2.0
	card.modulate.a = 0.0
	var tween := card.create_tween()
	tween.tween_property(card, "modulate:a", 1.0, duration * 0.15)
	tween.parallel().tween_property(card, "position:y", card.position.y - 40.0, duration * 0.2) \
		.set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	tween.tween_interval(duration * 0.45)
	tween.tween_property(card, "position", to - size_now / 2.0, duration * 0.3) \
		.set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN)
	tween.parallel().tween_property(card, "scale", Vector2.ONE * 0.2, duration * 0.3)
	tween.parallel().tween_property(card, "modulate:a", 0.0, duration * 0.3).set_delay(duration * 0.1)
	tween.tween_callback(card.queue_free)
	return card


## Значение строки своей панели плавно растёт от `from` до `to` (снабжение в доход).
func tick_stat(what: String, from: int, to: int, duration: float) -> void:
	var rows := {"materiel": "ui.materiel_short", "objectives": "ui.objectives_short"}
	var label: Label = _stat_values.get(rows.get(what, what))
	if label == null or not is_instance_valid(label):
		return
	var tween := label.create_tween()
	tween.tween_method(func(value: float) -> void:
		if is_instance_valid(label):
			label.text = str(int(round(value))), float(from), float(to), duration)
	var flash := label.create_tween()
	flash.tween_property(label, "modulate", Color(1.4, 1.3, 0.7), duration * 0.3)
	flash.tween_property(label, "modulate", Color.WHITE, duration * 0.7)


## Убрать всё, что сейчас летит (пропуск показа).
func clear_flights() -> void:
	for child in _fly_layer.get_children():
		child.queue_free()
	_banner = null


# --- Меню партии, настройки, справочник ----------------------------------------------------

func _build_game_menu() -> void:
	_game_menu = PanelContainer.new()
	_game_menu.name = "GameMenu"
	_game_menu.visible = false
	_game_menu.add_theme_stylebox_override("panel", FactionPanel.opaque_style())
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	_game_menu.add_child(column)
	var title := Label.new()
	title.text = "ui.pause_title"
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.add_theme_font_size_override("font_size", 22)
	column.add_child(title)
	for item: Array in [["ResumeButton", "ui.resume"], ["SettingsButton", "ui.settings"],
			["RulesButton", "ui.rules"], ["MainMenuButton", "ui.main_menu"]]:
		var button := Button.new()
		button.name = String(item[0])
		button.text = String(item[1])
		button.custom_minimum_size = Vector2(260, 44)
		column.add_child(button)
	column.get_node("ResumeButton").pressed.connect(func() -> void: _game_menu.visible = false)
	column.get_node("SettingsButton").pressed.connect(func() -> void:
		_game_menu.visible = false
		open_settings())
	column.get_node("RulesButton").pressed.connect(func() -> void:
		_game_menu.visible = false
		open_rules())
	column.get_node("MainMenuButton").pressed.connect(func() -> void: menu_pressed.emit())
	$Root.add_child(_game_menu)


func toggle_game_menu() -> void:
	_game_menu.visible = not _game_menu.visible
	if _game_menu.visible:
		_game_menu.reset_size()
		var screen := get_viewport().get_visible_rect().size
		_game_menu.position = ((screen - _game_menu.get_combined_minimum_size()) / 2.0).round()


func game_menu() -> Control:
	return _game_menu


func open_settings() -> void:
	settings_panel.open()


func open_rules(section := "") -> void:
	rules_reference.open(content, section)


## Закрыть верхнее окно (Esc). Возвращает `true`, если что-то закрылось.
func close_top() -> bool:
	for panel: Control in [settings_panel, rules_reference, faction_panel, _game_menu]:
		if panel != null and panel.visible:
			panel.visible = false
			if panel == settings_panel:
				settings_closed.emit()
			return true
	var sheet := $Root.get_node_or_null("FactionSheet") as Control
	if sheet != null and sheet.visible:
		sheet.visible = false
		return true
	return false
