extends SceneTree
## Экран партии без графики: сцена загружается, карта строится по виду партии, панель
## решения показывает запрос, а ответы через панель двигают партию дальше.
## Запуск: godot --headless --path game --script res://tests/game_scene.gd

const ANSWERS := 40
const MAX_FRAMES := 6000

var failures: Array[String] = []


func _initialize() -> void:
	Texts.ensure_loaded()
	Launch.new_game({"seed": 4, "seats": ["human", "random"], "first_player": 1})
	var scene: PackedScene = load("res://scenes/game.tscn")
	var game := scene.instantiate()
	root.add_child(game)
	# Сторож: зависшая сцена не должна вешать проверки.
	create_timer(60.0).timeout.connect(func() -> void:
		printerr("FAIL: game scene test timed out")
		quit(1))
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	var map: SectorMap = game.get_node("SectorMap")
	var hud: Hud = game.get_node("Hud")
	var panel := hud.decision_panel

	var answers := 0
	for frame in MAX_FRAMES:
		await process_frame
		client.queue.skip()
		if not panel.visible:
			continue
		if answers == 0:
			_check_map(map, client)
			_check_panel(panel, client)
		# Ответ через кнопку панели, как это сделал бы игрок: последняя видимая кнопка.
		var buttons := panel.find_children("*", "Button", true, false).filter(
			func(button: Node) -> bool: return button.is_visible_in_tree() and button.text.find("▸") != 0 \
				and button.text.find("▾") != 0)
		if buttons.is_empty():
			failures.append("decision panel has no option buttons")
			break
		(buttons.back() as Button).pressed.emit()
		answers += 1
		if answers >= ANSWERS:
			break
	if answers < ANSWERS:
		failures.append("only %d answers through the panel" % answers)
	_check_map(map, client)

	game.queue_free()
	await process_frame
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("game scene test passed: %d answers through the panel" % answers)
	quit(1 if not failures.is_empty() else 0)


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


func _check_panel(panel: DecisionPanel, client: GameClient) -> void:
	var title := panel.get_node("%Title") as Label
	if title.text != client.labels.decision_title(client.request):
		failures.append("panel title differs from the request")
