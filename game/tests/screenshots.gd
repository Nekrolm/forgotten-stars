extends SceneTree
## Снимки экрана партии для ручной проверки вида. В проверки не входит: нужна графика.
##
## Запуск без монитора (Linux):
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/screenshots.gd -- /tmp/m2-shots
## «Игрок» играет щелчками через режимы взаимодействия, как в tests/game_scene.gd, и при
## первом появлении каждого вида решения снимает экран; бой показывается без пропуска
## анимаций, чтобы снять постановку, итог боя и удар. В конце снимаются своя панель
## с колодами, справочник фракции, панель соперника, журнал и итог партии.
## `SHOT_KINDS` (через запятую) ограничивает снимки решений, `SHOT_LOCALE` задаёт язык,
## `SHOT_GAMES` — номера партий из [constant GAMES].

const GAMES := [
	# На четверых с полем, которое собирают игроки: решения подготовки, полоса игроков,
	# окошко мира, обзор поля 4×3, бой двух ботов глазами человека.
	{"config": {"seed": 8, "mode": "full", "seats": ["aggressive", "random", "human", "aggressive"],
		"factions": ["clans", "wardens", "remnant", "choir"]}, "rng": 7},
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 3},
	{"config": {"seed": 3, "seats": ["aggressive", "human"]}, "rng": 5},
	{"config": {"seed": 6, "seats": ["aggressive", "human"]}, "rng": 11},
	{"config": {"seed": 22, "seats": ["aggressive", "human"]}, "rng": 155},
	{"config": {"seed": 22, "seats": ["human", "aggressive"]}, "rng": 155},
	{"config": {"seed": 23, "seats": ["human", "aggressive"]}, "rng": 162},
]
const SHOTS := {
	"place_order": "10_planning_tray",
	"reveal_order": "11_reveal_order",
	"execute_or_defer": "12_execute_or_defer",
	"move_ships": "13_advance_ships",
	"move_ground_units": "14_advance_ground",
	"orbital_strike": "15_orbital_strike_choice",
	"deploy_units": "16_deploy_shop",
	"deploy_structure": "17_deploy_structure",
	"faction_ability": "18_faction_ability",
	"choose_asset": "19_choose_asset",
	"destroy_excess": "20_capacity",
	"choose_event_card": "21_event_cards",
	"move_storm": "22_storm_move",
	"resolve_event": "23_resolve_event",
	"commit_reinforcements": "30_combat_reinforcements",
	"choose_combat_card": "31_combat_card_choice",
	"card_ability": "32_card_ability",
	"assign_damage": "33_assign_damage",
	"retreat": "34_retreat",
	"setup_tile": "50_setup_tile",
	"setup_cell": "51_setup_cell",
	"setup_orientation": "52_setup_orientation",
	"setup_forces": "53_setup_forces",
	"setup_objective": "54_setup_objective",
	"setup_storm": "55_setup_storm",
	"buy_upgrades": "60_shop",
	"use_scheme": "62_scheme",
	"use_order_upgrade": "63_order_upgrade",
	"choose_player": "64_choose_player",
	"lose_asset": "65_lose_asset",
	"destroy_for_upgrade": "66_destroy_for_upgrade",
}

var out_dir := "/tmp/m2-shots"
var taken := {}
var wanted := SHOTS.duplicate()
var _pending_shot := ""
var _pending_frames := 0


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
			if SHOTS.has(kind):
				wanted[kind] = SHOTS[kind]
	var locale := OS.get_environment("SHOT_LOCALE")
	if not locale.is_empty():
		TranslationServer.set_locale(locale)
	# `SHOT_UI_SCALE` — масштаб интерфейса из настроек (0.85, 1.0, 1.15, 1.3).
	var ui_scale := OS.get_environment("SHOT_UI_SCALE")
	if not ui_scale.is_empty():
		Settings.path = "user://shots_settings.cfg"
		Settings.reset()
		Settings.set_value("graphics", "ui_scale", float(ui_scale))
	if OS.get_environment("SHOT_MENU") != "0":
		var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
		root.add_child(menu)
		await process_frame
		await _frames(10)
		await _shot("00_main_menu")
		menu.get_node("%NewGameButton").pressed.emit()
		await _frames(20)
		await _shot("01_new_game")
		var panel: NewGamePanel = menu.get_node("%SetupPanel")
		panel.set_opponent_count(3)
		panel.set_opponent(1, "clans", 1)
		panel.get_node("%AdvancedButton").button_pressed = true
		await _frames(20)
		await _shot("02_new_game_three")
		panel.reference_requested.emit(panel.own_faction())
		await _frames(20)
		await _shot("03_new_game_reference")
		menu.queue_free()
		await process_frame
	var games: Array = GAMES
	var chosen := OS.get_environment("SHOT_GAMES")
	if not chosen.is_empty():
		games = []
		for index in chosen.split(","):
			games.append(GAMES[int(index)])
	for index in games.size():
		await _play(games[index], index == games.size() - 1)
	print("shots: ", taken.keys())
	quit(0)


func _play(game_spec: Dictionary, last: bool) -> void:
	Launch.new_game(game_spec["config"])
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	var map: SectorMap = game.get_node("SectorMap")
	var stage: CombatStage = game.get_node("CombatStage")
	var hud: Hud = game.get_node("Hud")
	var game_over := hud.get_node("%GameOver") as Control
	var rng := RandomNumberGenerator.new()
	rng.seed = game_spec["rng"]
	# Итог боя и удар снимаются во время показа, без пропуска.
	client.event_presented.connect(func(event: Dictionary, _line: String, _d: float, _i: bool) -> void:
		var kind := String(event.get("event", ""))
		if kind == "combat_decided" and not taken.has("outcome"):
			taken["outcome"] = true
			_pending_shot = "35_combat_outcome"
			_pending_frames = 25
		elif kind == "dice_rolled" and stage.kind == "strike" and not taken.has("strike"):
			taken["strike"] = true
			_pending_shot = "36_orbital_strike"
			_pending_frames = 40
		elif kind == "combat_started" and not taken.has("start") \
				and client.human_seat() in [int(event["attacker"]), int(event["defender"])]:
			taken["start"] = true
			_pending_shot = "29_combat_start"
			_pending_frames = 18
		elif kind == "combat_started" and not taken.has("spectate") \
				and not client.human_seat() in [int(event["attacker"]), int(event["defender"])]:
			taken["spectate"] = true
			_pending_shot = "72_spectating_combat"
			_pending_frames = 90)
	for step in 20000:
		await process_frame
		if not _pending_shot.is_empty():
			# Очередь показа стоит, пока снимок не сделан: иначе бой успеет закончиться.
			_pending_frames -= 1
			client.queue.set_process(false)
			if _pending_frames <= 0:
				await _shot(_pending_shot)
				_pending_shot = ""
				client.queue.set_process(true)
			continue
		# Бои ботов между собой после снимка наблюдения и всё вне боя проматываются.
		var watching := stage.is_active() and (stage.seats.has(client.human_seat()) \
			or not taken.has("spectate"))
		if not watching:
			client.queue.skip()
		else:
			client.queue.speed = 3.0
		if game_over.visible:
			break
		# Все нужные снимки сделаны: партию можно не доигрывать.
		if wanted.keys().all(func(k: String) -> bool: return taken.has(k)) \
				and (not last or taken.has("panels") or OS.get_environment("SHOT_PANELS") == "0") and not OS.get_environment("SHOT_KINDS").is_empty():
			break
		if client.request.is_empty():
			continue
		var kind := String(client.request["decision"])
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			continue
		if wanted.has(kind) and not taken.has(kind):
			taken[kind] = true
			await _stage(kind, mode, map, client)
			await _frames(60)
			await _shot(wanted[kind])
		if kind == "place_order" and not taken.has("planet") and not stage.is_active():
			taken["planet"] = true
			await _planet_and_overview(game, map, hud, client)
		var targets := mode.targets()
		if targets.is_empty():
			continue
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		if kind == "execute_or_defer" and rng.randf() < 0.8:
			target = targets[0]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
		# Последнее действие хода ждёт кнопки «Применить»: первое такое при подготовке
		# поля и первое в приказе снимаются.
		var confirm := "56_setup_confirm" if kind.begins_with("setup_") else "57_order_confirm"
		if mode.is_confirming() and not taken.has(confirm) and OS.get_environment("SHOT_KINDS").is_empty():
			taken[confirm] = true
			await _frames(20)
			await _shot(confirm)
		# Посреди партии: своя панель с колодами, справочник, соперник, журнал.
		if last and int(client.view.get("round", 0)) >= 5 and not taken.has("panels") \
				and not stage.is_active() and kind == "place_order":
			taken["panels"] = true
			await _panels(hud, client)
	if last and game_over.visible:
		await _frames(30)
		await _shot("45_game_over")
	game.queue_free()
	await process_frame


func _panels(hud: Hud, client: GameClient) -> void:
	await _frames(30)
	hud.open_faction(client.human_seat(), FactionPanel.TAB_DECKS)
	await _frames(10)
	await _shot("40_player_decks")
	hud.open_faction(client.human_seat(), FactionPanel.TAB_REFERENCE)
	await _frames(10)
	await _shot("41_faction_reference")
	var other: int = (client.human_seat() + 1) % client.view["players"].size()
	hud.open_faction(other, FactionPanel.TAB_OVERVIEW)
	await _frames(10)
	await _shot("42_opponent_panel")
	hud.open_faction(other, FactionPanel.TAB_DECKS)
	await _frames(10)
	await _shot("43_opponent_decks")
	hud.faction_panel.visible = false
	await _frames(10)
	await _shot("44_map_and_log")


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
		"setup_orientation":
			mode.rotate(1)
		"setup_forces":
			for target: Dictionary in mode.targets():
				if target["type"] == "button" and (target["button"] as Button).toggle_mode:
					(target["button"] as Button).pressed.emit()
					break
		"setup_storm":
			# Граница под мышью загорается.
			for target: Dictionary in mode.targets():
				if target["type"] == "marker":
					map.hover_marker(String(target["id"]))
					break
		"buy_upgrades":
			# Выбрать боевое улучшение: в колоде подсвечиваются карты на замену.
			for target: Dictionary in mode.targets():
				var button := target.get("button") as Button
				if button != null and button.toggle_mode and not button.disabled:
					button.pressed.emit()
					break
		"move_storm":
			map.rig.overview()
			for target: Dictionary in mode.targets():
				if target["type"] == "marker":
					mode.pick(target)
					break


## Окошко мира под мышью и обзор поля с полосой игроков.
func _planet_and_overview(game: Node, map: SectorMap, hud: Hud, client: GameClient) -> void:
	map.rig.overview(true)
	await _frames(30)
	await _shot("71_overview_players")
	# Мир с отрядами: навести мышь и показать окошко.
	var best := -1
	var best_count := 0
	for area: Dictionary in client.shown_view["board"]["areas"]:
		if area["def"]["kind"] != "world":
			continue
		var count := 0
		for unit: Dictionary in client.shown_view["units"]:
			if int(unit["area"]) == int(area["id"]):
				count += 1
		for token: Dictionary in client.shown_view["objectives"]:
			if int(token["area"]) == int(area["id"]):
				count += 1
		if count > best_count:
			best = int(area["id"])
			best_count = count
	if best < 0:
		return
	map.rig.focus(map.area_center(best), 26.0, true)
	await _frames(20)
	var point := map.rig.camera.unproject_position(map.area_center(best) + Vector3(0, 1.0, 0))
	Input.warp_mouse(point)
	await _frames(2)
	map.target_hovered.emit({"type": "area", "id": best, "area": best})
	await _frames(10)
	await _shot("70_planet_tip")
	hud.show_planet(-1)
	map.rig.overview(true)
	await _frames(5)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	print("saved ", path)
