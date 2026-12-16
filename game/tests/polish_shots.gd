extends SceneTree
## Снимки читаемости карты для ручной проверки: плашки областей и легенда на обзоре
## (поле на четверых и на двоих, наибольшее отдаление, средний план), окошко мира с
## войсками и постройками и окошко пустоты с кораблями, своя панель, панель фракции
## (сводка и таблица отрядов), витрина развёртывания, шторм вблизи, наземный бой и бой
## в пустоте (с какой петлёй музыки); карты лицом в лавке, у замысла и у хода шторма,
## шторм между двумя системами вблизи. В проверки не входит: нужна графика.
##
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/polish_shots.gd -- /tmp/polish-shots
##
## `SHOT_PARTS` (через запятую: `map`, `panels`, `deploy`, `combat`, `cards`) ограничивает снимки,
## `SHOT_LOCALE` задаёт язык (к имени снимка добавляется `_<язык>`).

const MAP_GAME := {"seed": 5, "seats": ["aggressive", "human", "aggressive", "random"],
	"factions": ["choir", "remnant", "clans", "wardens"]}
const DUEL_GAME := {"seed": 2, "seats": ["human", "aggressive"]}
const COMBAT_GAMES := [
	{"config": {"seed": 5, "seats": ["aggressive", "human"]}, "rng": 38},
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 17},
	{"config": {"seed": 9, "seats": ["aggressive", "human"]}, "rng": 66},
	{"config": {"seed": 19, "seats": ["human", "aggressive"]}, "rng": 136},
]

var out_dir := "/tmp/polish-shots"
var parts: Array = ["map", "panels", "deploy", "combat", "cards"]
var taken := {}
var suffix := ""


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	var only := OS.get_environment("SHOT_PARTS")
	if not only.is_empty():
		parts = Array(only.split(","))
	var locale := OS.get_environment("SHOT_LOCALE")
	if not locale.is_empty():
		TranslationServer.set_locale(locale)
		suffix = "_" + locale
	create_timer(900.0).timeout.connect(func() -> void:
		printerr("shots: timed out, taken ", taken.keys())
		quit(1))
	if parts.has("map"):
		await _map_shots()
	if parts.has("panels"):
		await _panel_shots()
	if parts.has("deploy"):
		await _deploy_shot()
	if parts.has("combat"):
		for spec: Dictionary in COMBAT_GAMES:
			await _combat_shots(spec)
			if taken.has("40_combat_ground") and taken.has("41_combat_void"):
				break
	if parts.has("cards"):
		await _card_shots()
	print("shots: ", taken.keys())
	quit(0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s%s.png" % [out_dir, name, suffix]
	image.save_png(path)
	taken[name] = true
	print("saved ", path)


func _start(config: Dictionary) -> Node:
	Launch.new_game(config)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	return game


func _until_request(game: Node, kind: String, limit := 4000) -> void:
	var client: GameClient = game.get_node("GameClient")
	for _i in limit:
		await process_frame
		client.queue.skip()
		if String(client.request.get("decision", "")) == kind:
			return


func _hover(game: Node, area: int) -> void:
	var map: SectorMap = game.get_node("SectorMap")
	var point := map.rig.camera.unproject_position(map.area_center(area) + Vector3(0, 1.0, 0))
	Input.warp_mouse(point)
	await _frames(2)
	map.target_hovered.emit({"type": "area", "id": area, "area": area})
	await _frames(8)


func _map_shots() -> void:
	var game: Node = await _start(MAP_GAME)
	await _until_request(game, "place_order")
	var map: SectorMap = game.get_node("SectorMap")
	var client: GameClient = game.get_node("GameClient")
	var hud: Hud = game.get_node("Hud")
	map.rig.overview(true)
	await _frames(30)
	await _shot("01_map_overview_four_players")
	map.rig.focus(map.rig.overview_target, map.rig.max_distance, true)
	await _frames(20)
	await _shot("02_map_max_zoom_out")
	var world := _busiest(client.shown_view, true)
	map.rig.focus(map.area_center(world), 40.0, true)
	await _frames(20)
	await _shot("03_map_mid_zoom")
	map.rig.focus(map.area_center(world), 26.0, true)
	await _frames(20)
	await _hover(game, world)
	await _shot("04_planet_tip_troops_structures")
	var space := _busiest(client.shown_view, false)
	map.rig.focus(map.area_center(space), 26.0, true)
	await _frames(20)
	await _hover(game, space)
	await _shot("05_void_tip_ships")
	hud.show_planet(-1)
	# Шторм вблизи: модель, завеса позади и пульс свечения.
	var storms: Array = client.shown_view["board"].get("storms", [])
	if not storms.is_empty():
		var center := map.border_center(storms[0])
		map.rig.frame(center + Vector3(0, 1.5, 0), 16.0, 25.0, 30.0, true)
		await _frames(40)
		await _shot("06_storm_closeup")
	hud.legend.set_expanded(false)
	map.rig.overview(true)
	await _frames(10)
	await _shot("07_legend_collapsed")
	hud.legend.set_expanded(true)
	game.queue_free()
	await _frames(2)
	game = await _start(DUEL_GAME)
	await _until_request(game, "place_order")
	map = game.get_node("SectorMap")
	map.rig.overview(true)
	await _frames(30)
	await _shot("08_map_overview_two_players")
	game.queue_free()
	await _frames(2)


func _panel_shots() -> void:
	var game: Node = await _start(MAP_GAME)
	await _until_request(game, "place_order")
	var hud: Hud = game.get_node("Hud")
	var client: GameClient = game.get_node("GameClient")
	await _frames(10)
	hud.open_faction(client.human_seat(), FactionPanel.TAB_OVERVIEW)
	await _frames(10)
	await _shot("10_faction_sheet_overview")
	hud.faction_panel.visible = false
	hud.open_faction(client.human_seat(), FactionPanel.TAB_REFERENCE)
	await _frames(10)
	await _shot("11_faction_sheet_units")
	hud.faction_panel.visible = false
	hud.open_faction((client.human_seat() + 1) % 4, FactionPanel.TAB_REFERENCE)
	await _frames(10)
	await _shot("12_opponent_units")
	hud.faction_panel.visible = false
	game.queue_free()
	await _frames(2)


## Витрина развёртывания: партия идёт случайными щелчками, пока человеку не придёт покупка.
func _deploy_shot() -> void:
	for spec: Dictionary in COMBAT_GAMES:
		var game: Node = await _start(spec["config"])
		var client: GameClient = game.get_node("GameClient")
		var rng := RandomNumberGenerator.new()
		rng.seed = spec["rng"]
		for step in 20000:
			await process_frame
			client.queue.skip()
			if client.request.is_empty():
				continue
			var kind := String(client.request["decision"])
			var mode: InteractionMode = game.current_mode
			if mode == null or not mode.is_ready():
				continue
			if kind == "deploy_units":
				await _frames(20)
				await _shot("20_deploy_shop")
				break
			var targets := mode.targets()
			if targets.is_empty():
				continue
			var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
			if kind == "execute_or_defer":
				target = targets[0]
			if target["type"] == "button":
				(target["button"] as BaseButton).pressed.emit()
			else:
				mode.pick(target)
		game.queue_free()
		await _frames(2)
		if taken.has("20_deploy_shop"):
			return


func _combat_shots(spec: Dictionary) -> void:
	var game: Node = await _start(spec["config"])
	var client: GameClient = game.get_node("GameClient")
	var stage: CombatStage = game.get_node("CombatStage")
	var hud: Hud = game.get_node("Hud")
	var game_over := hud.get_node("%GameOver") as Control
	var rng := RandomNumberGenerator.new()
	rng.seed = spec["rng"]
	var waited := 0
	for step in 30000:
		await process_frame
		if game_over.visible:
			break
		if stage.is_active() and stage.is_arena_shown() and stage.arena != null and stage.kind == "combat":
			var name := "40_combat_ground" if stage.arena.on_world else "41_combat_void"
			if not taken.has(name):
				waited += 1
				if waited > 90:
					await _shot(name)
					print("%s music: %s" % [name, Sound.current_music()])
					waited = 0
		if taken.has("40_combat_ground") and taken.has("41_combat_void"):
			break
		if not stage.is_active():
			client.queue.skip()
		if client.request.is_empty():
			continue
		var kind := String(client.request["decision"])
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			continue
		var targets := mode.targets()
		if targets.is_empty():
			continue
		if stage.is_active() and waited > 0:
			continue
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		if kind == "execute_or_defer" and rng.randf() < 0.8:
			target = targets[0]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
	game.queue_free()
	await _frames(2)


## Область с наибольшим числом фигур: мир (с постройкой, если есть) или пустота.
func _busiest(view: Dictionary, world: bool) -> int:
	var best := -1
	var best_score := -1
	for area: Dictionary in view["board"]["areas"]:
		if (area["def"]["kind"] == "world") != world:
			continue
		var id := int(area["id"])
		var score := 0
		for unit: Dictionary in view["units"]:
			if int(unit["area"]) == id:
				score += 1
		for structure: Dictionary in view["structures"]:
			if int(structure["area"]) == id:
				score += 10
		if score > best_score:
			best = id
			best_score = score
	return best


## Карты лицом: лавка (колода и улучшения картами, выбранное улучшение подсвечивает карты
## на замену), замысел на руках (своя панель, наведение, панель фракции, окно применения),
## ход шторма рядом с взятой картой события и шторм между двумя системами вблизи. Партии
## идут щелчками через режимы ([ScenePlayer]); «игрок» останавливается, когда пора снимать.
const CARD_GAMES := [
	{"config": {"seed": 3, "seats": ["random", "human", "aggressive"]}, "rng": 5},
	{"config": {"seed": 4, "seats": ["aggressive", "human", "aggressive"],
		"factions": ["wardens", "choir", "remnant"]}, "rng": 13},
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 3},
	{"config": {"seed": 5, "seats": ["aggressive", "human", "aggressive", "random"],
		"factions": ["choir", "remnant", "clans", "wardens"]}, "rng": 16},
]
const CARD_SHOTS := {"buy_upgrades": "50_upgrade_deck_cards", "use_scheme": "51_held_scheme_prompt",
	"move_storm": "52_storm_decision_event_card"}


func _card_shots_done() -> bool:
	return CARD_SHOTS.values().all(func(name: String) -> bool: return taken.has(name)) \
		and taken.has("51_held_scheme_panel") and taken.has("53_storm_between_systems")


func _card_shots() -> void:
	for spec: Dictionary in CARD_GAMES:
		var game: Node = await _start(spec["config"])
		var client: GameClient = game.get_node("GameClient")
		var hud: Hud = game.get_node("Hud")
		var game_over := hud.get_node("%GameOver") as Control
		var player := ScenePlayer.new()
		player.try_restart = false
		var due := func() -> bool:
			if client.request.is_empty():
				return false
			var kind := String(client.request["decision"])
			if CARD_SHOTS.has(kind) and not taken.has(CARD_SHOTS[kind]):
				return true
			var own: Dictionary = client.view["players"][client.human_seat()]
			return own.get("scheme") != null and not taken.has("51_held_scheme_panel")
		for round_trip in 200:
			await player.play(self, game, int(spec["rng"]) + round_trip, due)
			if game_over.visible or _card_shots_done():
				break
			await _card_shot(game, client, hud)
		game.queue_free()
		await _frames(2)
		if _card_shots_done():
			return


func _card_shot(game: Node, client: GameClient, hud: Hud) -> void:
	var map: SectorMap = game.get_node("SectorMap")
	var mode: InteractionMode = game.current_mode
	var kind := String(client.request["decision"])
	await _frames(15)
	if CARD_SHOTS.has(kind) and not taken.has(CARD_SHOTS[kind]):
		if kind == "move_storm":
			map.rig.overview(true)
			await _frames(20)
		await _shot(CARD_SHOTS[kind])
		if kind == "buy_upgrades" and mode != null:
			# Выбрать боевое улучшение: карты колоды на замену в золотой рамке.
			for target: Dictionary in mode.targets():
				var button := target.get("button") as Button
				if button != null and button.toggle_mode and not button.disabled:
					button.pressed.emit()
					break
			await _frames(10)
			await _shot("50_upgrade_deck_cards_selected")
		if kind == "move_storm" and not taken.has("53_storm_between_systems"):
			await _storm_close(map, client)
		return
	var own: Dictionary = client.view["players"][client.human_seat()]
	if own.get("scheme") == null or taken.has("51_held_scheme_panel"):
		return
	await _shot("51_held_scheme_panel")
	var slot: Control = hud.find_child("SchemeSlot", true, false)
	if slot != null and slot.get_child_count() > 0:
		Input.warp_mouse((slot.get_child(0) as Control).get_global_rect().get_center())
		await _frames(50)
		await _shot("51_held_scheme_hover")
	Input.warp_mouse(Vector2(800, 120))
	await _frames(10)
	hud.open_faction(client.human_seat(), FactionPanel.TAB_OVERVIEW)
	await _frames(10)
	await _shot("51_held_scheme_faction_panel")
	hud.faction_panel.visible = false
	await _frames(2)


## Шторм вблизи между двумя системами: модель, своё движение и место на границе.
func _storm_close(map: SectorMap, client: GameClient) -> void:
	var storms: Array = client.shown_view["board"].get("storms", [])
	for storm: Dictionary in storms:
		# Шторм между двумя системами, а не на краю поля.
		var x := int(storm["x"])
		var y := int(storm["y"])
		var before := Vector2i(x - 1, y) if String(storm["line"]) == "vertical" else Vector2i(x, y - 1)
		if client.names.system_at(before.x, before.y) < 0 or client.names.system_at(x, y) < 0:
			continue
		var center := map.border_center(storm)
		var line := String(storm["line"])
		# Метки выбора шторма закрыли бы саму модель.
		map.clear_markers()
		map.rig.frame(center + Vector3(0, 1.0, 0), 20.0, 25.0 if line == "vertical" else 65.0, 28.0, true)
		await _frames(40)
		await _shot("53_storm_between_systems")
		return
