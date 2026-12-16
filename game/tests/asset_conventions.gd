extends SceneTree
## Соглашения о файлах художника без графики: порядок поиска моделей построек (своя
## у фракции, общая, заглушка), оттенки и свечение фракции, подсказка масштаба
## `Anchor_Scale`, анимации `idle`/`attack`/`rout`/`death`, жетоны, маркер цели, шторм,
## кубик, эмблемы и значки с заглушками. Файлы художника подменяются маленькими сценами
## и картинками, которые тест сам собирает в `user://` ([member Assets.overrides]).
## Запуск: godot --headless --path game --script res://tests/asset_conventions.gd

const FIXTURES := "user://fixture_assets/"
const COLOR := Color(0.25, 0.4, 0.95)

var failures: Array[String] = []


func _initialize() -> void:
	create_timer(60.0).timeout.connect(func() -> void:
		printerr("FAIL: asset conventions test timed out")
		quit(1))
	var started := Time.get_ticks_msec()
	var content: Dictionary = JSON.parse_string(StarsSession.content())
	Models.set_levels(content)
	_without_fixtures()
	_build_fixtures()
	Assets.overrides = [FIXTURES]
	Assets.clear_cache()
	Icons.clear_cache()
	_structure_lookup()
	_shades()
	_scale_hint()
	await _animations()
	_tokens()
	_dice()
	_icons_and_emblems()
	Assets.overrides = []
	Assets.clear_cache()
	Icons.clear_cache()
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("asset conventions test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


# --- Заготовки -----------------------------------------------------------------------------

## Сохранить сцену `root` по пути `relative` (без расширения) в корне заготовок.
func _save(root: Node, relative: String) -> void:
	for node in root.find_children("*", "", true, false):
		node.owner = root
	var packed := PackedScene.new()
	packed.pack(root)
	var path := FIXTURES + relative + ".tscn"
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(path.get_base_dir()))
	var error := ResourceSaver.save(packed, path)
	if error != OK:
		failures.append("could not save the fixture %s: %d" % [path, error])
	root.free()


func _material(slot: String, roughness := 0.5, metallic := 0.0, energy := -1.0) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.resource_name = slot
	material.albedo_color = Color(0.7, 0.7, 0.7)
	material.roughness = roughness
	material.metallic = metallic
	if energy > 0.0:
		material.emission_enabled = true
		material.emission = Color.WHITE
		material.emission_energy_multiplier = energy
	return material


## Модель-коробка `size` с узлом-меткой `tag` (по нему тест узнаёт, какой файл взят).
func _box_model(tag: String, size: Vector3, slots: Array = ["faction"]) -> Node3D:
	var root := Node3D.new()
	root.name = tag
	var body := MeshInstance3D.new()
	body.name = "Body"
	var mesh := ArrayMesh.new()
	for index in slots.size():
		var box := BoxMesh.new()
		box.size = size
		var arrays := box.get_mesh_arrays()
		# Части сдвинуты одна над другой: у каждой своя поверхность и свой материал.
		var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		for v in vertices.size():
			vertices[v] += Vector3(0, size.y / 2.0, 0)
		arrays[Mesh.ARRAY_VERTEX] = vertices
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		var slot: Variant = slots[index]
		mesh.surface_set_material(index, slot if slot is Material else _material(String(slot)))
	body.mesh = mesh
	root.add_child(body)
	var marker := Node3D.new()
	marker.name = "Tag_" + tag
	root.add_child(marker)
	return root


func _build_fixtures() -> void:
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(FIXTURES))
	# Постройки: своя у Стражей и общий город.
	_save(_box_model("WardensBastion", Vector3(0.5, 0.6, 0.5)), "models/structures/wardens/bastion")
	_save(_box_model("CommonCity", Vector3(0.5, 0.6, 0.5)), "models/structures/city")
	_save(_box_model("WardensWall", Vector3(1, 2, 4)), "models/arena/wardens/wall_segment")
	# Оттенки: все слоты сразу.
	_save(_box_model("Shades", Vector3(0.3, 0.3, 0.3), [
		_material("faction", 0.9, 0.1), _material("faction_dark", 0.8), _material("faction_light", 0.7),
		_material("glow_eye", 0.3, 0.0, 5.0), _material("glow"), _material("steel", 0.2, 0.9)]),
		"models/units/fixture_shades")
	# Низкая длинная машина: с подсказкой масштаба и без неё.
	var hinted := _box_model("Hinted", Vector3(0.5, 0.4, 1.2))
	var anchor := Node3D.new()
	anchor.name = "Anchor_Scale"
	anchor.position.y = 0.8
	hinted.add_child(anchor)
	_save(hinted, "models/units/fixture_hinted")
	_save(_box_model("Crawler", Vector3(0.5, 0.4, 1.2)), "models/units/fixture_crawler")
	# Анимации.
	var animated := _box_model("Animated", Vector3(0.2, 0.5, 0.2))
	var player := AnimationPlayer.new()
	player.name = "AnimationPlayer"
	var library := AnimationLibrary.new()
	for animation_name: String in ["idle", "attack", "rout", "death"]:
		var animation := Animation.new()
		animation.length = 1.0 if animation_name == "idle" else 0.4
		var track := animation.add_track(Animation.TYPE_POSITION_3D)
		animation.track_set_path(track, NodePath("Body"))
		animation.position_track_insert_key(track, 0.0, Vector3.ZERO)
		animation.position_track_insert_key(track, animation.length, Vector3(0, 0.1, 0))
		library.add_animation(animation_name, animation)
	player.add_animation_library("", library)
	animated.add_child(player)
	_save(animated, "models/units/fixture_animated")
	# Жетоны: лицо наступления, маркер цели, шторм.
	_save(_box_model("OrderAdvance", Vector3(2.4, 0.3, 2.4)), "models/tokens/order_advance")
	_save(_box_model("Objective", Vector3(0.4, 1.2, 0.4)), "models/tokens/objective")
	_save(_box_model("Storm", Vector3(6.0, 2.0, 0.5)), "models/tokens/storm")
	_save(_box_model("Reinforcement", Vector3(1.0, 0.1, 1.0)), "models/tokens/asset_reinforcement")
	# Кубик и значок.
	_save(_box_model("Die", Vector3(1, 1, 1), [_material("body")]), "models/dice/die")
	var image := Image.create(16, 16, false, Image.FORMAT_RGBA8)
	image.fill(Color.WHITE)
	for relative: String in ["icons/orders/advance.png", "icons/faces/morale.png", "emblems/choir.png",
			"cards/undying_lantern.png"]:
		var path := FIXTURES + relative
		DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(path.get_base_dir()))
		image.save_png(path)
	Models.levels["fixture_hinted"] = 2
	Models.levels["fixture_crawler"] = 2
	Models.levels["fixture_animated"] = 0


# --- Проверки ------------------------------------------------------------------------------

## Без файлов: заглушки.
func _without_fixtures() -> void:
	Assets.overrides = []
	Assets.clear_cache()
	if Models.structure_file_model("nothing_here", COLOR) != null:
		failures.append("a structure without a file has a file model")
	var back := Tokens.order_back("wardens", COLOR, "advance")
	if not back.get_node("Body") is MeshInstance3D or back.get_node_or_null("Mark") == null:
		failures.append("the placeholder order token lacks its disc or faction mark")
	back.free()
	if Tokens.order_face("advance", COLOR) != null:
		failures.append("an order face model appears without a file")
	if Tokens.storm(12.0) != null:
		failures.append("a storm model appears without a file")
	var marker := Tokens.objective(0.6, COLOR)
	if not marker.get_node("Marker") is MeshInstance3D:
		failures.append("the placeholder objective marker is not a prism")
	marker.free()
	var drawn := [Icons.order("advance", 16.0), Icons.face("morale", 16.0)]
	if not drawn[0] is Glyph or not drawn[1] is FaceIcon:
		failures.append("icons without files do not fall back to drawn glyphs")
	for node: Node in drawn:
		node.free()


func _has_tag(node: Node, tag: String) -> bool:
	return node != null and node.find_child("Tag_" + tag, true, false) != null


func _structure_lookup() -> void:
	var own := Models.structure(1, "bastion", COLOR, "wardens")
	if not _has_tag(own, "WardensBastion"):
		failures.append("the faction's own bastion model is not preferred")
	own.free()
	var other := Models.structure(2, "bastion", COLOR, "choir")
	if _has_tag(other, "WardensBastion"):
		failures.append("another faction gets the wardens bastion")
	if Assets.find("models/structures/bastion", Assets.SCENE_EXTENSIONS).begins_with("res://") \
			and other.get_node("Model").find_child("Body", true, false) == null:
		failures.append("the common bastion model is not used as the second choice")
	other.free()
	var city := Models.structure(3, "city", COLOR, "remnant")
	if not _has_tag(city, "CommonCity"):
		failures.append("the common city model is not used when the faction has none")
	city.free()
	# Арена: главная башня и стены бастиона Стражей — свои модели.
	var arena := CombatArena.new()
	arena.build({"on_world": true, "world_id": "talvesh", "seats": [0, 1], "colors": [COLOR, Color.ORANGE],
		"factions": ["wardens", "choir"], "structures": [{"id": 7, "kind": "bastion", "owner": 0},
			{"id": 8, "kind": "city", "owner": 1}], "levels": {}, "area": 1})
	var keep := arena.figure("bastion:7")
	if not _has_tag(keep, "WardensBastion"):
		failures.append("the arena keep does not use the faction's bastion model")
	if not _has_tag(arena.get_node("Fort_7"), "WardensWall"):
		failures.append("the arena walls do not use the faction's wall model")
	if not _has_tag(arena.get_node("Props"), "CommonCity"):
		failures.append("the arena background does not use the city model")
	arena.free()


func _shades() -> void:
	var model := Models.unit_model("fixture_shades", "ground", COLOR)
	var body := model.get_node("Body") as MeshInstance3D
	var materials := {}
	for surface in body.mesh.get_surface_count():
		var material := body.get_active_material(surface) as StandardMaterial3D
		materials[material.resource_name] = material
	var faction: StandardMaterial3D = materials["faction"]
	if not faction.albedo_color.is_equal_approx(COLOR) or not is_equal_approx(faction.roughness, 0.9) \
			or not is_equal_approx(faction.metallic, 0.1):
		failures.append("the faction material lost its own settings or colour")
	var dark: StandardMaterial3D = materials["faction_dark"]
	var light: StandardMaterial3D = materials["faction_light"]
	if dark.albedo_color.get_luminance() >= COLOR.get_luminance() - 0.02 \
			or light.albedo_color.get_luminance() <= COLOR.get_luminance() + 0.02:
		failures.append("faction_dark/faction_light are not darker/lighter shades")
	if absf(dark.albedo_color.h - COLOR.h) > 0.03 or absf(light.albedo_color.h - COLOR.h) > 0.03:
		failures.append("the faction shades change the hue")
	var glow: StandardMaterial3D = materials["glow_eye"]
	if not glow.emission_enabled or glow.emission.s < Models.GLOW_SATURATION - 0.01 \
			or absf(glow.emission.h - COLOR.h) > 0.03:
		failures.append("glow is not a saturated faction colour: %s" % glow.emission)
	if not is_equal_approx(glow.emission_energy_multiplier, 5.0):
		failures.append("glow lost the material's own emission energy")
	if not is_equal_approx((materials["glow"] as StandardMaterial3D).emission_energy_multiplier, Models.GLOW_ENERGY):
		failures.append("glow without its own energy does not get the default")
	var steel: StandardMaterial3D = materials["steel"]
	if not steel.albedo_color.is_equal_approx(Color(0.7, 0.7, 0.7)):
		failures.append("a non-faction material was repainted")
	# Пастельный цвет фракции: свечение всё равно насыщенное, не белёсое.
	var pale := Models.glow_color(Color(0.45, 0.92, 0.72))
	if pale.s < Models.GLOW_SATURATION - 0.01:
		failures.append("a pale faction colour glows near-white")
	# Две копии одной модели делят перекрашенный материал.
	var twin := Models.unit_model("fixture_shades", "ground", COLOR)
	if (twin.get_node("Body") as MeshInstance3D).get_active_material(0) != faction:
		failures.append("instances of one model do not share the painted material")
	twin.free()
	model.free()


func _scale_hint() -> void:
	var hinted := Models.unit_model("fixture_hinted", "ground", COLOR)
	if not is_equal_approx(Models.nominal_size(hinted), 0.8):
		failures.append("Anchor_Scale is not read as the nominal size")
	CombatArena._normalize(hinted, 3.5, true)
	if not is_equal_approx(hinted.scale.x, 3.5 / 0.8):
		failures.append("the arena ignores Anchor_Scale")
	hinted.free()
	var crawler := Models.unit_model("fixture_crawler", "ground", COLOR)
	CombatArena._normalize(crawler, 3.5, true)
	var box := Models.measure(crawler)
	var length := maxf(box.size.x, box.size.z) * crawler.scale.x
	if length > CombatArena.GROUND_WIDTH[2] * 1.05:
		failures.append("a long low machine is oversized on the arena: %.2f m long" % length)
	crawler.free()
	var piece := Models.unit(5, "fixture_hinted", "ground", COLOR)
	var model := piece.get_node("Model") as Node3D
	if not is_equal_approx(model.scale.x, Models.BOARD_HEIGHTS[2] / 0.8):
		failures.append("the board ignores Anchor_Scale")
	piece.free()


func _animations() -> void:
	var first := Models.unit(1, "fixture_animated", "ground", COLOR)
	var second := Models.unit(2, "fixture_animated", "ground", COLOR)
	root.add_child(first)
	root.add_child(second)
	await _frames(3)
	var players := [Models.animation_player(first), Models.animation_player(second)]
	for player: AnimationPlayer in players:
		if player == null or player.current_animation != "idle" or not player.is_playing():
			failures.append("idle does not play on the board")
	if players[0] != null and players[1] != null:
		var a: AnimationPlayer = players[0]
		var b: AnimationPlayer = players[1]
		if a.get_animation("idle").loop_mode != Animation.LOOP_LINEAR:
			failures.append("idle does not loop")
		if is_equal_approx(a.current_animation_position, b.current_animation_position):
			failures.append("idle starts in step on two pieces")
	first.free()
	second.free()
	# Арена: ожидание, атака вместо отдачи, бегство, гибель.
	var arena := CombatArena.new()
	arena.build({"on_world": true, "world_id": "talvesh", "seats": [0, 1], "colors": [COLOR, Color.ORANGE],
		"structures": [], "levels": {"fixture_animated": 0}, "area": 1})
	root.add_child(arena)
	arena.sync([[{"key": "unit:1", "kind": "fixture_animated", "class": "ground", "routed": false}], []], true)
	var figure := arena.figure("unit:1")
	var member := figure.get_node("Member_0") as Node3D
	var player := Models.animation_player(member)
	if player == null or player.current_animation != "idle" or not member.has_meta("animated"):
		failures.append("idle does not play on the arena")
	arena._recoil(member, 1.0)
	if player != null and player.current_animation != "attack":
		failures.append("attack does not play when an arena figure fires")
	arena.set_routed("unit:1", true, false)
	if player != null and player.current_animation != "rout":
		failures.append("rout does not play when a figure routs")
	if member.rotation.length() > 0.01:
		failures.append("a figure with its own rout animation is also tilted")
	arena.set_routed("unit:1", false, false)
	if player != null and player.current_animation != "idle":
		failures.append("idle does not resume after a rally")
	arena.destroy("unit:1", true)
	if player != null and player.current_animation != "death":
		failures.append("death does not play when a figure is destroyed")
	arena.free()
	# Без анимаций — процедурное покачивание, без ошибок.
	var plain := Models.unit_model("fixture_crawler", "ground", COLOR)
	if Models.play_idle(plain) or plain.has_meta("animated"):
		failures.append("a model without animations is marked animated")
	plain.free()


func _tokens() -> void:
	var back := Tokens.order_back("wardens", COLOR, "advance")
	var body := back.get_node("Body") as Node3D
	if not _has_tag(back, "OrderAdvance") or absf(absf(body.rotation.x) - PI) > 0.01:
		failures.append("without order_back the face-down token is not the flipped order model")
	var box := Models.measure(body)
	if absf(maxf(box.size.x, box.size.z) * body.scale.x - Tokens.ORDER_DIAMETER) > 0.01:
		failures.append("the order token model is not fitted to the token diameter")
	back.free()
	var face := Tokens.order_face("advance", COLOR)
	if face == null or not _has_tag(face, "OrderAdvance") or absf(face.rotation.x) > 0.01:
		failures.append("the face-up order token is not the order model")
	if face != null:
		face.free()
	if Tokens.order_face("deploy", COLOR) != null:
		failures.append("a missing order face file gives a model")
	var marker := Tokens.objective(0.6, COLOR)
	if not _has_tag(marker, "Objective"):
		failures.append("the objective marker model is not used")
	var marker_box := Models.measure(marker.get_node("Marker"))
	if absf(marker_box.size.y * (marker.get_node("Marker") as Node3D).scale.y - 0.6) > 0.01:
		failures.append("the objective marker is not fitted to its height")
	marker.free()
	var storm := Tokens.storm(12.0)
	if storm == null or absf(Models.measure(storm).size.x * storm.scale.x - 12.0) > 0.01:
		failures.append("the storm model is not stretched along the border")
	if storm != null:
		storm.free()
	var reinforcement := Tokens.asset("reinforcement", 2.0, COLOR)
	if not _has_tag(reinforcement, "Reinforcement"):
		failures.append("the reinforcement token model is not used")
	reinforcement.free()
	var forge := Tokens.asset("forge", 2.0)
	if not forge is MeshInstance3D:
		failures.append("a missing asset token file does not give a disc")
	forge.free()


func _dice() -> void:
	# Грань вверх: после поворота кубика направление из LAYOUT с этой гранью смотрит вверх.
	var rng := RandomNumberGenerator.new()
	rng.seed = 3
	for face: String in DiceTray.FACES:
		for attempt in 6:
			var rotation := DiceTray.face_rotation(face, rng)
			var up_face := ""
			for direction: Vector3 in DiceTray.LAYOUT:
				if (rotation * direction).distance_to(Vector3.UP) < 0.01:
					up_face = DiceTray.LAYOUT[direction]
			if up_face != face:
				failures.append("face_rotation(%s) shows %s on top" % [face, up_face])
				break
	var counts := {}
	for direction: Vector3 in DiceTray.LAYOUT:
		counts[DiceTray.LAYOUT[direction]] = int(counts.get(DiceTray.LAYOUT[direction], 0)) + 1
	if counts != {"offence": 3, "defence": 2, "morale": 1}:
		failures.append("the die layout is not three offence, two defence, one morale: %s" % counts)
	var die := DiceTray.make_die()
	var model := die.get_node("Body").get_node_or_null("Model") as Node3D
	if model == null or not _has_tag(model, "Die"):
		failures.append("the die model file is not used")
	else:
		var box := Models.measure(model)
		if absf(box.size.x * model.scale.x - DiceTray.DIE_SIZE) > 0.01 \
				or (model.transform * box.get_center()).length() > 0.01:
			failures.append("the die model is not fitted and centred")
	die.free()


func _icons_and_emblems() -> void:
	var icons := [Icons.order("advance", 16.0), Icons.order("deploy", 16.0), Icons.face("morale", 16.0),
		Icons.face("offence", 16.0)]
	if not icons[0] is TextureRect:
		failures.append("the order icon file is not used")
	if not icons[1] is Glyph:
		failures.append("a missing order icon is not drawn")
	if not icons[2] is TextureRect or not icons[3] is FaceIcon:
		failures.append("face icons do not follow the file-or-glyph rule")
	for node: Node in icons:
		node.free()
	if Emblems.image("choir") == null or Emblems.image("clans") != null:
		failures.append("emblem images are not looked up per faction")
	var emblem := Emblems.make("choir", COLOR)
	if not emblem.get_child(0) is Sprite3D:
		failures.append("the 3D emblem does not use the emblem picture")
	emblem.free()
	if CardArt.texture_for("undying_lantern") == null or CardArt.texture_for("enamel_bulwark") != null:
		failures.append("the card art file is not looked up per card")
	var art := CardArt.make("enamel_bulwark", "wardens", Vector2(100, 50))
	if not art is CardArt:
		failures.append("a card without a picture does not get the drawn pattern")
	art.free()
