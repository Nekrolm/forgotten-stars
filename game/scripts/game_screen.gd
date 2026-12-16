extends Node
## Экран партии: связывает клиент партии, карту сектора и интерфейс.
##
## Запрос решения показывает режим взаимодействия на карте ([ModeRegistry]); виды без
## своего режима показывает общая панель решения. Партия берётся из [Launch]: новая или
## продолжение. Если сцена запущена напрямую, начинается новая партия со случайным зерном.

## Расстояние камеры, когда она подлетает к системе раскрытого приказа.
const REVEAL_DISTANCE := 34.0

@onready var client: GameClient = $GameClient
@onready var map: SectorMap = $SectorMap
@onready var hud: Hud = $Hud

var modes: ModeRegistry
## Режим, который показывает текущий или последний запрос, или `null`.
var current_mode: InteractionMode
## Кто показал запросы каждого вида: имя режима или `panel`. Для тестов.
var handled: Dictionary = {}


func _ready() -> void:
	Texts.ensure_loaded()
	map.names = client.names
	var context := ModeContext.new()
	context.client = client
	context.map = map
	context.hud = hud
	context.bar = hud.mode_bar
	context.labels = client.labels
	context.names = client.names
	context.content = JSON.parse_string(StarsSession.content())
	context.choose = _choose
	context.restart_order = client.restart_order
	modes = ModeRegistry.new(context)

	client.view_changed.connect(_on_view_changed)
	client.event_presented.connect(_on_event_presented)
	client.decision_requested.connect(_on_decision_requested)
	client.decision_closed.connect(_on_decision_closed)
	client.bot_thinking.connect(_on_bot_thinking)
	client.game_over.connect(func(result: Dictionary) -> void:
		_finish_mode()
		hud.show_game_over(result, client.names))
	client.failed.connect(hud.toast)
	var panel := hud.decision_panel
	panel.option_chosen.connect(_choose)
	panel.option_hovered.connect(map.highlight)
	panel.option_unhovered.connect(map.clear_highlight)
	hud.speed_changed.connect(func(speed: float) -> void: client.queue.speed = speed)
	hud.skip_pressed.connect(client.queue.skip)
	hud.overview_pressed.connect(func() -> void: map.rig.overview())
	hud.menu_pressed.connect(_on_menu)
	map.target_clicked.connect(_on_target_clicked)
	map.target_hovered.connect(_on_target_hovered)
	map.rig.right_clicked.connect(_cancel)
	hud.set_thinking(false)
	_start()


func _start() -> void:
	var error := ""
	if not Launch.save_text.is_empty():
		error = client.resume(Launch.save_text)
	else:
		var config := Launch.config
		if config.is_empty():
			config = {"seed": randi(), "seats": ["human", "random"]}
		error = client.start_new(config)
	if not error.is_empty():
		hud.toast(error)


func _on_view_changed(view: Dictionary) -> void:
	map.show_view(view, false)
	hud.update_view(view, client.names)


func _on_event_presented(event: Dictionary, line: String, duration: float, instant: bool) -> void:
	map.present_event(event, duration, instant)
	if not line.is_empty():
		hud.add_log(line, event)
	if not instant:
		EventCues.present(event, map, client)


func _on_decision_requested(request: Dictionary) -> void:
	hud.update_view(client.view, client.names)
	var kind := String(request.get("decision", ""))
	var mode := modes.mode_for(kind)
	if mode != current_mode:
		_finish_mode()
	current_mode = mode
	if mode == null:
		handled[kind] = "panel"
		hud.decision_panel.show_request(request, client.view, client.labels)
		return
	handled[kind] = mode.mode_name()
	mode.begin(request, client.view)


func _on_decision_closed() -> void:
	hud.decision_panel.close()
	if current_mode != null:
		current_mode.suspend()


func _on_bot_thinking(active: bool) -> void:
	hud.set_thinking(active)
	if active:
		_finish_mode()


func _finish_mode() -> void:
	if current_mode != null:
		current_mode.finish()
	current_mode = null


func _choose(index: int) -> bool:
	map.clear_highlight()
	return client.choose(index)


func _on_target_clicked(target: Dictionary) -> void:
	if current_mode != null:
		current_mode.pick(target)


func _on_target_hovered(target: Dictionary) -> void:
	var text := ""
	if current_mode != null and current_mode.is_ready():
		text = current_mode.hover_text(target)
	if text.is_empty():
		text = MapTooltips.text(target, client.shown_view, client.names)
	hud.show_info(text)


func _cancel() -> void:
	if current_mode != null and current_mode.is_ready():
		current_mode.cancel()


func _unhandled_input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	var keycode := (event as InputEventKey).keycode
	if keycode == KEY_ESCAPE:
		_cancel()
		get_viewport().set_input_as_handled()
	elif current_mode != null and current_mode.is_ready() and current_mode.handle_key(keycode):
		get_viewport().set_input_as_handled()


func _on_menu() -> void:
	if client.is_running() and client.autosave:
		client.save_to(GameClient.AUTOSAVE_PATH)
	get_tree().change_scene_to_file(Launch.MENU_SCENE)
