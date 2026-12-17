class_name MapAnimator
extends Node
## Анимации событий на карте и поверх интерфейса: жетон приказа вылетает из лотка и ложится
## в стопку, переворачивается при раскрытии, уходит на колоду событий; отряды идут по пути
## из события (корабли скользят через пустоты, наземные взлетают с мира, идут через свои
## пустоты и садятся), постройки вырастают, купленные отряды проявляются, уничтоженные
## взрываются; шторм скользит вдоль границы; жетоны, цели, доход и карты летят к игроку;
## новый раунд — крупная надпись. Шаг для каждого вида события — в [EventSteps].
##
## Только показ. Конечную картину всегда задаёт вид партии: анимация события играет, пока
## очередь показа ждёт ([EventQueue]), а то, что появляется лишь с новым видом (купленная
## фигура, выложенная система, новый шторм), анимируется сразу после него
## ([method after_view]). [method skip] обрывает всё: временные узлы удаляются, придержанные
## фигуры отпускаются, свойства возвращаются к конечным значениям, и карта ставит фигуры по
## виду партии. Без графики анимаций нет (кроме теста, который включает их нарочно).

const FLY_ARC := 3.5
const TOKEN_COLOR_DARKEN := 0.15

## Анимировать ли (без графики — нет). Тест может включить нарочно.
var enabled := not Presentation.is_headless()

var map: SectorMap
var hud: Hud
var client: GameClient

var _fx: Node3D
var _tweens: Array[Tween] = []
## Свойства, которые после пропуска должны стать конечными: `[узел, свойство, значение]`.
var _finals: Array = []
## Фигуры, придержанные анимацией: узел → метка.
var _held: Dictionary = {}
## Что анимировать после следующего вида партии.
var _after: Array = []
## Временные узлы, которые живут до следующего вида партии (жетон лёг в стопку).
var _until_view: Array = []


func setup(sector_map: SectorMap, game_hud: Hud, game_client: GameClient) -> void:
	map = sector_map
	hud = game_hud
	client = game_client
	_fx = Node3D.new()
	_fx.name = "Fx"
	map.add_child(_fx)


## Показать событие. `duration` — уже с учётом скорости.
func present(event: Dictionary, duration: float, instant: bool) -> void:
	if instant or not enabled or map == null or map.view.is_empty():
		return
	var anim := String(EventSteps.step(String(event.get("event", ""))).get("anim", ""))
	if anim.is_empty():
		return
	var method := "_anim_" + anim
	if has_method(method):
		call(method, event, maxf(duration, 0.05))


## Есть ли шаг анимации с таким именем (для теста полноты таблицы).
func has_step(anim: String) -> bool:
	return anim.is_empty() or has_method("_anim_" + anim)


## Вид партии показан: удалить то, что ждало его, и анимировать появившееся.
func after_view(instant: bool) -> void:
	for node in _until_view:
		if is_instance_valid(node):
			node.queue_free()
	_until_view.clear()
	var pending := _after
	_after = []
	if instant or not enabled:
		return
	for item: Dictionary in pending:
		var method := "_appear_" + String(item["kind"])
		if has_method(method):
			call(method, item)


## Оборвать все анимации: картину сразу задаёт вид партии.
func skip() -> void:
	_tweens = _tweens.filter(func(t: Tween) -> bool: return t.is_valid() and t.is_running())
	var active := not _tweens.is_empty() or not _held.is_empty() or not _finals.is_empty() \
		or not _until_view.is_empty() or (_fx != null and _fx.get_child_count() > 0)
	for tween in _tweens:
		if tween.is_valid():
			tween.kill()
	_tweens.clear()
	for item: Array in _finals:
		if is_instance_valid(item[0]):
			(item[0] as Object).set_indexed(NodePath(String(item[1])), item[2])
	_finals.clear()
	for node: Variant in _held.keys():
		if is_instance_valid(node):
			map.release_piece(node as Node3D, int(_held[node]))
	_held.clear()
	_after.clear()
	_until_view.clear()
	if _fx != null:
		for child in _fx.get_children():
			child.queue_free()
	if hud != null:
		hud.clear_flights()
	# Оборванная анимация могла оставить фигуру на полпути или в другом масштабе: карта
	# ставит всё по последнему показанному виду партии.
	if active and map != null and not map.view.is_empty():
		map.show_view(map.view, true)


## Сколько временных узлов анимаций сейчас на карте (для тестов).
func fx_count() -> int:
	var count := 0
	for child in _fx.get_children():
		if not child.is_queued_for_deletion():
			count += 1
	return count


func is_holding() -> bool:
	return not _held.is_empty()


# --- Помощники -----------------------------------------------------------------------------

func _tween() -> Tween:
	var tween := create_tween()
	_tweens = _tweens.filter(func(t: Tween) -> bool: return t.is_valid())
	_tweens.append(tween)
	return tween


## Твин, который живёт с узлом: карта может удалить узел при новом виде партии.
func _tween_on(node: Node) -> Tween:
	var tween := node.create_tween()
	_tweens = _tweens.filter(func(t: Tween) -> bool: return t.is_valid())
	_tweens.append(tween)
	return tween


func _final(node: Object, property: String, value: Variant) -> void:
	_finals.append([node, property, value])


func _hold(node: Node3D) -> int:
	var serial := map.hold_piece(node)
	_held[node] = serial
	return serial


func _release(node: Node3D, serial: int) -> void:
	map.release_piece(node, serial)
	if _held.get(node) == serial:
		_held.erase(node)


func _screen(point: Vector3) -> Variant:
	var camera := map.rig.camera
	if camera == null or not camera.is_inside_tree() or camera.is_position_behind(point):
		return null
	return camera.unproject_position(point)


## Точка мира под точкой экрана на глубине `depth` от камеры.
func _world_at(screen_point: Vector2, depth: float) -> Vector3:
	return map.rig.camera.project_position(screen_point, depth)


func _color(seat: int) -> Color:
	return map.faction_color(seat)


func _faction(seat: int) -> String:
	var players: Array = map.view.get("players", [])
	return String(players[seat]["faction"]) if seat >= 0 and seat < players.size() else ""


func _quadratic(a: Vector3, control: Vector3, b: Vector3, t: float) -> Vector3:
	return a.lerp(control, t).lerp(control.lerp(b, t), t)


## Сглаженный путь через точки: Catmull-Rom по отрезкам, `t` от 0 до 1 по всей длине.
static func path_point(points: Array, t: float) -> Vector3:
	if points.size() == 1:
		return points[0]
	var segments := points.size() - 1
	var scaled := clampf(t, 0.0, 1.0) * segments
	var index := mini(int(scaled), segments - 1)
	var local := scaled - index
	var p0: Vector3 = points[maxi(index - 1, 0)]
	var p1: Vector3 = points[index]
	var p2: Vector3 = points[index + 1]
	var p3: Vector3 = points[mini(index + 2, segments)]
	var t2 := local * local
	var t3 := t2 * local
	return 0.5 * ((2.0 * p1) + (-p0 + p2) * local + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
		+ (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)


## Летящий жетон приказа: та же рубашка, что в стопке ([Tokens]).
func _token_mesh(seat: int) -> Node3D:
	var token := Tokens.order_back(_faction(seat), _color(seat))
	token.scale = Vector3.ONE * 1.15
	return token


## Светящийся материал вспышек карты (свой у каждой: гаснет через прозрачность). Его же
## рисует прогрев ([Warmup]).
static func glow_material(color: Color, energy := 2.5) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color = color
	material.emission_enabled = true
	material.emission = color
	material.emission_energy_multiplier = energy
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return material


## Расходящееся кольцо света на месте события.
func _ring(point: Vector3, color: Color, radius: float, duration: float, delay := 0.0) -> void:
	var ring := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 0.9
	torus.outer_radius = 1.0
	torus.rings = 24
	torus.ring_segments = 6
	ring.mesh = torus
	var material := glow_material(Color(color, 0.9))
	ring.material_override = material
	ring.position = point + Vector3(0, 0.15, 0)
	ring.scale = Vector3.ONE * 0.2
	ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_fx.add_child(ring)
	var tween := _tween()
	tween.tween_interval(delay)
	tween.tween_property(ring, "scale", Vector3.ONE * radius, duration).set_trans(Tween.TRANS_CUBIC) \
		.set_ease(Tween.EASE_OUT)
	tween.parallel().tween_property(material, "albedo_color:a", 0.0, duration)
	tween.tween_callback(ring.queue_free)


## Вспышка-шар (взрыв, проявление).
func _burst(point: Vector3, color: Color, radius: float, duration: float) -> void:
	var ball := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = 0.5
	sphere.height = 1.0
	sphere.radial_segments = 16
	sphere.rings = 8
	ball.mesh = sphere
	var material := glow_material(Color(color, 0.95), 4.0)
	ball.material_override = material
	ball.position = point
	ball.scale = Vector3.ONE * 0.1
	ball.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_fx.add_child(ball)
	var tween := _tween()
	tween.tween_property(ball, "scale", Vector3.ONE * radius, duration * 0.6).set_trans(Tween.TRANS_EXPO) \
		.set_ease(Tween.EASE_OUT)
	tween.parallel().tween_property(material, "albedo_color:a", 0.0, duration).set_ease(Tween.EASE_IN)
	tween.tween_callback(ball.queue_free)


## Осколки разлетаются из точки (только в полном качестве).
func _debris(point: Vector3, color: Color, count: int, duration: float) -> void:
	if Presentation.is_low():
		return
	var mesh := BoxMesh.new()
	mesh.size = Vector3(0.12, 0.12, 0.12)
	var material := glow_material(color.lightened(0.3), 2.0)
	for index in count:
		var bit := MeshInstance3D.new()
		bit.mesh = mesh
		bit.material_override = material
		bit.position = point
		bit.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_fx.add_child(bit)
		var angle := TAU * index / count + randf() * 0.4
		var target := point + Vector3(cos(angle), randf_range(0.6, 1.6), sin(angle)) * randf_range(1.0, 2.0)
		var tween := _tween()
		tween.tween_property(bit, "position", target, duration).set_trans(Tween.TRANS_QUAD) \
			.set_ease(Tween.EASE_OUT)
		tween.parallel().tween_property(bit, "rotation", Vector3(randf() * 6, randf() * 6, 0), duration)
		tween.parallel().tween_property(bit, "scale", Vector3.ONE * 0.1, duration).set_ease(Tween.EASE_IN)
		tween.tween_callback(bit.queue_free)


func _top_token(system: int) -> Node3D:
	var node := map.system_node(system)
	if node == null:
		return null
	var orders := node.get_node("Orders")
	return orders.get_child(orders.get_child_count() - 1) as Node3D if orders.get_child_count() > 0 else null


func _stack_size(system: int) -> int:
	for stack: Dictionary in map.view.get("order_stacks", []):
		if int(stack["system"]) == system:
			return (stack["tokens"] as Array).size()
	return 0


func _human() -> int:
	return client.human_seat() if client != null else -1


func _text(key: String) -> String:
	return TranslationServer.translate(key)


# --- Подготовка поля -----------------------------------------------------------------------

func _anim_tile_slide(event: Dictionary, _duration: float) -> void:
	_after.append({"kind": "tile", "system": int(event["system"])})


func _appear_tile(item: Dictionary) -> void:
	var node := map.system_node(int(item["system"]))
	if node == null:
		return
	var final_position := node.position
	_final(node, "position", final_position)
	node.position = final_position + Vector3(0, 5.0, -6.0)
	var tween := _tween_on(node)
	tween.tween_property(node, "position", final_position, 0.55).set_trans(Tween.TRANS_CUBIC) \
		.set_ease(Tween.EASE_OUT)
	tween.tween_callback(func() -> void: _ring(final_position, Color(0.7, 0.8, 1.0), SectorMap.TILE * 0.45, 0.5))


func _anim_drop_in(event: Dictionary, _duration: float) -> void:
	if event.has("unit"):
		_after.append({"kind": "drop", "unit": int(event["unit"])})
	elif event.has("structure"):
		_after.append({"kind": "drop", "structure": int(event["structure"])})


func _appear_drop(item: Dictionary) -> void:
	var node: Node3D = map.unit_node(int(item["unit"])) if item.has("unit") \
		else map.structure_node(int(item["structure"]))
	if node == null:
		return
	var serial := _hold(node)
	var tween := _tween_on(node)
	tween.tween_method(func(t: float) -> void:
		if not is_instance_valid(node):
			return
		var rest := map.rest_transform(node)
		var fall := (1.0 - t) * (1.0 - t) * 6.0
		node.transform = Transform3D(rest.basis, rest.origin + Vector3(0, fall, 0)), 0.0, 1.0, 0.45) \
		.set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	tween.tween_callback(func() -> void:
		_release(node, serial)
		if is_instance_valid(node):
			_ring(map.rest_transform(node).origin - Vector3(0, 0.1, 0), Color(0.85, 0.85, 0.75), 1.2, 0.35))


func _anim_objective_drop(event: Dictionary, _duration: float) -> void:
	_after.append({"kind": "objective", "area": int(event["area"])})


func _appear_objective(item: Dictionary) -> void:
	var area := map.area_node(int(item["area"]))
	var marker := area.get_node_or_null("Objective") as Node3D if area != null else null
	if marker == null:
		return
	var final_scale := marker.scale
	_final(marker, "scale", final_scale)
	marker.scale = Vector3.ONE * 0.01
	_tween_on(marker).tween_property(marker, "scale", final_scale, 0.4).set_trans(Tween.TRANS_BACK) \
		.set_ease(Tween.EASE_OUT)


func _anim_storm_appear(event: Dictionary, _duration: float) -> void:
	_after.append({"kind": "storm", "border": event["border"]})


func _storm_node(border: Dictionary) -> Node3D:
	var name := "Storm_%s_%d_%d" % [border["line"], int(border["x"]), int(border["y"])]
	return map.get_node("Storms").get_node_or_null(name) as Node3D


func _appear_storm(item: Dictionary) -> void:
	var node := _storm_node(item["border"])
	if node == null:
		return
	_final(node, "scale", Vector3.ONE)
	node.scale = Vector3(0.2, 0.01, 1.0)
	_tween_on(node).tween_property(node, "scale", Vector3.ONE, 0.6).set_trans(Tween.TRANS_ELASTIC) \
		.set_ease(Tween.EASE_OUT)


# --- Раунд и планирование ------------------------------------------------------------------

func _anim_round_banner(event: Dictionary, duration: float) -> void:
	var round_number := int(event["round"])
	var subtitle := ""
	if round_number == Hud.ROUNDS:
		subtitle = _text("ui.last_round")
	hud.banner(Texts.fmt("ui.round", {"round": round_number, "max": Hud.ROUNDS}), subtitle,
		maxf(duration, 1.2))


## Жетон вылетает из лотка игрока (своя полоса планирования, у соперника — его кнопка)
## и ложится лицом вниз на верх стопки системы.
func _anim_token_fly_in(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var system := int(event["system"])
	var node := map.system_node(system)
	if node == null:
		return
	var land := node.global_position + Vector3(0, Tokens.ORDER_BASE + Tokens.ORDER_STEP * _stack_size(system), 0)
	var camera := map.rig.camera
	var depth := camera.global_position.distance_to(land) * 0.45
	var start := _world_at(hud.tray_point(seat), depth)
	var token := _token_mesh(seat)
	token.position = start
	_fx.add_child(token)
	var control := start.lerp(land, 0.5) + Vector3(0, FLY_ARC, 0)
	var tween := _tween_on(token)
	tween.tween_method(func(t: float) -> void:
		if not is_instance_valid(token):
			return
		token.position = _quadratic(start, control, land, t)
		token.rotation.x = (1.0 - t) * TAU
		token.scale = Vector3.ONE * lerpf(1.4, 1.0, t), 0.0, 1.0, duration * 0.8) \
		.set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
	# Лёг: короткая осадка, и стопка становится на жетон выше.
	tween.tween_property(token, "scale", Vector3(1.12, 0.7, 1.12), duration * 0.08)
	tween.tween_property(token, "scale", Vector3.ONE, duration * 0.12)
	tween.tween_callback(func() -> void: _ring(Vector3(land.x, 0.05, land.z), _color(seat).lightened(0.3), 1.6, 0.35))
	_until_view.append(token)


## Раскрытие: верхний жетон подпрыгивает и переворачивается вокруг оси Z (как жетон
## в руке: верх рисунка остаётся в −Z). Если у художника есть модель
## лица приказа (`tokens/order_<kind>`), жетон ложится лицом вверх; иначе делает полный
## оборот (вид приказа подписан на самом жетоне).
func _anim_token_flip(event: Dictionary, duration: float) -> void:
	var token := _top_token(int(event["system"]))
	if token == null:
		return
	var rest := token.position
	_final(token, "position", rest)
	_final(token, "rotation", Vector3.ZERO)
	var face := Tokens.order_face(String(event.get("kind", "")), _color(int(event["seat"])))
	if face != null:
		# Лицо вверх ногами на месте рубашки: после поворота на пол-оборота оно сверху,
		# а рубашка со знаком к этому моменту прячется.
		var holder := Node3D.new()
		holder.name = "FaceModel"
		holder.rotation.z = PI
		holder.position.y = Tokens.ORDER_THICKNESS
		holder.visible = false
		holder.add_child(face)
		token.add_child(holder)
	var tween := _tween_on(token)
	tween.tween_property(token, "position:y", rest.y + 0.9, duration * 0.3).set_trans(Tween.TRANS_QUAD) \
		.set_ease(Tween.EASE_OUT)
	tween.parallel().tween_property(token, "rotation:z", PI, duration * 0.45)
	if face != null:
		tween.parallel().tween_callback(func() -> void:
			if not is_instance_valid(token):
				return
			for child in token.get_children():
				if child is Node3D and child.name in [&"Body", &"Mark"]:
					(child as Node3D).visible = false
			(token.get_node("FaceModel") as Node3D).visible = true).set_delay(duration * 0.22)
	if face == null:
		tween.tween_property(token, "rotation:z", TAU, duration * 0.25)
	tween.parallel().tween_property(token, "position:y", rest.y + (Tokens.ORDER_THICKNESS if face != null else 0.0),
		duration * 0.25).set_trans(Tween.TRANS_BOUNCE).set_ease(Tween.EASE_OUT)


## Жетон уходит на колоду событий: с карты в интерфейс, к строке приказов игрока.
func _anim_token_to_deck(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var from: Variant = null
	if event.has("system"):
		var token := _top_token(int(event["system"]))
		if token != null:
			from = _screen(token.global_position)
			token.visible = false
	if from == null:
		from = hud.fly_target("orders", seat) + Vector2(0, -60)
	hud.fly_chip(from, hud.fly_target("orders", seat), "◇ " + _text("order." + String(event["kind"])),
		_color(seat), duration, _faction(seat))


## Исполненный приказ уходит из стопки: в запас (тает) или на колоду событий.
func _anim_token_resolve(event: Dictionary, duration: float) -> void:
	if bool(event.get("to_event_deck", false)):
		_anim_token_to_deck(event, duration)
		return
	var token := _top_token(int(event["system"]))
	if token == null:
		return
	var tween := _tween_on(token)
	_final(token, "scale", token.scale)
	tween.tween_property(token, "scale", Vector3.ONE * 0.05, maxf(duration, 0.25)).set_trans(Tween.TRANS_BACK) \
		.set_ease(Tween.EASE_IN)


# --- Операции ------------------------------------------------------------------------------

## Перемещение по пути из события. Корабль скользит дугой; наземный отряд взлетает
## с мира, проходит через промежуточные области (пустоты со своими кораблями, свои миры)
## и опускается к миру назначения; на место на поверхности его ставит вид партии.
func _anim_move_path(event: Dictionary, duration: float) -> void:
	var unit := int(event["unit"])
	if map.staged_units.has(unit):
		return
	var node := map.unit_node(unit)
	if node == null:
		return
	var from := int(event["from"])
	var to := int(event["to"])
	var points: Array = [node.global_position]
	var ground := map.is_world(to)
	if ground:
		points.append(_above_world(from, 1.6))
		for area in event.get("via", []):
			points.append(_above_world(int(area), 1.2) if map.is_world(int(area))
				else map.area_center(int(area)) + Vector3(0, 1.4, 0))
		points.append(_above_world(to, 1.4))
		points.append(_above_world(to, 0.3))
	else:
		var end := map.area_center(to) + Vector3(0, 1.0, 0)
		points.append(node.global_position.lerp(end, 0.5) + Vector3(0, 1.6, 0))
		points.append(end)
	_glide(node, points, duration, not ground)


func _above_world(area: int, lift: float) -> Vector3:
	if not map.is_world(area):
		return map.area_center(area) + Vector3(0, 1.2, 0)
	var world := map.world_node(area)
	var centre := world.global_position if world != null else map.area_center(area)
	return centre + Vector3(0, map.world_radius(area) + lift, 0)


func _glide(node: Node3D, points: Array, duration: float, trail: bool) -> void:
	node.remove_meta("surface")
	node.remove_meta("hover_base")
	var serial := _hold(node)
	var basis := node.transform.basis
	var tween := _tween_on(node)
	var last := [0.0]
	tween.tween_method(func(t: float) -> void:
		if not is_instance_valid(node):
			return
		var point := path_point(points, t)
		node.transform = Transform3D(basis, point)
		if trail and t - last[0] > 0.08 and not Presentation.is_low():
			last[0] = t
			_spark(point, Color(0.6, 0.85, 1.0))
		, 0.0, 1.0, duration).set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
	tween.tween_callback(func() -> void: _release(node, serial))


## Искра следа двигателя: маленький светящийся шарик, который гаснет.
func _spark(point: Vector3, color: Color) -> void:
	var ball := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = 0.12
	sphere.height = 0.24
	sphere.radial_segments = 8
	sphere.rings = 4
	ball.mesh = sphere
	var material := glow_material(Color(color, 0.8), 3.0)
	ball.material_override = material
	ball.position = point
	ball.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_fx.add_child(ball)
	var tween := _tween()
	tween.tween_property(ball, "scale", Vector3.ONE * 0.1, 0.5)
	tween.parallel().tween_property(material, "albedo_color:a", 0.0, 0.5)
	tween.tween_callback(ball.queue_free)


## Отступление и отход: отряды уходят дугой в область назначения.
func _anim_retreat(event: Dictionary, duration: float) -> void:
	var to := int(event["to"])
	var index := 0
	for unit in event.get("units", []):
		var id := int(unit)
		var node := map.unit_node(id)
		if node == null or map.staged_units.has(id) or not node.visible:
			continue
		var end := _above_world(to, 0.4) if map.is_world(to) else map.area_center(to) + Vector3(0, 1.0, 0)
		end += Vector3((index % 3 - 1) * 0.5, 0, 0)
		var start := node.global_position
		_glide(node, [start, start.lerp(end, 0.5) + Vector3(0, 2.0, 0), end], duration, false)
		index += 1


## Покупка: отряд проявляется у фабрики — вспышка, и фигура вырастает из точки.
func _anim_materialise(event: Dictionary, duration: float) -> void:
	var area := int(event["area"])
	var point := _above_world(area, 0.2) if map.is_world(area) else map.area_center(area) + Vector3(0, 1.0, 0)
	_burst(point, _color(int(event["seat"])).lightened(0.5), 1.6, duration)
	_ring(point - Vector3(0, 0.2, 0), _color(int(event["seat"])).lightened(0.4), 2.0, duration)
	_after.append({"kind": "grow", "unit": int(event["unit"])})


func _appear_grow(item: Dictionary) -> void:
	var node := map.unit_node(int(item["unit"]))
	if node == null:
		return
	var serial := _hold(node)
	var tween := _tween_on(node)
	tween.tween_method(func(t: float) -> void:
		if not is_instance_valid(node):
			return
		var rest := map.rest_transform(node)
		node.transform = Transform3D(rest.basis.scaled(Vector3.ONE * maxf(t, 0.02)), rest.origin),
		0.0, 1.0, 0.4).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	tween.tween_callback(func() -> void:
		_release(node, serial)
		if is_instance_valid(node):
			node.transform = map.rest_transform(node))


## Постройка: строительный свет на мире, затем постройка вырастает из поверхности.
func _anim_rise(event: Dictionary, duration: float) -> void:
	var area := int(event["area"])
	var point := _above_world(area, 0.0)
	_ring(point, _color(int(event["seat"])).lightened(0.4), 1.8, duration, 0.0)
	_ring(point, Color(1.0, 0.85, 0.5), 1.2, duration, duration * 0.3)
	_after.append({"kind": "rise", "structure": int(event["structure"])})


func _anim_rise_area(event: Dictionary, duration: float) -> void:
	var area := int(event["area"])
	_ring(_above_world(area, 0.0), Color(1.0, 0.85, 0.5), 1.6, duration)
	for structure: Dictionary in client.view.get("structures", []):
		if int(structure["area"]) == area:
			_after.append({"kind": "rise", "structure": int(structure["id"])})


func _appear_rise(item: Dictionary) -> void:
	var node := map.structure_node(int(item["structure"]))
	if node == null:
		return
	var serial := _hold(node)
	var tween := _tween_on(node)
	tween.tween_method(func(t: float) -> void:
		if not is_instance_valid(node):
			return
		var rest := map.rest_transform(node)
		var grow := Vector3(maxf(t, 0.3), maxf(t, 0.02), maxf(t, 0.3))
		node.transform = Transform3D(rest.basis * Basis.from_scale(grow), rest.origin),
		0.0, 1.0, 0.6).set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	tween.tween_callback(func() -> void:
		_release(node, serial)
		if is_instance_valid(node):
			node.transform = map.rest_transform(node))


## Уничтожение: вспышка, осколки, фигура сжимается и пропадает. Если у модели отряда
## есть своя анимация `death`, играет она вместо сжатия; фигуру убирает вид партии.
func _anim_destroy(event: Dictionary, duration: float) -> void:
	var node: Node3D
	var seat := int(event.get("owner", -1))
	if event.has("unit"):
		node = map.unit_node(int(event["unit"]))
	elif event.has("structure"):
		node = map.structure_node(int(event["structure"]))
	if node == null or not node.visible:
		return
	var point := node.global_position + Vector3(0, 0.3, 0)
	_burst(point, Color(1.0, 0.6, 0.25), 2.2, duration)
	_debris(point, _color(seat), 8, duration * 1.2)
	var serial := _hold(node)
	var model := node.get_node_or_null("Model")
	if event.has("unit") and model != null and Models.play_once(model, "death"):
		var clip := Models.animation_length(model, "death")
		_tween_on(node).tween_callback(func() -> void: _release(node, serial)) \
			.set_delay(minf(clip, duration * 0.8))
		return
	var start := node.transform
	var tween := _tween_on(node)
	tween.tween_method(func(t: float) -> void:
		if is_instance_valid(node):
			node.transform = Transform3D(start.basis.scaled(Vector3.ONE * maxf(1.0 - t, 0.03)), start.origin),
		0.0, 1.0, duration * 0.7).set_ease(Tween.EASE_IN)
	tween.tween_callback(func() -> void: _release(node, serial))


## Захват постройки: кольцо цвета нового владельца; перекрашивает её вид партии.
func _anim_capture(event: Dictionary, duration: float) -> void:
	var node := map.structure_node(int(event["structure"]))
	var point := node.global_position if node != null else map.area_center(int(event["area"]))
	_ring(point, _color(int(event["to"])).lightened(0.4), 2.0, duration)
	_ring(point, _color(int(event["to"])).lightened(0.6), 1.2, duration, duration * 0.25)


## Господство: жетон ресурса летит с системы приказа в панель игрока.
func _anim_asset_fly(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var active: Variant = client.shown_view.get("active_order")
	var point := map.system_center(int(active["system"])) if active is Dictionary else Vector3.ZERO
	var from: Variant = _screen(point + Vector3(0, 1.5, 0))
	if from == null:
		return
	var kind := String(event["kind"])
	hud.fly_chip(from, hud.fly_target(kind, seat), "+" + _text("asset." + kind), _color(seat), duration * 1.6,
		_faction(seat))


## Улучшение куплено: карта показывается и уходит в колоду боя или к приказам.
func _anim_upgrade_card(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var title := ""
	var target := "upgrades"
	if event.has("card"):
		title = _text("combat_card." + String(event["card"]))
		target = "decks"
	else:
		title = _text("order_upgrade." + String(event["upgrade"]))
	hud.show_card(title, "", _color(seat), maxf(duration, 0.9), hud.fly_target(target, seat))


func _anim_scheme_card(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var card := String(event["card"])
	var to := hud.fly_target("scheme", seat) if event["event"] == "scheme_entered" \
		else Vector2(hud.get_viewport().get_visible_rect().size.x / 2.0, -40.0)
	hud.show_card(_text("event." + card), "", Color(0.75, 0.55, 1.0), maxf(duration, 0.9), to)


# --- Обновление ----------------------------------------------------------------------------

## Доход: у своих миров с доходом всплывает «+N», счётчик снабжения растёт.
func _anim_income(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var gained := int(event.get("gained", 0))
	if gained <= 0:
		return
	var defs := {}
	for area: Dictionary in map.view["board"]["areas"]:
		defs[int(area["id"])] = area["def"]
	var delay := 0.0
	var color := _color(seat).lightened(0.5)
	for info: Dictionary in map.view.get("areas", []):
		var owners: Array = info["owners"]
		var id := int(info["area"])
		var materiel := int(defs.get(id, {}).get("materiel", 0))
		if owners.size() != 1 or int(owners[0]) != seat or materiel <= 0:
			continue
		var point := map.area_center(id)
		var tween := _tween()
		tween.tween_interval(delay)
		tween.tween_callback(func() -> void: map.float_text(point, "+%d" % materiel, color, 1.0))
		delay += minf(0.08, duration / 8.0)
	if seat == _human():
		var player: Dictionary = client.shown_view["players"][seat]
		var before := int(player["materiel"])
		hud.tick_stat("materiel", before, before + gained, maxf(duration, 0.5))
	else:
		var from := hud.seat_point(seat) + Vector2(0, 50)
		hud.fly_chip(from, hud.seat_point(seat), "+%d" % gained, _color(seat), maxf(duration, 0.5))


## Цель собрана: знак цели слетает с мира к игроку.
func _anim_objective_fly(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var area := int(event["area"])
	var node := map.area_node(area)
	var marker := node.get_node_or_null("Objective") as Node3D if node != null else null
	var point := marker.global_position if marker != null else map.area_center(area)
	var from: Variant = _screen(point)
	if from == null:
		return
	if marker != null:
		_final(marker, "scale", marker.scale)
		_tween_on(marker).tween_property(marker, "scale", Vector3.ONE * 0.01, duration * 0.3)
	_ring(point, Color(1.0, 0.9, 0.5), 1.6, duration * 0.6)
	hud.fly_chip(from, hud.fly_target("objectives", seat), "★ " + _text("ui.cue_objective"),
		Color(1.0, 0.85, 0.4), duration * 1.4, _faction(seat))


## Восстановление: зелёные кольца у поднявшихся отрядов.
func _anim_rally(event: Dictionary, duration: float) -> void:
	for unit in event.get("units", []):
		var node := map.unit_node(int(unit))
		if node != null and node.visible:
			_ring(node.global_position, Color(0.5, 1.0, 0.6), 1.0, duration)


## Взятые карты событий: рубашки слетают с колоды к игроку.
func _anim_event_draw(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var screen := hud.get_viewport().get_visible_rect().size
	var from := Vector2(screen.x / 2.0, 90.0)
	for index in int(event.get("count", 1)):
		var tween := _tween()
		tween.tween_interval(index * duration * 0.15)
		tween.tween_callback(func() -> void:
			hud.fly_chip(from, hud.fly_target("orders", seat), "▮", Color(0.6, 0.5, 0.9), duration * 0.8))


## Раскрытая карта события крупно, затем уходит к игроку.
func _anim_event_card(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var card := String(event["card"])
	hud.show_card(_text("event." + card), "", Color(0.75, 0.55, 1.0), maxf(duration, 1.0), hud.seat_point(seat))


## Шторм скользит вдоль границы на новое место.
func _anim_storm_slide(event: Dictionary, duration: float) -> void:
	var node := _storm_node(event["from"])
	var to: Dictionary = event["to"]
	if node == null:
		return
	var target := map.border_center(to)
	var rotation_y := 90.0 if String(to["line"]) == "vertical" else 0.0
	_final(node, "position", target)
	_final(node, "rotation_degrees:y", rotation_y)
	var tween := _tween_on(node)
	tween.tween_property(node, "position", target, duration).set_trans(Tween.TRANS_SINE) \
		.set_ease(Tween.EASE_IN_OUT)
	tween.parallel().tween_property(node, "rotation_degrees:y", rotation_y, duration)
	_ring(target, Color(0.8, 0.6, 1.0), 3.0, duration, duration * 0.6)


## Знак первого игрока переходит к новому первому.
func _anim_first_player(event: Dictionary, duration: float) -> void:
	var seat := int(event["seat"])
	var old := int(client.shown_view.get("first_player", -1))
	var from := hud.seat_point(old) if old >= 0 else hud.seat_point(seat) + Vector2(0, 60)
	if from == Vector2.ZERO:
		return
	hud.fly_chip(from, hud.seat_point(seat), "★", Color(1.0, 0.85, 0.4), maxf(duration, 0.6))
