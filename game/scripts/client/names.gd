class_name Names
extends RefCounted
## Читаемые имена объектов партии: мест, систем, областей, отрядов, участников боя.
##
## Только перевод идентификаторов в текст через ключи локализации, без правил. Имена
## областей и систем строятся по полю из вида партии, имена отрядов — по их виду. Вид
## отряда запоминается, пока отряд есть в каком-нибудь виде партии, чтобы назвать его
## и в событии, пришедшем после его гибели.

var human: int = -1
var factions: Array = []
var board: Dictionary = {}
var _units: Dictionary = {}
## Тайлы систем, пока идёт подготовка поля: по ним называются тайлы на руках.
var _tiles: Dictionary = {}


## Обновить по свежему виду партии.
func update(view: Dictionary) -> void:
	human = int(view.get("viewer", human))
	board = view.get("board", board)
	factions.clear()
	for player: Dictionary in view.get("players", []):
		factions.append(player["faction"])
	for unit: Dictionary in view.get("units", []):
		_units[int(unit["id"])] = unit
	var setup: Variant = view.get("setup")
	if setup is Dictionary:
		for tile: Dictionary in setup.get("tiles", []):
			_tiles[String(tile["id"])] = tile


## Запомнить отряд из события (куплен, поставлен, заменён), пока он не появился в виде.
func remember_unit(id: int, kind: String, owner: int) -> void:
	_units[id] = {"id": id, "kind": kind, "owner": owner}


func faction(seat: int) -> String:
	if seat < 0 or seat >= factions.size():
		return "?"
	return tr("faction." + String(factions[seat]))


## Имя места для журнала и заголовков: фракция и пометка «вы» для человека.
func seat(seat_index: int) -> String:
	if seat_index == human:
		return Texts.fmt("ui.who_you", {"faction": faction(seat_index)})
	return faction(seat_index)


func area_data(area: int) -> Dictionary:
	var areas: Array = board.get("areas", [])
	if area < 0 or area >= areas.size():
		return {}
	return areas[area]


func system_data(system: int) -> Dictionary:
	var systems: Array = board.get("systems", [])
	if system < 0 or system >= systems.size():
		return {}
	return systems[system]


func world_id(area: int) -> String:
	var def: Dictionary = area_data(area).get("def", {})
	return def.get("id", "") if def.get("kind", "") == "world" else ""


## Название системы: по её первому миру по часовой стрелке. Своих названий у систем нет.
func system(system_index: int) -> String:
	var data := system_data(system_index)
	if data.is_empty():
		return "?"
	for item: Dictionary in board.get("areas", []):
		if int(item["system"]) == system_index and item["def"]["kind"] == "world":
			return Texts.fmt("ui.system_named", {"world": tr("world." + String(item["def"]["id"]))})
	return String(data.get("tile", "?"))


## Название тайла системы до того, как он лёг на поле: домашний по фракции, остальные
## по первому миру стороны «а».
func tile(id: String) -> String:
	var def: Dictionary = _tiles.get(id, {})
	if def.is_empty():
		return id
	if def.get("home") != null:
		return Texts.fmt("ui.home_system", {"faction": tr("faction." + String(def["home"]))})
	var side: Dictionary = def.get("a", {})
	for quadrant: String in ["nw", "ne", "se", "sw"]:
		var area_def: Dictionary = side.get(quadrant, {})
		if area_def.get("kind", "") == "world":
			return Texts.fmt("ui.system_named", {"world": tr("world." + String(area_def["id"]))})
	return id


func area(area_index: int) -> String:
	var data := area_data(area_index)
	if data.is_empty():
		return "?"
	var world := world_id(area_index)
	if not world.is_empty():
		return tr("world." + world)
	return Texts.fmt("ui.area_void", {
		"quadrant": tr("quadrant." + String(data["quadrant"])),
		"system": system(int(data["system"])),
	})


func unit_kind(kind: String) -> String:
	return tr("unit." + kind)


func unit_info(id: int) -> Dictionary:
	return _units.get(id, {})


## Отряд по номеру: вид и, если известна, область.
func unit(id: int, with_area := false) -> String:
	var info := unit_info(id)
	if info.is_empty():
		return "#%d" % id
	var name := unit_kind(String(info["kind"]))
	if with_area and info.has("area"):
		return Texts.fmt("ui.unit_at", {"unit": name, "area": area(int(info["area"]))})
	return name


## Участник боя: отряд, жетон подкрепления или бастион.
func combatant(target: Dictionary, area_index := -1) -> String:
	match String(target.get("combatant", "")):
		"unit":
			return unit(int(target["unit"]))
		"reinforcement":
			return Texts.fmt("ui.reinforcement_token", {"number": int(target["token"]) + 1})
		"bastion":
			return Texts.fmt("ui.bastion_of", {"area": area(area_index)})
	return "?"


## Номер системы в клетке поля или -1, если клетка пуста.
func system_at(x: int, y: int) -> int:
	var systems: Array = board.get("systems", [])
	for index in systems.size():
		var pos: Dictionary = systems[index].get("pos", {})
		if int(pos.get("x", -1)) == x and int(pos.get("y", -1)) == y:
			return int(systems[index].get("id", index))
	return -1


## Граница, на которой лежит шторм: по системам с обеих сторон, без координат сетки.
## Вертикальная граница `{x, y}` идёт между клетками `(x - 1, y)` и `(x, y)`,
## горизонтальная — между `(x, y - 1)` и `(x, y)` (см. `crates/core/src/board.rs`).
func border(value: Dictionary) -> String:
	var x := int(value.get("x", 0))
	var y := int(value.get("y", 0))
	var vertical := String(value.get("line", "")) == "vertical"
	var sides: Array[String] = []
	for cell: Vector2i in [Vector2i(x - 1, y) if vertical else Vector2i(x, y - 1), Vector2i(x, y)]:
		var index := system_at(cell.x, cell.y)
		if index >= 0:
			sides.append(system(index))
	match sides.size():
		2:
			return Texts.fmt("ui.storm_between", {"a": sides[0], "b": sides[1]})
		1:
			return Texts.fmt("ui.storm_edge", {"system": sides[0]})
	return tr("ui.storm_somewhere")


## Свободная клетка поля при подготовке: по соседним системам.
func cell(x: int, y: int) -> String:
	var near: Array[String] = []
	for offset: Vector2i in [Vector2i(0, -1), Vector2i(1, 0), Vector2i(0, 1), Vector2i(-1, 0)]:
		var index := system_at(x + offset.x, y + offset.y)
		if index >= 0:
			near.append(system(index))
	if near.is_empty():
		return tr("ui.cell_open")
	return Texts.fmt("ui.cell_near", {"systems": ", ".join(near.slice(0, 2))})


func order(kind: String) -> String:
	return tr("order." + kind)


func face(value: String) -> String:
	return tr("face." + value)


func combat_card(id: String) -> String:
	return tr("combat_card." + id)


func event_card(id: String) -> String:
	return tr("event." + id)


func order_upgrade(id: String) -> String:
	return tr("order_upgrade." + id)
