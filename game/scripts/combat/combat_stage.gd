class_name CombatStage
extends Node3D
## Постановка боя: заставка «один против другого», перенос камеры с карты на место боя
## и арена ([CombatArena]), где стоят и сражаются силы сторон. Орбитальный удар — легче,
## на самой карте: корабли над миром бьют по его поверхности.
##
## Порядок показа боя: событие `combat_started` открывает заставку ([VersusScene]),
## кубики начального броска (`dice_rolled` обеих сторон) бросаются в ней одновременно
## и переносятся под эмблемы; затем камера карты подлетает к спорной области, проходит
## сквозь атмосферу (вспышка цветом мира) и опускается на арену. По концу боя камера
## возвращается на карту туда, откуда прилетела. Очередь показа ждёт эти переходы
## ([method EventQueue.hold]); «Пропустить» и щелчок по заставке обрывают их сразу.
##
## Постановка ничего не решает: состав сторон, кубики, жетоны и итог приходят из событий
## и вида партии. События только анимируют переход, вид партии сверяет всё заново, поэтому
## продолжение из сохранения посреди боя сразу показывает арену (без заставки).
##
## Узлы: `CombatStage` стоит в центре спорной области на карте; `Arena` ([CombatArena],
## строится на каждый бой); `DiceTray` — лоток удара на карте; `Versus` — заставка;
## `Fade` — затемнение перехода; `StrikeFx` — эффекты удара на карте.

## Появилась или ушла постановка: интерфейс боя открывается и закрывается вместе с ней.
signal opened(kind: String)
signal closed
## Карта вокруг боя открыта или снова закрыта (выбор области, отступление).
signal map_toggled(open: bool)
## Идёт заставка или перелёт к арене: интерфейс боя ждёт.
signal intro_changed(active: bool)

const STRIKE_DISTANCE := 14.0
const CAMERA_SMOOTHING := 3.2
## Перелёт к арене при скорости 1: подлёт к миру, вспышка атмосферы, спуск на поле.
const APPROACH := 0.9
const FLASH := 0.25
const DESCENT := 1.1
## Возврат на карту после боя.
const RETURN := 0.45
## Длина удара по поверхности мира, пока идёт удар.
const STRIKE_VOLLEY := 0.16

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
## Активный лоток кубиков: арены в бою, карты при ударе.
var tray: DiceTray
## Арена текущего боя или `null`.
var arena: CombatArena

var _camera_return: Dictionary = {}
var _default_smoothing := 10.0
var _unit_areas: Dictionary = {}
var _tokens: Dictionary = {}
var _map_open := false
var _arena_shown := false
var _intro := false
var _versus_sides := 0
var _transition: Tween
var _strike_ships: Array = []
var _strike_timer := 0.0
var _strike_live := false
var _rng := RandomNumberGenerator.new()

@onready var map_tray: DiceTray = $DiceTray
@onready var versus: VersusScene = $Versus
@onready var _fade: ColorRect = $Fade/Rect
@onready var strike_fx: ArenaFx = $StrikeFx


func setup(sector_map: SectorMap, game_client: GameClient) -> void:
	map = sector_map
	client = game_client
	_default_smoothing = map.rig.smoothing
	map.extra_picker = pick_at
	map.highlights_added.connect(func(refs: Dictionary, color: Color) -> void:
		if arena != null:
			arena.highlight(refs, color))
	map.highlights_cleared.connect(func() -> void:
		if arena != null:
			arena.clear_highlight(false))
	client.queue.skipped.connect(finish_intro)
	versus.finished.connect(_on_versus_finished)
	versus.skip_requested.connect(skip_intro)
	visible = false
	tray = map_tray
	_rng.seed = 5
	_fade.color.a = 0.0
	_fade.visible = false


func is_active() -> bool:
	return not kind.is_empty()


## Идёт заставка или перелёт к арене.
func is_intro() -> bool:
	return _intro


## Арена на экране (а не карта вокруг боя).
func is_arena_shown() -> bool:
	return _arena_shown


## Сторона постановки (0 — левая, 1 — правая) для места или -1.
func side_of(seat: int) -> int:
	return seats.find(seat)


func _speed() -> float:
	return maxf(client.queue.speed, 0.1) if client != null else 1.0


# --- Вход и выход --------------------------------------------------------------------------

func _enter(new_kind: String, new_area: int, attacker_seat: int, defender_seat: int, instant: bool) -> void:
	if is_active():
		_leave(true)
	kind = new_kind
	area = new_area
	attacker = attacker_seat
	ending = false
	outcome = {}
	_tokens.clear()
	var human := client.human_seat()
	seats = [attacker_seat, defender_seat]
	if defender_seat == human:
		seats = [defender_seat, attacker_seat]
	_camera_return = map.rig.snapshot()
	position = map.area_center(area)
	visible = true
	_map_open = false
	if kind == "combat":
		_build_arena()
		tray = arena.tray
		if instant:
			_show_arena(true)
	else:
		tray = map_tray
		map_tray.visible = true
		map_tray.clear_side(0)
		map_tray.clear_side(1)
	opened.emit(kind)


func _build_arena() -> void:
	arena = CombatArena.new()
	var on_world := map.is_world(area)
	var world_id := ""
	var structures: Array = []
	var backdrop: Array = []
	var view := client.shown_view
	var system := map.area_system(area)
	for info: Dictionary in view["board"]["areas"]:
		if info["def"]["kind"] != "world":
			continue
		if int(info["id"]) == area:
			world_id = String(info["def"]["id"])
		elif int(info["system"]) == system:
			backdrop.append(String(info["def"]["id"]))
	for structure: Dictionary in view.get("structures", []):
		if int(structure["area"]) == area:
			structures.append({"id": int(structure["id"]), "kind": String(structure["kind"]),
				"owner": int(structure["owner"])})
	var levels := {}
	for faction: Dictionary in client.content().get("factions", []):
		for unit: Dictionary in faction.get("unit", []):
			levels[String(unit["id"])] = int(unit.get("level", 1))
	arena.build({"on_world": on_world, "world_id": world_id, "seats": seats, "area": area,
		"colors": [map.faction_color(seats[0]), map.faction_color(seats[1])],
		"factions": seats.map(func(seat: int) -> String:
			return String(view["players"][seat]["faction"]) if seat >= 0 else ""),
		"structures": structures, "backdrop": backdrop, "levels": levels})
	arena.visible = false
	add_child(arena)


## Показать арену вместо карты (камера арены, карта спрятана, мышь — по арене).
func _show_arena(at_rest: bool) -> void:
	if arena == null:
		return
	_arena_shown = true
	arena.visible = true
	arena.camera.current = true
	map.visible = false
	map.exclusive_picker = true
	if at_rest:
		arena._place_camera()


## Снова карта: её камера, мышь по карте.
func _show_map() -> void:
	_arena_shown = false
	if arena != null:
		arena.visible = false
	map.visible = true
	map.exclusive_picker = false
	map.rig.camera.current = true


func _enter_strike(seat: int, from: int, target: int, ships: Array, instant: bool) -> void:
	_enter("strike", target, seat, -1, instant)
	var aim := map.area_center(target)
	var radius := map.world_radius(target) if map.is_world(target) else 1.5
	position = aim
	# Камера смотрит на мир-цель чуть сверху; корабли висят над ним со стороны, откуда
	# пришли; лоток — перед миром, ближе к камере.
	map_tray.position = Vector3(0, 0.02, radius + 2.2)
	map.set_focus([map.area_system(target)], [from, target])
	map.rig.smoothing = CAMERA_SMOOTHING if not instant else _default_smoothing
	map.rig.frame(aim + Vector3(0, radius * 1.4, 0), STRIKE_DISTANCE + radius * 2.6, 0.0, 22.0, instant)
	_restore_smoothing_later()
	set_meta("from", from)
	_stage_strike_ships(ships, instant)


## Корабли удара встают дугой над миром-целью и смотрят на него.
func _stage_strike_ships(ships: Array, instant: bool) -> void:
	_strike_ships = ships.duplicate()
	var center := map.area_center(area)
	var radius := map.world_radius(area) if map.is_world(area) else 1.5
	var from: int = get_meta("from", area)
	var toward := (map.area_center(from) - center)
	toward.y = 0.0
	toward = toward.normalized() if toward.length() > 0.01 else Vector3.LEFT
	for index in _strike_ships.size():
		var spread := (index - (_strike_ships.size() - 1) / 2.0) * 0.9
		var side := toward.cross(Vector3.UP).normalized()
		# Не выше, чем помещается в кадр камеры удара (см. [method _enter_strike]).
		var point := center + toward * (radius + 1.4) + side * spread + Vector3(0, radius * 1.6 + 1.2, 0)
		var id := int(_strike_ships[index])
		map.stage_unit(id, point, 0.0 if instant else 0.6)
		var node := map.unit_node(id)
		if node != null:
			var aim := center + Vector3(0, radius, 0) - point
			node.basis = Basis.looking_at(aim, Vector3.UP).scaled(Vector3.ONE * SectorMap.PIECE_SCALE)
	_strike_live = true


func _leave(instant := false) -> void:
	if not is_active():
		return
	var was_arena := _arena_shown
	kind = ""
	area = -1
	ending = false
	_strike_live = false
	_strike_ships = []
	_end_intro()
	versus.abort()
	if _transition != null:
		_transition.kill()
		_transition = null
	map.unstage_all()
	map.clear_focus()
	map_tray.clear_highlight()
	map_tray.visible = false
	_show_map()
	if arena != null:
		arena.queue_free()
		arena = null
	tray = map_tray
	_tokens.clear()
	visible = false
	if was_arena and not instant:
		# Камера выходит с арены к миру и отлетает туда, где была до боя.
		_flash(Color(0.85, 0.9, 1.0), RETURN)
		map.rig.smoothing = CAMERA_SMOOTHING
		client.queue.hold(RETURN)
	else:
		map.rig.smoothing = CAMERA_SMOOTHING if not instant else _default_smoothing
	map.rig.restore(_camera_return, instant)
	_restore_smoothing_later()
	map.show_view(client.shown_view, instant)
	closed.emit()


func _restore_smoothing_later() -> void:
	if not is_inside_tree():
		return
	get_tree().create_timer(1.6).timeout.connect(func() -> void:
		if map != null and not _intro:
			map.rig.smoothing = _default_smoothing)


# --- Заставка и перелёт --------------------------------------------------------------------

func _start_versus() -> void:
	var info := {"factions": [], "colors": [], "names": [], "roles": []}
	for seat: int in seats:
		info["factions"].append(String(client.shown_view["players"][seat]["faction"]) if seat >= 0 else "")
		info["colors"].append(map.faction_color(seat))
		info["names"].append(client.names.faction(seat))
		info["roles"].append("attacker" if seat == attacker else "defender")
	_versus_sides = 0
	_set_intro(true)
	versus.begin(info, _speed())
	client.queue.hold(VersusScene.INTRO + 0.15)


func _on_versus_finished() -> void:
	if kind == "combat" and _intro and not _arena_shown:
		_start_dive()


## Перелёт: камера карты подлетает к области боя, вспышка атмосферы, камера арены
## опускается на поле.
func _start_dive() -> void:
	if arena == null:
		return
	_set_intro(true)
	var speed := _speed()
	var center := map.area_center(area)
	var on_world := map.is_world(area)
	var height := map.world_radius(area) + 0.1 if on_world else 1.0
	map.set_focus([map.area_system(area)], [area])
	map.rig.smoothing = CAMERA_SMOOTHING * 1.6 * speed
	map.rig.frame(center + Vector3(0, height, 0), (map.world_radius(area) * 2.6) if on_world else 7.0,
		0.0, 38.0)
	var tint := Color(0.9, 0.95, 1.0)
	if on_world:
		tint = (PlanetLook.of(arena.world_id)["horizon"] as Color).lightened(0.3)
	if _transition != null:
		_transition.kill()
	_transition = create_tween()
	_transition.set_speed_scale(speed)
	_transition.tween_interval(APPROACH)
	_transition.tween_callback(func() -> void: _flash(tint, FLASH * 2.0 / speed))
	_transition.tween_interval(FLASH)
	_transition.tween_callback(func() -> void:
		_show_arena(false)
		arena.camera.global_transform = arena.camera_entry())
	_transition.tween_method(func(t: float) -> void:
		if arena == null:
			return
		var from := arena.camera_entry()
		var to := arena.camera_rest()
		var eased := 1.0 - pow(1.0 - t, 3.0)
		arena.camera.global_transform = Transform3D(from.basis.slerp(to.basis, eased), from.origin.lerp(to.origin, eased)),
		0.0, 1.0, DESCENT)
	_transition.tween_callback(func() -> void:
		map.rig.smoothing = _default_smoothing
		_set_intro(false))


## Сколько (при скорости 1) идёт перелёт к арене.
static func dive_duration() -> float:
	return APPROACH + FLASH + DESCENT


## Вспышка на весь экран: нарастает и гаснет за `time` секунд.
func _flash(color: Color, time: float) -> void:
	if not is_inside_tree() or Presentation.is_headless():
		return
	_fade.visible = true
	_fade.color = Color(color, 0.0)
	var tween := _fade.create_tween()
	tween.tween_property(_fade, "color:a", 1.0, time * 0.45)
	tween.tween_property(_fade, "color:a", 0.0, time * 0.55)
	tween.tween_callback(func() -> void: _fade.visible = false)


## Пропустить заставку и перелёт (щелчок по заставке).
func skip_intro() -> void:
	finish_intro()
	client.queue.release()


## Сразу закончить заставку и перелёт: арена на месте, камера в покое. Зовётся и при
## пропуске очереди показа.
func finish_intro() -> void:
	if not _intro and not versus.is_playing():
		return
	versus.abort()
	if _transition != null:
		_transition.kill()
		_transition = null
	_fade.visible = false
	if kind == "combat" and arena != null and not _map_open:
		_show_arena(true)
	map.rig.smoothing = _default_smoothing
	_set_intro(false)


func _end_intro() -> void:
	if _intro:
		_set_intro(false)


func _set_intro(active: bool) -> void:
	if _intro == active:
		return
	_intro = active
	intro_changed.emit(active)


# --- Карта вокруг боя ----------------------------------------------------------------------

## Временно открыть карту вокруг (отступление, лишние отряды после отступления, отряд на
## другой мир системы): видны система боя и соседние. [method close_map] возвращает арену.
func open_map(systems: Array = []) -> void:
	if not is_active():
		return
	finish_intro()
	_map_open = true
	if kind == "combat":
		_show_map()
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
		_show_arena(true)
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
				int(combat["defender"]["seat"]), true)
		for role: String in ["attacker", "defender"]:
			var side: Dictionary = combat[role]
			var index := side_of(int(side["seat"]))
			tray.set_faces(index, side["dice"], false)
			tray.set_tokens(index, side.get("tokens", {}), not instant)
			_sync_tokens(int(side["seat"]), side["reinforcements"])
		_arrange(view, instant)
		return
	if strike is Dictionary:
		if kind != "strike" or area != int(strike["target"]):
			_enter_strike(int(strike["seat"]), int(strike["from"]), int(strike["target"]),
				strike.get("ships", []), true)
		tray.set_faces(0, strike["dice"]["dice"], false)
		return
	if is_active():
		_leave(instant)


## Строй сторон на арене: отряды области боя по владельцам и жетоны подкрепления.
func _arrange(view: Dictionary, instant: bool) -> void:
	if kind != "combat" or arena == null:
		return
	var members: Array = [[], []]
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) != area:
			continue
		var index := side_of(int(unit["owner"]))
		if index >= 0:
			members[index].append({"key": "unit:%d" % int(unit["id"]), "kind": String(unit["kind"]),
				"class": String(unit["class"]), "routed": bool(unit["routed"])})
	var ship := not map.is_world(area)
	for key: String in _tokens:
		var seat := int(key.get_slice(":", 0))
		var index := side_of(seat)
		if index >= 0:
			members[index].append({"key": "token:" + key, "kind": _token_kind(seat, ship),
				"class": "ship" if ship else "ground", "routed": bool(_tokens[key]), "token": true})
	arena.sync(members, instant or not _arena_shown)


## Жетоны подкрепления стороны по виду партии: `место:номер` → дрогнул ли.
func _sync_tokens(seat: int, tokens: Array) -> void:
	for key: String in _tokens.keys():
		if int(key.get_slice(":", 0)) == seat:
			_tokens.erase(key)
	for token: Dictionary in tokens:
		_tokens["%d:%d" % [seat, int(token["id"])]] = bool(token["routed"])


## Вид отряда нулевого уровня фракции этого класса: им считается жетон подкрепления.
func _token_kind(seat: int, ship: bool) -> String:
	var faction := String(client.shown_view["players"][seat]["faction"])
	for item: Dictionary in client.content().get("factions", []):
		if String(item["id"]) != faction:
			continue
		for unit: Dictionary in item.get("unit", []):
			if int(unit.get("level", 1)) == 0 and (String(unit.get("class", "")) == "ship") == ship:
				return String(unit["id"])
	return "_ship" if ship else "_ground"


func token_node(seat: int, id: int) -> Node3D:
	return arena.figure("token:%d:%d" % [seat, id]) if arena != null else null


## Подсветить жетоны подкрепления: `[[seat, id], ...]`.
func highlight_tokens(list: Array, color: Color) -> void:
	if arena != null:
		arena.highlight_tokens(list, color)


func clear_token_highlight() -> void:
	if arena != null:
		arena.clear_highlight(true)


# --- Мышь ----------------------------------------------------------------------------------

## Цель под мышью на постановке: кубик, жетон подкрепления, отряд или бастион на арене;
## кубик удара на карте.
func pick_at(point: Vector2) -> Dictionary:
	if not is_active():
		return {}
	if kind == "combat":
		if not _arena_shown or arena == null:
			return {}
		var target := arena.pick(point)
		if target.is_empty():
			return {}
		target["area"] = area
		if target["type"] == "die":
			var seat := int(seats[int(target["side"])])
			return {"type": "die", "seat": seat, "index": int(target["index"]), "id": int(target["index"]),
				"face": target["face"], "area": area}
		return target
	var die := map_tray.die_at(point, map.rig.camera)
	if not die.is_empty():
		var seat := int(seats[int(die["side"])])
		return {"type": "die", "seat": seat, "index": int(die["index"]), "id": int(die["index"]),
			"face": die["face"]}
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
			_arrange_from_presented(true)
			if not instant:
				if Presentation.versus_enabled:
					_start_versus()
				else:
					_start_dive()
					client.queue.hold(dive_duration())
		"orbital_strike_started":
			_enter_strike(int(event["seat"]), int(event["from"]), int(event["target"]),
				event.get("ships", []), instant)
	if not is_active():
		return
	if versus.is_playing() and event_kind != "dice_rolled" and event_kind != "combat_started":
		versus.throw_now()
	var side := side_of(int(event.get("seat", event.get("owner", -1))))
	match event_kind:
		"dice_rolled":
			if kind == "strike":
				tray.roll(0, event["faces"], not instant)
				if not instant:
					_strike_volley(true)
			elif side >= 0:
				tray.roll(side, event["faces"], false)
				if versus.is_playing():
					versus.load_dice(side, event["faces"])
					_versus_sides += 1
					if _versus_sides >= 2:
						client.queue.hold(VersusScene.throw_duration() + dive_duration())
					else:
						client.queue.hold(0.3)
		"die_gained":
			if side >= 0:
				tray.gain(side, String(event["face"]), not instant)
		"dice_lost":
			if side >= 0:
				tray.lose(side, String(event["face"]), int(event["count"]), bool(event.get("spent", false)),
					not instant)
		"die_rerolled":
			if side >= 0:
				tray.change(side, String(event["from"]), String(event["to"]), not instant)
		"die_converted":
			if side >= 0:
				tray.change(side, String(event["from"]), String(event["to"]), false)
		"combat_token_gained":
			if side >= 0:
				var tokens: Dictionary = tray.tokens(side).duplicate()
				var face := String(event["face"])
				tokens[face] = int(tokens.get(face, 0)) + 1
				tray.set_tokens(side, tokens, not instant)
		"combat_tokens_lost":
			if side >= 0:
				var tokens: Dictionary = tray.tokens(side).duplicate()
				var face := String(event["face"])
				tokens[face] = maxi(int(tokens.get(face, 0)) - int(event["count"]), 0)
				tray.set_tokens(side, tokens, not instant)
		"reinforcements_committed":
			var existing := 0
			for key: String in _tokens:
				if int(key.get_slice(":", 0)) == int(event["seat"]):
					existing += 1
			for index in int(event["count"]):
				_tokens["%d:%d" % [int(event["seat"]), existing + index]] = false
			_arrange_from_presented(instant)
		"reinforcement_placed":
			if int(event["area"]) == area:
				var count := 0
				for key: String in _tokens:
					if int(key.get_slice(":", 0)) == int(event["seat"]):
						count += 1
				_tokens["%d:%d" % [int(event["seat"]), count]] = false
				_arrange_from_presented(instant)
		"unit_routed", "combatant_rallied":
			var key := _combatant_key(event)
			if not key.is_empty() and arena != null:
				arena.set_routed(key, event_kind == "unit_routed", not instant)
				if key.begins_with("token:"):
					_tokens[key.trim_prefix("token:")] = event_kind == "unit_routed"
		"reinforcement_destroyed":
			var key := "token:%d:%d" % [int(event["owner"]), int(event["token"])]
			_tokens.erase(key.trim_prefix("token:"))
			if arena != null:
				arena.destroy(key, instant)
		"unit_destroyed":
			var key := "unit:%d" % int(event["unit"])
			_unit_areas[int(event["unit"])] = -1
			if arena != null:
				arena.destroy(key, instant)
		"structure_destroyed":
			if arena != null and int(event["area"]) == area:
				arena.destroy_bastion(int(event["structure"]), instant)
		"structure_captured":
			if arena != null and int(event["area"]) == area:
				arena.capture(int(event["structure"]), map.faction_color(int(event["to"])), instant)
		"damage_suffered":
			var key := _combatant_key(event)
			if kind == "strike":
				_strike_hit(event, instant)
			elif not key.is_empty() and arena != null:
				arena.hit(key, int(event["damage"]), instant)
		"unit_placed":
			_unit_areas[int(event["unit"])] = int(event["area"])
			if int(event["area"]) == area:
				_arrange_from_presented(instant)
		"units_retreated", "units_withdrawn":
			for unit in event["units"]:
				_unit_areas[int(unit)] = int(event["to"])
				if arena != null:
					arena.leave("unit:%d" % int(unit), instant)
		"card_unit_ability":
			if arena != null and bool(event.get("active", false)) and not instant:
				arena.cue_side(side, map.faction_color(int(event["seat"])))
		"combat_card_revealed", "execution_round_started", "damage_assessed":
			if arena != null and not instant:
				arena.volley(1.4 if event_kind == "execution_round_started" else 0.9)
		"morale_compared":
			outcome["attacker_morale"] = int(event["attacker"])
			outcome["defender_morale"] = int(event["defender"])
		"combat_decided":
			outcome["winner"] = int(event["winner"])
			outcome["by"] = String(event["by"])
			if arena != null:
				arena.ceasefire = true
				if not instant:
					arena.cue_side(side_of(int(event["winner"])), map.faction_color(int(event["winner"])))
		"combat_ended", "orbital_strike_ended":
			ending = true
			_strike_live = false
			tray.clear_highlight()
		"order_resolved", "round_started", "phase_started", "order_revealed":
			if ending:
				_leave(instant)


## Ключ фигуры арены для участника боя из события.
func _combatant_key(event: Dictionary) -> String:
	var target: Variant = event.get("target")
	if not (target is Dictionary):
		return ""
	match String(target.get("combatant", "")):
		"unit":
			return "unit:%d" % int(target["unit"])
		"reinforcement":
			return "token:%d:%d" % [int(event["owner"]), int(target["token"])]
		"bastion":
			return "bastion:%d" % int(target["structure"])
	return ""


## Строй по тому, что уже показано (до прихода вида партии): отряды, которые в области боя
## по последнему виду и по показанным перемещениям.
func _arrange_from_presented(instant: bool) -> void:
	if kind != "combat":
		return
	var view := client.shown_view.duplicate()
	var units: Array = []
	for unit: Dictionary in client.shown_view.get("units", []):
		var copy := unit.duplicate()
		copy["area"] = _unit_areas.get(int(unit["id"]), int(unit["area"]))
		units.append(copy)
	view["units"] = units
	_arrange(view, instant)


# --- Удар с орбиты -------------------------------------------------------------------------

## Залп кораблей удара по поверхности мира: лучи и вспышки на сфере.
func _strike_volley(big := false) -> void:
	if kind != "strike" or _strike_ships.is_empty():
		return
	var center := map.area_center(area)
	var radius := map.world_radius(area) if map.is_world(area) else 1.0
	var sphere := center + Vector3(0, radius + 0.1, 0)
	for id: int in _strike_ships:
		var node := map.unit_node(id)
		if node == null:
			continue
		var from := node.global_position
		var direction := (from - sphere).normalized()
		var jitter := Vector3(_rng.randf_range(-0.6, 0.6), _rng.randf_range(-0.4, 0.6), _rng.randf_range(-0.6, 0.6))
		var normal := (direction + jitter).normalized()
		var hit := sphere + normal * radius
		var color := map.faction_color(int(seats[0])).lightened(0.4)
		strike_fx.beam(from, hit, color, 1.6 if big else 0.8)
		strike_fx.explosion(hit, 0.35 if not big else 0.6, false)


func _strike_hit(event: Dictionary, instant: bool) -> void:
	if instant:
		return
	var target: Variant = event.get("target")
	var node: Node3D = null
	if target is Dictionary:
		match String(target.get("combatant", "")):
			"unit":
				node = map.unit_node(int(target["unit"]))
			"bastion":
				node = map.structure_node(int(target["structure"]))
	if node != null:
		strike_fx.explosion(node.global_position, 0.6, false)
		map.float_text(node.global_position, "−%d" % int(event["damage"]), Color(1.0, 0.45, 0.35), 1.0)


func _process(delta: float) -> void:
	if _strike_live and kind == "strike":
		_strike_timer -= delta
		if _strike_timer <= 0.0:
			_strike_timer = STRIKE_VOLLEY * _rng.randf_range(2.0, 4.0)
			_strike_volley(false)
