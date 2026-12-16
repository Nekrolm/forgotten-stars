extends SceneTree
## Сетевая партия в одном процессе: сервер хозяина (`StarsNetHost`) и два клиента
## (`StarsNetClient`) на петле. Лобби через панели лобби (хозяин садится сам, гость
## занимает место и выбирает фракцию, третье место — бот, готовность, «Начать»), затем
## партия до конца: хозяин играет щелчками через экран партии и режимы ([ScenePlayer]),
## гость — через `GameClient`. Посреди партии связь хозяина рвётся и восстанавливается:
## экран показывает окно переподключения и убирает его, гость видит, что хозяин отключался
## и вернулся. Клиенты получают только свои и общие события. Неверный пароль отклоняется.
## Запуск: godot --headless --path game --script res://tests/network.gd

var failures: Array[String] = []


func _initialize() -> void:
	create_timer(170.0).timeout.connect(func() -> void:
		printerr("FAIL: network test timed out")
		quit(1))
	Texts.ensure_loaded()
	TranslationServer.set_locale("ru")
	var started := Time.get_ticks_msec()
	await _network_game()
	for failure in failures.slice(0, 30):
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("network test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


## Ждать условия по кадрам, не дольше `seconds`.
func _until(condition: Callable, what: String, seconds := 20.0) -> bool:
	var deadline := Time.get_ticks_msec() + int(seconds * 1000.0)
	while not condition.call():
		if Time.get_ticks_msec() > deadline:
			failures.append("timed out waiting for " + what)
			return false
		await process_frame
		OS.delay_msec(1)
	return true


func _open(name: String, port: int, extra: Dictionary) -> StarsNetClient:
	var options := {"address": "127.0.0.1", "port": port, "name": name}
	options.merge(extra)
	var client := StarsNetClient.new()
	var answer: Dictionary = JSON.parse_string(client.open(JSON.stringify(options)))
	if not answer.get("ok", false):
		failures.append("open failed: %s" % answer)
	return client


func _check_event(event: Dictionary, seat: int, who: String) -> void:
	var visibility: Dictionary = event["visibility"]
	if visibility["to"] != "public" and int(visibility["seat"]) != seat:
		failures.append("%s got a foreign private event: %s" % [who, event])


func _network_game() -> void:
	var host := StarsNetHost.new()
	var server: Dictionary = JSON.parse_string(host.start(JSON.stringify({
		"room": {"players": 3, "seed": 11}, "port": 0, "bind": "127.0.0.1",
		"password": "pw", "bot_pace_ms": 0})))
	if not server.get("ok", false):
		failures.append("host failed: %s" % server)
		return
	var port := int(server["port"])
	var versions: Dictionary = JSON.parse_string(StarsNetHost.versions())
	if String(versions["core_version"]) != StarsCore.version():
		failures.append("versions disagree")

	# Неверный пароль: отказ с причиной.
	var wrong := _open("Wrong", port, {"password": "nope"})
	var reason := [""]
	await _until(func() -> bool:
		var polled: Dictionary = JSON.parse_string(wrong.poll())
		for notice: Dictionary in polled["notices"]:
			if notice["kind"] == "closed":
				reason[0] = String(notice.get("reason", ""))
		return not reason[0].is_empty(), "the wrong password to be rejected")
	if reason[0] != "password":
		failures.append("wrong password closed with %s" % reason[0])

	var host_client := _open("Host", port, {"password": "pw", "host_key": server["host_key"]})
	var guest_client := _open("Guest", port, {"password": "pw"})
	var host_lobby := LobbyPanel.new()
	var guest_lobby := LobbyPanel.new()
	root.add_child(host_lobby)
	root.add_child(guest_lobby)
	host_lobby.open(host_client, host, {})
	guest_lobby.open(guest_client, null, {"address": "127.0.0.1", "port": port})
	if not await _until(func() -> bool:
			return host_lobby._own_seat() == 0 and not guest_lobby.lobby.is_empty(),
			"the host to sit down"):
		return
	if not host_lobby.is_host() or guest_lobby.is_host():
		failures.append("host rights are wrong")
	guest_lobby.action({"action": "take_seat", "seat": 1})
	await _until(func() -> bool: return guest_lobby._own_seat() == 1, "the guest to sit down")
	guest_lobby.action({"action": "set_faction", "faction": "clans"})
	host_lobby.action({"action": "set_seat", "seat": 2, "occupant": {"kind": "bot", "bot": "easy"}})
	# Гость пробует занять место бота: отказ строкой состояния, без падения.
	guest_lobby.action({"action": "start"})
	await _until(func() -> bool:
		var seats: Array = host_lobby.lobby.get("seats", [])
		return seats.size() == 3 and seats[2]["kind"] == "bot" and seats[1].get("faction") == "clans" \
			and guest_lobby._status.visible, "seats and factions")
	if not host_lobby._start.disabled or host_lobby._start.tooltip_text.is_empty():
		failures.append("start should be disabled with a reason before everyone is ready")
	if guest_lobby._start.visible:
		failures.append("the guest sees the start button")
	if host_lobby._rows.get_node_or_null("Seat_1/Kick") == null:
		failures.append("the host cannot remove the guest")
	host_lobby._ready_button.button_pressed = true
	guest_lobby._ready_button.button_pressed = true
	await _until(func() -> bool: return host_lobby.lobby.get("blocker") == null, "everyone ready")
	if host_lobby._start.disabled:
		failures.append("start stays disabled")
	var begun := {"host": false, "guest": false}
	host_lobby.game_started.connect(func() -> void: begun["host"] = true)
	guest_lobby.game_started.connect(func() -> void: begun["guest"] = true)
	host_lobby._start.pressed.emit()
	if not await _until(func() -> bool: return begun["host"] and begun["guest"], "the game to start"):
		return
	host_lobby.release()
	guest_lobby.release()
	host_lobby.queue_free()
	guest_lobby.queue_free()

	# Партия: хозяин — экран партии, гость — клиент партии.
	Launch.network_game(host_client, host)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var host_game: GameClient = game.get_node("GameClient")
	var hud: Hud = game.get_node("Hud")
	if not host_game.remote or host_game.human_seat() != 0:
		failures.append("the host screen is not on its network seat")
	var guest := GameClient.new()
	guest.bot_delay = 0.0
	root.add_child(guest)
	guest.attach_remote(guest_client)
	var seen := {"host_lost": 0, "host_back": 0, "overlay": false, "guest_left": 0,
		"guest_returned": 0, "guest_over": false, "guest_answers": 0, "host_answers": 0}
	host_game.event_presented.connect(func(event: Dictionary, _l: String, _d: float, _i: bool) -> void:
		_check_event(event, 0, "host"))
	guest.event_presented.connect(func(event: Dictionary, _l: String, _d: float, _i: bool) -> void:
		_check_event(event, 1, "guest"))
	host_game.connection_changed.connect(func(state: String, _reason: String) -> void:
		if state == "lost":
			seen["host_lost"] += 1
			seen["overlay"] = hud.net_overlay().visible
		elif state == "back":
			seen["host_back"] += 1)
	guest.net_notice.connect(func(notice: Dictionary) -> void:
		var kind := String(notice.get("kind", ""))
		if kind == "left":
			seen["guest_left"] += 1
		elif kind == "returned":
			seen["guest_returned"] += 1)
	guest.game_over.connect(func(_result: Dictionary) -> void: seen["guest_over"] = true)
	host_game.decision_closed.connect(func() -> void: seen["host_answers"] += 1)
	_play_guest(guest, seen)
	var player := ScenePlayer.new()
	player.try_restart = true
	var actions: int = await player.play(self, game, 17, func() -> bool:
		OS.delay_msec(1)
		if seen["host_lost"] == 0 and seen["host_answers"] >= 15:
			host_client.drop_connection()
		if seen["host_lost"] > 0 and seen["host_back"] > 0 and hud.net_overlay().visible:
			failures.append("the reconnect overlay stayed after the return")
		return false)
	failures.append_array(player.failures)
	await _until(func() -> bool: return seen["guest_over"], "the guest to see the end", 30.0)
	if actions < 10:
		failures.append("the host made only %d actions" % actions)
	if seen["host_lost"] != 1 or seen["host_back"] != 1 or not seen["overlay"]:
		failures.append("host reconnect not shown: %s" % seen)
	if seen["guest_left"] < 1 or seen["guest_returned"] < 1:
		failures.append("the guest did not see the host leave and return: %s" % seen)
	if not host_game.view.get("finished", false) or not guest.view.get("finished", false):
		failures.append("the game did not finish on both sides")
	elif host_game.view["result"] != guest.view["result"]:
		failures.append("the two sides disagree on the result")
	var strip := hud.get_node("%Players") as HBoxContainer
	var guest_button := strip.get_node_or_null("Seat_1") as Button
	if guest_button == null or not guest_button.text.contains("●"):
		failures.append("no presence mark on the guest's seat")
	if (hud.get_node("Root").find_child("TimerLabel", true, false) as Label).visible:
		failures.append("the turn clock shows although timers are off")
	print("network game: host %d actions, guest %d answers" % [actions, seen["guest_answers"]])
	Launch.end_network()
	guest.queue_free()
	game.queue_free()
	await process_frame


## Гость отвечает случайным допустимым вариантом, пока партия не кончится.
func _play_guest(guest: GameClient, seen: Dictionary) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 23
	while not seen["guest_over"]:
		await process_frame
		if not is_instance_valid(guest):
			return
		guest.queue.skip()
		if guest.request.is_empty():
			continue
		var options: Array = guest.request["options"]
		if guest.choose(rng.randi_range(0, options.size() - 1)):
			seen["guest_answers"] += 1
