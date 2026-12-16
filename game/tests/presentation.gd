extends SceneTree
## Подача боя и карты без графики: заставка перед боем идёт и пропускается, арена строится
## для мира и для пустоты с отрядами всех фракций (масштаб приведён, щелчок по фигуре
## выбирает её), щелчок по отряду на вращающемся мире выбирает этот отряд, пропуск
## очереди посреди заставки боя оставляет картину, которая совпадает с видом партии.
## Запуск: godot --headless --path game --script res://tests/presentation.gd

const COMBAT_GAME := {"seed": 5, "seats": ["aggressive", "human"]}

var failures: Array[String] = []
var content: Dictionary = {}


func _initialize() -> void:
	create_timer(150.0).timeout.connect(func() -> void:
		printerr("FAIL: presentation test timed out")
		quit(1))
	Texts.ensure_loaded()
	content = JSON.parse_string(StarsSession.content())
	Models.set_levels(content)
	var started := Time.get_ticks_msec()
	await _versus_plays_and_skips()
	_arena_builds(true)
	_arena_builds(false)
	await _pick_on_rotating_planet()
	await _skip_mid_combat()
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("presentation test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


# --- Заставка ------------------------------------------------------------------------------

func _versus_plays_and_skips() -> void:
	var versus: VersusScene = load("res://scenes/combat/versus_scene.tscn").instantiate()
	root.add_child(versus)
	await process_frame
	var info := {"factions": ["wardens", "clans"], "colors": [Color.BLUE, Color.ORANGE],
		"names": ["A", "B"], "roles": ["attacker", "defender"]}
	var done := [false]
	versus.finished.connect(func() -> void: done[0] = true)
	versus.begin(info, 6.0)
	if not versus.visible or not versus.is_playing():
		failures.append("the versus scene does not start")
	var left := ["offence", "defence", "morale", "offence"]
	var right := ["defence", "offence"]
	versus.load_dice(0, left)
	if versus.phase == "thrown":
		failures.append("the versus scene threw before both sides rolled")
	versus.load_dice(1, right)
	for _i in 600:
		await process_frame
		if done[0]:
			break
	if not done[0]:
		failures.append("the versus scene never finished")
	for side in 2:
		var dice: Array = versus.dice(side)
		var faces: Array = left if side == 0 else right
		if dice.size() != faces.size():
			failures.append("versus side %d shows %d dice for %d faces" % [side, dice.size(), faces.size()])
			continue
		for index in dice.size():
			var die: Node3D = dice[index]
			if die.position.distance_to(VersusScene.under_point(side, index, dice.size())) > 0.05:
				failures.append("versus die %d of side %d is not under its emblem" % [index, side])
				break
			# Грань ядра смотрит вверх (до поворота к зрителю — вверх и к камере).
			var body := die.get_node("Body") as Node3D
			var up := body.quaternion * _face_direction(String(faces[index]), body.quaternion)
			if up.y < 0.3 or up.z < 0.3:
				failures.append("versus die %d of side %d does not show %s" % [index, side, faces[index]])
	# Пропуск посреди броска: заставка сразу уходит.
	done[0] = false
	versus.begin(info, 1.0)
	versus.load_dice(0, left)
	versus.load_dice(1, right)
	await _frames(3)
	versus.abort()
	if versus.visible or versus.is_playing() or not done[0]:
		failures.append("aborting the versus scene does not hide it at once")
	versus.queue_free()
	await process_frame


## Направление (в координатах кубика) грани `face`, ближайшее к верху при этом повороте.
func _face_direction(face: String, rotation: Quaternion) -> Vector3:
	var best := Vector3.UP
	var best_up := -INF
	for direction: Vector3 in DiceTray.LAYOUT:
		if DiceTray.LAYOUT[direction] != face:
			continue
		var world := rotation * direction
		if world.y + world.z > best_up:
			best_up = world.y + world.z
			best = direction
	return best


# --- Арена ---------------------------------------------------------------------------------

## Арена мира (с бастионом, городом и фабрикой) или пустоты с отрядами всех фракций:
## фигуры построены и приведены к масштабу, у каждой есть точки привязки, щелчок по фигуре
## выбирает её, дрогнувшая отходит, уничтоженная остаётся остовом и не выбирается.
func _arena_builds(on_world: bool) -> void:
	var arena := CombatArena.new()
	var members: Array = [[], []]
	var levels := {}
	var next := 0
	for index in content["factions"].size():
		var faction: Dictionary = content["factions"][index]
		for unit: Dictionary in faction["unit"]:
			levels[String(unit["id"])] = int(unit["level"])
			if (String(unit["class"]) == "ship") == on_world:
				continue
			members[index % 2].append({"key": "unit:%d" % next, "kind": String(unit["id"]),
				"class": String(unit["class"]), "routed": false})
			next += 1
	members[1].append({"key": "token:1:0", "kind": "_ship" if not on_world else "_ground",
		"class": "ship" if not on_world else "ground", "routed": false, "token": true})
	var structures := [{"id": 7, "kind": "bastion", "owner": 1}, {"id": 8, "kind": "city", "owner": 1},
		{"id": 9, "kind": "factory", "owner": 0}] if on_world else []
	arena.build({"on_world": on_world, "world_id": "talvesh" if on_world else "", "seats": [0, 1],
		"colors": [Color.BLUE, Color.ORANGE], "structures": structures, "backdrop": ["nyxara"],
		"levels": levels, "area": 3})
	root.add_child(arena)
	arena.camera.current = true
	arena.sync(members, true)
	var label := "world" if on_world else "void"
	var expected: int = (members[0] as Array).size() + (members[1] as Array).size() + (1 if on_world else 0)
	if arena.figure_keys().size() != expected:
		failures.append("%s arena has %d figures for %d" % [label, arena.figure_keys().size(), expected])
	if on_world and arena.get_node_or_null("Terrain") == null:
		failures.append("the world arena has no terrain")
	if on_world and arena.get_node_or_null("Fort_7") == null:
		failures.append("the bastion is not part of the world arena")
	for side in 2:
		for member: Dictionary in members[side]:
			var key := String(member["key"])
			var figure := arena.figure(key)
			if figure == null:
				failures.append("%s arena lacks %s" % [label, key])
				continue
			for part in ["Member_0", "Highlight", "Anchor_Center", "Anchor_Top"]:
				if figure.get_node_or_null(part) == null:
					failures.append("%s figure %s lacks %s" % [label, key, part])
			if member.get("token", false):
				continue
			var level := int(levels[String(member["kind"])])
			var model := figure.get_node("Member_0") as Node3D
			var box := Models.measure(model)
			# Размер для приведения: высота, у низкой длинной машины — с учётом длины.
			var size := Models.size_for_fit(model, not on_world) * model.scale.x
			var want: float = CombatArena.GROUND_HEIGHTS[level] if on_world else CombatArena.SHIP_LENGTHS[level]
			var length := maxf(box.size.x, box.size.z) * model.scale.x
			# Длинная машина может быть меньше своего уровня: её ограничивает колонна строя.
			var column: float = CombatArena.GROUND_WIDTH[level] * CombatArena.FIT_IN_COLUMN
			var by_column := on_world and absf(length - column) < column * 0.03 and size < want
			if absf(size - want) > want * 0.05 and not by_column:
				failures.append("%s %s is %.2f m, not %.2f m" % [label, member["kind"], size, want])
			# Номинальная высота из `Anchor_Scale` не считает шест, фонарь или нимб: им можно
			# подняться над уровнем, но не больше чем на треть.
			var overshoot := 1.4 if Models.nominal_size(model) > 0.0 else 1.05
			if on_world and box.size.y * model.scale.y > want * overshoot:
				failures.append("world %s is taller than its level" % member["kind"])
			if on_world and length > CombatArena.GROUND_WIDTH[level] * 1.05:
				failures.append("world %s is longer than its column" % member["kind"])
			var point := arena.screen_point(key)
			var picked := arena.pick(point)
			if picked.get("type") != "unit" or int(picked.get("id", -1)) != int(key.get_slice(":", 1)):
				failures.append("%s pick at %s gives %s, not %s" % [label, point, picked, key])
	# Дрогнул, уничтожен.
	var first := String(members[0][0]["key"])
	var rest: Vector3 = arena.figure(first).get_meta("rest")
	arena.set_routed(first, true, false)
	if arena.figure(first).position.x >= rest.x:
		failures.append("a routed %s figure does not fall back" % label)
	arena.destroy(first, true)
	if arena.figure(first) != null or first in arena.figure_keys():
		failures.append("a destroyed %s figure is still a combatant" % label)
	var leaving := String(members[1][0]["key"])
	arena.sync([members[0].slice(1), members[1].slice(1)], true)
	if arena.figure(leaving) != null:
		failures.append("a %s figure that left the area is still on the arena" % label)
	if on_world:
		arena.capture(7, Color.BLUE, true)
		arena.destroy_bastion(7, true)
		if arena.figure("bastion:7") != null:
			failures.append("a destroyed bastion can still be picked")
	arena.queue_free()


# --- Мир вращается -------------------------------------------------------------------------

func _start(config: Dictionary) -> Node:
	Launch.new_game(config)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	return game


## Отряды стоят на поверхности мира и вращаются с ним; щелчок по отряду, обращённому
## к камере, выбирает именно его, а отряд на обратной стороне не выбирается.
func _pick_on_rotating_planet() -> void:
	var game: Node = await _start({"seed": 4, "seats": ["human", "aggressive"]})
	var client: GameClient = game.get_node("GameClient")
	var map: SectorMap = game.get_node("SectorMap")
	for _i in 300:
		await process_frame
		client.queue.skip()
		if not client.request.is_empty():
			break
	var on_worlds := []
	for unit: Dictionary in client.shown_view["units"]:
		if map.is_world(int(unit["area"])):
			on_worlds.append(int(unit["id"]))
	if on_worlds.is_empty():
		failures.append("no units on worlds to pick")
	var checked := 0
	var hidden := 0
	for turn in 4:
		map.spin_all(1.3)
		for id: int in on_worlds:
			var node := map.unit_node(id)
			var area := int(node.get_meta("area"))
			map.rig.frame(map.area_center(area), 12.0, 0.0, 50.0 if turn % 2 == 0 else map.rig.min_pitch, true)
			var world := map.world_node(area)
			# Фигура на поверхности: её ось вверх — нормаль сферы.
			var normal := (node.global_position - world.global_position).normalized()
			if node.global_transform.basis.y.normalized().dot(normal) < 0.95:
				failures.append("unit %d does not stand along the planet normal" % id)
			var anchor := (node.get_node("Anchor_Center") as Node3D).global_position
			var camera := map.rig.camera
			var facing := normal.dot(camera.global_position - node.global_position) > 0.0
			var point := camera.unproject_position(anchor)
			var target := map.target_at(point)
			if facing:
				checked += 1
				if target.get("type") != "unit":
					failures.append("click on unit %d of a rotating planet gives %s" % [id, target])
				elif int(target["id"]) != id:
					# Рядом стоит другой отряд: годится только если он ближе к точке щелчка.
					var other := map.unit_node(int(target["id"]))
					var other_point := camera.unproject_position((other.get_node("Anchor_Center") as Node3D).global_position)
					if other_point.distance_to(point) > 1.0:
						failures.append("click on unit %d picks unit %d" % [id, int(target["id"])])
			elif target.get("type") == "unit" and int(target["id"]) == id:
				failures.append("unit %d on the far side of its planet can be picked" % id)
			else:
				hidden += 1
	if checked == 0:
		failures.append("no unit on a planet faced the camera")
	print("planet picks: %d facing, %d hidden" % [checked, hidden])
	# Под мышью мир останавливается.
	var area := int(map.unit_node(on_worlds[0]).get_meta("area"))
	map._hover = {"type": "area", "id": area, "area": area}
	for _i in 120:
		map._spin_worlds(0.05)
	var before := map.world_node(area).rotation.y
	map._spin_worlds(0.5)
	if absf(map.world_node(area).rotation.y - before) > 0.0001:
		failures.append("a hovered planet keeps rotating")
	map._hover = {}
	game.queue_free()
	await process_frame


# --- Пропуск посреди боя -------------------------------------------------------------------

## Партия идёт без пропуска (быстро), пока не начнётся бой и не пойдёт заставка; тогда
## показ пропускается целиком. Заставка и перелёт обрываются, на экране арена, и всё
## на ней совпадает с видом партии: фигуры сторон, дрогнувшие, кубики, жетоны.
func _skip_mid_combat() -> void:
	var game: Node = await _start(COMBAT_GAME)
	var client: GameClient = game.get_node("GameClient")
	var stage: CombatStage = game.get_node("CombatStage")
	var rng := RandomNumberGenerator.new()
	rng.seed = 38
	client.queue.speed = 60.0
	var in_versus := false
	for _i in 20000:
		await process_frame
		if stage.versus.is_playing():
			in_versus = true
			break
		if client.request.is_empty():
			continue
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			continue
		var targets := mode.targets()
		if targets.is_empty():
			continue
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
	if not in_versus:
		failures.append("no combat started with the versus scene")
		game.queue_free()
		return
	client.queue.speed = 1.0
	await _frames(4)
	client.queue.skip()
	await _frames(2)
	if stage.versus.is_playing() or stage.versus.visible:
		failures.append("skipping leaves the versus scene on")
	if stage.is_intro():
		failures.append("skipping leaves the camera flight on")
	_check_stage(client, stage, "after the skip")
	# Дальше по решению человека: картина та же, что в виде партии.
	for _i in 200:
		await process_frame
		client.queue.skip()
		if not client.request.is_empty():
			break
	_check_stage(client, stage, "at the next decision")
	game.queue_free()
	await process_frame


func _check_stage(client: GameClient, stage: CombatStage, moment: String) -> void:
	var view := client.shown_view
	var combat: Variant = view.get("combat")
	if not (combat is Dictionary):
		if stage.is_active() and stage.kind == "combat":
			failures.append("%s: the stage shows a combat the view does not have" % moment)
		return
	if not stage.is_active() or not stage.is_arena_shown():
		failures.append("%s: the combat arena is not shown" % moment)
		return
	var area := int(combat["area"])
	var expected := {}
	for unit: Dictionary in view["units"]:
		if int(unit["area"]) == area and stage.side_of(int(unit["owner"])) >= 0:
			expected["unit:%d" % int(unit["id"])] = bool(unit["routed"])
	for role: String in ["attacker", "defender"]:
		var side: Dictionary = combat[role]
		var index := stage.side_of(int(side["seat"]))
		for token: Dictionary in side["reinforcements"]:
			expected["token:%d:%d" % [int(side["seat"]), int(token["id"])]] = bool(token["routed"])
		if stage.tray.faces(index) != side["dice"]:
			failures.append("%s: dice of seat %d are %s, view %s" % [moment, int(side["seat"]),
				stage.tray.faces(index), side["dice"]])
		for face: String in ["offence", "defence", "morale"]:
			if int(stage.tray.tokens(index).get(face, 0)) != int(side["tokens"].get(face, 0)):
				failures.append("%s: %s tokens of seat %d differ from the view" % [moment, face, int(side["seat"])])
	print("%s: %d figures on the arena, %d in the view" % [moment, stage.arena.figure_keys().size(), expected.size()])
	for key: String in stage.arena.figure_keys():
		if key.begins_with("bastion:"):
			continue
		if not expected.has(key):
			failures.append("%s: the arena shows %s, which the view does not have" % [moment, key])
	for key: String in expected:
		var figure := stage.arena.figure(key)
		if figure == null:
			failures.append("%s: the arena lacks %s" % [moment, key])
		elif bool(figure.get_meta("routed", false)) != bool(expected[key]):
			failures.append("%s: routed state of %s differs from the view" % [moment, key])
