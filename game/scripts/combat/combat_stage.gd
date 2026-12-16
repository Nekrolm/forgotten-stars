class_name CombatStage
extends Node3D
## Постановка боя прямо на карте: камера переносит игрока в область, где идёт бой.
##
## Когда начинается бой, камера плавно подлетает к спорной области, остальная карта
## прячется, а силы сторон встают строем слева и справа: те же фигуры карты, бастион
## и жетоны подкрепления (дрогнувшие лежат на боку). Посередине, ближе к камере, — лоток
## с кубиками ([DiceTray]). По концу боя камера возвращается туда, откуда прилетела.
## Орбитальный удар показывается легче: пустота с кораблями, мир-цель и кубики удара.
##
## Постановка ничего не решает: состав сторон, кубики, жетоны и итог приходят из событий
## и вида партии. События только анимируют переход, вид партии сверяет всё заново.
##
## Узлы для будущей сцены с моделями: `CombatStage` стоит в центре области боя, ось +X
## смотрит от левой стороны к правой; `DiceTray` (с `Side_0`/`Side_1`/`Die_<n>`),
## `Tokens/Token_<seat>_<id>` — жетоны подкрепления (обёртки как у отрядов, `Model`,
## `Anchor_Top`, `Anchor_Center`, `Highlight`), `Anchor_Left` и `Anchor_Right` — середины
## строя сторон. Фигуры отрядов остаются узлами карты (`Pieces/Unit_<id>`), постановка
## только задаёт им места ([method SectorMap.stage_unit]).

## Появилась или ушла постановка: интерфейс боя открывается и закрывается вместе с ней.
signal opened(kind: String)
signal closed
## Карта вокруг боя открыта или снова закрыта (выбор области, отступление).
signal map_toggled(open: bool)

const CAMERA_DISTANCE := 13.5
const CAMERA_PITCH := 30.0
const STRIKE_DISTANCE := 14.0
## Насколько строй сторон отстоит от центра области и шаг строя, метры карты.
const LINE_OFFSET := 3.3
const ROW_STEP := 1.3
const COLUMN_STEP := 1.05
const PER_COLUMN := 4
## Лоток с кубиками: на сколько ближе к камере, чем центр области.
const TRAY_OFFSET := 2.7
const CAMERA_SMOOTHING := 3.2

var map: SectorMap
var client: GameClient
## Идёт постановка: `combat` или `strike`; пустая строка — постановки нет.
var kind := ""
var area := -1
## Места слева и справа. Человек, если участвует, всегда слева.
var seats: Array = [-1, -1]
var attacker := -1
## Бой закончен, постановка уйдёт при следующем виде партии без боя.
var ending := false
## Итог боя для интерфейса: `{"winner", "by", "attacker_morale", "defender_morale"}`.
var outcome: Dictionary = {}

var _camera_return: Dictionary = {}
var _default_smoothing := 10.0
var _unit_areas: Dictionary = {}
var _tokens: Dictionary = {}
var _map_open := false

@onready var tray: DiceTray = $DiceTray
@onready var _tokens_root: Node3D = $Tokens


func setup(sector_map: SectorMap, game_client: GameClient) -> void:
	map = sector_map
	client = game_client
	_default_smoothing = map.rig.smoothing
	map.extra_picker = pick_at
	visible = false


func is_active() -> bool:
	return not kind.is_empty()


## Сторона постановки (0 — левая, 1 — правая) для места или -1.
func side_of(seat: int) -> int:
	return seats.find(seat)


# --- Вход и выход --------------------------------------------------------------------------

func _enter(new_kind: String, new_area: int, attacker_seat: int, defender_seat: int, instant: bool) -> void:
	if is_active():
		_leave(true)
	kind = new_kind
	area = new_area
	attacker = attacker_seat
	ending = false
	outcome = {}
	var human := client.human_seat()
	seats = [attacker_seat, defender_seat]
	if defender_seat == human:
		seats = [defender_seat, attacker_seat]
	_camera_return = map.rig.snapshot()
	var center := map.area_center(area)
	position = center
	visible = true
	tray.clear_side(0)
	tray.clear_side(1)
	tray.position = Vector3(0, 0.02, TRAY_OFFSET)
	tray.visible = true
	map.rig.smoothing = CAMERA_SMOOTHING if not instant else _default_smoothing
	if kind == "combat":
		map.set_focus([map.area_system(area)], [area])
		map.rig.frame(center + Vector3(0, 0, 1.6), CAMERA_DISTANCE, 0.0, CAMERA_PITCH, instant)
	_map_open = false
	_restore_smoothing_later()
	opened.emit(kind)


func _enter_strike(seat: int, from: int, target: int, instant: bool) -> void:
	_enter("strike", target, seat, -1, instant)
	var source := map.area_center(from)
	var aim := map.area_center(target)
	var middle := (source + aim) / 2.0
	position = aim
	tray.position = (middle - aim) + Vector3(0, 0.02, TRAY_OFFSET)
	map.set_focus([map.area_system(target)], [from, target])
	map.rig.frame(middle + Vector3(0, 0, 1.5), STRIKE_DISTANCE, 0.0, 40.0, instant)
	set_meta("from", from)


func _leave(instant := false) -> void:
	if not is_active():
		return
	kind = ""
	area = -1
	ending = false
	visible = false
	_reset_facing()
	map.unstage_all()
	map.clear_focus()
	for node: Node3D in _tokens.values():
		node.queue_free()
	_tokens.clear()
	tray.clear_highlight()
	map.rig.smoothing = CAMERA_SMOOTHING if not instant else _default_smoothing
	map.rig.restore(_camera_return, instant)
	_restore_smoothing_later()
	map.show_view(client.shown_view, instant)
	closed.emit()


func _restore_smoothing_later() -> void:
	if not is_inside_tree():
		return
	get_tree().create_timer(1.4).timeout.connect(func() -> void:
		if map != null:
			map.rig.smoothing = _default_smoothing)


## Временно открыть карту вокруг (отступление, лишние отряды после отступления, отряд на
## другой мир системы): видны система боя и соседние. [method close_map] возвращает
## постановку.
func open_map(systems: Array = []) -> void:
	if not is_active():
		return
	_map_open = true
	map_toggled.emit(true)
	var list := systems.duplicate()
	if list.is_empty():
		list = [map.area_system(area)]
		for system: int in _adjacent_systems(map.area_system(area)):
			list.append(system)
	map.set_focus(list, [])
	map.rig.frame(map.area_center(area) + Vector3(0, 0, 2.0), 30.0, 0.0, 52.0)


func close_map() -> void:
	if not is_active() or not _map_open:
		return
	_map_open = false
	map_toggled.emit(false)
	if kind == "combat":
		map.set_focus([map.area_system(area)], [area])
		map.rig.frame(map.area_center(area) + Vector3(0, 0, 1.6), CAMERA_DISTANCE, 0.0, CAMERA_PITCH)
	else:
		map.set_focus([map.area_system(area)], [int(get_meta("from", area)), area])


func is_map_open() -> bool:
	return _map_open


func _adjacent_systems(system: int) -> Array:
	var result := []
	var systems: Array = client.shown_view["board"]["systems"]
	var pos: Dictionary = systems[system]["pos"]
	for other: Dictionary in systems:
		var dx := absi(int(other["pos"]["x"]) - int(pos["x"]))
		var dy := absi(int(other["pos"]["y"]) - int(pos["y"]))
		if dx + dy == 1:
			result.append(int(other["id"]))
	return result


# --- Вид партии ----------------------------------------------------------------------------

## Сверить постановку с видом партии: войти в бой (в том числе при продолжении сохранения
## посреди боя), расставить строй, кубики, жетоны; выйти, если боя больше нет.
func show_view(view: Dictionary, instant: bool) -> void:
	_unit_areas.clear()
	for unit: Dictionary in view.get("units", []):
		_unit_areas[int(unit["id"])] = int(unit["area"])
	var combat: Variant = view.get("combat")
	var strike: Variant = view.get("orbital_strike")
	if combat is Dictionary:
		var combat_area := int(combat["area"])
		if kind != "combat" or area != combat_area:
			_enter("combat", combat_area, int(combat["attacker"]["seat"]),
				int(combat["defender"]["seat"]), instant)
		for role: String in ["attacker", "defender"]:
			var side: Dictionary = combat[role]
			var index := side_of(int(side["seat"]))
			tray.set_faces(index, side["dice"], false)
			_sync_tokens(int(side["seat"]), side["reinforcements"])
		_arrange(view)
		return
	if strike is Dictionary:
		if kind != "strike" or area != int(strike["target"]):
			_enter_strike(int(strike["seat"]), int(strike["from"]), int(strike["target"]), instant)
		tray.set_faces(0, strike["dice"]["dice"], false)
		return
	if is_active():
		_leave(instant)


## Строй сторон: отряды области боя и бастионы по владельцам, жетоны подкрепления.
func _arrange(view: Dictionary) -> void:
	if kind != "combat":
		return
	var by_side: Array = [[], []]
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) != area:
			continue
		var index := side_of(int(unit["owner"]))
		if index >= 0:
			by_side[index].append({"unit": int(unit["id"]), "ship": unit["class"] == "ship"})
	for structure: Dictionary in view.get("structures", []):
		if int(structure["area"]) == area and structure["kind"] == "bastion":
			var index := side_of(int(structure["owner"]))
			if index >= 0:
				by_side[index].push_front({"structure": int(structure["id"])})
	for key: String in _tokens:
		var seat := int(key.get_slice(":", 0))
		var index := side_of(seat)
		if index >= 0:
			by_side[index].append({"token": key, "ship": not map.is_world(area)})
	for index in 2:
		var members: Array = by_side[index]
		for position_index in members.size():
			var member: Dictionary = members[position_index]
			var point := line_point(index, position_index, member.get("ship", false))
			if member.has("unit"):
				map.stage_unit(int(member["unit"]), point)
				_face(map.unit_node(int(member["unit"])), index)
			elif member.has("structure"):
				map.stage_structure(int(member["structure"]), point)
			else:
				var node: Node3D = _tokens[member["token"]]
				node.position = point - position
				_face(node, index)
	# Отряды, ушедшие из области боя, возвращаются в слоты карты.
	for id: int in map.staged_units.keys():
		if int(_unit_areas.get(id, -1)) != area:
			var node := map.unit_node(id)
			if node != null:
				node.rotation_degrees.y = 0.0
			map.stage_unit(id, null)


## Место в строю: колонны по [constant PER_COLUMN], первая — ближе к центру.
func line_point(side: int, index: int, ship := false) -> Vector3:
	var column := index / PER_COLUMN
	var row := index % PER_COLUMN
	var direction := -1.0 if side == 0 else 1.0
	var x := direction * (LINE_OFFSET + column * COLUMN_STEP)
	var z := (row - (PER_COLUMN - 1) / 2.0) * ROW_STEP - 0.2
	return position + Vector3(x, 1.1 if ship else 0.05, z)


## Фигура смотрит на противника: нос модели — −Z.
func _face(node: Node3D, side: int) -> void:
	if node != null:
		node.rotation_degrees.y = -90.0 if side == 0 else 90.0


func _reset_facing() -> void:
	for id: int in map.staged_units:
		var node := map.unit_node(id)
		if node != null:
			node.rotation_degrees.y = 0.0


## Жетоны подкрепления стороны по виду партии.
func _sync_tokens(seat: int, tokens: Array) -> void:
	var seen := {}
	for token: Dictionary in tokens:
		var key := "%d:%d" % [seat, int(token["id"])]
		seen[key] = true
		var node: Node3D = _tokens.get(key)
		if node == null:
			node = _make_token(seat, int(token["id"]))
		_set_token_routed(node, bool(token["routed"]))
	for key: String in _tokens.keys():
		if int(key.get_slice(":", 0)) == seat and not seen.has(key):
			(_tokens[key] as Node3D).queue_free()
			_tokens.erase(key)


func _make_token(seat: int, id: int) -> Node3D:
	var key := "%d:%d" % [seat, id]
	var ship := not map.is_world(area)
	var unit_kind := _token_kind(seat, ship)
	var node := Models.unit(0, unit_kind, "ship" if ship else "ground", map.faction_color(seat))
	node.name = "Token_%d_%d" % [seat, id]
	node.scale = Vector3.ONE * SectorMap.PIECE_SCALE
	node.set_meta("seat", seat)
	node.set_meta("token", id)
	# Жетон отличается от фигуры подставкой-диском.
	var disc := MeshInstance3D.new()
	disc.name = "TokenBase"
	var mesh := CylinderMesh.new()
	mesh.top_radius = 0.26
	mesh.bottom_radius = 0.28
	mesh.height = 0.04
	disc.mesh = mesh
	var material := StandardMaterial3D.new()
	material.albedo_color = map.faction_color(seat).darkened(0.35)
	material.emission_enabled = true
	material.emission = map.faction_color(seat) * 0.3
	disc.material_override = material
	node.add_child(disc)
	_tokens_root.add_child(node)
	_tokens[key] = node
	node.position = line_point(side_of(seat), 7) - position
	return node


## Вид отряда нулевого уровня фракции этого класса: им считается жетон подкрепления.
func _token_kind(seat: int, ship: bool) -> String:
	var faction := String(client.shown_view["players"][seat]["faction"])
	var content: Dictionary = client.content()
	for item: Dictionary in content.get("factions", []):
		if String(item["id"]) != faction:
			continue
		for unit: Dictionary in item.get("unit", []):
			if int(unit.get("level", 1)) == 0 and (String(unit.get("class", "")) == "ship") == ship:
				return String(unit["id"])
	return "_ship" if ship else "_ground"


func _set_token_routed(node: Node3D, routed: bool) -> void:
	var model := node.get_node("Model") as Node3D
	model.rotation_degrees = Vector3(0, 0, 80) if routed else Vector3.ZERO
	for mesh_instance in model.find_children("*", "MeshInstance3D", true, false):
		(mesh_instance as GeometryInstance3D).transparency = 0.45 if routed else 0.0


func token_node(seat: int, id: int) -> Node3D:
	return _tokens.get("%d:%d" % [seat, id])


## Подсветить жетоны подкрепления: `[[seat, id], ...]`.
func highlight_tokens(list: Array, color: Color) -> void:
	for item: Array in list:
		var node := token_node(int(item[0]), int(item[1]))
		if node != null:
			var ring := node.get_node("Highlight") as MeshInstance3D
			(ring.material_override as StandardMaterial3D).albedo_color = color
			ring.visible = true


func clear_token_highlight() -> void:
	for node: Node3D in _tokens.values():
		(node.get_node("Highlight") as Node3D).visible = false


# --- Мышь ----------------------------------------------------------------------------------

## Цель под мышью на постановке: кубик или жетон подкрепления.
func pick_at(point: Vector2) -> Dictionary:
	if not is_active():
		return {}
	var camera := map.rig.camera
	var die := tray.die_at(point, camera)
	if not die.is_empty():
		var seat := int(seats[int(die["side"])])
		return {"type": "die", "seat": seat, "index": int(die["index"]), "id": int(die["index"]),
			"face": die["face"]}
	for key: String in _tokens:
		var node: Node3D = _tokens[key]
		var anchor := node.get_node("Anchor_Center") as Node3D
		if camera.is_position_behind(anchor.global_position):
			continue
		if point.distance_to(camera.unproject_position(anchor.global_position)) < SectorMap.PICK_RADIUS_UNIT:
			return {"type": "token", "seat": int(node.get_meta("seat")), "id": int(node.get_meta("token"))}
	for id: int in map.staged_structures:
		var node := map.structure_node(id)
		if node == null:
			continue
		var at := node.global_position + Vector3(0, 0.5, 0)
		if not camera.is_position_behind(at) \
				and point.distance_to(camera.unproject_position(at)) < SectorMap.PICK_RADIUS_UNIT * 1.5:
			return {"type": "structure", "id": id}
	return {}


# --- События -------------------------------------------------------------------------------

## Показать событие на постановке. Бой и удар начинаются здесь, ещё до вида партии.
func present_event(event: Dictionary, duration: float, instant: bool) -> void:
	var event_kind := String(event.get("event", ""))
	match event_kind:
		"unit_moved":
			_unit_areas[int(event["unit"])] = int(event["to"])
		"combat_started":
			_enter("combat", int(event["area"]), int(event["attacker"]), int(event["defender"]), instant)
			_arrange_from_presented()
		"orbital_strike_started":
			_enter_strike(int(event["seat"]), int(event["from"]), int(event["target"]), instant)
	if not is_active():
		return
	var side := side_of(int(event.get("seat", event.get("owner", -1))))
	match event_kind:
		"dice_rolled":
			if kind == "strike":
				side = 0
			if side >= 0:
				tray.roll(side, event["faces"], not instant)
		"die_gained":
			if side >= 0:
				tray.gain(side, String(event["face"]), not instant)
		"dice_lost":
			if side >= 0:
				tray.lose(side, String(event["face"]), int(event["count"]))
		"die_rerolled":
			if side >= 0:
				tray.change(side, String(event["from"]), String(event["to"]), not instant)
		"die_converted":
			if side >= 0:
				tray.change(side, String(event["from"]), String(event["to"]), false)
		"reinforcements_committed":
			var existing := 0
			for key: String in _tokens:
				if int(key.get_slice(":", 0)) == int(event["seat"]):
					existing += 1
			for index in int(event["count"]):
				_make_token(int(event["seat"]), existing + index)
			_arrange_from_presented()
		"unit_routed", "combatant_rallied":
			_show_combatant_state(event, event_kind == "unit_routed")
		"reinforcement_destroyed":
			var node := token_node(int(event["owner"]), int(event["token"]))
			if node != null and not instant:
				var tween := node.create_tween()
				tween.tween_property(node, "scale", Vector3.ONE * 0.05, maxf(duration, 0.2))
		"damage_suffered":
			_flash_target(event)
		"unit_placed":
			_unit_areas[int(event["unit"])] = int(event["area"])
		"units_retreated":
			for unit in event["units"]:
				map.stage_unit(int(unit), null)
				_unit_areas[int(unit)] = int(event["to"])
				var node := map.unit_node(int(unit))
				if node != null and not instant:
					node.rotation_degrees.y = 0.0
					var tween := node.create_tween()
					tween.tween_property(node, "position", map.area_center(int(event["to"])), maxf(duration, 0.3))
		"morale_compared":
			outcome["attacker_morale"] = int(event["attacker"])
			outcome["defender_morale"] = int(event["defender"])
		"combat_decided":
			outcome["winner"] = int(event["winner"])
			outcome["by"] = String(event["by"])
		"combat_ended", "orbital_strike_ended":
			ending = true
			tray.clear_highlight()
		"order_resolved", "round_started", "phase_started", "order_revealed":
			if ending:
				_leave(instant)


## Строй по тому, что уже показано (до прихода вида партии): отряды, которые в области боя
## по последнему виду и по показанным перемещениям.
func _arrange_from_presented() -> void:
	if kind != "combat":
		return
	var view := client.shown_view.duplicate()
	var units: Array = []
	for unit: Dictionary in client.shown_view.get("units", []):
		var copy := unit.duplicate()
		copy["area"] = _unit_areas.get(int(unit["id"]), int(unit["area"]))
		units.append(copy)
	view["units"] = units
	_arrange(view)


func _show_combatant_state(event: Dictionary, routed: bool) -> void:
	var target: Variant = event.get("target")
	if not (target is Dictionary):
		return
	match String(target.get("combatant", "")):
		"unit":
			map.show_routed(int(target["unit"]), routed)
		"reinforcement":
			var node := token_node(int(event["owner"]), int(target["token"]))
			if node != null:
				_set_token_routed(node, routed)


func _flash_target(event: Dictionary) -> void:
	var target: Variant = event.get("target")
	if not (target is Dictionary):
		return
	var node: Node3D = null
	match String(target.get("combatant", "")):
		"unit":
			node = map.unit_node(int(target["unit"]))
		"reinforcement":
			node = token_node(int(event["owner"]), int(target["token"]))
		"bastion":
			node = map.structure_node(int(target["structure"]))
	if node != null:
		map.float_text(node.global_position, "−%d" % int(event["damage"]), Color(1.0, 0.45, 0.35), 1.0)
