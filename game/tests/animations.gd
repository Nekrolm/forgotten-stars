extends SceneTree
## Подача: анимации событий, звук, настройки, меню и справочник — без графики.
##
## - Таблица показа ([EventSteps]) полна: в ней каждый вид события, который может прислать
##   ядро (`StarsSession.content()["event_kinds"]`), и ничего лишнего; у каждого шага есть
##   метод [MapAnimator]; каждый звук таблицы и музыка находятся по соглашению о путях.
## - Партии идут с включёнными анимациями в темпе очереди (быстро), пропуск приходится на
##   случайные моменты; после каждого пропуска картина совпадает с видом партии: временных
##   узлов нет, фигуры не придержаны, стоят в своих областях, жетонов в стопках и штормов
##   столько, сколько в виде.
## - Настройки сохраняются в файл, читаются обратно и применяются.
## - Главное меню, настройки, справочник правил и меню партии открываются.
## Запуск: godot --headless --path game --script res://tests/animations.gd

const GAMES := [
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 17},
	{"config": {"seed": 8, "mode": "full", "seats": ["aggressive", "random", "human"],
		"factions": ["clans", "wardens", "remnant"]}, "rng": 7},
]
const SPEED := 150.0
const SETTINGS_FILE := "user://test_settings.cfg"

var failures: Array[String] = []
var content: Dictionary = {}
var presented := {}
var skips := 0


func _initialize() -> void:
	create_timer(150.0).timeout.connect(func() -> void:
		printerr("FAIL: animations test timed out")
		quit(1))
	Texts.ensure_loaded()
	content = JSON.parse_string(StarsSession.content())
	Settings.path = SETTINGS_FILE
	Settings.reset()
	var started := Time.get_ticks_msec()
	_table_is_complete()
	_sounds_resolve()
	_settings_persist()
	await _menus_open()
	for game: Dictionary in GAMES:
		await _play(game)
	for kind: String in ["order_placed", "order_revealed", "unit_moved", "round_started",
			"materiel_gained", "storm_moved", "system_placed", "unit_placed"]:
		if not presented.has(kind):
			failures.append("no %s event was animated: pick other seeds" % kind)
	if skips < 5:
		failures.append("only %d skips in the middle of the show" % skips)
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SETTINGS_FILE))
	for failure in failures.slice(0, 30):
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("animations test passed in %d ms (%d kinds animated, %d skips)" % [
			Time.get_ticks_msec() - started, presented.size(), skips])
	quit(1 if not failures.is_empty() else 0)


# --- Таблица и звук ------------------------------------------------------------------------

func _table_is_complete() -> void:
	var kinds: Array = content.get("event_kinds", [])
	if kinds.size() < 90:
		failures.append("the bridge lists only %d event kinds" % kinds.size())
	var animator := MapAnimator.new()
	for kind: String in kinds:
		if not EventSteps.STEPS.has(kind):
			failures.append("event %s has no presentation step in EventSteps" % kind)
			continue
		var anim := String(EventSteps.STEPS[kind]["anim"])
		if not animator.has_step(anim):
			failures.append("step %s of %s has no MapAnimator method" % [anim, kind])
		if not EventQueue.DURATIONS.has(kind) and not anim.is_empty() and not EventSteps.STEPS[kind].has("combat"):
			failures.append("animated event %s has no duration in EventQueue" % kind)
	for kind: String in EventSteps.STEPS:
		if not kinds.has(kind):
			failures.append("EventSteps lists %s, which the core does not emit" % kind)
	animator.free()


func _sounds_resolve() -> void:
	for id: String in EventSteps.sound_ids():
		var path := Sound.resolve("sfx", id)
		if path.is_empty():
			failures.append("sound %s has no file under %s" % [id, Sound.SFX_DIR])
		elif not load(path) is AudioStream:
			failures.append("sound %s does not load as a stream" % id)
	for faction: Dictionary in content["factions"]:
		if Sound.variants("cry_" + String(faction["id"])).size() < 2:
			failures.append("battle cry of %s has fewer than two variants" % faction["id"])
	var factions := ["clans", "wardens"]
	if EventSteps.cry_for({"event": "combat_card_revealed", "seat": 1}, factions) != "cry_wardens":
		failures.append("a revealed combat card does not sound its faction's battle cry")
	if not EventSteps.cry_for({"event": "event_card_revealed", "seat": 0}, factions).is_empty():
		failures.append("an event card sounds a battle cry")
	for track: String in ["menu", "map", "combat", "combat_ground", "combat_void"]:
		var stream := Sound.music_stream(track)
		if stream == null:
			failures.append("music %s has no file under %s" % [track, Sound.MUSIC_DIR])
		elif stream.get_length() < 20.0:
			failures.append("music %s is too short for a loop" % track)
	Sound.ensure_buses()
	for bus: String in ["Music", "SFX", "UI"]:
		if AudioServer.get_bus_index(bus) < 0:
			failures.append("no audio bus %s" % bus)


# --- Настройки -----------------------------------------------------------------------------

func _settings_persist() -> void:
	Settings.set_value("game", "anim_speed", 1.5)
	Settings.set_value("game", "versus_intro", false)
	Settings.set_value("graphics", "quality", "low")
	Settings.set_value("audio", "music", 0.25)
	Settings.set_key("skip_show", KEY_K)
	Settings.reset()
	Settings.load_settings()
	if not is_equal_approx(float(Settings.value("game", "anim_speed")), 1.5):
		failures.append("the animation speed was not stored")
	if bool(Settings.value("game", "versus_intro")):
		failures.append("the intro switch was not stored")
	if Settings.key_for("skip_show") != KEY_K:
		failures.append("the key binding was not stored")
	Settings.apply()
	if Presentation.quality != "low" or Presentation.versus_enabled:
		failures.append("settings were not applied to the presentation")
	var music := AudioServer.get_bus_index("Music")
	if music < 0 or absf(AudioServer.get_bus_volume_db(music) - linear_to_db(0.25)) > 0.1:
		failures.append("the music volume was not applied")
	var bound := false
	for event: InputEvent in InputMap.action_get_events("skip_show"):
		if event is InputEventKey and (event as InputEventKey).keycode == KEY_K:
			bound = true
	if not bound:
		failures.append("the key binding was not applied to the input map")
	# Испорченное значение не принимается.
	var config := ConfigFile.new()
	config.load(SETTINGS_FILE)
	config.set_value("game", "anim_speed", "fast")
	config.save(SETTINGS_FILE)
	Settings.load_settings()
	if not is_equal_approx(float(Settings.value("game", "anim_speed")), 1.0):
		failures.append("a broken settings value was accepted")
	Settings.reset()
	Settings.save()
	Settings.apply()


# --- Меню ----------------------------------------------------------------------------------

func _menus_open() -> void:
	var menu: Node = load("res://scenes/main_menu.tscn").instantiate()
	root.add_child(menu)
	await process_frame
	await process_frame
	if menu.get_node_or_null("ShipPivot/Ship") == null:
		failures.append("the main menu has no ship")
	menu.get_node("%SettingsButton").pressed.emit()
	var settings: SettingsPanel = menu.get_node("%Settings")
	if not settings.visible:
		failures.append("the settings panel does not open from the menu")
	menu.get_node("%RulesButton").pressed.emit()
	var rules: RulesReference = menu.get_node("%Rules")
	if not rules.visible:
		failures.append("the rules reference does not open from the menu")
	for section: String in RulesReference.SECTIONS:
		rules.show_section(section)
		await process_frame
		if rules._body.get_child_count() < 2:
			failures.append("the rules section %s is empty" % section)
	for faction: String in RulesReference.FACTIONS:
		rules.card_faction = faction
		rules.show_section("cards")
		await process_frame
		var tiles := rules._body.find_children("*", "CardFace", true, false)
		if tiles.size() < 5:
			failures.append("the card list of %s shows %d cards" % [faction, tiles.size()])
	menu.queue_free()
	await process_frame


# --- Партии с анимациями -------------------------------------------------------------------

func _play(spec: Dictionary) -> void:
	Launch.new_game(spec["config"])
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	var animator: MapAnimator = game.animator
	animator.enabled = true
	client.autosave = false
	client.bot_delay = 0.0
	game._hud_speed = SPEED
	game.apply_settings()
	client.bot_delay = 0.0
	client.event_presented.connect(func(event: Dictionary, _line: String, _d: float, instant: bool) -> void:
		if not instant and not String(EventSteps.step(String(event["event"])).get("anim", "")).is_empty():
			presented[String(event["event"])] = true)
	var hud: Hud = game.get_node("Hud")
	hud.toggle_game_menu()
	if not hud.game_menu().visible:
		failures.append("the game menu does not open")
	hud.toggle_game_menu()
	var player := ScenePlayer.new()
	player.try_restart = false
	player.skip_chance = 0.02
	player.after_skip = func() -> void:
		skips += 1
		_check_consistent(game, client, animator)
	var actions: int = await player.play(self, game, spec["rng"])
	if not (hud.get_node("%GameOver") as Control).visible:
		failures.append("game %s did not finish with animations on (%d actions)" % [spec["config"], actions])
	failures.append_array(player.failures)
	game.queue_free()
	await process_frame


## После пропуска картина совпадает с последним показанным видом партии.
func _check_consistent(game: Node, client: GameClient, animator: MapAnimator) -> void:
	var map: SectorMap = game.get_node("SectorMap")
	var view := map.view
	if animator.fx_count() > 0:
		failures.append("%d animation nodes left after a skip" % animator.fx_count())
	if animator.is_holding():
		failures.append("pieces still held by an animation after a skip")
	for child in (game.get_node("Hud") as Hud).fly_layer().get_children():
		if not child.is_queued_for_deletion():
			failures.append("a flying chip stayed after a skip")
			break
	for unit: Dictionary in view.get("units", []):
		var id := int(unit["id"])
		var node := map.unit_node(id)
		if node == null:
			failures.append("unit %d has no node after a skip" % id)
			continue
		if map.staged_units.has(id):
			continue
		var area := int(unit["area"])
		if int(node.get_meta("area", -1)) != area or int(node.get_meta("transit", 0)) != 0:
			failures.append("unit %d is not settled in area %d after a skip" % [id, area])
		var expected := SectorMap.SURFACE_SCALE if map.is_world(area) else SectorMap.PIECE_SCALE
		if absf(node.scale.x - expected) > 0.01:
			failures.append("unit %d has scale %.2f after a skip" % [id, node.scale.x])
		if not map.is_world(area) and node.has_meta("hover_base") \
				and node.position.distance_to(node.get_meta("hover_base")) > 0.2:
			failures.append("ship %d is away from its place after a skip" % id)
	for system: Dictionary in view["board"]["systems"]:
		var node := map.system_node(int(system["id"]))
		if node != null and node.position.distance_to(map.system_center(int(system["id"]))) > 0.01:
			failures.append("system %d is not in its cell after a skip" % int(system["id"]))
	for stack: Dictionary in view.get("order_stacks", []):
		var node := map.system_node(int(stack["system"]))
		if node == null:
			continue
		var tokens := node.get_node("Orders").get_children().filter(func(c: Node) -> bool:
			return not c.is_queued_for_deletion())
		if tokens.size() != (stack["tokens"] as Array).size():
			failures.append("stack %d shows %d tokens for %d" % [int(stack["system"]), tokens.size(),
				(stack["tokens"] as Array).size()])
		for token: Node3D in tokens:
			if not token.visible or token.rotation.length() > 0.01:
				failures.append("an order token is hidden or turned after a skip")
				break
	var storms: Array = view["board"].get("storms", [])
	var storm_nodes := map.get_node("Storms").get_children().filter(func(c: Node) -> bool:
		return not c.is_queued_for_deletion())
	if storm_nodes.size() != storms.size():
		failures.append("%d storms shown for %d after a skip" % [storm_nodes.size(), storms.size()])
	for storm: Node3D in storm_nodes:
		if absf(storm.scale.y - 1.0) > 0.01:
			failures.append("a storm is half grown after a skip")
			break
