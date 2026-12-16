class_name Hud
extends CanvasLayer
## Интерфейс поверх карты: раунд, фаза, чей ход, первый игрок; свои запасы; журнал
## событий; скорость показа; итог партии. Панель решения — отдельная сцена внутри.
##
## Всё показывается по виду партии, который пришёл из очереди показа; сам интерфейс
## ничего не считает.

signal speed_changed(speed: float)
signal skip_pressed
signal overview_pressed
signal menu_pressed

const SPEEDS := [1.0, 2.0, 4.0]
const MAX_LOG_LINES := 400
const ROUNDS := 8

@onready var decision_panel: DecisionPanel = %DecisionPanel
@onready var mode_bar: ModeBar = %ModeBar
@onready var _round: Label = %RoundLabel
@onready var _phase: Label = %PhaseLabel
@onready var _turn: Label = %TurnLabel
@onready var _first: Label = %FirstLabel
@onready var _faction: Label = %FactionLabel
@onready var _stats: GridContainer = %Stats
@onready var _log_panel: Control = %LogPanel
@onready var _log: RichTextLabel = %Log
@onready var _info: Label = %InfoLabel
@onready var _toast: Label = %Toast
@onready var _game_over: Control = %GameOver
@onready var _result_title: Label = %ResultTitle
@onready var _result_text: Label = %ResultText
@onready var _speeds: HBoxContainer = %Speeds

var _toast_time := 0.0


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
	%MenuButton.pressed.connect(func() -> void: menu_pressed.emit())
	%ResultMenuButton.pressed.connect(func() -> void: menu_pressed.emit())
	%ResultMapButton.pressed.connect(func() -> void: _game_over.visible = false)
	_game_over.visible = false
	_toast.visible = false
	_info.text = tr("ui.camera_hint")
	_reserve_bar_space.call_deferred()
	get_viewport().size_changed.connect(_reserve_bar_space)


## Полоса режима встаёт между своей панелью и журналом.
func _reserve_bar_space() -> void:
	var player_panel := %PlayerPanel as Control
	mode_bar.reserve_left = player_panel.get_rect().end.x + 12.0
	var screen := get_viewport().get_visible_rect().size.x
	mode_bar.reserve_right = screen - _log_panel.get_rect().position.x + 12.0 if _log_panel.visible else 12.0
	mode_bar.refit()


## Обновить по виду партии.
func update_view(view: Dictionary, names: Names) -> void:
	if view.is_empty():
		return
	_round.text = Texts.fmt("ui.round", {"round": int(view["round"]), "max": ROUNDS})
	_phase.text = tr("phase." + String(view["phase"]))
	_first.text = Texts.fmt("ui.first_player", {"who": names.seat(int(view["first_player"]))})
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
	else:
		_turn.text = Texts.fmt("ui.waiting_for", {"who": ", ".join(waiting)})
	_update_player(view["players"][human], names, human)


## Свои запасы. Приказы по видам показывает лоток приказов в планировании, здесь только число.
func _update_player(player: Dictionary, names: Names, human: int) -> void:
	_faction.text = names.faction(human)
	_faction.modulate = SectorMap.FACTION_COLORS.get(String(player["faction"]), Color.WHITE).lightened(0.35)
	for child in _stats.get_children():
		child.queue_free()
	var assets: Dictionary = player["assets"]
	var rows := [
		[tr("ui.materiel"), int(player["materiel"])],
		[tr("asset.forge"), int(assets["forge"])],
		[tr("asset.cache"), int(assets["cache"])],
		[tr("asset.reinforcement"), int(assets["reinforcement"])],
		[tr("ui.objectives"), int(player["objectives_collected"])],
		[tr("ui.command_level"), int(player["command_level"])],
		[tr("ui.worlds"), int(player["friendly_worlds"])],
	]
	for row: Array in rows:
		_add_stat(String(row[0]), str(row[1]))
	_add_stat(tr("ui.orders_in_hand"), str(int(player["orders_in_hand"])))


func _add_stat(title: String, value: String) -> void:
	var name_label := Label.new()
	name_label.text = title
	name_label.modulate = Color(0.75, 0.78, 0.85)
	name_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	var value_label := Label.new()
	value_label.text = value
	value_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	value_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_stats.add_child(name_label)
	_stats.add_child(value_label)


## Добавить строку в журнал. Начало раунда и фазы выделяются.
func add_log(line: String, event: Dictionary) -> void:
	var kind := String(event.get("event", ""))
	var text := line.replace("[", "[lb]")
	match kind:
		"round_started", "game_ended":
			text = "\n[b]%s[/b]" % text
		"phase_started":
			text = "[color=#9fb4d8]— %s —[/color]" % text
		"combat_started", "player_eliminated":
			text = "[color=#ff9a7a]%s[/color]" % text
	_log.append_text(text + "\n")
	if _log.get_paragraph_count() > MAX_LOG_LINES:
		_log.remove_paragraph(0)


func show_info(text: String) -> void:
	_info.text = text if not text.is_empty() else tr("ui.camera_hint")


func toast(text: String) -> void:
	_toast.text = text
	_toast.visible = true
	_toast_time = 4.0


func set_thinking(active: bool) -> void:
	%ThinkingLabel.visible = active


## Итог партии: победа, поражение или общая победа, причина и показатели.
func show_game_over(result: Dictionary, names: Names) -> void:
	var winners: Array = result.get("winners", [])
	var human := names.human
	if winners.size() > 1:
		_result_title.text = tr("ui.shared_victory")
	elif winners.has(float(human)) or winners.has(human):
		_result_title.text = tr("ui.you_won")
	else:
		_result_title.text = tr("ui.you_lost")
	var lines: Array[String] = []
	var winner_names: Array[String] = []
	for seat in winners:
		winner_names.append(names.seat(int(seat)))
	lines.append("%s (%s)" % [Texts.fmt("ui.winners", {"who": ", ".join(winner_names)}),
		tr("end_reason." + String(result.get("reason", "")))])
	for standing: Dictionary in result.get("standings", []):
		var line := Texts.fmt("ui.standing", {
			"who": names.seat(int(standing["seat"])),
			"objectives": int(standing["objectives"]),
			"worlds": int(standing["worlds"]),
			"units": int(standing["units"]),
		})
		if standing.get("eliminated", false):
			line += ", " + tr("ui.eliminated")
		lines.append(line)
	_result_text.text = "\n".join(lines)
	_game_over.visible = true


func _process(delta: float) -> void:
	if _toast_time > 0.0:
		_toast_time -= delta
		if _toast_time <= 0.0:
			_toast.visible = false
