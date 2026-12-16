extends SceneTree
## Снимки экрана партии для ручной проверки вида. В проверки не входит: нужна графика.
##
## Запуск без монитора (Linux):
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/screenshots.gd -- /tmp/m2-shots
## «Игрок» играет щелчками через режимы взаимодействия, как в tests/game_scene.gd, и при
## первом появлении каждого режима снимает экран: лоток приказов с подсветкой систем, выбор
## приказа, исполнить или отложить, наступление с выбранными отрядами и стрелками пути,
## орбитальный удар, витрина развёртывания, постройка, господство, вместимость, карты
## событий, сдвиг шторма, способность карты, выбор боевой карты (общая панель).
## Итог партии снимала часть 1; здесь снимки кончаются, когда сняты все режимы.

## Те же партии и зёрна, что в tests/game_scene.gd: вместе они доходят до всех режимов.
const GAMES := [
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 3},
	{"config": {"seed": 3, "seats": ["aggressive", "human"]}, "rng": 5},
	{"config": {"seed": 6, "seats": ["aggressive", "human"]}, "rng": 11},
]
const SHOTS := {
	"place_order": "10_planning_tray",
	"reveal_order": "11_reveal_order",
	"execute_or_defer": "12_execute_or_defer",
	"move_ships": "13_advance_ships",
	"move_ground_units": "14_advance_ground",
	"orbital_strike": "15_orbital_strike",
	"deploy_units": "16_deploy_shop",
	"deploy_structure": "17_deploy_structure",
	"faction_ability": "18_faction_ability",
	"choose_asset": "19_choose_asset",
	"destroy_excess": "20_capacity",
	"choose_event_card": "21_event_cards",
	"move_storm": "22_storm_move",
	"resolve_event": "23_resolve_event",
	"choose_combat_card": "24_combat_panel",
}

var out_dir := "/tmp/m2-shots"
var taken := {}
## Какие снимки делать: все или виды решений из переменной окружения `SHOT_KINDS`
## (через запятую), чтобы не ждать остальные.
var wanted := SHOTS.duplicate()


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	var only := OS.get_environment("SHOT_KINDS")
	if not only.is_empty():
		wanted = {}
		for kind in only.split(","):
			wanted[kind] = SHOTS[kind]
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
	for game_spec: Dictionary in GAMES:
		await _play(game_spec)
		if taken.size() == wanted.size():
			break
	print("shots: ", taken.keys())
	quit(0)


func _play(game_spec: Dictionary) -> void:
	Launch.new_game(game_spec["config"])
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
	rng.seed = game_spec["rng"]
	for step in 6000:
		await _until(func() -> bool: return game_over.visible or not client.request.is_empty())
		client.queue.skip()
		if game_over.visible or client.request.is_empty():
			break
		var kind := String(client.request["decision"])
		var mode: InteractionMode = game.current_mode
		if wanted.has(kind) and not taken.has(kind):
			taken[kind] = true
			await _stage(kind, mode, map, client)
			await _frames(70)
			await _shot(wanted[kind])
			if taken.size() == wanted.size():
				break
		if panel.visible:
			var buttons := panel.find_children("*", "Button", true, false).filter(
				func(button: Node) -> bool: return button.is_visible_in_tree() \
					and button.text.find("▸") != 0 and button.text.find("▾") != 0)
			(buttons[rng.randi_range(0, buttons.size() - 1)] as Button).pressed.emit()
			await process_frame
			continue
		if mode == null or not mode.is_ready():
			await process_frame
			continue
		var targets := mode.targets()
		if targets.is_empty():
			await process_frame
			continue
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		if kind == "execute_or_defer" and rng.randf() < 0.8:
			target = targets[0]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
		await process_frame
	game.queue_free()
	await process_frame


## Подготовить кадр: выбрать что-нибудь в режиме, чтобы была видна подсветка.
func _stage(kind: String, mode: InteractionMode, map: SectorMap, client: GameClient) -> void:
	await _frames(5)
	match kind:
		"place_order":
			map.rig.overview()
			mode.select_kind("advance")
		"move_ships", "move_ground_units":
			var units: Array = []
			for target: Dictionary in mode.targets():
				if target["type"] == "unit":
					units.append(int(target["id"]))
			if not units.is_empty():
				mode.toggle_unit(units[0])
				for target: Dictionary in mode.targets():
					if target["type"] == "area":
						mode.hover_text({"type": "area", "id": target["id"], "area": target["id"]})
						break
			map.rig.focus(map.system_center(int(client.request["system"])), 30.0)
		"deploy_units", "deploy_structure":
			for target: Dictionary in mode.targets():
				if target["type"] == "button" and target["button"] is Button \
						and (target["button"] as Button).toggle_mode:
					(target["button"] as Button).pressed.emit()
					break
			map.rig.focus(map.system_center(int(client.request["system"])), 30.0)
		"faction_ability":
			map.rig.focus(map.system_center(int(client.request["system"])), 30.0)
		"move_storm":
			map.rig.overview()
			# Выбрать первый шторм, чтобы были видны призраки границ.
			for target: Dictionary in mode.targets():
				if target["type"] == "marker":
					mode.pick(target)
					break
		"choose_combat_card":
			map.rig.focus(map.area_center(int(client.request["area"])), 14.0)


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
