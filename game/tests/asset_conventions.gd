extends SceneTree
## Соглашения о файлах художника без графики: порядок поиска моделей построек (своя
## у фракции, общая, заглушка), оттенки и свечение фракции, подсказка масштаба
## `Anchor_Scale`, анимации `idle`/`attack`/`rout`/`death`, жетоны, маркер цели, шторм,
## кубик, эмблемы и значки с заглушками. Файлы художника подменяются маленькими сценами
## и картинками, которые тест сам собирает в `user://` ([member Assets.overrides]); пока
## идут эти проверки, сам `res://assets/` из поиска убран ([member Assets.overrides_only]),
## поэтому они не зависят от того, какие файлы художник уже положил.
##
## Последняя группа проверяет настоящие файлы `res://assets/`: всё, что клиент может
## попросить (модели отрядов, постройки фракций, детали арены, жетоны, кубик, эмблемы,
## значки), находится; у каждой модели отряда есть `Anchor_Scale` и четыре анимации;
## грани модели кубика лежат по [constant DiceTray.LAYOUT].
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
	Assets.overrides_only = true
	_without_fixtures()
	_build_fixtures()
	_use_roots([FIXTURES], true)
	_structure_lookup()
	_shades()
	_scale_hint()
	await _animations()
	await _board_rout()
	_tokens()
	_dice()
	_icons_and_emblems()
	_arena_props()
	_use_roots([], false)
	_real_assets(content)
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("asset conventions test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


## Корни поиска файлов: `only` — без `res://assets/`.
func _use_roots(roots: Array, only: bool) -> void:
	Assets.overrides = roots
	Assets.overrides_only = only
	Assets.clear_cache()
	Icons.clear_cache()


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
## Сетка лежит в узле `rig` (как у отрядов художника: `Rig`, `Hull`; у деталей — `Body`).
func _box_model(tag: String, size: Vector3, slots: Array = ["faction"], rig := "Body") -> Node3D:
	var root := Node3D.new()
	root.name = tag
	var body := MeshInstance3D.new()
	body.name = rig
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
	_save(_box_model("CommonBastion", Vector3(0.5, 0.6, 0.5)), "models/structures/bastion")
	_save(_box_model("CommonCity", Vector3(0.5, 0.6, 0.5)), "models/structures/city")
	_save(_box_model("WardensWall", Vector3(1, 2, 4)), "models/arena/wardens/wall_segment")
	# Оттенки: все слоты сразу; сетка в `Rig`, и в ней вложенная подвижная часть, как у
	# моделей художника.
	var shades := _box_model("Shades", Vector3(0.3, 0.3, 0.3), [
		_material("faction", 0.9, 0.1), _material("faction_dark", 0.8), _material("faction_light", 0.7),
		_material("glow_eye", 0.3, 0.0, 5.0), _material("glow"), _material("steel", 0.2, 0.9)], "Rig")
	var part := _box_model("Part", Vector3(0.1, 0.1, 0.1), [_material("faction"), _material("lit_windows", 0.5, 0.0, 2.0),
		_material("ember", 0.5, 0.0, 2.0), _material("storm", 0.5, 0.0, 2.0)]).get_node("Body") as MeshInstance3D
	part.get_parent().remove_child(part)
	part.name = "Lantern"
	shades.get_node("Rig").add_child(part)
	_save(shades, "models/units/fixture_shades")
	# Низкая длинная машина: с подсказкой масштаба и без неё.
	var hinted := _box_model("Hinted", Vector3(0.5, 0.4, 0.9))
	var anchor := Node3D.new()
	anchor.name = "Anchor_Scale"
	anchor.position.y = 0.8
	hinted.add_child(anchor)
	_save(hinted, "models/units/fixture_hinted")
	# Длинная машина, у которой подсказка — её высота (как у сборки художника по умолчанию).
	var long_hinted := _box_model("LongHinted", Vector3(0.5, 0.5, 1.4))
	var long_anchor := Node3D.new()
	long_anchor.name = "Anchor_Scale"
	long_anchor.position.y = 0.5
	long_hinted.add_child(long_anchor)
	_save(long_hinted, "models/units/fixture_long")
	_save(_box_model("Crawler", Vector3(0.5, 0.4, 1.2)), "models/units/fixture_crawler")
	# Анимации (дорожки на `Rig`, как у художника).
	var animated := _box_model("Animated", Vector3(0.2, 0.5, 0.2), ["faction"], "Rig")
	var player := AnimationPlayer.new()
	player.name = "AnimationPlayer"
	var library := AnimationLibrary.new()
	for animation_name: String in ["idle", "attack", "rout", "death"]:
		var animation := Animation.new()
		animation.length = 1.0 if animation_name == "idle" else 0.4
		var track := animation.add_track(Animation.TYPE_POSITION_3D)
		animation.track_set_path(track, NodePath("Rig"))
		animation.position_track_insert_key(track, 0.0, Vector3.ZERO)
		animation.position_track_insert_key(track, animation.length, Vector3(0, 0.1, 0))
		library.add_animation(animation_name, animation)
	player.add_animation_library("", library)
	animated.add_child(player)
	_save(animated, "models/units/fixture_animated")
	# Жетоны: лицо наступления, маркер цели, шторм.
	_save(_box_model("OrderAdvance", Vector3(2.4, 0.3, 2.4)), "models/tokens/order_advance")
	_save(_box_model("Objective", Vector3(0.4, 1.2, 0.4)), "models/tokens/objective")
	_save(_box_model("FlatObjective", Vector3(1.0, 0.3, 0.94)), "flat/models/tokens/objective")
	_save(_box_model("Storm", Vector3(6.0, 2.0, 0.5)), "models/tokens/storm")
	_save(_box_model("Reinforcement", Vector3(1.0, 0.1, 1.0)), "models/tokens/asset_reinforcement")
	# Детали арены: нейтральный камень и бетон, свет окон.
	var rock_dark := _material("rock_dark")
	rock_dark.albedo_color = Color(0.3, 0.3, 0.3)
	_save(_box_model("Rock", Vector3(1, 1, 1), [_material("rock"), rock_dark, _material("lit_windows"),
		_material("faction")]), "models/arena/rock_a")
	# Кубик: значки выступают за ребро, ребро задаёт `Anchor_Scale`.
	var die := _box_model("Die", Vector3(1.04, 1.04, 1.04), [_material("body")])
	var die_anchor := Node3D.new()
	die_anchor.name = "Anchor_Scale"
	die_anchor.position.y = 1.0
	die.add_child(die_anchor)
	_save(die, "models/dice/die")
	var image := Image.create(16, 16, false, Image.FORMAT_RGBA8)
	image.fill(Color.WHITE)
	for relative: String in ["icons/orders/advance.png", "icons/faces/morale.png", "emblems/choir.png",
			"cards/undying_lantern.png"]:
		var path := FIXTURES + relative
		DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(path.get_base_dir()))
		image.save_png(path)
	Models.levels["fixture_hinted"] = 2
	Models.levels["fixture_crawler"] = 2
	Models.levels["fixture_long"] = 2
	Models.levels["fixture_animated"] = 0


# --- Проверки ------------------------------------------------------------------------------

## Без файлов: заглушки (поиск не видит ни заготовок, ни `res://assets/`).
func _without_fixtures() -> void:
	_use_roots([], true)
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
		failures.append("the placeholder objective marker is not a plate")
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
	if not _has_tag(other, "CommonBastion"):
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
	var body := model.get_node("Rig") as MeshInstance3D
	var materials := {}
	for surface in body.mesh.get_surface_count():
		var material := body.get_active_material(surface) as StandardMaterial3D
		materials[material.resource_name] = material
	# Вложенная часть красится так же, нейтральные светящиеся материалы — нет.
	var lantern := body.get_node("Lantern") as MeshInstance3D
	var nested := {}
	for surface in lantern.mesh.get_surface_count():
		var material := lantern.get_active_material(surface) as StandardMaterial3D
		nested[material.resource_name] = material
	if not (nested["faction"] as StandardMaterial3D).albedo_color.is_equal_approx(COLOR):
		failures.append("a nested mesh of the rig is not painted")
	for neutral: String in ["lit_windows", "ember", "storm"]:
		var material := nested[neutral] as StandardMaterial3D
		if not material.albedo_color.is_equal_approx(Color(0.7, 0.7, 0.7)) or material.emission != Color.WHITE:
			failures.append("the neutral emissive material %s was repainted" % neutral)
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
	if (twin.get_node("Rig") as MeshInstance3D).get_active_material(0) != faction:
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
	# Длинная машина с подсказкой высоты: на карте не длиннее предела, на арене — колонны.
	var long_piece := Models.unit(6, "fixture_long", "ground", COLOR)
	var long_model := long_piece.get_node("Model") as Node3D
	var long_box := Models.measure(long_model)
	if maxf(long_box.size.x, long_box.size.z) * long_model.scale.x > Models.BOARD_GROUND_LENGTH + 0.01:
		failures.append("a long hinted machine is longer than the board limit")
	long_piece.free()
	var arena := CombatArena.new()
	arena.build({"on_world": true, "world_id": "talvesh", "seats": [0, 1], "colors": [COLOR, Color.ORANGE],
		"structures": [], "levels": {"fixture_long": 2}, "area": 1})
	arena.sync([[{"key": "unit:9", "kind": "fixture_long", "class": "ground", "routed": false}], []], true)
	var member := arena.figure("unit:9").get_node("Member_0") as Node3D
	var member_box := Models.measure(member)
	if maxf(member_box.size.x, member_box.size.z) * member.scale.x > CombatArena.GROUND_WIDTH[2] * CombatArena.FIT_IN_COLUMN + 0.01:
		failures.append("a long hinted machine does not fit its arena column")
	arena.free()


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
	var scale_before := member.scale
	arena.destroy("unit:1", true)
	if player != null and player.current_animation != "death":
		failures.append("death does not play when a figure is destroyed")
	if not member.scale.is_equal_approx(scale_before) or member.rotation.length() > 0.01:
		failures.append("a figure with its own death animation is also toppled or shrunk")
	arena.free()
	# Без своих анимаций на арене — наклон бегства и опрокинутый остов.
	var still := CombatArena.new()
	still.build({"on_world": true, "world_id": "talvesh", "seats": [0, 1], "colors": [COLOR, Color.ORANGE],
		"structures": [], "levels": {"fixture_crawler": 2}, "area": 1})
	root.add_child(still)
	still.sync([[{"key": "unit:2", "kind": "fixture_crawler", "class": "ground", "routed": false}], []], true)
	var plain_member := still.figure("unit:2").get_node("Member_0") as Node3D
	still.set_routed("unit:2", true, false)
	if plain_member.rotation.length() < 0.1:
		failures.append("a figure without a rout animation is not tilted")
	still.free()
	# Без анимаций — процедурное покачивание, без ошибок.
	var plain := Models.unit_model("fixture_crawler", "ground", COLOR)
	if Models.play_idle(plain) or plain.has_meta("animated"):
		failures.append("a model without animations is marked animated")
	plain.free()


func _tokens() -> void:
	var back := Tokens.order_back("wardens", COLOR, "advance")
	var body := back.get_node("Body") as Node3D
	# Перевёрнут на пол-оборота вокруг Z, как у художника: верх рисунка остаётся в −Z.
	if not _has_tag(back, "OrderAdvance") or absf(absf(body.rotation.z) - PI) > 0.01 \
			or absf(body.rotation.x) > 0.01:
		failures.append("without order_back the face-down token is not the flipped order model")
	if absf(Models.measure(back).position.y) > 0.01:
		failures.append("the flipped order token does not lie on the ground")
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
	# Плоская метка меряется по наибольшему габариту, не раздувается по тонкой высоте.
	_use_roots([FIXTURES + "flat/"], true)
	var flat := Tokens.objective(0.6, COLOR)
	_use_roots([FIXTURES], true)
	var flat_marker := flat.get_node("Marker") as Node3D
	var flat_box := Models.measure(flat_marker)
	var flat_size := maxf(maxf(flat_box.size.x, flat_box.size.y), flat_box.size.z) * flat_marker.scale.x
	if not _has_tag(flat, "FlatObjective") or absf(flat_size - 0.6) > 0.01:
		failures.append("a flat objective marker is not fitted by its largest dimension: %.2f" % flat_size)
	flat.free()
	var storm := Tokens.storm(12.0)
	if storm == null or absf(Models.measure(storm).size.x * storm.scale.x - 12.0) > 0.01:
		failures.append("the storm model is not stretched along the border")
	elif Models.measure(storm).size.y * storm.scale.y > Tokens.STORM_HEIGHT + 0.01:
		failures.append("the storm model towers above the storm height")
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
		# Ребро — по `Anchor_Scale` (1,0), а не по габариту со значками (1,04).
		var box := Models.measure(model)
		if absf(model.scale.x - DiceTray.DIE_SIZE / 1.0) > 0.001 \
				or (model.transform * box.get_center()).length() > 0.01:
			failures.append("the die model is not fitted to its Anchor_Scale edge and centred")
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
	elif not (icons[2] as Control).modulate.is_equal_approx(FaceIcon.COLORS["morale"]):
		failures.append("a face icon file does not keep the canonical face colour")
	if CardText.face_texture("morale") == null \
			or not CardText.face_tint("morale").is_equal_approx(FaceIcon.COLORS["morale"]) \
			or CardText.face_tint("offence") != Color.WHITE:
		failures.append("inline face icons in card texts do not keep the canonical colours")
	var token_face := Icons.face("morale", 20.0, true)
	if not token_face is FaceIcon or token_face.get_child_count() != 1 \
			or not (token_face.get_child(0) as Control).modulate.is_equal_approx(FaceIcon.COLORS["morale"]):
		failures.append("a face icon file on a token is not drawn in the token disc")
	token_face.free()
	for node: Node in icons:
		node.free()
	var order := OrderToken.make("advance", "wardens", 28.0)
	if not order.has_meta("picture") or not (order.get_child(0) as Control).modulate.is_equal_approx(OrderToken.SYMBOL_COLOR):
		failures.append("the order token does not show the order icon file in the symbol colour")
	order.free()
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


## Карта: дрогнувший отряд со своей анимацией `rout` не кладётся набок (наклон не
## накладывается на позу), без анимации — ложится; оба полупрозрачны. Модели художника
## собраны в `Rig`, поэтому проверяется вся вложенная сетка, а не один `Body`.
func _board_rout() -> void:
	var animated := Models.unit(3, "fixture_animated", "ground", COLOR)
	var plain := Models.unit(4, "fixture_crawler", "ground", COLOR)
	root.add_child(animated)
	root.add_child(plain)
	await _frames(2)
	var model := animated.get_node("Model") as Node3D
	Models.set_routed(model, true, false)
	var player := Models.animation_player(model)
	if player == null or player.current_animation != "rout":
		failures.append("rout does not play on the board")
	if model.rotation.length() > 0.01:
		failures.append("a board piece with its own rout animation is also tilted")
	Models.set_routed(model, true, false)
	if player != null and player.current_animation_position > 0.2:
		failures.append("a repeated routed state restarts the board rout animation")
	for mesh: Node in model.find_children("*", "MeshInstance3D", true, false):
		if not is_equal_approx((mesh as GeometryInstance3D).transparency, 0.45):
			failures.append("a routed piece is not dimmed in every mesh of its rig")
			break
	Models.set_routed(model, false, false)
	if player != null and player.current_animation != "idle":
		failures.append("idle does not resume on the board after a rally")
	var plain_model := plain.get_node("Model") as Node3D
	Models.set_routed(plain_model, true, false)
	if plain_model.rotation.length() < 0.1:
		failures.append("a board piece without a rout animation is not tilted")
	# Отряд, который появился уже дрогнувшим: поза бегства сразу конечная.
	var fresh := Models.unit(5, "fixture_animated", "ground", COLOR)
	root.add_child(fresh)
	var fresh_model := fresh.get_node("Model") as Node3D
	Models.set_routed(fresh_model, true, false, false)
	var fresh_player := Models.animation_player(fresh_model)
	if fresh_player == null or fresh_player.current_animation_position < fresh_player.current_animation_length - 0.01:
		failures.append("a piece that appears routed does not hold the last rout pose")
	for node: Node in [animated, plain, fresh]:
		node.free()


## Детали арены из файла: камень и бетон подкрашены цветом рельефа (как заглушки),
## яркость своя; свет окон и цвет владельца — по своим правилам.
func _arena_props() -> void:
	var terrain := Color(0.75, 0.62, 0.2)
	var rng := RandomNumberGenerator.new()
	var rock := ArenaProps.make("rock_a", rng, terrain, Color.RED)
	if not _has_tag(rock, "Rock"):
		failures.append("the arena rock model file is not used")
		rock.free()
		return
	var body := rock.get_node("Body") as MeshInstance3D
	var materials := {}
	for surface in body.mesh.get_surface_count():
		var material := body.get_active_material(surface) as StandardMaterial3D
		materials[material.resource_name] = material
	var stone: Color = (materials["rock"] as StandardMaterial3D).albedo_color
	var dark: Color = (materials["rock_dark"] as StandardMaterial3D).albedo_color
	if absf(stone.h - terrain.h) > 0.05 or stone.s < 0.25:
		failures.append("an arena rock is not tinted by the terrain colour: %s" % stone)
	if dark.get_luminance() >= stone.get_luminance():
		failures.append("terrain tint loses the material's own brightness")
	if not (materials["lit_windows"] as StandardMaterial3D).albedo_color.is_equal_approx(Color(0.7, 0.7, 0.7)):
		failures.append("lit windows of an arena prop were tinted")
	if not (materials["faction"] as StandardMaterial3D).albedo_color.is_equal_approx(Color.RED):
		failures.append("the owner colour of an arena prop is lost")
	rock.free()


# --- Настоящие файлы -------------------------------------------------------------------------

## Всё, что клиент может попросить, лежит в `res://assets/` под ожидаемым именем: так
## ловится пропущенный или неверно названный файл художника.
func _real_assets(content: Dictionary) -> void:
	var missing: Array = []
	var factions: Array = []
	var units: Array = []
	for faction: Dictionary in content["factions"]:
		factions.append(String(faction["id"]))
		for unit: Dictionary in faction["unit"]:
			units.append(String(unit["id"]))
	for kind: String in units:
		_require("models/units/" + kind, missing)
		_require_icon("units", kind, missing)
	for kind: String in Models.STRUCTURE_SHAPES:
		_require_icon("structures", kind, missing)
		for faction: String in factions:
			if Assets.scene(Models.structure_paths(kind, faction)) == null:
				missing.append("models/structures/%s/%s" % [faction, kind])
	for prop: String in ArenaProps.NAMES:
		_require("models/arena/" + prop, missing)
	for kind: String in Tokens.ORDER_KINDS:
		_require(Tokens.DIR + "order_" + kind, missing)
		_require_icon("orders", kind, missing)
	for kind: String in Tokens.ASSET_KINDS:
		_require(Tokens.DIR + "asset_" + kind, missing)
	for name: String in ["order_back", "objective", "storm"]:
		_require(Tokens.DIR + name, missing)
	_require(DiceTray.MODEL_RELATIVE, missing)
	for faction: String in factions:
		_require("emblems/" + faction, missing)
	for name: String in Icons.RESOURCES:
		_require_icon("resources", name, missing)
	for face: String in DiceTray.FACES:
		_require_icon("faces", face, missing)
	if not missing.is_empty():
		failures.append("asset files the client asks for are missing: %s" % ", ".join(missing))
	_real_units(units)
	_real_die()


func _require(relative: String, missing: Array) -> void:
	if Assets.find(relative, Assets.SCENE_EXTENSIONS).is_empty() or Assets.scene(relative) == null:
		missing.append(relative)


func _require_icon(category: String, icon_name: String, missing: Array) -> void:
	if Icons.texture(category, icon_name) == null:
		missing.append("icons/%s/%s" % [category, icon_name])


## У каждой модели отряда — подсказка масштаба и все четыре анимации.
func _real_units(units: Array) -> void:
	for kind: String in units:
		var model := Assets.instantiate("models/units/" + kind)
		if model == null:
			continue
		if Models.nominal_size(model) <= 0.0:
			failures.append("the unit model %s has no Anchor_Scale" % kind)
		var player := Models.animation_player(model)
		for animation: String in Models.ANIMATIONS:
			if player == null or not player.has_animation(animation):
				failures.append("the unit model %s lacks the %s animation" % [kind, animation])
		model.free()


## Грани настоящего кубика: у каждого треугольника знака (материалы `die_offence`,
## `die_defence`, `die_morale`), лежащего на грани, нормаль смотрит наружу этой грани.
## Набор направлений каждого знака должен совпасть с [constant DiceTray.LAYOUT].
func _real_die() -> void:
	var model := Assets.instantiate(DiceTray.MODEL_RELATIVE)
	if model == null:
		return
	var found := {}
	for node: Node in model.find_children("*", "MeshInstance3D", true, false):
		var mesh_instance := node as MeshInstance3D
		var to_model := Models._to_root(model, mesh_instance)
		for surface in mesh_instance.mesh.get_surface_count():
			var material := mesh_instance.get_active_material(surface)
			var slot := material.resource_name if material != null else ""
			if not slot.begins_with("die_") or not DiceTray.FACES.has(slot.trim_prefix("die_")):
				continue
			var face := slot.trim_prefix("die_")
			var arrays := mesh_instance.mesh.surface_get_arrays(surface)
			var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
			var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
			var count := indices.size() if not indices.is_empty() else vertices.size()
			for t in range(0, count, 3):
				var a := to_model * vertices[indices[t] if not indices.is_empty() else t]
				var b := to_model * vertices[indices[t + 1] if not indices.is_empty() else t + 1]
				var c := to_model * vertices[indices[t + 2] if not indices.is_empty() else t + 2]
				var centre := (a + b + c) / 3.0
				var axis := _main_axis(centre)
				# Нормаль по обходу в Godot: передняя грань — по часовой стрелке.
				var normal := (c - a).cross(b - a).normalized()
				if normal.dot(axis) < 0.9:
					continue
				if not found.has(face):
					found[face] = {}
				found[face][axis] = true
	model.free()
	for face: String in DiceTray.FACES:
		var expected := {}
		for direction: Vector3 in DiceTray.LAYOUT:
			if DiceTray.LAYOUT[direction] == face:
				expected[direction] = true
		var actual: Dictionary = found.get(face, {})
		var same := actual.size() == expected.size()
		for direction: Vector3 in expected:
			same = same and actual.has(direction)
		if not same:
			failures.append("the die model shows %s on %s, the layout wants %s" % [face, actual.keys(), expected.keys()])


## Ось, вдоль которой точка дальше всего от центра (направление грани кубика).
func _main_axis(point: Vector3) -> Vector3:
	var index := point.abs().max_axis_index()
	var axis := Vector3.ZERO
	axis[index] = signf(point[index])
	return axis
