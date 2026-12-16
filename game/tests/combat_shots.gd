extends SceneTree
## Снимки подачи этапа M5 (часть 1) для ручной проверки: миры с отрядами на поверхности,
## окошко мира, заставка перед боем, арена наземного боя и боя в пустоте, удар с орбиты,
## выбор цели способности на арене. В проверки не входит: нужна графика.
##
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/combat_shots.gd -- /tmp/m5-shots/part1
##
## `SHOT_PARTS` (через запятую: `map`, `combat`, `void`, `strike`, `showcase`) ограничивает
## снимки.

const MAP_GAME := {"seed": 5, "seats": ["aggressive", "human", "aggressive", "random"],
	"factions": ["choir", "remnant", "clans", "wardens"]}

## Партии, в которых снимаются бои: идут, пока не сняты все кадры боя.
const COMBAT_GAMES := [
	{"config": {"seed": 5, "seats": ["aggressive", "human"]}, "rng": 38},
	{"config": {"seed": 2, "seats": ["human", "aggressive"]}, "rng": 17},
	{"config": {"seed": 9, "seats": ["aggressive", "human"]}, "rng": 66},
	{"config": {"seed": 19, "seats": ["human", "aggressive"]}, "rng": 136},
]
const COMBAT_SHOTS := ["10_versus_throw", "11_versus_under", "12_arena_start", "13_arena_fight",
	"14_arena_rout", "15_arena_outcome", "16_arena_ability_target", "18_void_fight", "19_orbital_strike"]
## Снимок начала боя в пустоте берётся, если заставка этого боя кончилась при снятой
## арене, но партию из-за него не ждём: в выбранных партиях так бывает не всегда.

var out_dir := "/tmp/m5-shots/part1"
var parts: Array = ["map", "showcase", "combat"]
var taken := {}
var _pending: Array = []
var _stage: CombatStage


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	Texts.ensure_loaded()
	var only := OS.get_environment("SHOT_PARTS")
	if not only.is_empty():
		parts = Array(only.split(","))
	if parts.has("map"):
		await _map_shots()
	if parts.has("showcase"):
		await _showcase()
	if parts.has("combat"):
		for spec: Dictionary in COMBAT_GAMES:
			await _combat_shots(spec)
			if _all_taken():
				break
	print("shots: ", taken.keys())
	quit(0)


func _start(config: Dictionary) -> Node:
	Launch.new_game(config)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	return game


func _until_request(game: Node, kind: String, limit := 4000) -> void:
	var client: GameClient = game.get_node("GameClient")
	for _i in limit:
		await process_frame
		client.queue.skip()
		if String(client.request.get("decision", "")) == kind:
			return


func _map_shots() -> void:
	var game: Node = await _start(MAP_GAME)
	await _until_request(game, "place_order")
	var map: SectorMap = game.get_node("SectorMap")
	var client: GameClient = game.get_node("GameClient")
	var hud: Hud = game.get_node("Hud")
	map.rig.overview(true)
	await _frames(30)
	await _shot("01_map_overview")
	var best := _busiest_world(client.shown_view)
	map.rig.frame(map.area_center(best) + Vector3(0, 2.0, 0), 17.0, 20.0, 42.0, true)
	await _frames(20)
	await _shot("02_planet_closeup")
	map.spin_all(1.6)
	await _frames(5)
	await _shot("03_planet_closeup_rotated")
	map.rig.focus(map.area_center(best), 26.0, true)
	await _frames(20)
	var point := map.rig.camera.unproject_position(map.area_center(best) + Vector3(0, 2.0, 0))
	Input.warp_mouse(point)
	await _frames(2)
	map.target_hovered.emit({"type": "area", "id": best, "area": best})
	await _frames(10)
	await _shot("04_planet_tip")
	hud.show_planet(-1)
	game.queue_free()
	await process_frame


func _all_taken() -> bool:
	for name: String in COMBAT_SHOTS:
		if not taken.has(name):
			return false
	return true


## Бои партии без пропуска: заставка, арена, перестрелка, бегство, итог, способность,
## бой в пустоте, удар с орбиты.
func _combat_shots(spec: Dictionary) -> void:
	var game: Node = await _start(spec["config"])
	var client: GameClient = game.get_node("GameClient")
	var stage: CombatStage = game.get_node("CombatStage")
	var hud: Hud = game.get_node("Hud")
	var game_over := hud.get_node("%GameOver") as Control
	var rng := RandomNumberGenerator.new()
	rng.seed = spec["rng"]
	var pending: Array = []
	_pending = pending
	_stage = stage
	client.event_presented.connect(_on_event)
	stage.intro_changed.connect(_on_intro)
	for step in 30000:
		await process_frame
		if not pending.is_empty():
			var shot: Dictionary = pending[0]
			if shot["pause"]:
				client.queue.set_process(false)
			await create_timer(float(shot["after"])).timeout
			await _shot(String(shot["name"]))
			taken[shot["name"]] = true
			pending.pop_front()
			client.queue.set_process(true)
			continue
		if _all_taken() or game_over.visible:
			break
		var watching := stage.is_active()
		if not watching:
			client.queue.skip()
		client.queue.speed = 1.0
		if client.request.is_empty():
			continue
		var kind := String(client.request["decision"])
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			continue
		var targets := mode.targets()
		if targets.is_empty():
			continue
		if kind == "card_ability" and stage.is_arena_shown() and not taken.has("16_arena_ability_target"):
			var on_arena := targets.any(func(t: Dictionary) -> bool: return t["type"] in ["unit", "token", "die", "structure"])
			if on_arena:
				await _frames(20)
				await _shot("16_arena_ability_target")
				taken["16_arena_ability_target"] = true
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		if kind == "execute_or_defer" and rng.randf() < 0.8:
			target = targets[0]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
	game.queue_free()
	await process_frame


func _on_event(event: Dictionary, _line: String, _duration: float, instant: bool) -> void:
	if instant:
		return
	var kind := String(event.get("event", ""))
	var void_combat := _stage.arena != null and not _stage.arena.on_world
	if kind == "dice_rolled":
		if _stage.kind == "strike":
			_want(_pending, "19_orbital_strike", 1.1)
		elif _stage.versus.is_playing() and _stage._versus_sides >= 2:
			_want(_pending, "10_versus_throw", 0.3, false)
			_want(_pending, "11_versus_under", 1.35, false)
	elif kind == "execution_round_started":
		_want(_pending, "18_void_fight" if void_combat else "13_arena_fight", 0.7)
	elif kind == "unit_routed" and not void_combat:
		_want(_pending, "14_arena_rout", 0.55)
	elif kind == "combat_decided" and not void_combat:
		_want(_pending, "15_arena_outcome", 1.2)


func _on_intro(active: bool) -> void:
	if not active and _stage.arena != null:
		_want(_pending, "17_void_start" if not _stage.arena.on_world else "12_arena_start", 0.6)


func _want(pending: Array, name: String, after: float, pause := true) -> void:
	if taken.has(name):
		return
	for item: Dictionary in pending:
		if item["name"] == name:
			return
	pending.append({"name": name, "after": after, "pause": pause})


## Арены без партии: наземный бой и бой в пустоте с отрядами всех фракций.
func _showcase() -> void:
	var content: Dictionary = JSON.parse_string(StarsSession.content())
	for on_world: bool in [true, false]:
		var arena := CombatArena.new()
		var levels := {}
		var members: Array = [[], []]
		for index in content["factions"].size():
			var faction: Dictionary = content["factions"][index]
			var side := 0 if index < 2 else 1
			for unit: Dictionary in faction["unit"]:
				levels[String(unit["id"])] = int(unit["level"])
				if (String(unit["class"]) == "ship") != (not on_world):
					continue
				members[side].append({"key": "unit:%d" % (members[0].size() + members[1].size() + 100 * index),
					"kind": String(unit["id"]), "class": String(unit["class"]), "routed": false})
		arena.build({"on_world": on_world, "world_id": "korrath" if on_world else "", "seats": [0, 1],
			"colors": [SectorMap.FACTION_COLORS["wardens"], SectorMap.FACTION_COLORS["clans"]],
			"structures": [{"id": 1, "kind": "bastion", "owner": 1}, {"id": 2, "kind": "city", "owner": 1},
				{"id": 3, "kind": "factory", "owner": 1}] if on_world else [],
			"backdrop": ["umbrath", "veshkar"], "levels": levels})
		root.add_child(arena)
		arena.camera.current = true
		arena.sync(members, true)
		arena.tray.set_faces(0, ["offence", "defence", "morale", "offence", "offence"])
		arena.tray.set_faces(1, ["defence", "defence", "offence"])
		arena.tray.set_tokens(0, {"offence": 1, "morale": 2})
		await _frames(90)
		await _shot("20_showcase_ground" if on_world else "21_showcase_void")
		# Второй кадр чуть позже: видно, что анимации моделей идут.
		await create_timer(0.7).timeout
		await _shot("20_showcase_ground_later" if on_world else "21_showcase_void_later")
		arena.queue_free()
		await process_frame


func _busiest_world(view: Dictionary) -> int:
	var best := -1
	var best_count := -1
	for area: Dictionary in view["board"]["areas"]:
		if area["def"]["kind"] != "world":
			continue
		var count := 0
		for unit: Dictionary in view["units"]:
			if int(unit["area"]) == int(area["id"]):
				count += 1
		for structure: Dictionary in view["structures"]:
			if int(structure["area"]) == int(area["id"]):
				count += 1
		if count > best_count:
			best = int(area["id"])
			best_count = count
	return best


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	print("saved ", path)
