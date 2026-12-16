extends SceneTree
## Галерея второй партии материалов для проверки глазами: кубик, жетоны, эмблемы, детали
## арены, постройки фракций, значки, ключевые позы анимаций. В проверки не входит.
##
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/asset_gallery.gd -- /tmp/m6-shots/assets2
##
## `GALLERY_ONLY` (через запятую: `dice`, `tokens`, `emblems`, `arena`, `structures`,
## `icons`, `anim`, `units`) ограничивает снимки. Материалы красятся по соглашению
## docs/art.md (`faction`, `faction_dark`, `faction_light`, `glow`) своим кодом галереи,
## чтобы снимки не зависели от того, что уже умеет загрузчик игры; `GALLERY_PAINT=game`
## красит через `Models.paint`, как игра.

const COLORS := {
	"wardens": Color(0.25, 0.4, 0.95), "choir": Color(0.7, 0.1, 0.22),
	"remnant": Color(0.45, 0.92, 0.72), "clans": Color(1.0, 0.78, 0.2),
}
const FACTIONS := {
	"wardens": ["watcher", "plated_guard", "siege_ark", "lantern_colossus", "lantern_frigate", "beacon_ship"],
	"choir": ["novice", "blade_cantor", "bone_reaper", "rift_voice", "herald_corvette", "cathedral_cruiser"],
	"remnant": ["glass_husk", "lightbearer", "mirror_strider", "hollow_sovereign", "shard_skiff", "nacre_spire"],
	"clans": ["scrapper", "welder", "junk_crawler", "furnace_walker", "hulk_raft", "chain_hulk"],
}
const ORDERS := ["advance", "deploy", "dominate", "strategize"]
const TOKENS := ["order_advance", "order_deploy", "order_dominate", "order_strategize", "order_back",
	"asset_forge", "asset_cache", "asset_reinforcement", "objective", "storm"]
const PROPS := ["rock_a", "rock_b", "wall_ruin", "trench_straight", "sandbags", "wall_segment",
	"tower", "keep", "bunker", "city_block", "factory_hall", "chimney", "wreck_ground",
	"debris_ship", "asteroid"]
const TILE := 800

var out_dir := "/tmp/m6-shots/assets2"
var camera: Camera3D
var stage: Node3D
var items: Node3D
var only: Array = []
var game_paint := false


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	var filter := OS.get_environment("GALLERY_ONLY")
	if not filter.is_empty():
		only = Array(filter.split(","))
	game_paint = OS.get_environment("GALLERY_PAINT") == "game"
	_build_stage()
	await _frames(3)
	if _want("dice"):
		await _dice()
	if _want("tokens"):
		await _tokens()
	if _want("emblems"):
		await _emblems()
	if _want("arena"):
		await _arena()
	if _want("structures"):
		await _structures()
	if _want("units"):
		await _units()
	if _want("anim"):
		await _animations()
	if _want("icons"):
		await _icons()
	quit(0)


func _want(part: String) -> bool:
	return only.is_empty() or only.has(part)


# --- Сцены ---------------------------------------------------------------------------------

func _dice() -> void:
	_clear()
	var scene := _load("res://assets/models/dice/die.glb")
	if scene == null:
		return
	# Шесть кубиков, у каждого вверх смотрит своя грань по `DiceTray.LAYOUT`; ребро как в лотке.
	var index := 0
	for direction: Vector3 in DiceTray.LAYOUT:
		var die := scene.instantiate() as Node3D
		die.scale = Vector3.ONE * DiceTray.DIE_SIZE
		var up := Quaternion(direction, Vector3.UP) if direction != Vector3.DOWN else Quaternion(Vector3.RIGHT, PI)
		die.quaternion = up
		die.position = Vector3((index - 2.5) * 0.7, DiceTray.DIE_SIZE / 2.0, 0)
		items.add_child(die)
		index += 1
	_look(Vector3(0, 0.2, 0), Vector3(0.0, 2.2, 2.6), 34.0)
	await _shot("01_dice_faces_up")
	_look(Vector3(0, 0.2, 0), Vector3(1.6, 1.0, 2.4), 34.0)
	await _shot("02_dice_three_quarter")
	# С расстояния боевой камеры: кубики мелкие.
	_look(Vector3(0, 0.2, 0), Vector3(0.0, 5.5, 8.0), 34.0)
	await _shot("03_dice_combat_distance")


func _tokens() -> void:
	_clear()
	var column := 0
	for token: String in TOKENS:
		var scene := _load("res://assets/models/tokens/%s.glb" % token)
		if scene == null:
			continue
		if token == "storm":
			# Шторм длиной в сторону клетки (12 м): в ряду жетонов он уменьшен до шага ряда
			# и стоит одной стороной.
			var storm := scene.instantiate() as Node3D
			var length := maxf(Models.measure(storm).size.x, 0.01)
			var holder := Node3D.new()
			holder.add_child(storm)
			holder.scale = Vector3.ONE * (1.1 / length)
			holder.position = Vector3((column - 4.5) * 1.25, 0.0, 0.0)
			items.add_child(holder)
			column += 1
			continue
		for row in 2:
			var node := scene.instantiate() as Node3D
			_paint(node, COLORS.values()[column % 4])
			var holder := Node3D.new()
			holder.add_child(node)
			holder.position = Vector3((column - 4.5) * 1.25, 0.0, row * 1.5)
			if row == 1:
				# Нижняя сторона: перевернуть и поднять.
				node.rotation.z = PI
				node.position.y = 0.16
			items.add_child(holder)
		column += 1
	_look(Vector3(0, 0, 0.7), Vector3(0.0, 9.0, 4.0), 40.0)
	await _shot("05_tokens_both_sides")
	_look(Vector3(-3.2, 0, 0.4), Vector3(0.0, 3.2, 2.6), 40.0)
	await _shot("06_tokens_orders_close")
	_look(Vector3(2.6, 0, 0.4), Vector3(0.0, 3.2, 2.6), 40.0)
	await _shot("07_tokens_assets_close")


func _emblems() -> void:
	_clear()
	(stage.get_node("Ground") as Node3D).visible = false
	var column := 0
	for faction: String in COLORS:
		for row in 2:
			var scene := _load("res://assets/emblems/%s.glb" % faction)
			if scene == null:
				continue
			var node := scene.instantiate() as Node3D
			_paint(node, COLORS[faction])
			node.position = Vector3((column - 1.5) * 3.2, 1.6 - row * 3.4, 0)
			if row == 1:
				node.rotation.y = -0.7
			items.add_child(node)
		column += 1
	_look(Vector3(0, -0.1, 0), Vector3(0.0, 0.0, 14.5), 34.0)
	await _shot("10_emblems_front_and_turned")
	_look(Vector3(-3.2, 1.6, 0), Vector3(1.6, 0.0, 6.2), 34.0)
	await _shot("11_emblems_wardens_choir")
	_look(Vector3(3.2, 1.6, 0), Vector3(-1.6, 0.0, 6.2), 34.0)
	await _shot("12_emblems_remnant_clans")
	# Как в заставке: через `Emblems.make` (краска игры).
	_clear()
	column = 0
	for faction: String in COLORS:
		var emblem := Emblems.make(faction, COLORS[faction])
		emblem.position = Vector3((column - 1.5) * 3.2, 0, 0)
		items.add_child(emblem)
		column += 1
	_look(Vector3(0, 0, 0), Vector3(0.0, 0.0, 11.0), 34.0)
	await _shot("13_emblems_game_loader")
	(stage.get_node("Ground") as Node3D).visible = true


func _arena() -> void:
	_clear()
	var rng := RandomNumberGenerator.new()
	rng.seed = 3
	var spots := {
		"rock_a": Vector3(-14, 0, 6), "rock_b": Vector3(-10, 0, 6), "sandbags": Vector3(-6, 0, 6),
		"trench_straight": Vector3(-1, 0, 6), "wreck_ground": Vector3(4, 0, 6), "debris_ship": Vector3(8.5, 0, 6),
		"asteroid": Vector3(13, 1.5, 6), "bunker": Vector3(-13, 0, 0), "wall_ruin": Vector3(-7, 0, 0),
		"wall_segment": Vector3(-2, 0, 0), "tower": Vector3(2, 0, 0), "keep": Vector3(8, 0, 0),
		"chimney": Vector3(14, 0, 0), "city_block": Vector3(-9, 0, -14), "factory_hall": Vector3(10, 0, -14),
	}
	for prop: String in PROPS:
		var node := ArenaProps.make(prop, rng, Color(0.45, 0.43, 0.4), COLORS["wardens"])
		if not game_paint:
			_paint(node, COLORS["wardens"])
		node.position = spots[prop]
		items.add_child(node)
	# Мерка: пехотинец арены (1,75 м) рядом с деталями.
	for x: float in [-11.8, -4.0, 0.2, 5.6]:
		var figure := Models.unit_model("watcher", "ground", COLORS["wardens"])
		var box := Models.measure(figure)
		figure.scale = Vector3.ONE * (1.75 / box.size.y)
		figure.position = Vector3(x, 0, 2.5)
		items.add_child(figure)
	_look(Vector3(0, 1.5, 3), Vector3(0.0, 9.0, 19.0), 40.0)
	await _shot("20_arena_props_front_rows")
	_look(Vector3(0, 4.0, -12), Vector3(0.0, 10.0, 34.0), 40.0)
	await _shot("21_arena_props_background")
	_look(Vector3(-9, 1.0, 5), Vector3(2.0, 4.0, 9.0), 40.0)
	await _shot("22_arena_props_left_close")
	_look(Vector3(6, 1.0, 5), Vector3(-2.0, 4.0, 10.0), 40.0)
	await _shot("23_arena_props_right_close")
	_look(Vector3(2, 2.5, 0), Vector3(3.0, 5.0, 13.0), 40.0)
	await _shot("24_arena_props_fortress")
	_look(Vector3(-10, 1.5, 0), Vector3(-2.0, 4.0, 9.0), 40.0)
	await _shot("25_arena_props_bunker_ruin")


func _structures() -> void:
	_clear()
	var row := 0
	var kinds := ["bastion", "city", "factory"]
	for faction: String in COLORS:
		for column in kinds.size():
			var path := "res://assets/models/structures/%s/%s.glb" % [faction, kinds[column]]
			var scene := _load(path)
			if scene == null:
				scene = _load("res://assets/models/structures/%s.glb" % kinds[column])
			var node := scene.instantiate() as Node3D
			_paint(node, COLORS[faction])
			node.scale = Vector3.ONE * 2.0
			node.position = Vector3((column - 1.0) * 2.2 + (row - 1.5) * 0.0, 0, (row - 1.5) * 2.2)
			node.set_meta("sheet", "%s_%s" % [faction, kinds[column]])
			items.add_child(node)
		row += 1
	_look(Vector3(0, 0.4, 0), Vector3(5.5, 6.5, 8.5), 36.0)
	await _shot("30_structures_all")
	_look(Vector3(0, 0.3, 0), Vector3(0.0, 13.0, 2.0), 36.0)
	await _shot("31_structures_board_distance")
	await _sheet("32_structures_sheet", 3, Vector3(0.9, 0.6, 1.0))
	await _sheet("33_structures_back", 3, Vector3(-0.9, 0.5, -1.0))


func _units() -> void:
	for faction: String in FACTIONS:
		_clear()
		for kind: String in FACTIONS[faction]:
			var scene := _load("res://assets/models/units/%s.glb" % kind)
			var node := scene.instantiate() as Node3D
			_paint(node, COLORS[faction])
			node.position = Vector3(items.get_child_count() * 3.0, 0, 0)
			node.set_meta("sheet", kind)
			items.add_child(node)
		await _sheet("4%d_units_%s_sheet" % [FACTIONS.keys().find(faction), faction], 3, Vector3(0.9, 0.5, -1.0))
		await _sheet("5%d_units_%s_side" % [FACTIONS.keys().find(faction), faction], 3, Vector3(1.0, 0.1, 0.0))


## Ключевые позы: начало, середина и три четверти `idle`, середина `attack`.
func _animations() -> void:
	for faction: String in FACTIONS:
		_clear()
		var names: Array = []
		for kind: String in FACTIONS[faction]:
			var scene := _load("res://assets/models/units/%s.glb" % kind)
			var probe := scene.instantiate() as Node3D
			var player := probe.find_child("AnimationPlayer", true, false) as AnimationPlayer
			var list := player.get_animation_list() if player != null else PackedStringArray()
			names.append("%s: %s" % [kind, ", ".join(list)])
			var animated := player != null
			probe.free()
			if not animated:
				continue
			for pose: Array in [["idle", 0.0], ["idle", 0.5], ["attack", 0.4]]:
				var node := scene.instantiate() as Node3D
				_paint(node, COLORS[faction])
				var anim := node.find_child("AnimationPlayer", true, false) as AnimationPlayer
				var clip := String(pose[0])
				if anim.has_animation(clip):
					anim.play(clip)
					anim.seek(anim.get_animation(clip).length * float(pose[1]), true)
					anim.pause()
				node.position = Vector3(items.get_child_count() * 3.0, 0, 0)
				node.set_meta("sheet", "%s_%s_%d" % [kind, clip, int(float(pose[1]) * 100)])
				items.add_child(node)
		print("gallery: animations ", names, " poses ", items.get_child_count())
		await _sheet("6%d_anim_%s" % [FACTIONS.keys().find(faction), faction], 6, Vector3(0.9, 0.4, -1.0), 400)


func _icons() -> void:
	_clear()
	var layer := CanvasLayer.new()
	root.add_child(layer)
	var panel := ColorRect.new()
	panel.color = Color(0.09, 0.1, 0.13)
	panel.size = Vector2(1600, 900)
	layer.add_child(panel)
	var groups := [["units", [], true], ["structures", ["bastion", "city", "factory"], false],
		["resources", Icons.RESOURCES, false],
		["orders", ORDERS, false], ["faces", ["offence", "defence", "morale"], false]]
	var y := 16.0
	for faction: String in FACTIONS:
		var x := 16.0
		for kind: String in FACTIONS[faction]:
			x = _icon_set(panel, "units", kind, Vector2(x, y), COLORS[faction]) + 24.0
		y += 110.0
	var x2 := 16.0
	for group: Array in groups:
		if bool(group[2]):
			continue
		for icon_name: String in group[1]:
			var tint := Color(0.85, 0.87, 0.92)
			if String(group[0]) == "resources":
				tint = Glyph.COLORS.get(icon_name, tint)
			elif String(group[0]) == "faces":
				tint = FaceIcon.COLORS.get(icon_name, tint)
			x2 = _icon_set(panel, String(group[0]), icon_name, Vector2(x2, y), tint) + 14.0
			if x2 > 1420.0:
				x2 = 16.0
				y += 110.0
		x2 += 30.0
	# Нижняя строка: значки отрядов мелко в ряд, как в окошке мира (16 и 20 точек).
	y += 120.0
	var x3 := 16.0
	for size: float in [16.0, 20.0, 24.0]:
		for faction: String in FACTIONS:
			for kind: String in FACTIONS[faction]:
				var icon := Icons.make("units", kind, "ground", size, COLORS[faction])
				icon.position = Vector2(x3, y)
				icon.size = Vector2(size, size)
				panel.add_child(icon)
				x3 += size + 6.0
		x3 = 16.0
		y += size + 10.0
	await _frames(3)
	await _shot("70_icon_sheet")
	layer.queue_free()


func _icon_set(panel: Control, category: String, icon_name: String, at: Vector2, tint: Color) -> float:
	var x := at.x
	for size: float in [64.0, 32.0, 24.0]:
		var icon := Icons.make(category, icon_name, "dot", size, tint)
		icon.position = Vector2(x, at.y)
		icon.size = Vector2(size, size)
		panel.add_child(icon)
		x += size + 6.0
	var label := Label.new()
	label.text = icon_name
	label.add_theme_font_size_override("font_size", 11)
	label.modulate = Color(0.6, 0.62, 0.7)
	label.position = Vector2(at.x, at.y + 70.0)
	panel.add_child(label)
	return maxf(x, at.x + label.text.length() * 6.5)


# --- Основа --------------------------------------------------------------------------------

func _load(path: String) -> PackedScene:
	if not ResourceLoader.exists(path):
		print("gallery: missing ", path)
		return null
	return load(path) as PackedScene


## Краска по соглашению: `faction*` — цвет фракции с собственной шероховатостью материала,
## `faction_dark*` / `faction_light*` — темнее и светлее, `glow*` — свечение.
func _paint(node: Node, color: Color) -> void:
	if game_paint:
		Models.paint(node, color)
		return
	for child in node.find_children("*", "MeshInstance3D", true, false):
		var mesh_instance := child as MeshInstance3D
		for surface in mesh_instance.mesh.get_surface_count():
			var source := mesh_instance.mesh.surface_get_material(surface) as StandardMaterial3D
			if source == null:
				continue
			var slot := source.resource_name
			if not (slot.begins_with("faction") or slot.begins_with("glow")):
				continue
			var material := source.duplicate() as StandardMaterial3D
			if slot.begins_with("faction_dark"):
				material.albedo_color = color.darkened(0.45)
			elif slot.begins_with("faction_light"):
				material.albedo_color = color.lightened(0.4)
			elif slot.begins_with("faction"):
				material.albedo_color = color
			else:
				var bright := color.lightened(0.35)
				material.albedo_color = bright
				material.emission_enabled = true
				material.emission = bright
				material.emission_energy_multiplier = 2.5
			mesh_instance.set_surface_override_material(surface, material)


func _clear() -> void:
	for child in items.get_children():
		items.remove_child(child)
		child.queue_free()


func _build_stage() -> void:
	stage = Node3D.new()
	root.add_child(stage)
	var environment := Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = Color(0.1, 0.11, 0.13)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.62, 0.66, 0.74)
	environment.ambient_light_energy = 0.3
	environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	var world := WorldEnvironment.new()
	world.environment = environment
	stage.add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48, -35, 0)
	sun.light_energy = 0.85
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 80.0
	stage.add_child(sun)
	var fill := DirectionalLight3D.new()
	fill.rotation_degrees = Vector3(-25, 120, 0)
	fill.light_energy = 0.22
	fill.light_color = Color(0.75, 0.85, 1.0)
	stage.add_child(fill)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(200, 200)
	ground.mesh = plane
	var ground_material := StandardMaterial3D.new()
	ground_material.albedo_color = Color(0.2, 0.2, 0.21)
	ground_material.roughness = 0.95
	ground.material_override = ground_material
	ground.name = "Ground"
	stage.add_child(ground)
	items = Node3D.new()
	items.name = "Items"
	stage.add_child(items)
	camera = Camera3D.new()
	camera.near = 0.02
	camera.far = 300.0
	stage.add_child(camera)
	camera.make_current()


func _look(target: Vector3, offset: Vector3, fov: float) -> void:
	camera.fov = fov
	camera.position = target + offset
	camera.look_at(target, Vector3.UP)


## Лист: каждый предмет сцены снимается один, плитки собираются в одну картинку.
func _sheet(name: String, columns: int, direction: Vector3, tile := TILE) -> void:
	var nodes := items.get_children()
	if nodes.is_empty():
		return
	var sheet := Image.create(tile * columns, tile * ceili(nodes.size() / float(columns)), false, Image.FORMAT_RGBA8)
	for index in nodes.size():
		for other in nodes:
			(other as Node3D).visible = other == nodes[index]
		var node := nodes[index] as Node3D
		var box := Models.measure(node)
		var middle := node.position + (box.position + box.size * 0.5) * node.scale.x
		var radius := box.size.length() * 0.5 * node.scale.x
		_look(middle, direction.normalized() * radius * 3.4, 34.0)
		await RenderingServer.frame_post_draw
		var image := root.get_texture().get_image()
		image.convert(Image.FORMAT_RGBA8)
		var side := mini(image.get_width(), image.get_height())
		var crop := image.get_region(Rect2i((image.get_width() - side) / 2, (image.get_height() - side) / 2, side, side))
		crop.resize(tile, tile, Image.INTERPOLATE_LANCZOS)
		sheet.blit_rect(crop, Rect2i(0, 0, tile, tile), Vector2i((index % columns) * tile, (index / columns) * tile))
	for other in nodes:
		(other as Node3D).visible = true
	var path := "%s/%s.png" % [out_dir, name]
	sheet.save_png(path)
	print("saved ", path)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await _frames(2)
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	print("saved ", path)
