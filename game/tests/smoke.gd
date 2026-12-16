extends SceneTree
## Дымовой тест: расширение на Rust загружено и ядро отвечает.
## Запуск: godot --headless --path game --script res://tests/smoke.gd


func _init() -> void:
	var failures: Array[String] = []

	if not ClassDB.class_exists("StarsCore"):
		failures.append("class StarsCore is not registered: the Rust extension did not load")
	else:
		var version: String = StarsCore.version()
		if version.is_empty():
			failures.append("StarsCore.version() returned an empty string")

		var first: String = StarsCore.roll_dice(42, 5)
		var faces: Variant = JSON.parse_string(first)
		if typeof(faces) != TYPE_ARRAY or faces.size() != 5:
			failures.append("roll_dice(42, 5) returned %s" % first)
		if StarsCore.roll_dice(42, 5) != first:
			failures.append("roll_dice is not deterministic for the same seed")

		var capped: Variant = JSON.parse_string(StarsCore.roll_dice(1, 20))
		if typeof(capped) != TYPE_ARRAY or capped.size() != 8:
			failures.append("roll_dice must cap at 8 dice")

		for path in ["res://scenes/main_menu.tscn", "res://scenes/game.tscn"]:
			var scene: PackedScene = load(path)
			var node: Node = scene.instantiate() if scene != null else null
			if node == null:
				failures.append("%s failed to load" % path)
			else:
				node.free()

		if not ClassDB.class_exists("StarsSession"):
			failures.append("class StarsSession is not registered")
		else:
			var locales: Variant = JSON.parse_string(StarsSession.locales())
			if typeof(locales) != TYPE_ARRAY or not locales.has("ru") or not locales.has("en"):
				failures.append("StarsSession.locales() returned %s" % locales)
			var texts: Variant = JSON.parse_string(StarsSession.texts("ru"))
			if typeof(texts) != TYPE_DICTIONARY or not texts.has("ui.new_game"):
				failures.append("StarsSession.texts(ru) lacks ui.new_game")

	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("smoke test passed")
	quit(1 if not failures.is_empty() else 0)
