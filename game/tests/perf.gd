extends SceneTree
## Подтормаживания при игре (без графики): то, что раньше останавливало кадр, больше не
## повторяется.
##
## - Картинки карт фракций партии грузятся в фоне в начале партии и дальше берутся из памяти:
##   карточка, построенная второй раз, не читает файл заново, а двадцать карт руки строятся
##   с запасом быстрее бюджета.
## - Стопки приказов на карте не перестраиваются, если вид партии их не менял (раньше каждый
##   вид партии создавал жетоны и надписи заново, и видеокарта собирала их шейдеры снова).
## - Прогрев ([Warmup]) держит образцы всего, что появляется впервые посреди боя: каждый
##   отряд фракций партии обычным и дрогнувшим (полупрозрачным), кубик, жетоны граней,
##   вспышки, дым, надписи; через несколько кадров образцы спрятаны, но живы.
## - Ход бота «сложный» в бою (и вообще) занимает доли бюджета кадра: ответ бота на выбор
##   карты не держит кадр.
## Запуск: godot --headless --path game --script res://tests/perf.gd

const GAME := {"seed": 11, "seats": ["human", "hard", "hard"]}
## Бюджеты с большим запасом: проверка ловит возврат к прежней беде, а не мерит скорость.
const FACES_BUDGET_MS := 600.0
const BOT_BUDGET_MS := 250.0

var failures: Array[String] = []
var content: Dictionary = {}


func _initialize() -> void:
	create_timer(150.0).timeout.connect(func() -> void:
		printerr("FAIL: perf test timed out")
		quit(1))
	Texts.ensure_loaded()
	content = JSON.parse_string(StarsSession.content())
	Models.set_levels(content)
	CardFace.set_content(content)
	var started := Time.get_ticks_msec()
	await _card_pictures_are_cached()
	await _game_screen()
	_bots_answer_fast()
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("perf test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


## Картинки карт: фоновая загрузка, затем из памяти; карточки строятся быстро.
func _card_pictures_are_cached() -> void:
	var ids: Array = Warmup.card_ids(content, ["wardens"])
	if ids.is_empty():
		failures.append("no cards for wardens")
		return
	CardArt.preload_cards(ids)
	for _i in 600:
		if ids.all(func(id: String) -> bool: return CardArt.is_ready(id) or CardArt.texture_for(id) == null):
			break
		await process_frame
	for id: String in ids:
		if not CardArt.is_ready(id) and CardArt.texture_for(id) != null:
			failures.append("card picture %s is not loaded after preload" % id)
	var first := CardArt.texture_for(String(ids[0]))
	if first == null:
		failures.append("card %s has no picture" % ids[0])
	elif CardArt.texture_for(String(ids[0])) != first:
		failures.append("card picture %s is loaded again instead of taken from memory" % ids[0])
	var combat: Array = []
	for item: Dictionary in content["combat_cards"]:
		if String(item["faction"]) == "wardens":
			combat.append(String(item["id"]))
	var hand := Control.new()
	root.add_child(hand)
	var at := Time.get_ticks_usec()
	for index in 20:
		hand.add_child(CardFace.of("combat", String(combat[index % combat.size()]), CardFace.Layout.HAND))
	var ms := (Time.get_ticks_usec() - at) / 1000.0
	if ms > FACES_BUDGET_MS:
		failures.append("20 card faces took %.0f ms (budget %.0f)" % [ms, FACES_BUDGET_MS])
	hand.free()
	await process_frame


## Экран партии: прогрев с образцами и стопки приказов без лишних перестроек.
func _game_screen() -> void:
	Warmup.force = true
	Launch.new_game(GAME)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	Warmup.force = false
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	var warmup: Warmup = game.get("warmup")
	if warmup == null or warmup.samples().is_empty():
		failures.append("the game screen did not warm up")
	else:
		await _check_warmup(warmup, client)
	# Дойти до планирования: на поле стоят стопки приказов.
	var map: SectorMap = game.get_node("SectorMap")
	for _i in 3000:
		await process_frame
		client.queue.skip()
		if client.request.is_empty():
			continue
		if not (client.shown_view.get("order_stacks", []) as Array).is_empty():
			break
		client.choose(0)
	var stacks: Array = client.shown_view.get("order_stacks", [])
	if stacks.is_empty():
		failures.append("no order stack on the map to check")
	else:
		var system := int(stacks[0]["system"])
		var before := _token_ids(map, system)
		map.show_view(client.shown_view, true)
		map.show_view(client.shown_view.duplicate(true), true)
		if _token_ids(map, system) != before or before.is_empty():
			failures.append("order stacks are rebuilt for an unchanged view")
	game.queue_free()
	await process_frame


func _token_ids(map: SectorMap, system: int) -> Array:
	var ids: Array = []
	for token in map.system_node(system).get_node("Orders").get_children():
		ids.append(token.get_instance_id())
	return ids


func _check_warmup(warmup: Warmup, client: GameClient) -> void:
	var routed := 0
	var units := 0
	var labels := 0
	var chips := 0
	for sample: Node3D in warmup.samples():
		match String(sample.get_meta("sample", "")):
			"label":
				labels += 1
			"chip":
				chips += 1
			"unit":
				units += 1
			"routed":
				units += 1
				var meshes := sample.find_children("*", "MeshInstance3D", true, false)
				if not meshes.is_empty() and (meshes[0] as GeometryInstance3D).transparency > 0.0:
					routed += 1
	var expected := 0
	for player: Dictionary in client.view["players"]:
		for faction: Dictionary in content["factions"]:
			if faction["id"] == player["faction"]:
				expected += (faction["unit"] as Array).size()
	if units != expected * 2 or routed != expected:
		failures.append("warm-up has %d unit samples (%d routed), expected %d and %d" % [units, routed,
			expected * 2, expected])
	if labels == 0:
		failures.append("warm-up has no 3D label")
	if chips != FaceIcon.COLORS.size():
		failures.append("warm-up has %d combat token samples, not %d" % [chips, FaceIcon.COLORS.size()])
	await _frames(Warmup.FRAMES + 2)
	if warmup.is_warming():
		failures.append("warm-up samples are still drawn after %d frames" % Warmup.FRAMES)
	for sample: Node3D in warmup.samples():
		if sample.visible or not sample.is_inside_tree():
			failures.append("warm-up sample %s is not hidden and kept" % sample.name)
			break


## Ходы ботов «сложный»: каждый в пределах бюджета (человек отвечает первым вариантом).
func _bots_answer_fast() -> void:
	var session := StarsSession.new()
	var answer: Dictionary = JSON.parse_string(session.start(JSON.stringify(GAME)))
	if not answer.get("ok", false):
		failures.append("bot game did not start: %s" % answer)
		return
	var worst := 0.0
	var steps := 0
	for _i in 4000:
		var status: Dictionary = JSON.parse_string(session.status())
		if status["finished"]:
			break
		if status["bot_to_move"]:
			var at := Time.get_ticks_usec()
			session.step_bot()
			worst = maxf(worst, (Time.get_ticks_usec() - at) / 1000.0)
			steps += 1
		elif status["human_to_move"]:
			session.submit_option(0)
	if steps < 100:
		failures.append("only %d bot steps were measured" % steps)
	if worst > BOT_BUDGET_MS:
		failures.append("the slowest bot step took %.0f ms (budget %.0f)" % [worst, BOT_BUDGET_MS])
	print("bot steps: %d, slowest %.1f ms" % [steps, worst])
