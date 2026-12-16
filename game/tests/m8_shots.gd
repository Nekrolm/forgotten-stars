extends SceneTree
## Снимки этапа M8 для ручной проверки: главное меню с версией и пунктом «Обучение»,
## «Об игре», настройки (подсказки, сброс), окно ошибки и подсказки обучения в разные
## моменты обучающей партии (начало, планирование с советом на карте, раскрытие приказа,
## бой с рукой карт, обновление). Игрок берёт совет ядра. В проверки не входит: нужна графика.
##
## Запуск без монитора (Linux):
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/m8_shots.gd -- /tmp/m8-shots
## `SHOT_LOCALE` задаёт язык (по умолчанию `en`); имена снимков кончаются языком.

## Подсказки, которые снимаются, по порядку партии; на последней сценарий кончается.
const HINTS := ["welcome", "planning", "reveal", "refresh", "combat", "card"]

var out_dir := "/tmp/m8-shots"
var locale := "en"
var taken := {}


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	Settings.path = "user://shots_settings.cfg"
	Settings.reset()
	Tutorial.path = "user://shots_tutorial.cfg"
	Tutorial.restart()
	var wanted := OS.get_environment("SHOT_LOCALE")
	if not wanted.is_empty():
		locale = wanted
	TranslationServer.set_locale(locale)
	create_timer(1500.0).timeout.connect(func() -> void:
		printerr("shots: timed out, taken ", taken.keys())
		quit(1))
	await _menu()
	await _tutorial()
	print("shots: ", taken.keys())
	quit(0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s_%s.png" % [out_dir, name, locale]
	image.save_png(path)
	taken[name] = true
	print("saved ", path)


func _menu() -> void:
	var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
	root.add_child(menu)
	await _frames(40)
	await _shot("00_menu")
	menu.credits_panel().open()
	await _frames(10)
	await _shot("01_credits")
	menu.credits_panel().visible = false
	var settings: SettingsPanel = menu.get_node("%Settings")
	settings.open()
	await _frames(10)
	await _shot("02_settings")
	settings.visible = false
	menu.show_notice(Texts.fmt("ui.save_other_version", {"saved": "0.0.9", "current": StarsCore.version()}))
	await _frames(5)
	await _shot("03_menu_save_notice")
	menu.queue_free()
	await _frames(2)


func _tutorial() -> void:
	Tutorial.set_in_progress(true)
	Launch.tutorial_game()
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await _frames(2)
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	var tutor: Tutor = game.get("tutor")
	# Подсказка ждёт снимка; потом её убирает «Понятно». Остальные убираются сразу.
	tutor.min_show = 1000.0
	var bubble: Control = tutor.get_node("Bubble")
	var answered := {}
	var index := 0
	for frame in 200000:
		await process_frame
		if index >= HINTS.size():
			break
		var target: String = HINTS[index]
		if tutor.current_id() == target and bubble.visible:
			# Камера и подсказка успевают встать на место.
			await _frames(45)
			await _shot("1%d_hint_%s" % [index, target])
			tutor.dismiss()
			index += 1
			continue
		if bubble.visible and tutor.current_id() != target:
			tutor.dismiss()
		client.queue.skip()
		if client.request.is_empty() or answered.get("request") == client.request:
			continue
		# Подсказку о решении снимаем до ответа: ответ её убирает.
		var kinds: Array = Tutorial.hint(target).get("kinds", [])
		# Подсказка с `after` на этом решении может и не появиться: ждём недолго.
		if kinds.has(String(client.request["decision"])) and not tutor.history.has(target) \
				and int(answered.get("waited", 0)) < 60:
			answered["waited"] = int(answered.get("waited", 0)) + 1
			continue
		answered["waited"] = 0
		answered["request"] = client.request
		game.call("_choose", maxi(tutor.suggested, 0))
	var hud: Hud = game.get_node("Hud")
	hud.show_error("unreadable answer from the rules core")
	await _frames(5)
	await _shot("20_error")
	game.queue_free()
	await _frames(2)
