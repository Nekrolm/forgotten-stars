extends Node
## Экран партии: связывает клиент партии, карту сектора, постановку боя и интерфейс.
##
## Запрос решения показывает режим взаимодействия ([ModeRegistry]); виды без своего
## режима показывает общая панель решения (запасной путь: в обычной партии таких нет).
## Бой и орбитальный удар показывает постановка на карте ([CombatStage]) вместе
## с интерфейсом боя ([CombatHud]). Партия берётся из [Launch]: новая или продолжение.
## Если сцена запущена напрямую, начинается новая партия со случайным зерном.

## Сколько секунд показывать карту вокруг боя по кнопке «Отступить».
const RETREAT_PREVIEW := 2.5
## События, после которых полоса режима, ждущего ответа ядра, больше не нужна: очередь
## показывает уже другое (бой, конец приказа, новая фаза), и прежняя подсказка устарела.
const BAR_CLOSERS := ["combat_started", "orbital_strike_started", "order_resolved",
	"phase_started", "round_started", "game_ended", "combat_decided"]

@onready var client: GameClient = $GameClient
@onready var map: SectorMap = $SectorMap
@onready var stage: CombatStage = $CombatStage
@onready var hud: Hud = $Hud

var modes: ModeRegistry
var animator: MapAnimator
## Подсказки обучения и первой партии.
var tutor: Tutor
## Скорость, выбранная кнопками верхней строки (множится на скорость из настроек).
var _hud_speed := 1.0
## Режим, который показывает текущий или последний запрос, или `null`.
var current_mode: InteractionMode
## Прогрев отрисовки и картинок карт ([Warmup]).
var warmup: Warmup
## Кто показал запросы каждого вида: имя режима или `panel`. Для тестов.
var handled: Dictionary = {}

var _preview_serial := 0


func _ready() -> void:
	Texts.ensure_loaded()
	Settings.apply()
	Models.set_levels(client.content())
	CardFace.set_content(client.content())
	animator = MapAnimator.new()
	animator.name = "MapAnimator"
	add_child(animator)
	animator.setup(map, hud, client)
	map.names = client.names
	hud.names = client.names
	hud.content = client.content()
	stage.setup(map, client)
	var context := ModeContext.new()
	context.client = client
	context.map = map
	context.hud = hud
	context.bar = hud.mode_bar
	context.labels = client.labels
	context.names = client.names
	context.content = client.content()
	context.choose = _choose
	context.restart_order = client.restart_order
	context.undo = client.undo
	context.stage = stage
	context.combat_hud = hud.combat_hud
	modes = ModeRegistry.new(context)

	client.view_changed.connect(_on_view_changed)
	client.event_presented.connect(_on_event_presented)
	client.decision_requested.connect(_on_decision_requested)
	client.decision_closed.connect(_on_decision_closed)
	client.bot_thinking.connect(_on_bot_thinking)
	client.game_over.connect(_on_game_over)
	client.failed.connect(hud.toast)
	client.fatal.connect(_on_fatal)
	client.net_notice.connect(_on_net_notice)
	client.presence_changed.connect(hud.set_presence)
	client.connection_changed.connect(_on_connection_changed)
	var panel := hud.decision_panel
	panel.option_chosen.connect(_choose)
	panel.option_hovered.connect(map.highlight)
	panel.option_unhovered.connect(map.clear_highlight)
	hud.speed_changed.connect(func(speed: float) -> void:
		_hud_speed = speed
		apply_settings())
	hud.skip_pressed.connect(client.queue.skip)
	hud.settings_closed.connect(apply_settings)
	client.queue.skipped.connect(animator.skip)
	hud.overview_pressed.connect(func() -> void: map.rig.overview())
	hud.menu_pressed.connect(_on_menu)
	hud.new_game_pressed.connect(_on_new_game)
	hud.log_hovered.connect(_on_log_hovered)
	hud.log_clicked.connect(_on_log_clicked)
	hud.combat_hud.retreat_hovered.connect(_on_retreat_preview)
	stage.opened.connect(_on_stage_opened)
	stage.closed.connect(_on_stage_closed)
	stage.map_toggled.connect(func(open: bool) -> void:
		hud.combat_hud.set_map_open(open)
		hud.refit_bars())
	stage.intro_changed.connect(hud.combat_hud.set_intro)
	map.target_clicked.connect(_on_target_clicked)
	map.target_hovered.connect(_on_target_hovered)
	map.rig.right_clicked.connect(_cancel)
	hud.set_thinking(false)
	tutor = Tutor.new()
	hud.get_node("Root").add_child(tutor)
	tutor.setup(_tutor_scope(), client, map, hud, stage)
	apply_settings()
	Sound.music("map")
	_start()


## Обучающая партия — подсказки обучения; иначе подсказки первой партии, если они включены.
func _tutor_scope() -> String:
	if Launch.self_test:
		return ""
	if Launch.tutorial:
		return "tutorial"
	return "hints" if bool(Settings.value("interface", "hints")) else ""


## Скорость показа и пауза ботов из настроек (вместе со скоростью верхней строки).
func apply_settings() -> void:
	client.queue.speed = _hud_speed * float(Settings.value("game", "anim_speed"))
	client.bot_delay = 0.0 if Launch.self_test else float(Settings.value("game", "bot_pause"))


func _start() -> void:
	var error := ""
	if Launch.net != null:
		error = client.attach_remote(Launch.net)
	elif not Launch.save_text.is_empty():
		error = client.resume(Launch.save_text)
	else:
		var config := Launch.config
		if config.is_empty():
			config = {"seed": randi(), "seats": ["human", "normal"]}
		error = client.start_new(config)
	if not error.is_empty():
		hud.show_error(error)
		return
	# Шейдеры редких эффектов и картинки карт — до первого боя, а не посреди него.
	warmup = Warmup.start(map.rig.camera, client.view, client.content())
	tutor.on_start()


func _process(_delta: float) -> void:
	if Launch.self_test:
		client.queue.skip()
	if client.remote:
		hud.update_timers(client.timers, client.human_seat())


## Сетевая партия: игрок отключился, за него ходит бот, вернулся, вышло время.
## Сбой ядра: понятное сообщение и кнопка в меню. Автосохранение не трогается: оно
## записано до сбоя, и «Продолжить» попробует снова.
func _on_fatal(message: String) -> void:
	_finish_mode()
	hud.show_error(message)
	if Launch.self_test:
		printerr("self-test: failure: ", message)
		get_tree().quit(1)


func _on_net_notice(notice: Dictionary) -> void:
	var kind := String(notice.get("kind", ""))
	if kind == "error":
		# Отказ сервера в ответе (запрос уже закрыт) показывать незачем: клиент сам
		# возьмёт свежий запрос.
		return
	var key := "net.notice_" + kind
	if not Texts.has(key):
		return
	# О себе игрок узнаёт из окна связи, а не из подсказки.
	if notice.get("seat") != null and int(notice["seat"]) == client.human_seat():
		return
	var who := String(notice.get("name", ""))
	if notice.get("seat") != null:
		var seat := client.names.seat(int(notice["seat"]))
		who = seat if who.is_empty() else "%s (%s)" % [who, seat]
	hud.net_cue(Texts.fmt(key, {"name": who}))


func _on_connection_changed(state: String, reason: String) -> void:
	hud.show_connection(state, reason)
	if state == "back":
		hud.net_cue(tr("net.reconnected"))


func _on_view_changed(view: Dictionary) -> void:
	# Постановка первой: она задаёт места фигур в строю, карта сверяет фигуры уже с ними.
	# Самый первый вид (в том числе продолжение посреди боя) сначала строит поле.
	var first := map.view.is_empty()
	var instant := first or client.queue.instant_now
	var started := Perf.now()
	if first:
		map.show_view(view, true)
	stage.show_view(view, instant)
	Perf.add("view.stage", started)
	started = Perf.now()
	map.show_view(view, instant)
	Perf.add("view.map", started)
	started = Perf.now()
	animator.after_view(instant)
	Perf.add("view.animator", started)
	started = Perf.now()
	hud.update_view(view, client.names)
	Perf.add("view.hud", started)


func _on_event_presented(event: Dictionary, line: String, duration: float, instant: bool) -> void:
	var started := Perf.now()
	_present_event(event, line, duration, instant)
	Perf.add("event." + String(event.get("event", "")), started)


func _present_event(event: Dictionary, line: String, duration: float, instant: bool) -> void:
	map.present_event(event, duration, instant)
	stage.present_event(event, duration, instant)
	animator.present(event, duration, instant)
	hud.add_log(line, event)
	hud.track_stats(event)
	_present_combat_event(event, instant)
	# Подсказка прежнего решения не висит, пока очередь показывает уже другое.
	if String(event.get("event", "")) in BAR_CLOSERS and current_mode != null and not current_mode.is_ready():
		_finish_mode()
	tutor.on_event(event)
	if not instant:
		EventCues.present(event, map, client, hud)
		Sound.play(EventSteps.sound_for(event, map, client.human_seat()))
		Sound.play(EventSteps.cry_for(event, client.names.factions))


## События боя в интерфейсе боя: раскрытая карта, раунд, итог.
var _strike_ships := 0


func _present_combat_event(event: Dictionary, instant := false) -> void:
	var combat_hud := hud.combat_hud
	if not combat_hud.is_open():
		return
	match String(event.get("event", "")):
		"combat_card_revealed":
			combat_hud.reveal_card(int(event["seat"]), String(event["card"]), not instant)
		"combat_card_discarded":
			if not instant:
				combat_hud.discard_card(int(event["seat"]), String(event["card"]))
		"execution_round_started":
			combat_hud.set_round(int(event["round"]))
		"combat_decided":
			combat_hud.show_outcome(stage.outcome)
		"orbital_strike_started":
			_strike_ships = (event["ships"] as Array).size()
			combat_hud.strike_info(int(event["seat"]), _strike_ships)
		"dice_rolled":
			if stage.kind == "strike":
				combat_hud.strike_info(int(event["seat"]), _strike_ships, (event["faces"] as Array).size())
		"orbital_strike_ended":
			combat_hud.show_note(tr("ui.strike_done"),
				Texts.fmt("ui.strike_damage", {"damage": int(event["damage"])}))
		"retreat_impossible":
			var text := tr("retreat_blocked." + String(event.get("reason", "no_area")))
			if stage.arena != null and stage.is_arena_shown():
				stage.arena.fx.float_text(Vector3(0, 4.0, -2.0), text, Color(1.0, 0.6, 0.5), 2.0)
			else:
				map.float_text(map.area_center(int(event["area"])), text, Color(1.0, 0.6, 0.5), 2.0)


func _on_stage_opened(kind: String) -> void:
	hud.combat_hud.open(kind, stage.area, stage.seats, stage.attacker, client.human_seat(),
		client.names, client.content())
	hud.combat_hud.update(client.shown_view)
	hud.set_combat(true)
	# Музыка боя своя у наземного боя и у боя в пустоте; после боя — снова карта.
	if kind == "combat":
		Sound.music(Sound.combat_track(map.is_world(stage.area)))


func _on_stage_closed() -> void:
	hud.combat_hud.close()
	hud.set_combat(false)
	Sound.music("map")


func _on_decision_requested(request: Dictionary) -> void:
	var started := Perf.now()
	_show_decision(request)
	Perf.add("decision." + String(request.get("decision", "")), started)


func _show_decision(request: Dictionary) -> void:
	hud.update_view(client.view, client.names)
	var kind := String(request.get("decision", ""))
	var mode := modes.mode_for(kind)
	if mode != current_mode:
		_finish_mode()
	current_mode = mode
	# Решение вне боя посреди постановки (лишние отряды после отступления): карта вокруг.
	# Окно замысла карты не требует: арена остаётся. Решение боя возвращает арену.
	var mode_name := mode.mode_name() if mode != null else ""
	if stage.is_active() and mode_name != "combat" and mode_name != "scheme":
		stage.open_map()
	elif stage.is_active() and mode_name == "combat" and stage.is_map_open() and kind != "retreat":
		stage.close_map()
	if mode == null:
		handled[kind] = "panel"
		hud.decision_panel.show_request(request, client.view, client.labels)
		return
	handled[kind] = mode.mode_name()
	mode.begin(request, client.view)
	tutor.on_decision(request)
	if Launch.self_test:
		_self_test_answer.call_deferred(request)


func _on_decision_closed() -> void:
	tutor.on_decision_closed()
	hud.decision_panel.close()
	if current_mode != null:
		current_mode.suspend()


func _on_bot_thinking(active: bool) -> void:
	hud.set_thinking(active)
	if active:
		_finish_mode()


func _on_game_over(result: Dictionary) -> void:
	_finish_mode()
	Sound.music("menu")
	hud.show_game_over(result, client.names)
	tutor.on_game_over()
	# Подсказки первой партии выключаются после первой доигранной партии.
	if not Launch.tutorial and bool(Settings.value("interface", "first_game")):
		Settings.set_value("interface", "first_game", false)
		Settings.set_value("interface", "hints", false)
	if Launch.self_test:
		print("self-test: game over after %d rounds, result %s" % [int(client.view.get("round", 0)),
			JSON.stringify(result)])
		get_tree().quit(0)
		return
	# Оконченную партию продолжать незачем.
	if client.autosave and FileAccess.file_exists(GameClient.AUTOSAVE_PATH):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(GameClient.AUTOSAVE_PATH))
	if client.remote and Launch.net_host != null and FileAccess.file_exists(Launch.NET_SAVE):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(Launch.NET_SAVE))


func _finish_mode() -> void:
	if current_mode != null:
		current_mode.finish()
	current_mode = null


## Самопроверка: ответить советом ядра (или первым вариантом, если совета нет).
func _self_test_answer(request: Dictionary) -> void:
	if client.request != request:
		return
	var index := int(client.session.suggest()) if client.session.has_method("suggest") else -1
	_choose(maxi(index, 0))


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
	# Окошко области — над миром или пустотой под мышью, кроме постановки боя: там важнее строй.
	var area := int(target.get("area", -1))
	var tip := area >= 0 and String(target.get("type", "")) in ["area", "unit"] and not stage.is_active()
	# Сведения об области уже в окошке: строка внизу повторяет только подсказку режима.
	if text.is_empty() and not tip:
		text = MapTooltips.text(target, client.shown_view, client.names)
	hud.show_info(text)
	hud.show_planet(area if tip else -1)


## Наведение на строку журнала: вспыхивает то, о чём строка (система, область, отряд).
func _on_log_hovered(event: Dictionary) -> void:
	if event.is_empty():
		return
	map.flash(EventRefs.of(event, client.shown_view), 1.2)


## Щелчок по строке журнала: камера к месту события, если его не видно.
func _on_log_clicked(event: Dictionary) -> void:
	if event.is_empty() or stage.is_active():
		return
	var point: Variant = EventRefs.point(event, map)
	if point != null:
		map.ensure_visible(point)


## Кнопка «Отступить» в бою: на время показать карту вокруг и куда отступили бы свои.
func _on_retreat_preview(areas: Array) -> void:
	if areas.is_empty() or not stage.is_active() or stage.is_map_open():
		return
	_preview_serial += 1
	var serial := _preview_serial
	stage.open_map()
	map.add_highlight({"areas": areas}, "option")
	await get_tree().create_timer(RETREAT_PREVIEW).timeout
	if serial != _preview_serial or not stage.is_active():
		return
	if current_mode != null and current_mode.is_ready() and current_mode.mode_name() == "combat" \
			and String(current_mode.request.get("decision", "")) == "retreat":
		return
	stage.close_map()
	map.clear_highlight()
	if current_mode != null and current_mode.is_ready():
		current_mode.show()


## Отменить выбор в режиме. Возвращает `true`, если было что отменять.
func _cancel() -> bool:
	if current_mode != null and current_mode.is_ready():
		if not current_mode.cancel_confirm():
			current_mode.cancel()
		return true
	return false


func _unhandled_input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	var keycode := (event as InputEventKey).keycode
	if keycode == KEY_ESCAPE:
		if not hud.close_top() and not _cancel():
			hud.toggle_game_menu()
		get_viewport().set_input_as_handled()
	elif event.is_action("skip_show"):
		client.queue.skip()
		get_viewport().set_input_as_handled()
	elif event.is_action("toggle_log"):
		hud.toggle_log()
		get_viewport().set_input_as_handled()
	elif event.is_action("open_reference"):
		hud.open_rules()
		get_viewport().set_input_as_handled()
	elif current_mode != null and current_mode.is_ready() and _mode_key(event as InputEventKey):
		get_viewport().set_input_as_handled()


## Клавиши режима: Ctrl+Z отменяет последнее действие, Enter подтверждает последнее
## действие хода, остальное разбирает сам режим.
func _mode_key(event: InputEventKey) -> bool:
	if event.keycode == KEY_Z and event.is_command_or_control_pressed():
		return current_mode.undo()
	if current_mode.is_confirming():
		if event.keycode in [KEY_ENTER, KEY_KP_ENTER]:
			current_mode.confirm_final()
		return true
	return current_mode.handle_key(event.keycode)


func _on_menu() -> void:
	if client.is_running() and client.autosave and not client.view.get("finished", false):
		client.save_to(GameClient.AUTOSAVE_PATH)
	# Сетевая партия: уходим со своего места; свой сервер останавливается с сохранением.
	Launch.end_network()
	get_tree().change_scene_to_file(Launch.MENU_SCENE)


## Новая партия с теми же местами, фракциями и видом поля и новым зерном. После сетевой
## партии — главное меню: новый стол собирается в лобби.
func _on_new_game() -> void:
	if client.remote:
		_on_menu()
		return
	var settings: Dictionary = Launch.config.duplicate()
	var seats: Array = settings.get("seats", [])
	if seats.is_empty():
		var human := client.human_seat()
		var factions: Array = []
		for player: Dictionary in client.view.get("players", []):
			seats.append("human" if int(player["seat"]) == human else "normal")
			factions.append(player["faction"])
		settings["seats"] = seats
		settings["factions"] = factions
	settings["seed"] = randi()
	Launch.new_game(settings)
	get_tree().reload_current_scene()
