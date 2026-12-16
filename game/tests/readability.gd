extends SceneTree
## Читаемость карты без графики: у каждой области поля есть плашка с данными из вида
## партии (название, вместимость, доход, ресурс, цели) и плашки не ловят мышь; легенда
## в левом верхнем углу объясняет каждый значок ресурса, сворачивается и прячется в бою;
## у значка отряда есть уровень; таблица отрядов панели фракции — со значками; своя
## панель — со значками ресурсов; окошко области делит войска (корабли) и постройки;
## шторм движется (клип `idle` модели и своё движение поверх неё); петля боя своя у боя
## на мире и в пустоте.
## Запуск: godot --headless --path game --script res://tests/readability.gd

const GAME := {"seed": 5, "seats": ["aggressive", "human", "aggressive", "random"],
	"factions": ["choir", "remnant", "clans", "wardens"]}
const TEST_ROOT := "user://readability_assets/"

var failures: Array[String] = []
var content: Dictionary = {}


func _initialize() -> void:
	create_timer(120.0).timeout.connect(func() -> void:
		printerr("FAIL: readability test timed out")
		quit(1))
	Texts.ensure_loaded()
	content = JSON.parse_string(StarsSession.content())
	Models.set_levels(content)
	var started := Time.get_ticks_msec()
	_unit_icons_show_level()
	await process_frame
	_faction_tables_have_icons()
	_storm_plays_idle()
	_combat_tracks()
	await _game_screen()
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("readability test passed in %d ms" % (Time.get_ticks_msec() - started))
	quit(1 if not failures.is_empty() else 0)


func _frames(count: int) -> void:
	for _i in count:
		await process_frame


# --- Значки отрядов ------------------------------------------------------------------------

## Значок отряда несёт уровень из данных игры; уровень можно задать явно; у неизвестного
## вида без уровня значка уровня нет.
func _unit_icons_show_level() -> void:
	for faction: Dictionary in content["factions"]:
		for unit: Dictionary in faction["unit"]:
			var icon := Icons.unit(String(unit["id"]), String(unit["class"]), 28.0)
			var badge := icon.get_node_or_null("Level") as Label
			if badge == null or badge.text != str(int(unit["level"])):
				failures.append("unit icon %s has no level %d" % [unit["id"], int(unit["level"])])
			icon.free()
	var explicit := Icons.unit("no_such_unit", "ship", 20.0, Color.WHITE, 2)
	if explicit.get_node_or_null("Level") == null or (explicit.get_node("Level") as Label).text != "2":
		failures.append("an explicit unit level is not shown")
	explicit.free()
	var unknown := Icons.unit("no_such_unit", "ground", 20.0)
	if unknown.get_node_or_null("Level") != null:
		failures.append("a unit of unknown level shows a level")
	unknown.free()


## Таблица отрядов справочника фракции: в каждой строке значок отряда с уровнем; у построек
## тоже значки.
func _faction_tables_have_icons() -> void:
	var panel := FactionPanel.new()
	root.add_child(panel)
	for faction: Dictionary in content["factions"]:
		panel.open_reference(String(faction["id"]), content)
		var grid := panel.find_child("Units", true, false) as GridContainer
		if grid == null:
			failures.append("faction %s reference has no unit table" % faction["id"])
			continue
		for unit: Dictionary in faction["unit"]:
			var icon := grid.get_node_or_null("Icon_" + String(unit["id"]))
			if icon == null or icon.get_node_or_null("Level") == null:
				failures.append("unit table of %s has no icon with level for %s" % [faction["id"], unit["id"]])
	panel.queue_free()


# --- Шторм ---------------------------------------------------------------------------------

## Модель шторма с клипом `idle` играет его по кругу; поверх модели — своё движение:
## пульс свечения на копиях материалов (общий ресурс не меняется); своей завесы у такой
## модели нет (у неё свои), у статичной модели — есть.
func _storm_plays_idle() -> void:
	DirAccess.make_dir_recursive_absolute(TEST_ROOT + "models/tokens")
	var model := Node3D.new()
	model.name = "storm"
	var body := MeshInstance3D.new()
	body.name = "Body"
	var box := BoxMesh.new()
	box.size = Vector3(1.0, 0.5, 0.2)
	var glow := StandardMaterial3D.new()
	glow.emission_enabled = true
	glow.emission = Color(0.6, 0.3, 1.0)
	box.material = glow
	body.mesh = box
	model.add_child(body)
	body.owner = model
	var player := AnimationPlayer.new()
	player.name = "AnimationPlayer"
	var library := AnimationLibrary.new()
	var idle := Animation.new()
	idle.length = 2.0
	var track := idle.add_track(Animation.TYPE_VALUE)
	idle.track_set_path(track, "Body:position:y")
	idle.track_insert_key(track, 0.0, 0.0)
	idle.track_insert_key(track, 1.0, 0.1)
	library.add_animation("idle", idle)
	player.add_animation_library("", library)
	model.add_child(player)
	player.owner = model
	var packed := PackedScene.new()
	packed.pack(model)
	ResourceSaver.save(packed, TEST_ROOT + "models/tokens/storm.tscn")
	model.free()
	Assets.overrides = [TEST_ROOT]
	Assets.overrides_only = true
	Assets.clear_cache()
	var storm := Node3D.new()
	storm.name = "Storm_test"
	root.add_child(storm)
	var made := Tokens.storm(12.0)
	if made == null:
		failures.append("the test storm model was not found")
	else:
		storm.add_child(made)
		var animation := Models.animation_player(made)
		if animation == null or not animation.is_playing() or animation.current_animation != "idle":
			failures.append("the storm model does not play its idle clip")
		elif animation.get_animation("idle").loop_mode != Animation.LOOP_LINEAR:
			failures.append("the storm idle clip does not loop")
		var veil := ShaderMaterial.new()
		var motion := StormMotion.attach(storm, made, veil)
		if motion.pulsing() != 1:
			failures.append("storm motion pulses %d glowing materials, not 1" % motion.pulsing())
		var mesh := made.get_node("Body") as MeshInstance3D
		if mesh.get_surface_override_material(0) == null or mesh.get_surface_override_material(0) == mesh.mesh.surface_get_material(0):
			failures.append("storm motion changes the shared model material")
		# У модели со своим клипом свои завесы: своя завеса не ставится, движение есть.
		if storm.get_node_or_null("Motion") == null:
			failures.append("the storm has no motion node")
		if storm.get_node_or_null("Veil") != null:
			failures.append("an animated storm model gets a second veil")
	storm.free()
	# Статичная модель: движение и своя бегущая завеса позади.
	var still := Node3D.new()
	still.name = "Storm_still"
	root.add_child(still)
	var plain := Node3D.new()
	var plain_body := MeshInstance3D.new()
	plain_body.mesh = BoxMesh.new()
	plain.add_child(plain_body)
	still.add_child(plain)
	StormMotion.attach(still, plain, ShaderMaterial.new())
	if still.get_node_or_null("Veil") == null or still.get_node_or_null("Motion") == null:
		failures.append("a still storm model has no veil or motion node")
	still.free()
	Assets.overrides = []
	Assets.overrides_only = false
	Assets.clear_cache()


# --- Музыка --------------------------------------------------------------------------------

## Петли боя на мире и в пустоте разные и лежат в проекте; без графики звук не играет,
## но просьба о петле запоминается.
func _combat_tracks() -> void:
	var ground := Sound.combat_track(true)
	var space := Sound.combat_track(false)
	if ground != Sound.COMBAT_GROUND or space != Sound.COMBAT_VOID:
		failures.append("combat tracks are %s and %s" % [ground, space])
	for track: String in [ground, space, "map"]:
		if Sound.resolve("music", track).is_empty():
			failures.append("music %s has no file" % track)
	Sound.music(ground)
	if Sound.current_music() != ground:
		failures.append("the music request is not remembered without graphics")


# --- Экран партии --------------------------------------------------------------------------

func _game_screen() -> void:
	Launch.new_game(GAME)
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	await process_frame
	var client: GameClient = game.get_node("GameClient")
	client.autosave = false
	client.bot_delay = 0.0
	for _i in 600:
		await process_frame
		client.queue.skip()
		if String(client.request.get("decision", "")) == "place_order":
			break
	if Sound.current_music() != "map":
		failures.append("the game screen plays %s, not map" % Sound.current_music())
	var map: SectorMap = game.get_node("SectorMap")
	var hud: Hud = game.get_node("Hud")
	map.rig.overview(true)
	await _frames(3)
	_check_plates(map, client)
	_check_legend(hud, client)
	_check_panel(hud)
	_check_tip(hud, map, client)
	_check_storms(map, client)
	game.queue_free()
	await process_frame


## Плашка у каждой области с данными вида партии; на обзоре плашки видны, мышь сквозь них
## проходит; в строгом фокусе боя и на крупном плане они спрятаны.
func _check_plates(map: SectorMap, client: GameClient) -> void:
	var view := client.shown_view
	var tokens := {}
	for token: Dictionary in view.get("objectives", []):
		(tokens.get_or_add(int(token["area"]), []) as Array).append(int(token["owner"]))
	var shown := 0
	for area: Dictionary in view["board"]["areas"]:
		var id := int(area["id"])
		var plate := map.plates.plate(id)
		if plate == null:
			failures.append("area %d has no plate" % id)
			continue
		var data: Dictionary = plate.get_meta("data", {})
		var def: Dictionary = area["def"]
		var world: bool = def["kind"] == "world"
		var want := {
			"name": client.names.area(id) if world else "",
			"capacity": int(view["areas"][id]["capacity"]),
			"materiel": int(def.get("materiel", 0)),
			"asset": String(def["asset"]) if def.get("asset") != null else "",
			"objectives": tokens.get(id, []),
		}
		for key: String in want:
			if str(data.get(key)) != str(want[key]):
				failures.append("plate %d shows %s = %s, not %s" % [id, key, data.get(key), want[key]])
		var value := plate.find_child("Value", true, false) as Label
		if value == null or value.text != str(want["capacity"]):
			failures.append("plate %d has no capacity number" % id)
		if world and (plate.find_child("Name", true, false) as Label).text != want["name"]:
			failures.append("plate %d has no name" % id)
		if (plate.find_child("Asset", true, false) != null) != not String(want["asset"]).is_empty():
			failures.append("plate %d shows the resource icon wrongly" % id)
		var marks := plate.find_children("Objective", "", true, false).size()
		if marks != (want["objectives"] as Array).size():
			failures.append("plate %d shows %d objectives for %d" % [id, marks, (want["objectives"] as Array).size()])
		for node in [plate] + plate.find_children("*", "Control", true, false):
			if (node as Control).mouse_filter != Control.MOUSE_FILTER_IGNORE:
				failures.append("plate %d catches the mouse (%s)" % [id, node.name])
				break
		if plate.visible:
			shown += 1
	if shown == 0:
		failures.append("no plate is visible on the overview")
	var world_area := -1
	for area: Dictionary in view["board"]["areas"]:
		if area["def"]["kind"] == "world":
			world_area = int(area["id"])
			break
	map.set_focus([map.area_system(world_area)], [world_area])
	map.plates.place()
	if map.plates.plate(world_area).visible:
		failures.append("a plate is shown in the combat focus")
	map.clear_focus()
	map.rig.focus(map.area_center(world_area), 5.0, true)
	map.plates.place()
	if map.plates.plate(world_area).visible:
		failures.append("a plate is shown on the close-up")
	map.rig.overview(true)
	map.plates.place()


## Легенда в левом верхнем углу: значок каждого ресурса поля, вместимость, доход и цель;
## сворачивается; в бою спрятана.
func _check_legend(hud: Hud, client: GameClient) -> void:
	var legend := hud.legend
	if legend == null or not legend.is_visible_in_tree():
		failures.append("the map key is not shown")
		return
	var rect := legend.get_global_rect()
	if rect.position.x > 40.0 or rect.position.y > 80.0:
		failures.append("the map key is not in the top-left corner: %s" % rect)
	var kinds := legend.kinds()
	var wanted := ["capacity", "materiel", "objective"]
	for asset: String in ["forge", "cache", "reinforcement", "any"]:
		wanted.append(asset)
	for area: Dictionary in client.shown_view["board"]["areas"]:
		if area["def"].get("asset") != null and not wanted.has(String(area["def"]["asset"])):
			wanted.append(String(area["def"]["asset"]))
	for kind: String in wanted:
		if not kinds.has(kind):
			failures.append("the map key does not explain %s" % kind)
	legend.set_expanded(false)
	if legend.is_expanded():
		failures.append("the map key does not collapse")
	legend.set_expanded(true)
	hud.set_combat(true)
	if legend.visible:
		failures.append("the map key stays in combat")
	hud.set_combat(false)


## Своя панель: у каждой строки запасов значок.
func _check_panel(hud: Hud) -> void:
	var stats := hud.get_node("%Stats") as GridContainer
	for kind: String in ["materiel", "forge", "cache", "reinforcement", "command", "objective"]:
		if stats.get_node_or_null("Icon_" + kind) == null:
			failures.append("the own panel has no %s icon" % kind)


## Окошко мира: войска и постройки отдельными разделами; окошко пустоты: корабли.
func _check_tip(hud: Hud, map: SectorMap, client: GameClient) -> void:
	var view := client.shown_view
	var world := -1
	var space := -1
	for area: Dictionary in view["board"]["areas"]:
		var id := int(area["id"])
		var units: Array = view["units"].filter(func(unit: Dictionary) -> bool: return int(unit["area"]) == id)
		var structures: Array = view["structures"].filter(func(item: Dictionary) -> bool: return int(item["area"]) == id)
		if map.is_world(id) and not units.is_empty() and not structures.is_empty() and world < 0:
			world = id
		if not map.is_world(id) and not units.is_empty() and space < 0:
			space = id
	if world < 0 or space < 0:
		failures.append("no world with troops and structures or void with ships to check the tip")
		return
	var unit_kinds := {}
	for unit: Dictionary in view["units"]:
		unit_kinds[String(unit["kind"])] = true
	hud.show_planet(world)
	var tip := hud.planet_tip
	var troops := tip.find_child("Troops", true, false)
	var buildings := tip.find_child("Structures", true, false)
	if troops == null or buildings == null:
		failures.append("the world tip has no separate troop and structure sections")
	else:
		for node in troops.find_children("*", "", true, false):
			if node.has_meta("kind") and not unit_kinds.has(String(node.get_meta("kind"))):
				failures.append("a structure sits among the troops: %s" % node.get_meta("kind"))
			if node.has_meta("kind") and node.get_node_or_null("Level") == null:
				failures.append("a troop icon in the tip has no level")
		for node in buildings.find_children("*", "", true, false):
			if node.has_meta("kind") and unit_kinds.has(String(node.get_meta("kind"))):
				failures.append("a unit sits among the structures: %s" % node.get_meta("kind"))
	hud.show_planet(space)
	troops = tip.find_child("Troops", true, false)
	if troops == null or tip.find_child("Structures", true, false) != null:
		failures.append("the void tip does not show ships alone")
	elif not (troops.find_children("*", "Label", true, false) as Array).any(func(label: Label) -> bool:
			return label.text == tr("ui.tip_ships").to_upper()):
		failures.append("the void tip does not call its section ships")
	hud.show_planet(-1)


## У каждого шторма на карте своё движение.
func _check_storms(map: SectorMap, client: GameClient) -> void:
	var storms := map.get_node("Storms").get_children()
	if storms.size() != (client.shown_view["board"].get("storms", []) as Array).size():
		failures.append("storm count differs from the view")
	for storm in storms:
		if storm.get_node_or_null("Model") != null and storm.get_node_or_null("Motion") == null:
			failures.append("storm %s has no motion" % storm.name)
