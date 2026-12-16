extends SceneTree
## Экран партии без графики: партии целиком «щелчками» через режимы взаимодействия.
##
## «Игрок» на каждом шаге выбирает случайную цель из тех, что режим сейчас предлагает
## (`InteractionMode.targets`): область, отряд, стопку, метку шторма или кнопку полосы —
## то же, что сделал бы щелчок мышью. Решения боя пока идут через общую панель: в ней
## нажимается случайная кнопка. Проверяется, что партии доходят до конца, каждое решение
## планирования и операций показал свой режим, а не панель, карта строит узлы для всех
## объектов, а «Начать заново» возвращает фигуры к началу приказа.
## Запуск: godot --headless --path game --script res://tests/game_scene.gd

## Партии: настройки и зерно «игрока». Зёрна подобраны так, чтобы вместе партии дошли
## до всех решений из [constant COVERED]; если правила или режимы изменятся и какое-то
## решение пропадёт, тест скажет какое — тогда нужно подобрать другие зёрна.
const GAMES := [
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 3},
	{"config": {"seed": 3, "seats": ["aggressive", "human"]}, "rng": 5},
	{"config": {"seed": 6, "seats": ["aggressive", "human"]}, "rng": 11},
]
const MAX_FRAMES := 40000
## Сколько кадров подряд режим может не предлагать целей, пока ждёт ответа ядра.
const MAX_IDLE := 200
## Решения, которые партии теста должны показать через свои режимы.
const COVERED := [
	"place_order", "reveal_order", "execute_or_defer", "deploy_units", "deploy_structure",
	"move_ships", "move_ground_units", "choose_asset", "faction_ability", "destroy_excess",
	"choose_event_card", "move_storm", "resolve_event", "orbital_strike",
]
const STEP_KINDS := ["move_ships", "move_ground_units", "deploy_units", "deploy_structure"]

var failures: Array[String] = []
var handled := {}
var restarts := 0


func _initialize() -> void:
	# Сторож: зависшая сцена не должна вешать проверки.
	create_timer(150.0).timeout.connect(func() -> void:
		printerr("FAIL: game scene test timed out")
		quit(1))
	Texts.ensure_loaded()
	var started := Time.get_ticks_msec()
	for game: Dictionary in GAMES:
		await _play(game["config"], game["rng"])
	var dedicated: Array = []
	for kind: String in handled:
		if handled[kind] != "panel":
			dedicated.append(kind)
	for kind: String in COVERED:
		if not handled.has(kind):
			failures.append("no %s decision reached the human: pick other seeds" % kind)
	if restarts == 0:
		failures.append("the order restart was never tried")
	for failure in failures.slice(0, 30):
		printerr("FAIL: ", failure)
	print("decisions by mode: ", handled)
	if failures.is_empty():
		print("game scene test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _play(config: Dictionary, rng_seed: int) -> void:
	Launch.new_game(config)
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
	rng.seed = rng_seed
	var registry: ModeRegistry = game.modes

	var actions := 0
	var idle := 0
	var checked_map := false
	var order_start_units := ""
	var restart_pending := ""
	var last_request := {}
	for frame in MAX_FRAMES:
		await process_frame
		client.queue.skip()
		if game_over.visible:
			break
		if client.request.is_empty():
			continue
		if not checked_map:
			checked_map = true
			_check_map(map, client)
		var request := client.request
		var kind := String(request["decision"])
		if request != last_request:
			last_request = request
			# Начало приказа: здесь фигуры стоят так, как вернёт «Начать заново».
			if kind in STEP_KINDS and not client.can_restart_order:
				order_start_units = _units_key(client.view)
			if not restart_pending.is_empty():
				if _units_key(client.view) != restart_pending:
					failures.append("restart did not return the pieces to the start of the order")
				restart_pending = ""
		if panel.visible:
			if registry.mode_for(kind) != null:
				failures.append("panel shown for %s, which has its own mode" % kind)
			var buttons := panel.find_children("*", "Button", true, false).filter(
				func(button: Node) -> bool: return button.is_visible_in_tree() \
					and button.text.find("▸") != 0 and button.text.find("▾") != 0)
			if buttons.is_empty():
				failures.append("decision panel has no option buttons")
				break
			(buttons[rng.randi_range(0, buttons.size() - 1)] as Button).pressed.emit()
			actions += 1
			continue
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			idle += 1
			if idle > MAX_IDLE:
				failures.append("no mode answers %s" % kind)
				break
			continue
		if not hud.mode_bar.visible:
			failures.append("mode bar hidden for %s" % kind)
		# Один раз за партию: отменить сделанное в приказе.
		if client.can_restart_order and restarts < GAMES.size() and rng.randf() < 0.5:
			var restart := _restart_button(hud)
			if restart == null:
				failures.append("restart is allowed but has no button in %s" % kind)
			else:
				restarts += 1
				restart_pending = order_start_units
				restart.pressed.emit()
				continue
		var targets := mode.targets()
		if targets.is_empty():
			idle += 1
			if idle > MAX_IDLE:
				failures.append("mode %s offers nothing for %s" % [mode.mode_name(), kind])
				break
			continue
		idle = 0
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		# Приказы чаще исполняются, чем откладываются: так партия доходит до большего
		# числа решений.
		if kind == "execute_or_defer" and rng.randf() < 0.8:
			target = targets[0]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
		actions += 1
		if failures.size() > 20:
			break
	if not game_over.visible:
		failures.append("game %s did not finish (%d actions)" % [config, actions])
	for kind: String in game.handled:
		handled[kind] = game.handled[kind]
	print("game %s: %d actions" % [config["seats"], actions])
	game.queue_free()
	await process_frame


func _restart_button(hud: Hud) -> Button:
	for button: Button in hud.mode_bar.actions():
		if button.get_meta("restart", false) and not button.disabled:
			return button
	return null


## Положение фигур для сравнения: номер, вид и область каждого отряда.
func _units_key(view: Dictionary) -> String:
	var parts: Array[String] = []
	for unit: Dictionary in view["units"]:
		parts.append("%d:%s:%d" % [int(unit["id"]), unit["kind"], int(unit["area"])])
	parts.sort()
	return ",".join(parts)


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
		elif area["def"]["kind"] == "world" and node.get_node_or_null("Summary") == null:
			failures.append("world %d has no summary" % int(area["id"]))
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
