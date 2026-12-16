class_name SectorMap
extends Node3D
## Карта сектора из примитивов: системы, области, миры, штормы, стопки приказов, отряды,
## постройки, цели и сводки миров.
##
## Карта строится по виду партии ([method show_view]) и ничего не решает сама. Поле
## (системы и области) строится один раз, фигуры сверяются с каждым новым видом по номерам:
## новые появляются, пропавшие исчезают, остальные переезжают. События из очереди показа
## ([method present_event]) только подсвечивают и двигают уже существующие узлы.
##
## Узлы с постоянными именами (части 2 и 3 этапа M2 опираются на них):
## `Systems/System_<id>` с `Area_<id>` (у мира — `World`, `Summary`, `Owner`, `Objective`),
## `Systems/System_<id>/Orders` — стопка приказов, `Storms/Storm_<line>_<x>_<y>`,
## `Pieces/Unit_<id>`, `Pieces/Structure_<id>`. Геометрия: [method system_center],
## [method area_center], [method slot_position]. Подробнее в `docs/client.md`.

## Наведение мыши на область (или -1, когда мышь ушла с поля).
signal area_hovered(area: int)
## Щелчок по области.
signal area_clicked(area: int)

## Сторона системы и зазор между системами, метры карты.
const TILE := 12.0
const GAP := 0.8
const PITCH := TILE + GAP
const QUADRANT_OFFSETS := {
	"nw": Vector2(-1, -1), "ne": Vector2(1, -1), "se": Vector2(1, 1), "sw": Vector2(-1, 1),
}
## Цвета фракций: основной цвет фигур и маркеров.
const FACTION_COLORS := {
	"wardens": Color(0.25, 0.45, 0.95),
	"choir": Color(0.8, 0.12, 0.16),
	"remnant": Color(0.2, 0.8, 0.75),
	"clans": Color(0.9, 0.65, 0.15),
}
const NEUTRAL_COLOR := Color(0.6, 0.6, 0.6)
## Масштаб фигур на карте: модели в метрах карты, но на обзоре сектора их нужно видеть.
const PIECE_SCALE := 2.0
const HIGHLIGHT_COLOR := Color(1.0, 0.85, 0.3)
const PULSE_COLOR := Color(1.0, 0.35, 0.2)

var view: Dictionary = {}
var names: Names

var _board_key := ""
var _areas: Dictionary = {}
var _systems: Dictionary = {}
var _units: Dictionary = {}
var _structures: Dictionary = {}
var _highlighted: Array = []
var _pulses: Array = []
var _storm_material: StandardMaterial3D
var _time := 0.0

@onready var _systems_root: Node3D = $Systems
@onready var _storms_root: Node3D = $Storms
@onready var _pieces_root: Node3D = $Pieces
@onready var rig: CameraRig = $CameraRig


func _ready() -> void:
	_storm_material = StandardMaterial3D.new()
	_storm_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_storm_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_storm_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	_storm_material.albedo_color = Color(0.65, 0.35, 1.0, 0.28)
	rig.zoom_changed.connect(_on_zoom_changed)
	_build_starfield()


## Звёзды на дальней сфере: только фон, со своим зерном, чтобы небо не менялось.
func _build_starfield() -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 2026
	var star := SphereMesh.new()
	star.radius = 0.35
	star.height = 0.7
	star.radial_segments = 4
	star.rings = 2
	var material := _flat(Color(0.85, 0.88, 1.0))
	star.material = material
	var multimesh := MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = star
	multimesh.instance_count = 700
	for index in multimesh.instance_count:
		var direction := Vector3(rng.randf_range(-1, 1), rng.randf_range(-0.4, 1), rng.randf_range(-1, 1))
		var size := rng.randf_range(0.3, 1.2)
		var basis := Basis.from_scale(Vector3.ONE * size)
		multimesh.set_instance_transform(index, Transform3D(basis, direction.normalized() * 320.0))
	var stars := MultiMeshInstance3D.new()
	stars.name = "Starfield"
	stars.multimesh = multimesh
	stars.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(stars)


# --- Геометрия -----------------------------------------------------------------------------

func system_center(system: int) -> Vector3:
	var data: Dictionary = view["board"]["systems"][system]
	return Vector3(float(data["pos"]["x"]) * PITCH, 0.0, float(data["pos"]["y"]) * PITCH)


func area_center(area: int) -> Vector3:
	var data: Dictionary = view["board"]["areas"][area]
	var offset: Vector2 = QUADRANT_OFFSETS[String(data["quadrant"])] * (TILE / 4.0)
	return system_center(int(data["system"])) + Vector3(offset.x, 0.0, offset.y)


func is_world(area: int) -> bool:
	return view["board"]["areas"][area]["def"]["kind"] == "world"


func world_radius(area: int) -> float:
	var def: Dictionary = view["board"]["areas"][area]["def"]
	return 0.7 + 0.2 * float(def.get("capacity", 1))


## Место фигуры номер `index` из `count` в области: наземные отряды кольцом вокруг мира,
## корабли строем над пустотой.
func slot_position(area: int, index: int, count: int) -> Vector3:
	var center := area_center(area)
	if is_world(area):
		var radius := world_radius(area) + 0.9
		var angle := TAU * float(index) / float(maxi(count, 6)) + PI * 0.75
		return center + Vector3(cos(angle) * radius, 0.0, sin(angle) * radius)
	var columns := 3
	var row := index / columns
	var column := index % columns
	return center + Vector3((column - 1) * 1.6, 1.0 + 0.15 * row, (row - 0.5) * 1.9)


func faction_color(seat: int) -> Color:
	var players: Array = view.get("players", [])
	if seat < 0 or seat >= players.size():
		return NEUTRAL_COLOR
	return FACTION_COLORS.get(String(players[seat]["faction"]), NEUTRAL_COLOR)


# --- Построение по виду партии -------------------------------------------------------------

## Показать вид партии: при первом виде строится поле, дальше сверяются фигуры.
func show_view(new_view: Dictionary, instant := true) -> void:
	view = new_view
	if names == null:
		names = Names.new()
		names.update(view)
	var key := JSON.stringify(view["board"]["systems"])
	if key != _board_key:
		_board_key = key
		_build_board()
	_sync_storms()
	_sync_areas()
	_sync_orders()
	_sync_pieces(instant)


func _build_board() -> void:
	for child in _systems_root.get_children():
		child.free()
	_areas.clear()
	_systems.clear()
	var rect := AABB()
	var first := true
	for system: Dictionary in view["board"]["systems"]:
		var id := int(system["id"])
		var node := Node3D.new()
		node.name = "System_%d" % id
		node.position = system_center(id)
		_systems_root.add_child(node)
		_systems[id] = node
		_build_centre(node)
		var tile_rect := AABB(node.position - Vector3(TILE / 2, 0, TILE / 2), Vector3(TILE, 0, TILE))
		rect = tile_rect if first else rect.merge(tile_rect)
		first = false
	for area: Dictionary in view["board"]["areas"]:
		_build_area(area)
	rig.set_bounds(rect)
	rig.overview(true)


func _build_centre(system_node: Node3D) -> void:
	var disc := MeshInstance3D.new()
	disc.name = "OrderSpot"
	var mesh := CylinderMesh.new()
	mesh.top_radius = 0.9
	mesh.bottom_radius = 0.9
	mesh.height = 0.06
	disc.mesh = mesh
	disc.position.y = 0.04
	disc.material_override = _flat(Color(0.25, 0.27, 0.33))
	system_node.add_child(disc)
	var orders := Node3D.new()
	orders.name = "Orders"
	system_node.add_child(orders)


func _build_area(area: Dictionary) -> void:
	var id := int(area["id"])
	var system_node: Node3D = _systems[int(area["system"])]
	var node := Node3D.new()
	node.name = "Area_%d" % id
	node.position = area_center(id) - system_node.position
	system_node.add_child(node)
	_areas[id] = node
	var world: bool = area["def"]["kind"] == "world"

	var plate := MeshInstance3D.new()
	plate.name = "Plate"
	var plate_mesh := BoxMesh.new()
	plate_mesh.size = Vector3(TILE / 2 - 0.25, 0.12, TILE / 2 - 0.25)
	plate.mesh = plate_mesh
	plate.position.y = -0.08
	var plate_material := StandardMaterial3D.new()
	plate_material.albedo_color = Color(0.11, 0.12, 0.16) if world else Color(0.03, 0.04, 0.08, 0.55)
	if not world:
		plate_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	plate_material.roughness = 0.9
	plate.material_override = plate_material
	node.add_child(plate)

	var glow := MeshInstance3D.new()
	glow.name = "Highlight"
	var glow_mesh := PlaneMesh.new()
	glow_mesh.size = Vector2(TILE / 2 - 0.4, TILE / 2 - 0.4)
	glow.mesh = glow_mesh
	glow.position.y = 0.0
	var glow_material := _flat(HIGHLIGHT_COLOR)
	glow_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow_material.albedo_color.a = 0.25
	glow.material_override = glow_material
	glow.visible = false
	node.add_child(glow)

	var pick := Area3D.new()
	pick.name = "Pick"
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(TILE / 2 - 0.25, 2.5, TILE / 2 - 0.25)
	shape.shape = box
	shape.position.y = 1.2
	pick.add_child(shape)
	pick.input_event.connect(_on_area_input.bind(id))
	pick.mouse_entered.connect(func() -> void: area_hovered.emit(id))
	pick.mouse_exited.connect(func() -> void: area_hovered.emit(-1))
	node.add_child(pick)

	if world:
		_build_world(node, id, area["def"])
	else:
		_build_void(node)


func _build_world(node: Node3D, id: int, def: Dictionary) -> void:
	var radius := world_radius(id)
	var sphere := MeshInstance3D.new()
	sphere.name = "World"
	var mesh := SphereMesh.new()
	mesh.radius = radius
	mesh.height = radius * 2.0
	sphere.mesh = mesh
	sphere.position.y = radius + 0.1
	var material := StandardMaterial3D.new()
	material.albedo_color = _world_color(String(def["id"]))
	material.roughness = 0.85
	sphere.material_override = material
	node.add_child(sphere)

	var owner_ring := MeshInstance3D.new()
	owner_ring.name = "Owner"
	var torus := TorusMesh.new()
	torus.inner_radius = radius + 0.08
	torus.outer_radius = radius + 0.22
	owner_ring.mesh = torus
	owner_ring.position.y = radius + 0.1
	owner_ring.rotation_degrees = Vector3(12, 0, 8)
	owner_ring.visible = false
	node.add_child(owner_ring)

	var objective := MeshInstance3D.new()
	objective.name = "Objective"
	var prism := PrismMesh.new()
	prism.size = Vector3(0.45, 0.5, 0.45)
	objective.mesh = prism
	objective.position.y = radius * 2.0 + 0.75
	objective.rotation_degrees.x = 180.0
	objective.visible = false
	node.add_child(objective)

	var summary := Label3D.new()
	summary.name = "Summary"
	summary.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	summary.fixed_size = true
	summary.pixel_size = 0.00045
	summary.font_size = 34
	summary.outline_size = 12
	summary.no_depth_test = true
	summary.position.y = radius * 2.0 + 1.5
	summary.text = _summary_text(id, def)
	node.add_child(summary)


func _build_void(node: Node3D) -> void:
	# Пустота — это открытый космос: тусклая пыль вместо плиты, чтобы её было видно.
	var dust := MeshInstance3D.new()
	dust.name = "Dust"
	var mesh := TorusMesh.new()
	mesh.inner_radius = 1.6
	mesh.outer_radius = 1.75
	dust.mesh = mesh
	dust.position.y = 0.05
	var material := _flat(Color(0.3, 0.4, 0.6))
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color.a = 0.35
	dust.material_override = material
	node.add_child(dust)


func _summary_text(id: int, def: Dictionary) -> String:
	var name := tr("world." + String(def["id"]))
	var parts: Array[String] = ["▣%d" % int(def.get("capacity", 0))]
	if int(def.get("materiel", 0)) > 0:
		parts.append("+%d" % int(def["materiel"]))
	if def.get("asset") != null:
		parts.append(tr("asset." + String(def["asset"])) if def["asset"] != "any" else tr("ui.any_asset"))
	return "%s\n%s" % [name, "  ".join(parts)]


func _world_color(world_id: String) -> Color:
	# Цвет мира выводится из его идентификатора: у каждого мира свой оттенок.
	var hue := float(hash(world_id) % 360) / 360.0
	return Color.from_hsv(hue, 0.35, 0.55)


func _flat(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = color
	return material


func _sync_storms() -> void:
	for child in _storms_root.get_children():
		child.free()
	for storm: Dictionary in view["board"].get("storms", []):
		var x := float(storm["x"])
		var y := float(storm["y"])
		var node := MeshInstance3D.new()
		node.name = "Storm_%s_%d_%d" % [storm["line"], int(x), int(y)]
		var box := BoxMesh.new()
		if storm["line"] == "vertical":
			box.size = Vector3(0.5, 3.0, TILE)
			node.position = Vector3((x - 0.5) * PITCH, 1.5, y * PITCH)
		else:
			box.size = Vector3(TILE, 3.0, 0.5)
			node.position = Vector3(x * PITCH, 1.5, (y - 0.5) * PITCH)
		node.mesh = box
		node.material_override = _storm_material
		_storms_root.add_child(node)
		var core := MeshInstance3D.new()
		core.name = "Core"
		var core_box := BoxMesh.new()
		core_box.size = box.size * Vector3(0.3, 0.8, 0.96) if storm["line"] == "vertical" \
			else box.size * Vector3(0.96, 0.8, 0.3)
		core.mesh = core_box
		var core_material := _flat(Color(0.85, 0.6, 1.0, 0.45))
		core_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		core.material_override = core_material
		node.add_child(core)


func _sync_areas() -> void:
	var objectives := {}
	for token: Dictionary in view.get("objectives", []):
		objectives[int(token["area"])] = int(token["owner"])
	for info: Dictionary in view.get("areas", []):
		var id := int(info["area"])
		var node: Node3D = _areas.get(id)
		if node == null or not is_world(id):
			continue
		var owners: Array = info["owners"]
		var ring := node.get_node("Owner") as MeshInstance3D
		var summary := node.get_node("Summary") as Label3D
		ring.visible = not owners.is_empty()
		var color := Color.WHITE
		if owners.size() == 1:
			color = faction_color(int(owners[0]))
		ring.material_override = _flat(color)
		summary.modulate = color.lightened(0.4) if owners.size() == 1 else Color(0.85, 0.87, 0.9)
		var objective := node.get_node("Objective") as MeshInstance3D
		objective.visible = objectives.has(id)
		if objective.visible:
			var material := _flat(faction_color(objectives[id]).lightened(0.25))
			objective.material_override = material


func _sync_orders() -> void:
	for system_node: Node3D in _systems.values():
		for child in system_node.get_node("Orders").get_children():
			child.free()
	for stack: Dictionary in view.get("order_stacks", []):
		var system_node: Node3D = _systems.get(int(stack["system"]))
		if system_node == null:
			continue
		var orders := system_node.get_node("Orders")
		var tokens: Array = stack["tokens"]
		for index in tokens.size():
			var token: Dictionary = tokens[index]
			var disc := MeshInstance3D.new()
			disc.name = "Token_%d" % index
			var mesh := CylinderMesh.new()
			mesh.top_radius = 0.55
			mesh.bottom_radius = 0.6
			mesh.height = 0.16
			disc.mesh = mesh
			disc.position.y = 0.15 + 0.19 * index
			var material := StandardMaterial3D.new()
			material.albedo_color = faction_color(int(token["owner"])).darkened(0.15)
			material.metallic = 0.4
			disc.material_override = material
			orders.add_child(disc)
			if token.get("kind") != null:
				var label := Label3D.new()
				label.name = "Face"
				label.text = tr("order." + String(token["kind"]))
				label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
				label.fixed_size = true
				label.pixel_size = 0.00045
				label.font_size = 30
				label.outline_size = 10
				label.no_depth_test = true
				label.position.y = 0.5
				disc.add_child(label)


func _sync_pieces(instant: bool) -> void:
	var by_area := {}
	for unit: Dictionary in view.get("units", []):
		var area := int(unit["area"])
		if not by_area.has(area):
			by_area[area] = []
		by_area[area].append(unit)
	var seen := {}
	for area: int in by_area:
		var list: Array = by_area[area]
		for index in list.size():
			var unit: Dictionary = list[index]
			var id := int(unit["id"])
			seen[id] = true
			var node: Node3D = _units.get(id)
			if node == null or node.get_meta("kind") != unit["kind"] \
					or node.get_meta("owner") != int(unit["owner"]):
				if node != null:
					node.free()
				node = Models.unit(id, String(unit["kind"]), String(unit["class"]),
					faction_color(int(unit["owner"])))
				node.set_meta("kind", unit["kind"])
				node.set_meta("owner", int(unit["owner"]))
				node.position = slot_position(area, index, list.size())
				node.scale = Vector3.ONE * PIECE_SCALE
				_pieces_root.add_child(node)
				_units[id] = node
			var target := slot_position(area, index, list.size())
			_place(node, target, instant)
			_set_routed(node, bool(unit["routed"]), String(unit["class"]))
			node.set_meta("area", area)
	for id: int in _units.keys():
		if not seen.has(id):
			(_units[id] as Node3D).queue_free()
			_units.erase(id)

	var structures_by_area := {}
	for structure: Dictionary in view.get("structures", []):
		var area := int(structure["area"])
		if not structures_by_area.has(area):
			structures_by_area[area] = []
		structures_by_area[area].append(structure)
	var structures_seen := {}
	for area: int in structures_by_area:
		var list: Array = structures_by_area[area]
		var top := area_center(area) + Vector3(0, world_radius(area) * 2.0 + 0.05, 0)
		for index in list.size():
			var structure: Dictionary = list[index]
			var id := int(structure["id"])
			structures_seen[id] = true
			var node: Node3D = _structures.get(id)
			if node == null or node.get_meta("owner") != int(structure["owner"]):
				if node != null:
					node.free()
				node = Models.structure(id, String(structure["kind"]),
					faction_color(int(structure["owner"])))
				node.set_meta("owner", int(structure["owner"]))
				node.scale = Vector3.ONE * PIECE_SCALE
				_pieces_root.add_child(node)
				_structures[id] = node
			# Постройки стоят на вершине мира, несколько — в ряд.
			node.position = top + Vector3((index - (list.size() - 1) * 0.5) * 0.6 * PIECE_SCALE, 0, 0)
			node.set_meta("area", area)
	for id: int in _structures.keys():
		if not structures_seen.has(id):
			(_structures[id] as Node3D).queue_free()
			_structures.erase(id)


func _place(node: Node3D, target: Vector3, instant: bool) -> void:
	if instant or node.position.distance_to(target) < 0.01:
		node.position = target
		return
	var tween := node.create_tween()
	tween.tween_property(node, "position", target, 0.3)


func _set_routed(node: Node3D, routed: bool, unit_class: String) -> void:
	# Дрогнувший отряд лежит на боку (корабль кренится) и тускнеет.
	var model := node.get_node("Model") as Node3D
	if routed:
		model.rotation_degrees = Vector3(0, 0, 80) if unit_class == "ground" else Vector3(0, 0, 45)
	else:
		model.rotation_degrees = Vector3.ZERO
	for mesh_instance in model.find_children("*", "MeshInstance3D", true, false):
		(mesh_instance as GeometryInstance3D).transparency = 0.45 if routed else 0.0


func unit_node(id: int) -> Node3D:
	return _units.get(id)


func structure_node(id: int) -> Node3D:
	return _structures.get(id)


func area_node(id: int) -> Node3D:
	return _areas.get(id)


func system_node(id: int) -> Node3D:
	return _systems.get(id)


# --- Подсветка и показ событий -------------------------------------------------------------

## Подсветить системы, области и отряды: `{"systems": [], "areas": [], "units": []}`.
func highlight(refs: Dictionary) -> void:
	clear_highlight()
	for system: int in refs.get("systems", []):
		for info: Dictionary in view["board"]["areas"]:
			if int(info["system"]) == system:
				_show_highlight(_areas.get(int(info["id"])), HIGHLIGHT_COLOR)
	for area: int in refs.get("areas", []):
		_show_highlight(_areas.get(area), HIGHLIGHT_COLOR)
	for unit: int in refs.get("units", []):
		var node: Node3D = _units.get(unit)
		if node != null:
			var ring := node.get_node("Highlight") as Node3D
			ring.visible = true
			_highlighted.append(ring)


func clear_highlight() -> void:
	for node: Node3D in _highlighted:
		if is_instance_valid(node):
			node.visible = false
	_highlighted.clear()


func _show_highlight(area_node_value: Node3D, color: Color) -> Node3D:
	if area_node_value == null:
		return null
	var glow := area_node_value.get_node("Highlight") as MeshInstance3D
	(glow.material_override as StandardMaterial3D).albedo_color = Color(color, 0.28)
	glow.visible = true
	_highlighted.append(glow)
	return glow


## Показать событие: вспышка там, где оно случилось, и переезд отряда. Состояние карты
## от этого не меняется: его задаёт следующий вид партии.
func present_event(event: Dictionary, duration: float, instant: bool) -> void:
	if instant or view.is_empty():
		return
	var kind := String(event.get("event", ""))
	match kind:
		"unit_moved":
			var node: Node3D = _units.get(int(event["unit"]))
			if node != null:
				var to := int(event["to"])
				var tween := node.create_tween()
				tween.tween_property(node, "position", slot_position(to, 0, 1), duration)
			_pulse_area(int(event["to"]), duration)
			return
		"unit_destroyed":
			var node: Node3D = _units.get(int(event["unit"]))
			if node != null:
				var tween := node.create_tween()
				tween.tween_property(node, "scale", Vector3.ONE * 0.05 * PIECE_SCALE, duration)
	if event.has("area") and typeof(event["area"]) == TYPE_FLOAT:
		_pulse_area(int(event["area"]), duration)
	elif event.has("target") and typeof(event["target"]) == TYPE_FLOAT:
		_pulse_area(int(event["target"]), duration)
	elif event.has("system"):
		_pulse_system(int(event["system"]), duration)


func _pulse_area(area: int, duration: float) -> void:
	var node: Node3D = _areas.get(area)
	if node == null:
		return
	var glow := node.get_node("Highlight") as MeshInstance3D
	if glow.visible:
		return
	(glow.material_override as StandardMaterial3D).albedo_color = Color(PULSE_COLOR, 0.35)
	glow.visible = true
	_pulses.append([glow, maxf(duration, 0.2)])


func _pulse_system(system: int, duration: float) -> void:
	var node: Node3D = _systems.get(system)
	if node == null:
		return
	var spot := node.get_node("OrderSpot") as MeshInstance3D
	var material := spot.material_override as StandardMaterial3D
	material.albedo_color = PULSE_COLOR
	_pulses.append([spot, maxf(duration, 0.2)])


func _process(delta: float) -> void:
	_time += delta
	if _storm_material != null:
		_storm_material.albedo_color.a = 0.22 + 0.08 * sin(_time * 2.0)
	for pulse: Array in _pulses.duplicate():
		pulse[1] -= delta
		if pulse[1] <= 0.0:
			_pulses.erase(pulse)
			var node := pulse[0] as MeshInstance3D
			if not is_instance_valid(node):
				continue
			if node.name == "OrderSpot":
				(node.material_override as StandardMaterial3D).albedo_color = Color(0.25, 0.27, 0.33)
			elif not _highlighted.has(node):
				node.visible = false


func _on_zoom_changed(distance: float) -> void:
	# Сводки миров нужны в стратегическом масштабе; на крупном плане они мешают.
	var show := distance > 9.0
	for node: Node3D in _areas.values():
		var summary := node.get_node_or_null("Summary") as Label3D
		if summary != null:
			summary.visible = show


func _on_area_input(_camera: Node, event: InputEvent, _position: Vector3, _normal: Vector3,
		_shape: int, area: int) -> void:
	if not (event is InputEventMouseButton) or event.button_index != MOUSE_BUTTON_LEFT:
		return
	if event.pressed and event.double_click:
		rig.focus(area_center(area), 12.0)
	elif not event.pressed and not rig.is_dragging():
		area_clicked.emit(area)
