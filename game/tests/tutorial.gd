extends SceneTree
## Обучение без графики.
##
## 1. Обучающая партия от начала до конца, игрок каждый раз берёт совет ядра: подсказки
##    приходят по порядку и покрывают планирование, стопку, все четыре приказа, бой (карта,
##    урон), обновление (событие, шторм) и победу; в конце обучение отмечено пройденным.
## 2. Обучающая партия, где игрок совет не слушает (случайные щелчки [ScenePlayer]):
##    партия доходит до конца, подсказки приходят к месту, ошибок нет.
## 3. Пропуск: кнопка на подсказке выключает обучение, партия идёт дальше без подсказок.
## 4. Пройденное помнится в файле; подсказки первой партии в обычной игре показываются
##    только один раз и только отмеченные для обычной игры.
## У каждой подсказки есть текст на обоих языках и существующий раздел справочника.
## Запуск: godot --headless --path game --script res://tests/tutorial.gd

## Подсказки, которые обязана показать партия по советам.
const REQUIRED := ["welcome", "planning", "stack", "reveal", "execute", "advance", "deploy",
	"dominate", "strategize", "combat", "card", "damage", "refresh", "event_card", "storm",
	"victory", "done"]

var failures: Array[String] = []


func _initialize() -> void:
	create_timer(170.0).timeout.connect(func() -> void:
		printerr("FAIL: tutorial test timed out")
		quit(1))
	Texts.ensure_loaded()
	Tutorial.path = "user://test_tutorial.cfg"
	Settings.path = "user://test_tutorial_settings.cfg"
	_remove(Tutorial.path)
	_remove(Settings.path)
	Settings.load_settings()
	var started := Time.get_ticks_msec()
	_check_table()
	await _follow_suggestions()
	print("_follow_suggestions: %d ms" % (Time.get_ticks_msec() - started))
	await _ignore_suggestions()
	print("_ignore_suggestions: %d ms" % (Time.get_ticks_msec() - started))
	await _skip()
	print("_skip: %d ms" % (Time.get_ticks_msec() - started))
	await _first_game_hints()
	print("_first_game_hints: %d ms" % (Time.get_ticks_msec() - started))
	_remove(Tutorial.path)
	_remove(Settings.path)
	for failure in failures.slice(0, 30):
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("tutorial test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _remove(path: String) -> void:
	if FileAccess.file_exists(path):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(path))


func _check_table() -> void:
	var ids := []
	for entry: Dictionary in Tutorial.HINTS:
		var id := String(entry["id"])
		ids.append(id)
		if not String(entry["ref"]) in RulesReference.SECTIONS:
			failures.append("hint %s links to a missing reference section" % id)
		for locale: String in ["en", "ru"]:
			TranslationServer.set_locale(locale)
			if not Texts.has("tutorial." + id):
				failures.append("hint %s has no %s text" % [id, locale])
			elif Texts.text("tutorial." + id).length() > 170:
				failures.append("hint %s is too long in %s" % [id, locale])
		if entry.has("after") and not ids.has(entry["after"]):
			failures.append("hint %s waits for a later hint" % id)
	TranslationServer.set_locale("en")
	for id: String in REQUIRED:
		if not ids.has(id):
			failures.append("required hint %s is not in the table" % id)


func _new_game(tutorial: bool) -> Node:
	if tutorial:
		Tutorial.restart()
		Tutorial.set_in_progress(true)
		Launch.tutorial_game()
	else:
		Launch.new_game({"seed": 3, "seats": ["human", "easy"]})
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	return game


## Экран партии готов (первый `_ready` в `_initialize` приходит только с первым кадром).
func _ready_game(game: Node) -> void:
	await process_frame
	(game.get("tutor") as Tutor).min_show = 0.0
	(game.get_node("GameClient") as GameClient).bot_delay = 0.0


## Партия по советам ядра до конца.
func _follow_suggestions() -> void:
	var game := _new_game(true)
	await _ready_game(game)
	var client: GameClient = game.get_node("GameClient")
	var tutor: Tutor = game.get("tutor")
	var game_over := game.get_node("Hud").get_node("%GameOver") as Control
	if tutor.scope != "tutorial":
		failures.append("the tutorial game has no tutor")
	var answered := {}
	var bubbles := 0
	var without := 0
	for frame in 40000:
		await process_frame
		client.queue.skip()
		if tutor.get_node("Bubble").visible:
			bubbles += 1
		if game_over.visible:
			break
		if client.request.is_empty() or answered.get("request") == client.request:
			continue
		answered["request"] = client.request
		# Решение боя показывается на арене, даже если перед ним было окно замысла.
		var stage: CombatStage = game.get("stage")
		if String(client.request["decision"]) == "choose_combat_card" and stage.kind == "combat" \
				and (stage.is_map_open() or not stage.is_arena_shown()):
			failures.append("a combat card is chosen with the map instead of the arena")
		var index := tutor.suggested
		if index < 0:
			without += 1
			index = 0
		game.call("_choose", index)
	if not game_over.visible:
		failures.append("the tutorial game following suggestions did not finish")
	if without > 0:
		failures.append("%d decisions had no suggestion" % without)
	for id: String in REQUIRED:
		if not tutor.history.has(id):
			failures.append("following suggestions never showed hint %s" % id)
	if tutor.history.size() != _unique(tutor.history).size():
		failures.append("a hint was shown twice: %s" % [tutor.history])
	if bubbles == 0:
		failures.append("the hint bubble was never visible")
	if not Tutorial.is_completed() or Tutorial.is_in_progress():
		failures.append("a finished tutorial is not remembered as completed")
	print("tutorial hints: ", tutor.history)
	game.queue_free()
	await process_frame


func _unique(list: Array) -> Array:
	var result := []
	for item: Variant in list:
		if not result.has(item):
			result.append(item)
	return result


## Партия, где совет не слушают: подсказки приходят по виду решения и фазе.
func _ignore_suggestions() -> void:
	var game := _new_game(true)
	await _ready_game(game)
	var tutor: Tutor = game.get("tutor")
	var player := ScenePlayer.new()
	player.try_restart = false
	await player.play(self, game, 21)
	failures.append_array(player.failures)
	if not (game.get_node("Hud").get_node("%GameOver") as Control).visible:
		failures.append("the tutorial game ignoring suggestions did not finish")
	for id: String in ["welcome", "planning", "reveal", "refresh", "done"]:
		if not tutor.history.has(id):
			failures.append("ignoring suggestions never showed hint %s" % id)
	print("hints when ignoring suggestions: ", tutor.history)
	game.queue_free()
	await process_frame


## Пропуск: первая же подсказка, кнопка «Пропустить обучение».
func _skip() -> void:
	var game := _new_game(true)
	await _ready_game(game)
	var client: GameClient = game.get_node("GameClient")
	var tutor: Tutor = game.get("tutor")
	for _i in 20:
		await process_frame
		client.queue.skip()
		if tutor.get_node("Bubble").visible:
			break
	var skip := tutor.find_child("SkipButton", true, false) as Button
	if not tutor.get_node("Bubble").visible or skip == null or not skip.visible:
		failures.append("no skip button on the first hint")
		game.queue_free()
		await process_frame
		return
	skip.pressed.emit()
	if tutor.is_active() or tutor.get_node("Bubble").visible:
		failures.append("skipping leaves the tutor active")
	if not Tutorial.is_completed():
		failures.append("a skipped tutorial is offered again")
	var shown := tutor.history.size()
	var answered := {}
	for _i in 400:
		await process_frame
		client.queue.skip()
		if not client.request.is_empty() and answered.get("request") != client.request:
			answered["request"] = client.request
			game.call("_choose", 0)
	if tutor.history.size() != shown or tutor.suggested >= 0:
		failures.append("hints or suggestions continue after skipping")
	# Пройденное помнится и в новом чтении файла.
	var config := ConfigFile.new()
	config.load(Tutorial.path)
	if not bool(config.get_value("tutorial", "completed", false)):
		failures.append("completion is not stored in the file")
	game.queue_free()
	await process_frame


## Подсказки первой партии в обычной игре: только отмеченные, без совета, один раз.
func _first_game_hints() -> void:
	Tutorial.reset_hints()
	for run in 2:
		# Первая доигранная партия выключает подсказки; второй прогон включает их снова,
		# чтобы проверить, что показанные не повторяются.
		Settings.set_value("interface", "hints", true)
		var game := _new_game(false)
		await _ready_game(game)
		var client: GameClient = game.get_node("GameClient")
		var tutor: Tutor = game.get("tutor")
		if tutor.scope != "hints":
			failures.append("a normal game with hints on has no first-game tutor")
		var answered := {}
		for _i in 600:
			await process_frame
			client.queue.skip()
			if tutor.suggested >= 0:
				failures.append("a normal game shows a suggestion")
				break
			if not client.request.is_empty() and answered.get("request") != client.request:
				answered["request"] = client.request
				game.call("_choose", 0)
		for id: String in tutor.history:
			if not Tutorial.hint(id).get("context", false):
				failures.append("hint %s is tutorial-only but showed in a normal game" % id)
		if run == 0 and tutor.history.is_empty():
			failures.append("the first normal game showed no hints")
		if run == 1 and not tutor.history.is_empty():
			failures.append("first-game hints repeat: %s" % [tutor.history])
		game.queue_free()
		await process_frame
