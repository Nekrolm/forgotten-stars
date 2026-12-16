extends SceneTree
## Снимки сетевой игры (этап M7) для ручной проверки: форма «Создать стол», форма
## «Подключиться», лобби на четыре места (хозяин, два гостя, бот), экран партии с
## отметками присутствия и часами хода, окно переподключения. Всё в одном процессе на
## петле. В проверки не входит: нужна графика.
##
## Запуск без монитора (Linux):
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/net_shots.gd -- /tmp/m7-shots
## `SHOT_LOCALE` задаёт язык.

var out_dir := "/tmp/m7-shots"
var taken := {}


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	Settings.path = "user://shots_settings.cfg"
	Settings.reset()
	var locale := OS.get_environment("SHOT_LOCALE")
	if not locale.is_empty():
		TranslationServer.set_locale(locale)
	await _shots()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(Launch.NET_SAVE))
	print("shots: ", taken.keys())
	quit(0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	taken[name] = true
	print("saved ", path)


func _until(condition: Callable, seconds := 20.0) -> bool:
	var deadline := Time.get_ticks_msec() + int(seconds * 1000.0)
	while not condition.call():
		if Time.get_ticks_msec() > deadline:
			printerr("shots: timed out")
			return false
		await process_frame
	return true


func _guest(name: String, port: int) -> StarsNetClient:
	var client := StarsNetClient.new()
	client.open(JSON.stringify({"address": "127.0.0.1", "port": port, "name": name}))
	return client


func _shots() -> void:
	var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
	root.add_child(menu)
	await _frames(30)
	menu.show_page("net")
	var net: NetPanel = menu.net_panel()
	net.fill({"name": "Вега", "players": 4, "timer": 1, "port": 7777})
	net.open_tab("host")
	await _frames(10)
	await _shot("00_host_form")
	net.fill({"address": "192.168.1.20"})
	net.open_tab("join")
	await _frames(10)
	await _shot("01_join_form")

	net.open_tab("host")
	var options := net.host_options()
	menu.host_game(options)
	var lobby: LobbyPanel = menu.lobby_panel()
	if not await _until(func() -> bool: return lobby._own_seat() == 0):
		return
	var port := lobby.host.port()
	var guests: Array[StarsNetClient] = [_guest("Орион", port), _guest("Лира", port)]
	var guest_lobbies: Array[LobbyPanel] = []
	for client in guests:
		var panel := LobbyPanel.new()
		panel.visible = false
		root.add_child(panel)
		panel.open(client, null, {"address": "127.0.0.1", "port": port})
		guest_lobbies.append(panel)
	await _until(func() -> bool: return lobby.lobby.get("members", []).size() == 3)
	guest_lobbies[0].action({"action": "take_seat", "seat": 1})
	guest_lobbies[1].action({"action": "take_seat", "seat": 2})
	lobby.action({"action": "set_seat", "seat": 3, "occupant": {"kind": "bot", "bot": "normal"}})
	await _until(func() -> bool: return guest_lobbies[1]._own_seat() == 2 and guest_lobbies[0]._own_seat() == 1)
	guest_lobbies[0].action({"action": "set_faction", "faction": "clans"})
	guest_lobbies[0]._ready_button.button_pressed = true
	await _frames(30)
	await _shot("02_lobby_host")

	for panel in guest_lobbies:
		panel._ready_button.button_pressed = true
	lobby._ready_button.button_pressed = true
	await _until(func() -> bool: return lobby.lobby.get("blocker") == null)
	# Сцену партии снимок открывает сам, без перехода меню.
	lobby.game_started.disconnect(menu._on_network_started)
	var started := [false]
	lobby.game_started.connect(func() -> void: started[0] = true)
	lobby._start.pressed.emit()
	await _until(func() -> bool: return started[0])
	print("shots: game started")
	for panel in guest_lobbies:
		panel.release()
		panel.queue_free()
	var host := lobby.host
	var host_client := lobby.client
	lobby.release()
	menu.queue_free()

	Launch.network_game(host_client, host)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	var players: Array[GameClient] = []
	for client in guests:
		var player := GameClient.new()
		player.bot_delay = 0.0
		root.add_child(player)
		player.attach_remote(client)
		players.append(player)
	# Гости отвечают первым вариантом; второй гость позже уходит из-за стола.
	var answering := [true]
	var answer := func() -> void:
		while answering[0]:
			await process_frame
			for player in players:
				if is_instance_valid(player):
					player.queue.skip()
					if not player.request.is_empty():
						player.choose(0)
	answer.call()
	await create_timer(6.0).timeout
	guests[1].leave()
	await create_timer(2.0).timeout
	await _shot("03_game_presence_timer")

	var hud: Hud = game.get_node("Hud")
	# Обрыв связи: окно видно, пока клиент не вернётся (несколько кадров).
	answering[0] = false
	host_client.drop_connection()
	await _until(func() -> bool: return hud.net_overlay().visible, 10.0)
	await _shot("04_reconnect_overlay")
	await _until(func() -> bool: return not hud.net_overlay().visible, 10.0)
	# Хозяин закрыл стол: партия здесь окончена, кнопка в меню.
	host.stop()
	await _until(func() -> bool: return hud.net_overlay().visible, 10.0)
	await _frames(10)
	await _shot("05_table_closed")
	Launch.end_network()
