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
	if OS.get_environment("SHOT_MENU") != "0":
		var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
		root.add_child(menu)
		await process_frame
		menu.get_node("%NewGameButton").pressed.emit()
		await _frames(20)
		await _shot("00_main_menu")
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
		elif kind == "combat_started" and not taken.has("start"):
			taken["start"] = true
			_pending_shot = "29_combat_start"
			_pending_frames = 18)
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
		if not stage.is_active():
			client.queue.skip()
		else:
			client.queue.speed = 3.0
		if game_over.visible:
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
	var other := 1 - client.human_seat()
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
		"move_storm":
			map.rig.overview()
			for target: Dictionary in mode.targets():
				if target["type"] == "marker":
					mode.pick(target)
					break


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	print("saved ", path)
