extends SceneTree
## Снимки экрана партии для ручной проверки вида. В проверки не входит: нужна графика.
##
## Запуск без монитора (Linux):
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --script res://tests/screenshots.gd -- /tmp/m2-shots
## Снимки: главное меню, обзор сектора с панелью решения, подсветка варианта, крупный план
## системы в операциях, выбор боевой карты, итог партии.

var out_dir := "/tmp/m2-shots"


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	var locale := OS.get_environment("SHOT_LOCALE")
	if not locale.is_empty():
		TranslationServer.set_locale(locale)
	var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
	root.add_child(menu)
	await process_frame
	menu.get_node("%NewGameButton").pressed.emit()
	await _frames(20)
	await _shot("00_main_menu")
	menu.queue_free()
	await process_frame

	# Партия, в которой «человек» со случайными ответами попадает в бой (то же зерно, что
	# в tests/full_game.gd).
	Launch.new_game({"seed": 2, "seats": ["aggressive", "human"]})
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	var map: SectorMap = game.get_node("SectorMap")
	var hud: Hud = game.get_node("Hud")
	var panel := hud.decision_panel
	var game_over := hud.get_node("%GameOver") as Control
	var rng := RandomNumberGenerator.new()
	rng.seed = 2

	var shots := {}
	for answer in 3000:
		await _until(func() -> bool: return panel.visible or game_over.visible)
		client.queue.skip()
		if client.request.is_empty():
			break
		var request := client.request
		var kind := String(request["decision"])
		if not shots.has("planning"):
			shots["planning"] = true
			await _frames(30)
			await _shot("01_overview_planning")
			var option: Dictionary = request["options"][4]
			panel.option_hovered.emit(client.labels.option_refs(option, request, client.view))
			await _frames(5)
			await _shot("02_option_highlight")
			map.clear_highlight()
		elif not shots.has("operations") and kind in ["deploy_units", "move_ground_units", "move_ships"]:
			shots["operations"] = true
			map.rig.focus(map.system_center(int(request["system"])), 22.0)
			panel.option_hovered.emit(client.labels.option_refs(request["options"][0], request, client.view))
			await _frames(90)
			await _shot("03_operations_closeup")
			map.clear_highlight()
			map.rig.overview()
			await _frames(90)
			await _shot("04_overview_operations")
		elif not shots.has("combat") and kind == "choose_combat_card":
			shots["combat"] = true
			map.rig.focus(map.area_center(int(request["area"])), 12.0)
			await _frames(90)
			await _shot("05_combat_card_choice")
			map.rig.overview()
		client.choose(rng.randi_range(0, request["options"].size() - 1))
	await _until(func() -> bool: return game_over.visible)
	await _frames(60)
	await _shot("06_game_over")
	quit(0)
func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _until(condition: Callable, limit := 3000) -> void:
	for _i in limit:
		if condition.call():
			return
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	print("saved ", path)
