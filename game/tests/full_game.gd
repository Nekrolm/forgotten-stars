extends SceneTree
## Партия целиком через мост и клиент без графики: «человек» отвечает случайным
## допустимым вариантом, пока партия не кончится.
##
## Проверяет, что партия доходит до итога, события текут, вид партии согласован
## с запросом, а у каждого запроса, варианта и события есть подпись без пропущенных ключей.
## Запуск: godot --headless --path game --script res://tests/full_game.gd

const MAX_STEPS := 20000

## Виды решений, которые партии теста должны показать человеку.
const COVERED := [
	"place_order", "reveal_order", "execute_or_defer", "deploy_units", "deploy_structure",
	"move_ships", "move_ground_units", "destroy_excess", "choose_combat_card", "card_ability",
	"assign_damage", "retreat", "commit_reinforcements", "choose_event_card", "move_storm",
	"resolve_event", "faction_ability", "choose_asset", "orbital_strike", "buy_upgrades",
	"use_scheme", "use_order_upgrade", "setup_tile", "setup_cell", "setup_orientation",
	"setup_forces", "setup_objective", "setup_storm",
]

var failures: Array[String] = []
## Сколько раз человеку пришёл запрос каждого вида, по всем партиям.
var decisions := {}


func _initialize() -> void:
	# Сторож: ошибка в скрипте обрывает тест, не вызвав quit; тогда выходим с ошибкой сами.
	create_timer(120.0).timeout.connect(func() -> void:
		printerr("FAIL: full game test did not finish")
		quit(1))
	var started := Time.get_ticks_msec()
	Texts.ensure_loaded()
	TranslationServer.set_locale("ru")
	# Зёрна подобраны так, чтобы «человек» попал в бой (выбор карты, способность карты,
	# отступление, урон, подкрепления), в орбитальный удар, в лавку стратегии, к замыслу
	# и к улучшению приказа. Если правила изменятся и решение пропадёт, тест скажет,
	# каких решений не было, — тогда нужно подобрать другие зёрна.
	_play({"seed": 15, "seats": ["human", "aggressive"]}, 11)
	_play({"seed": 4, "seats": ["aggressive", "human"]}, 2)
	_play({"seed": 21, "seats": ["aggressive", "human"]}, 2)
	# Новые фракции: по партии за каждую, соперник — тоже новая или первая фракция.
	_play({"seed": 5, "seats": ["human", "aggressive"], "factions": ["remnant", "clans"]}, 3)
	_play({"seed": 9, "seats": ["aggressive", "human"], "factions": ["wardens", "clans"]}, 5)
	_play({"seed": 12, "seats": ["human", "aggressive"], "factions": ["remnant", "choir"]}, 7)
	# Партии на троих и на четверых: готовая раскладка и поле, которое собирают игроки.
	_play({"seed": 3, "seats": ["random", "human", "aggressive"]}, 13)
	_play({"seed": 8, "mode": "full", "seats": ["aggressive", "random", "human", "aggressive"],
		"factions": ["clans", "wardens", "remnant", "choir"]}, 17)
	# По партии против каждого уровня сложности.
	_play({"seed": 2, "seats": ["human", "easy"]}, 19)
	_play({"seed": 6, "seats": ["normal", "human"]}, 23)
	_play({"seed": 10, "seats": ["human", "hard"], "factions": ["choir", "wardens"]}, 29)
	for kind in COVERED:
		if not decisions.has(kind):
			failures.append("no %s decision reached the human: pick other seeds" % kind)
	for failure in failures.slice(0, 30):
		printerr("FAIL: ", failure)
	print("decisions shown to the human: ", decisions)
	if failures.is_empty():
		print("full game test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _check_text(text: String, what: String) -> void:
	if text.is_empty() or text.contains("{") or text.contains("}"):
		failures.append("%s: bad text `%s`" % [what, text])
	for prefix in ["command.", "decision.", "log.", "unit.", "world.", "order.", "face.", "ui."]:
		if text.begins_with(prefix) or text.contains(" " + prefix):
			failures.append("%s: missing translation in `%s`" % [what, text])


func _play(config: Dictionary, rng_seed: int) -> void:
	var client := GameClient.new()
	client.autosave = false
	client.bot_delay = 0.0
	root.add_child(client)
	var rng := RandomNumberGenerator.new()
	rng.seed = rng_seed
	# Лямбды захватывают локальные переменные по значению, поэтому счётчики в словаре.
	var seen := {"events": 0, "finished": false, "result": {}}
	var answers := 0
	client.event_presented.connect(func(event: Dictionary, line: String, _d: float, _i: bool) -> void:
		seen["events"] += 1
		var kind := String(event.get("event", ""))
		if not line.is_empty():
			_check_text(line, "log line for " + kind)
		elif not kind in Labels.QUIET_EVENTS and not Texts.has("log." + kind):
			failures.append("no log line for event " + kind)
		var visibility: Dictionary = event["visibility"]
		if visibility["to"] != "public" and int(visibility["seat"]) != client.human_seat():
			failures.append("foreign private event reached the client: %s" % event)
	)
	client.game_over.connect(func(value: Dictionary) -> void:
		seen["finished"] = true
		seen["result"] = value
	)

	var error := client.start_new(config)
	if not error.is_empty():
		failures.append("start failed: " + error)
		return
	for _step in MAX_STEPS:
		client.queue.skip()
		client._process(1.0)
		if seen["finished"]:
			break
		if client.request.is_empty():
			continue
		var request := client.request
		var view := client.view
		if view.get("decision") != request:
			failures.append("view.decision differs from the request")
		decisions[request["decision"]] = decisions.get(request["decision"], 0) + 1
		var title := client.labels.decision_title(request)
		_check_text(title, "title of " + String(request["decision"]))
		var options: Array = request["options"]
		for option: Dictionary in options:
			_check_text(client.labels.option_label(option, request, view), "option %s" % option)
			client.labels.option_refs(option, request, view)
			client.labels.option_group(option)
		if not client.choose(rng.randi_range(0, options.size() - 1)):
			failures.append("choose was rejected")
			break
		answers += 1
		if failures.size() > 30:
			break

	var result: Dictionary = seen["result"]
	var events: int = seen["events"]
	if not seen["finished"]:
		failures.append("game %s did not finish (%d answers)" % [config, answers])
	elif result.is_empty() or result.get("winners", []).is_empty():
		failures.append("game over without a result")
	if answers < 10 or events < 50:
		failures.append("too little happened: %d answers, %d events" % [answers, events])
	var view := client.view
	if not view.get("finished", false):
		failures.append("final view is not finished")
	print("game %s: %d answers, %d events, round %d" % [
		config["seats"], answers, events, int(result.get("round", 0))])
	client.queue.free()
	client.free()
