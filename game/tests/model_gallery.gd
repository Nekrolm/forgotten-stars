extends SceneTree
## Галерея моделей для проверки глазами: все отряды и постройки загружаются через `Models`
## точно так же, как в игре, и снимаются общим планом, по фракциям, по одной (вид в три
## четверти и сбоку) и сверху с «расстояния стола». В проверки не входит: нужна графика.
##
##   xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
##     --resolution 1600x900 --script res://tests/model_gallery.gd -- /tmp/m6-shots/models
##
## `GALLERY_ONLY` (через запятую: идентификаторы фракций, `structures`) ограничивает
## листы с отдельными моделями.

const FACTIONS := {
	"wardens": ["watcher", "plated_guard", "siege_ark", "lantern_colossus", "lantern_frigate", "beacon_ship"],
	"choir": ["novice", "blade_cantor", "bone_reaper", "rift_voice", "herald_corvette", "cathedral_cruiser"],
	"remnant": ["glass_husk", "lightbearer", "mirror_strider", "hollow_sovereign", "shard_skiff", "nacre_spire"],
	"clans": ["scrapper", "welder", "junk_crawler", "furnace_walker", "hulk_raft", "chain_hulk"],
}
const SHIPS := ["lantern_frigate", "beacon_ship", "herald_corvette", "cathedral_cruiser", "shard_skiff",
	"nacre_spire", "hulk_raft", "chain_hulk"]
const STRUCTURES := ["bastion", "city", "factory"]
const SPACING := 1.7
const ROW := 2.4
const TILE := 800

var out_dir := "/tmp/m6-shots/models"
var camera: Camera3D
var pieces: Dictionary = {}
var rows: Dictionary = {}
var stage: Node3D


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		out_dir = args[0]
	DirAccess.make_dir_recursive_absolute(out_dir)
	_build_stage()
	await _frames(4)
	var missing: Array = []
	for key: String in pieces:
		if not (pieces[key] as Node3D).get_meta("from_file", false):
			missing.append(key)
	print("gallery: models from files ", pieces.size() - missing.size(), ", placeholders ", missing)
	# Общий план и «расстояние стола».
	var center := Vector3(0, 0.3, ROW * 2.0)
	_look(center, Vector3(0.0, 9.5, 11.5), 38.0)
	await _shot("00_gallery")
	_look(center + Vector3(0, 0, 0.4), Vector3(0.0, 21.0, 4.0), 38.0)
	await _shot("01_board_distance")
	var only := OS.get_environment("GALLERY_ONLY")
	var groups: Array = FACTIONS.keys() + ["structures"]
	if not only.is_empty():
		groups = Array(only.split(","))
	var index := 0
	for group: String in groups:
		var z: float = rows[group]
		_look(Vector3(0, 0.45, z), Vector3(3.2, 2.6, -5.2), 40.0)
		await _shot("1%d_%s_row" % [index, group])
		_look(Vector3(0, 0.3, z), Vector3(0.0, 7.5, -0.6), 40.0)
		await _shot("1%d_%s_top" % [index, group])
		await _sheet(group, "2%d_%s_sheet" % [index, group], Vector3(0.9, 0.55, -1.0))
		await _sheet(group, "3%d_%s_side" % [index, group], Vector3(1.0, 0.12, 0.0))
		await _sheet(group, "4%d_%s_back" % [index, group], Vector3(-0.8, 0.7, 1.0))
		index += 1
	quit(0)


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
	sun.rotation_degrees = Vector3(-48, 145, 0)
	sun.light_energy = 0.85
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 40.0
	stage.add_child(sun)
	var fill := DirectionalLight3D.new()
	fill.rotation_degrees = Vector3(-25, -60, 0)
	fill.light_energy = 0.22
	fill.light_color = Color(0.75, 0.85, 1.0)
	stage.add_child(fill)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(60, 60)
	ground.mesh = plane
	var ground_material := StandardMaterial3D.new()
	ground_material.albedo_color = Color(0.2, 0.2, 0.21)
	ground_material.roughness = 0.95
	ground.material_override = ground_material
	ground.name = "Ground"
	stage.add_child(ground)
	camera = Camera3D.new()
	camera.near = 0.02
	stage.add_child(camera)
	camera.make_current()
	var id := 1
	var row := 0
	for faction: String in FACTIONS:
		var color: Color = SectorMap.FACTION_COLORS[faction]
		var kinds: Array = FACTIONS[faction]
		rows[faction] = row * ROW
		for column in kinds.size():
			var kind: String = kinds[column]
			var unit_class := "ship" if SHIPS.has(kind) else "ground"
			var piece := Models.unit(id, kind, unit_class, color)
			piece.set_meta("from_file", ResourceLoader.exists(Models.UNIT_DIR + kind + ".glb"))
			_place(piece, kind, Vector3((column - 2.5) * SPACING, 0, row * ROW))
			id += 1
		row += 1
	# Постройки: по одной в цвете каждой фракции (модель у построек общая).
	rows["structures"] = row * ROW
	var column := 0
	for faction: String in FACTIONS:
		for kind: String in STRUCTURES:
			if column >= 6:
				break
			var piece := Models.structure(id, kind, SectorMap.FACTION_COLORS[faction])
			piece.set_meta("from_file", ResourceLoader.exists(Models.STRUCTURE_DIR + kind + ".glb"))
			_place(piece, "%s_%s" % [kind, faction], Vector3((column - 2.5) * SPACING, 0, row * ROW))
			id += 1
			column += 1


func _place(piece: Node3D, key: String, at: Vector3) -> void:
	stage.add_child(piece)
	piece.position = at
	# Как на карте: фигуры увеличены в `SectorMap.PIECE_SCALE` раз.
	piece.scale = Vector3.ONE * SectorMap.PIECE_SCALE
	pieces[key] = piece
	# Отметка точки привязки `Anchor_Top`: маленький шарик, чтобы видеть её на снимках.
	var marker := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = 0.012
	sphere.height = 0.024
	marker.mesh = sphere
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = Color(1, 1, 1)
	marker.material_override = material
	marker.name = "TopMarker"
	(piece.get_node("Anchor_Top") as Node3D).add_child(marker)


func _look(target: Vector3, offset: Vector3, fov: float) -> void:
	camera.fov = fov
	camera.position = target + offset
	camera.look_at(target, Vector3.UP)


## Лист отдельных моделей группы: каждая снимается одна, плитки собираются в одну картинку.
func _sheet(group: String, name: String, direction: Vector3) -> void:
	var keys: Array = []
	for key: String in pieces:
		var piece: Node3D = pieces[key]
		if is_equal_approx(piece.position.z, float(rows[group])):
			keys.append(key)
	var columns := 3
	var sheet := Image.create(TILE * columns, TILE * ceili(keys.size() / float(columns)), false, Image.FORMAT_RGBA8)
	for index in keys.size():
		for key: String in pieces:
			(pieces[key] as Node3D).visible = key == keys[index]
		var piece: Node3D = pieces[keys[index]]
		var model := piece.get_node("Model") as Node3D
		var box := Models.measure(model)
		var size := box.size * piece.scale.x
		var middle := piece.position + (box.position + box.size * 0.5) * piece.scale.x
		var radius := size.length() * 0.5
		_look(middle, direction.normalized() * radius * 3.4, 34.0)
		await RenderingServer.frame_post_draw
		var image := root.get_texture().get_image()
		image.convert(Image.FORMAT_RGBA8)
		var side := mini(image.get_width(), image.get_height())
		var crop := image.get_region(Rect2i((image.get_width() - side) / 2, (image.get_height() - side) / 2, side, side))
		crop.resize(TILE, TILE, Image.INTERPOLATE_LANCZOS)
		sheet.blit_rect(crop, Rect2i(0, 0, TILE, TILE), Vector2i((index % columns) * TILE, (index / columns) * TILE))
	for key: String in pieces:
		(pieces[key] as Node3D).visible = true
	var path := "%s/%s.png" % [out_dir, name]
	sheet.save_png(path)
	print("saved ", path)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var path := "%s/%s.png" % [out_dir, name]
	image.save_png(path)
	print("saved ", path)
