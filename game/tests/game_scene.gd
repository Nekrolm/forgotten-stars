extends SceneTree
## Экран партии без графики: партии целиком «щелчками» через режимы взаимодействия.
##
## «Игрок» ([ScenePlayer]) на каждом шаге выбирает случайную цель из тех, что режим сейчас
## предлагает: область, отряд, стопку, метку шторма, кубик, жетон подкрепления, бастион
## или кнопку полосы или руки карт — то же, что сделал бы щелчок мышью. Проверяется, что
## партии доходят до конца, каждое решение (планирование, приказы, бой, способности боевых
## карт) показал свой режим, а общая панель не открывалась ни разу; карта строит узлы для
## всех объектов; «Начать заново» возвращает фигуры к началу приказа; партия, сохранённая
## посреди боя, продолжается в бою: постановка и интерфейс боя на месте, тот же запрос;
## у каждой области есть плашка; бой на мире и бой в пустоте включают каждый свою музыку,
## после боя снова играет музыка карты.
## Запуск: godot --headless --path game --script res://tests/game_scene.gd

## Партии: настройки, зерно «игрока», пробовать ли «Начать заново» и «Отменить» (`undo`). Зёрна подобраны так,
## чтобы вместе партии дошли до всех решений из [constant COVERED] и форм вопросов карт
## из [constant SHAPES]; если правила или режимы изменятся и что-то пропадёт, тест скажет
## что — тогда нужно подобрать другие зёрна.
const GAMES := [
	{"config": {"seed": 3, "seats": ["human", "aggressive"]}, "rng": 22, "restart": false},
	{"config": {"seed": 14, "seats": ["aggressive", "human"]}, "rng": 99, "restart": false},
	{"config": {"seed": 9, "seats": ["aggressive", "human"]}, "rng": 66, "restart": false},
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 15, "restart": false},
	# С отменой шагов: «игрок» иногда берёт перемещение или покупку назад.
	{"config": {"seed": 19, "seats": ["human", "aggressive"]}, "rng": 136, "restart": false, "undo": true},
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 3, "restart": true},
	{"config": {"seed": 7, "seats": ["human", "aggressive"], "factions": ["clans", "remnant"]},
		"rng": 11, "restart": false},
	{"config": {"seed": 7, "seats": ["aggressive", "human"], "factions": ["clans", "remnant"]},
		"rng": 12, "restart": false},
	{"config": {"seed": 11, "seats": ["aggressive", "human"]}, "rng": 102, "restart": false},
	# На троих и на четверых по готовой раскладке и с полем, которое собирают игроки: подготовка
	# поля, лавка, замыслы, улучшения приказов, потеря запаса по чужому событию.
	{"config": {"seed": 3, "seats": ["random", "human", "aggressive"]}, "rng": 5,
		"restart": false, "rare": true},
	{"config": {"seed": 4, "seats": ["aggressive", "human", "aggressive"],
		"factions": ["wardens", "choir", "remnant"]}, "rng": 13, "restart": false},
	{"config": {"seed": 5, "seats": ["aggressive", "human", "aggressive", "random"],
		"factions": ["choir", "remnant", "clans", "wardens"]}, "rng": 16, "restart": false},
	{"config": {"seed": 8, "mode": "full", "seats": ["aggressive", "random", "human", "aggressive"],
		"factions": ["clans", "wardens", "remnant", "choir"]}, "rng": 7, "restart": false, "undo": true},
]
## Партия, которая сохраняется посреди боя и продолжается из сохранения.
const RESUME_GAME := {"config": {"seed": 11, "seats": ["human", "aggressive"]}, "rng": 102}
## Решения, которые партии теста должны показать через свои режимы.
const COVERED := [
	"place_order", "reveal_order", "execute_or_defer", "deploy_units", "deploy_structure",
	"move_ships", "move_ground_units", "choose_asset", "faction_ability", "destroy_excess",
	"choose_event_card", "move_storm", "resolve_event", "orbital_strike",
	"commit_reinforcements", "choose_combat_card", "assign_damage", "retreat", "card_ability",
	"buy_upgrades", "use_scheme", "use_order_upgrade",
	"setup_tile", "setup_cell", "setup_orientation", "setup_forces", "setup_objective", "setup_storm",
]
## Решения, которые проверяются на собранном вопросе (см. [method _check_rare_modes]).
const RARE := ["choose_player", "lose_asset", "destroy_for_upgrade"]
## Фракции, за которые человек должен сыграть хотя бы одну партию теста.
const FACTIONS := ["wardens", "choir", "remnant", "clans"]
## Решения боя, до которых человек должен дойти на обоих местах.
const BOTH_SEATS := ["choose_combat_card", "card_ability", "assign_damage"]
## Формы вопросов способностей боевых карт: выбор варианта, переворот и плата кубиком,
## привести в дрожь, поставить отряды, согласиться и отказаться.
const SHAPES := [
	"choose_alternative", "convert_die", "spend_die", "rout_unit", "place_units", "execute", "done",
]

var failures: Array[String] = []
var handled := {}
var kinds := {}
var shapes := {}
## Шаги подготовки поля, чей показ уже проверен ([method _check_setup]).
var setup_checks := {}
var restarts := 0
var undos := 0
var confirms := 0
var human_factions := {}
var player_counts := {}
## Петли боя, которые включались при открытии постановки боя (наземный бой, бой в пустоте).
var combat_music := {}
## Где карты лицом проверены ([member ScenePlayer.card_views]).
var card_views := {}


func _initialize() -> void:
	# Сторож: зависшая сцена не должна вешать проверки.
	create_timer(170.0).timeout.connect(func() -> void:
		printerr("FAIL: game scene test timed out")
		quit(1))
	Texts.ensure_loaded()
	var started := Time.get_ticks_msec()
	for game: Dictionary in GAMES:
		await _play(game)
	await _resume_in_combat()
	for kind: String in COVERED:
		if not kinds.has(kind):
			failures.append("no %s decision reached the human: pick other seeds" % kind)
	for kind: String in BOTH_SEATS:
		for seat in [0, 1]:
			if kinds.has(kind) and not kinds[kind].has(seat):
				failures.append("no %s decision reached the human on seat %d" % [kind, seat])
	for shape: String in SHAPES:
		if not shapes.has(shape):
			failures.append("no card ability asked %s: pick other seeds" % shape)
	for kind: String in handled:
		if handled[kind] == "panel" and not kind in ScenePlayer.PANEL_KINDS:
			failures.append("%s was shown by the fallback panel" % kind)
	for kind: String in RARE:
		if not handled.has(kind):
			failures.append("%s was never shown" % kind)
	for faction: String in FACTIONS:
		if not human_factions.has(faction):
			failures.append("no game has the human play %s" % faction)
	for count in [2, 3, 4]:
		if not player_counts.has(count):
			failures.append("no game for %d players" % count)
	if restarts == 0:
		failures.append("the order restart was never tried")
	if undos == 0:
		failures.append("undo was never tried")
	for kind: String in ["setup_tile", "setup_orientation", "setup_storm"]:
		if not setup_checks.has(kind):
			failures.append("the setup screen of %s was never checked" % kind)
	if confirms == 0:
		failures.append("no final step was confirmed with the apply button")
	for where: String in ["buy_upgrades", "move_storm", "use_scheme", "held_scheme"]:
		if not card_views.has(where):
			failures.append("card faces were never checked in %s: pick other seeds" % where)
	for track: String in [Sound.COMBAT_GROUND, Sound.COMBAT_VOID]:
		if not combat_music.has(track):
			failures.append("no combat played %s: pick other seeds" % track)
	for failure in failures.slice(0, 30):
		printerr("FAIL: ", failure)
	print("decisions by mode: ", handled)
	print("card ability shapes: ", shapes.keys())
	if failures.is_empty():
		print("game scene test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _new_game(config: Dictionary, save := "") -> Node:
	if save.is_empty():
		Launch.new_game(config)
	else:
		Launch.continue_game(save)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	return game


func _play(spec: Dictionary) -> void:
	var game := _new_game(spec["config"])
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	_watch_music(game)
	var player := ScenePlayer.new()
	player.try_restart = spec["restart"]
	player.try_undo = spec.get("undo", false)
	var checked := [false]
	var actions: int = await player.play(self, game, spec["rng"], func() -> bool:
		if not checked[0] and not client.request.is_empty():
			checked[0] = true
			_check_map(game.get_node("SectorMap"), client)
			var view := client.view
			human_factions[String(view["players"][int(view["viewer"])]["faction"])] = true
			player_counts[view["players"].size()] = true
			if spec.get("rare", false):
				_check_rare_modes(game, client)
		var kind := String(client.request.get("decision", ""))
		if kind.begins_with("setup_") and not setup_checks.has(kind) and game.current_mode != null \
				and game.current_mode.is_ready() and not game.current_mode.is_confirming():
			setup_checks[kind] = true
			_check_setup(kind, game, client)
		return false)
	if not (game.get_node("Hud").get_node("%GameOver") as Control).visible:
		failures.append("game %s did not finish (%d actions)" % [spec["config"], actions])
	_collect(player)
	print("game %s: %d actions" % [spec["config"]["seats"], actions])
	game.queue_free()
	await process_frame


## Музыка боя: при открытии боя играет петля по месту боя (на мире — наземная, в
## пустоте — космическая), после боя — снова карта.
func _watch_music(game: Node) -> void:
	var stage: CombatStage = game.get_node("CombatStage")
	var map: SectorMap = game.get_node("SectorMap")
	stage.opened.connect(func(kind: String) -> void:
		if kind != "combat":
			return
		var want := Sound.COMBAT_GROUND if map.is_world(stage.area) else Sound.COMBAT_VOID
		if Sound.current_music() != want:
			failures.append("combat in area %d plays %s, not %s" % [stage.area, Sound.current_music(), want])
		combat_music[want] = true)
	stage.closed.connect(func() -> void:
		if Sound.current_music() != "map":
			failures.append("after combat the music is %s, not map" % Sound.current_music()))


func _collect(player: ScenePlayer) -> void:
	failures.append_array(player.failures)
	restarts += player.restarts
	undos += player.undos
	confirms += player.confirms
	for kind: String in player.handled:
		handled[kind] = player.handled[kind]
	for kind: String in player.kinds:
		if not kinds.has(kind):
			kinds[kind] = []
		for seat: int in player.kinds[kind]:
			if not kinds[kind].has(seat):
				kinds[kind].append(seat)
	for shape: String in player.ability_shapes:
		shapes[shape] = true
	for where: String in player.card_views:
		card_views[where] = true


## Сохранить партию на выборе боевой карты, продолжить её из сохранения и доиграть.
func _resume_in_combat() -> void:
	var game := _new_game(RESUME_GAME["config"])
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	var player := ScenePlayer.new()
	player.try_restart = false
	player.save_at = "choose_combat_card"
	await player.play(self, game, RESUME_GAME["rng"], func() -> bool: return not player.saved.is_empty())
	game.queue_free()
	await process_frame
	if player.saved.is_empty():
		failures.append("the resume game reached no combat card choice")
		return
	var resumed := _new_game({}, player.saved)
	await process_frame
	var resumed_client: GameClient = resumed.get_node("GameClient")
	resumed_client.autosave = false
	resumed_client.bot_delay = 0.0
	for _i in 60:
		await process_frame
		resumed_client.queue.skip()
		if not resumed_client.request.is_empty():
			break
	var stage: CombatStage = resumed.get_node("CombatStage")
	var hud: Hud = resumed.get_node("Hud")
	if String(resumed_client.request.get("decision", "")) != player.saved_kind:
		failures.append("resumed at %s, saved at %s" % [resumed_client.request.get("decision"), player.saved_kind])
	if not stage.is_active() or stage.kind != "combat":
		failures.append("the resumed game does not show the combat stage")
	# Продолжение посреди боя: сразу арена, заставка и перелёт не повторяются.
	if stage.versus.is_playing() or stage.versus.visible or stage.is_intro():
		failures.append("the resumed game replays the intro of the combat")
	if not stage.is_arena_shown():
		failures.append("the resumed game does not show the combat arena")
	if not hud.combat_hud.is_open() or hud.combat_hud.hand_buttons().is_empty():
		failures.append("the resumed game does not show the combat interface with the hand")
	var mode: InteractionMode = resumed.current_mode
	if mode == null or mode.mode_name() != "combat":
		failures.append("the resumed combat decision has no combat mode")
	var rest := ScenePlayer.new()
	rest.try_restart = false
	var actions: int = await rest.play(self, resumed, 77)
	if not hud.get_node("%GameOver").visible:
		failures.append("the resumed game did not finish (%d actions)" % actions)
	if stage.is_active():
		failures.append("the combat stage stayed on after the game")
	_collect(rest)
	print("resumed game: %d actions" % actions)
	resumed.queue_free()
	await process_frame


## Решения, до которых партии теста доходят редко: выбор соперника, у которого отнять
## запас, потеря запаса, снос своего ради чужого улучшения приказа. Режим проверяется на
## вопросе, собранном из вида партии: вопрос показан своим режимом (не общей панелью),
## у каждого варианта есть цель для щелчка. Ответ не отправляется: после проверки режим
## снова показывает настоящий вопрос партии.
func _check_rare_modes(game: Node, client: GameClient) -> void:
	var view := client.view
	var human := int(view["viewer"])
	var others := []
	for seat in view["players"].size():
		if seat != human:
			others.append({"command": "choose_player", "player": seat})
	var assets := [{"command": "choose_asset", "kind": "materiel"},
		{"command": "choose_asset", "kind": "cache"}]
	var own := []
	var area := -1
	for unit: Dictionary in view["units"]:
		if int(unit["owner"]) == human and (area < 0 or int(unit["area"]) == area):
			area = int(unit["area"])
			own.append({"command": "destroy_unit", "unit": int(unit["id"])})
	var upgrade := String(client.content()["order_upgrades"][0]["id"])
	var requests := [
		{"decision": "choose_player", "seat": human, "options": others},
		{"decision": "lose_asset", "seat": human, "by": others[0]["player"], "options": assets},
		{"decision": "destroy_for_upgrade", "seat": human, "upgrade": upgrade, "area": area,
			"options": own},
	]
	var real := client.request
	for request: Dictionary in requests:
		var kind := String(request["decision"])
		game._on_decision_requested(request)
		var mode: InteractionMode = game.current_mode
		if mode == null or game.handled.get(kind) == "panel":
			failures.append("no mode shows %s" % kind)
			continue
		handled[kind] = mode.mode_name()
		# Полоса раскладывается отложенно: здесь — сразу, чтобы кнопки были видны.
		(game.get_node("Hud") as Hud).mode_bar.refit()
		var targets: Array = mode.targets()
		if targets.size() < request["options"].size():
			failures.append("%s offers %d targets for %d options" % [kind, targets.size(),
				request["options"].size()])
	game._on_decision_requested(real)


## Подготовка поля на экране: рука систем — рисунки с данными миров; предпросмотр системы —
## настоящие планеты и плашки с ресурсами над ними; у шторма метка под мышью меняет цвет.
func _check_setup(kind: String, game: Node, client: GameClient) -> void:
	var map: SectorMap = game.get_node("SectorMap")
	var bar := (game.get_node("Hud") as Hud).mode_bar.content()
	match kind:
		"setup_tile":
			var minis := bar.find_children("Side_*", "", true, false)
			if minis.is_empty():
				failures.append("the hand of systems shows no tile pictures")
			for mini: TileMini in minis:
				for key: String in TileMini.QUADRANTS:
					var cell := mini.quadrant(key)
					var def: Dictionary = mini.layout.get(key, {})
					if cell == null:
						failures.append("a tile picture has no quadrant %s" % key)
					elif def.get("kind", "") == "world" \
							and int(cell.get_meta("data")["capacity"]) != int(def["capacity"]):
						failures.append("a tile picture shows a wrong capacity")
					elif def.get("kind", "") != "world" and int(cell.get_meta("data")["capacity"]) <= 0:
						failures.append("a tile picture shows no capacity of the void")
		"setup_orientation":
			var preview := map.get_node_or_null("TilePreview")
			if preview == null:
				failures.append("the system has no preview on the map")
				return
			var worlds := 0
			for key: String in SectorMap.QUADRANT_OFFSETS:
				var plate := map.plates.preview_plate(key)
				if plate == null:
					failures.append("the preview of quadrant %s has no plate" % key)
					continue
				var part := preview.get_node("Quadrant_" + key)
				var data: Dictionary = plate.get_meta("data", {})
				if part.get_node_or_null("World") != null:
					worlds += 1
					if String(data.get("name", "")).is_empty() or int(data.get("capacity", 0)) <= 0:
						failures.append("the preview plate of a world has no name or capacity")
					if (part.get_node("World") as MeshInstance3D).material_override == null \
							and (part.get_node("World") as MeshInstance3D).get_active_material(0) == null:
						failures.append("the preview world has no surface")
				elif int(data.get("capacity", 0)) <= 0:
					failures.append("the preview plate of a void has no capacity")
			if worlds == 0:
				failures.append("the preview shows no worlds")
		"setup_storm":
			var keys := map.marker_keys()
			if keys.is_empty():
				failures.append("the storm placement shows no borders")
				return
			var key := String(keys[0])
			var rest := map.marker_color(key)
			map.hover_marker(key)
			if map.hovered_marker() != key or map.marker_color(key).is_equal_approx(rest):
				failures.append("the border under the cursor does not change colour")
			map.hover_marker("")
			if not map.marker_color(key).is_equal_approx(rest):
				failures.append("the border keeps the hover colour after the cursor left")


func _check_map(map: SectorMap, client: GameClient) -> void:
	var view := client.shown_view
	var systems: Array = view["board"]["systems"]
	for system: Dictionary in systems:
		if map.system_node(int(system["id"])) == null:
			failures.append("no node for system %d" % int(system["id"]))
	for area: Dictionary in view["board"]["areas"]:
		var node := map.area_node(int(area["id"]))
		if node == null:
			failures.append("no node for area %d" % int(area["id"]))
		elif map.plates.plate(int(area["id"])) == null:
			failures.append("area %d has no plate" % int(area["id"]))
	for unit: Dictionary in view["units"]:
		var node := map.unit_node(int(unit["id"]))
		if node == null:
			failures.append("no node for unit %d" % int(unit["id"]))
		elif node.get_node_or_null("Model") == null or node.get_node_or_null("Anchor_Top") == null:
			failures.append("unit %d lacks Model or Anchor_Top" % int(unit["id"]))
	for structure: Dictionary in view["structures"]:
		if map.structure_node(int(structure["id"])) == null:
			failures.append("no node for structure %d" % int(structure["id"]))
	var storms: Array = view["board"]["storms"]
	if map.get_node("Storms").get_child_count() != storms.size():
		failures.append("storm count differs from the view")
