extends SceneTree
## Снимки подачи (этап M5, часть 2) для ручной проверки: главное меню, настройки,
## справочник правил, подготовка партии, планирование посреди перелёта жетона, раскрытие
## приказа, перемещение, шаги обновления (доход, цель, шторм, новый раунд), начало боя,
## итог партии. В проверки не входит: нужна графика.
##
## Запуск без монитора (Linux):
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/m5_shots.gd -- /tmp/m5-shots/part2
## `SHOT_PARTS` (через запятую: `menu`, `game`) ограничивает снимки, `SHOT_LOCALE` задаёт язык.

const GAME := {"config": {"seed": 5, "seats": ["aggressive", "human"], "mode": "full"}, "rng": 38}
## Событие → имя снимка и доля длительности показа, на которой снимать.
const EVENT_SHOTS := {
	"order_placed": ["20_planning_token_flight", 0.45],
	"order_revealed": ["21_order_reveal", 0.55],
	"unit_moved": ["22_move_in_progress", 0.5],
	"unit_purchased": ["23_purchase", 0.5],
	"materiel_gained": ["30_refresh_income", 0.5],
	"objective_collected": ["31_refresh_objective", 0.45],
	"storm_moved": ["32_refresh_storm_move", 0.5],
	"round_started": ["33_round_banner", 0.35],
	"first_player_passed": ["34_first_player", 0.5],
	"combat_started": ["40_combat_start_versus", 0.6],
	"combat_decided": ["42_combat_outcome", 0.9],
	"storm_placed": ["10_setup_storm", 0.6],
	"system_placed": ["11_setup_tile_slide", 1.3],
}

var out_dir := "/tmp/m5-shots/part2"
var taken := {}
var _pending: Array = []


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	Settings.path = "user://shots_settings.cfg"
	Settings.reset()
	var locale := OS.get_environment("SHOT_LOCALE")
	if not locale.is_empty():
		TranslationServer.set_locale(locale)
	var parts := OS.get_environment("SHOT_PARTS")
	if parts.is_empty() or parts.contains("menu"):
		await _menu()
	if parts.is_empty() or parts.contains("game"):
		await _game()
	print("shots: ", taken.keys())
	quit(0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	taken[name] = true
	print("saved ", path)


func _menu() -> void:
	var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
	root.add_child(menu)
	await _frames(40)
	await _shot("00_main_menu")
	menu.get_node("%SettingsButton").pressed.emit()
	await _frames(10)
	await _shot("01_settings_game")
	var settings: SettingsPanel = menu.get_node("%Settings")
	settings._tabs.current_tab = 2
	await _frames(5)
	await _shot("02_settings_audio")
	settings._tabs.current_tab = 3
	await _frames(5)
	await _shot("03_settings_controls")
	settings.visible = false
	var rules: RulesReference = menu.get_node("%Rules")
	menu.get_node("%RulesButton").pressed.emit()
	await _frames(10)
	await _shot("04_rules_round")
	rules.card_faction = "choir"
	rules.show_section("cards")
	await _frames(10)
	await _shot("05_rules_cards")
	rules.show_section("icons")
	await _frames(10)
	await _shot("06_rules_icons")
	rules.visible = false
	menu.get_node("%NewGameButton").pressed.emit()
	await _frames(15)
	await _shot("07_new_game")
	menu.queue_free()
	await process_frame


func _game() -> void:
	Launch.new_game(GAME["config"])
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	var hud: Hud = game.get_node("Hud")
	var queue := client.queue
	client.event_presented.connect(func(event: Dictionary, _line: String, duration: float, instant: bool) -> void:
		var kind := String(event["event"])
		if instant or not EVENT_SHOTS.has(kind) or taken.has(EVENT_SHOTS[kind][0]):
			return
		if kind == "materiel_gained" and int(event.get("gained", 0)) == 0:
			return
		if kind == "order_placed" and int(event["seat"]) == client.human_seat():
			return
		if kind == "round_started" and int(event["round"]) < 2:
			return
		_pending.append([EVENT_SHOTS[kind][0], Time.get_ticks_msec() + int(duration * float(EVENT_SHOTS[kind][1]) * 1000.0)]))
	var rng := RandomNumberGenerator.new()
	rng.seed = GAME["rng"]
	var combat_arena_shot := false
	var fast := false
	var last_request := {}
	for frame in 60000:
		await process_frame
		for item: Array in _pending.duplicate():
			if Time.get_ticks_msec() >= int(item[1]):
				_pending.erase(item)
				if not taken.has(item[0]):
					await _shot(String(item[0]))
		var stage: CombatStage = game.get_node("CombatStage")
		if not combat_arena_shot and stage.is_arena_shown() and not stage.is_intro() and not client.request.is_empty():
			combat_arena_shot = true
			await _frames(20)
			await _shot("41_combat_start_arena")
		var wanted := EVENT_SHOTS.values().map(func(v: Array) -> String: return String(v[0]))
		if not fast and wanted.all(func(n: String) -> bool: return taken.has(n)) and combat_arena_shot:
			fast = true
		if fast or frame > 40000:
			queue.skip()
		if (hud.get_node("%GameOver") as Control).visible:
			break
		if client.request.is_empty() or queue.is_busy():
			continue
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			continue
		if client.request == last_request and not fast:
			await _frames(2)
		last_request = client.request
		var targets := mode.targets()
		if targets.is_empty():
			continue
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		if String(client.request["decision"]) == "execute_or_defer":
			target = targets[0]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
	await _frames(30)
	await _shot("50_results")
	game.queue_free()
	await process_frame
