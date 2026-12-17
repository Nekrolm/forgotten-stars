extends InteractionMode
## Наступление: перемещение кораблей (`move_ships`), затем наземных отрядов
## (`move_ground_units`), затем орбитальный удар (`orbital_strike`).
##
## Ядро спрашивает по одному перемещению за раз. Игрок выбирает щелчком один или несколько
## отрядов (щелчок по области выбирает все подвижные отряды в ней), подсвечиваются области,
## куда их можно перевести; область, которая станет спорной, отмечена красным, а наведение
## на область показывает стрелки пути. Щелчок по области переводит выбранные отряды: режим
## отвечает ядру по одному перемещению, пока они допустимы. Перемещения сразу видны
## на карте; до конца шагов приказа их можно отменить кнопкой «Начать заново» (ядро
## возвращает партию к началу приказа).
##
## Орбитальный удар: пустота, откуда бьют корабли, затем вражеский мир; кнопка «Без удара».

var _selected: Array[int] = []
var _source := -1


func mode_name() -> String:
	return "advance"


func reset() -> void:
	_selected.clear()
	_source = -1


func _kind() -> String:
	return String(request.get("decision", ""))


func show() -> void:
	open_bar()
	add_upgrade_chips("advance")
	ctx.map.ensure_visible(ctx.map.system_center(int(request["system"])))
	if _kind() == "orbital_strike":
		_show_strike()
		return
	var movable := _movable()
	_selected.assign(_selected.filter(func(unit: int) -> bool: return movable.has(unit)))
	var done := command_index("done")
	if done >= 0:
		if _kind() == "move_ships":
			add_option_action(done, tr("ui.ships_done"), tr("ui.ships_done_tip"))
		else:
			add_option_action(done, tr("ui.finish_move"), tr("ui.finish_move_tip"))
	add_undo_action()
	add_restart_action()
	_refresh()


# --- Перемещение ---------------------------------------------------------------------------

## Отряды, которые можно переместить сейчас, по порядку вариантов.
func _movable() -> Array[int]:
	var result: Array[int] = []
	for option: Dictionary in options():
		if option["command"] == "move_unit" and not result.has(int(option["unit"])):
			result.append(int(option["unit"]))
	return result


## Области, куда можно перевести хотя бы один из отрядов.
func _destinations(units: Array[int]) -> Array:
	var result := []
	for option: Dictionary in options():
		if option["command"] == "move_unit" and units.has(int(option["unit"])) \
				and not result.has(int(option["to"])):
			result.append(int(option["to"]))
	return result


func _refresh() -> void:
	if _kind() == "orbital_strike":
		_refresh_strike()
		return
	ctx.map.clear_highlight()
	ctx.map.clear_arrows()
	var movable := _movable()
	var others: Array[int] = []
	others.assign(movable.filter(func(unit: int) -> bool: return not _selected.has(unit)))
	ctx.map.add_highlight({"units": others}, "option")
	ctx.map.add_highlight({"units": _selected}, "selected")
	var destinations := _destinations(_selected)
	ctx.map.add_highlight({"areas": destinations}, "option")
	# Красным — области, которые станут спорными, и уже спорная область этого наступления.
	var danger := destinations.filter(func(area: int) -> bool: return has_foreign(area))
	for area: int in _system_areas():
		if view["areas"][area]["owners"].size() > 1:
			danger.append(area)
	ctx.map.add_highlight({"areas": danger}, "danger")
	if movable.is_empty():
		ctx.bar.set_info("")
	elif _selected.is_empty():
		ctx.bar.set_info(tr("ui.pick_units"))
	else:
		ctx.bar.set_info(Texts.fmt("ui.selected_units", {"count": _selected.size()}))


func _system_areas() -> Array:
	var result := []
	for area: Dictionary in view["board"]["areas"]:
		if int(area["system"]) == int(request["system"]):
			result.append(int(area["id"]))
	return result


## Выбрать отряд или снять выбор.
func toggle_unit(unit: int) -> void:
	if not _movable().has(unit):
		return
	if _selected.has(unit):
		_selected.erase(unit)
	else:
		_selected.append(unit)
	_refresh()


func pick_unit(unit: int) -> void:
	if _kind() == "orbital_strike" or not _movable().has(unit):
		super.pick_unit(unit)
		return
	toggle_unit(unit)


func pick_area(area: int) -> void:
	if _kind() == "orbital_strike":
		_pick_strike_area(area)
		return
	if not _selected.is_empty() and _destinations(_selected).has(area):
		var plan := []
		for unit: int in _selected:
			for option: Dictionary in options():
				if option["command"] == "move_unit" and int(option["unit"]) == unit \
						and int(option["to"]) == area:
					plan.append(option)
					break
		_selected.clear()
		ctx.map.clear_arrows()
		submit_plan(plan)
		return
	# Щелчок по области с подвижными отрядами выбирает их все (или снимает выбор).
	var here: Array[int] = []
	here.assign(_movable().filter(func(unit: int) -> bool: return unit_area(unit) == area))
	if here.is_empty():
		return
	var all_selected := here.all(func(unit: int) -> bool: return _selected.has(unit))
	for unit: int in here:
		if all_selected:
			_selected.erase(unit)
		elif not _selected.has(unit):
			_selected.append(unit)
	_refresh()


func cancel() -> bool:
	if _kind() == "orbital_strike":
		if _source < 0 or _sources().size() == 1:
			return false
		_source = -1
		_refresh()
		return true
	if _selected.is_empty():
		return false
	_selected.clear()
	_refresh()
	return true


## Наведение на область назначения: стрелки от выбранных отрядов и подпись.
func hover_text(target: Dictionary) -> String:
	ctx.map.clear_arrows()
	if _kind() == "orbital_strike" or _selected.is_empty() or target.is_empty():
		return ""
	var area := int(target.get("area", -1))
	if not _destinations(_selected).has(area):
		return ""
	var pairs := []
	var count := 0
	for unit: int in _selected:
		if find_option({"command": "move_unit", "unit": unit, "to": area}) >= 0:
			var node := ctx.map.unit_node(unit)
			if node != null:
				pairs.append([node.position, ctx.map.area_center(area)])
			count += 1
	ctx.map.set_arrows(pairs, SectorMap.STYLE_COLORS["selected"])
	var text := Texts.fmt("ui.move_here", {"count": count, "area": ctx.names.area(area)})
	if has_foreign(area) and view["areas"][area]["owners"].size() < 2:
		text += " · " + tr("ui.becomes_contested")
	return text


func mode_targets() -> Array:
	var result := button_targets()
	if _kind() == "orbital_strike":
		for area: int in _sources():
			result.append({"type": "area", "id": area})
		for area: int in _targets_from(_source):
			result.append({"type": "area", "id": area})
		return result
	for unit: int in _movable():
		result.append({"type": "unit", "id": unit})
	for area: int in _destinations(_selected):
		result.append({"type": "area", "id": area})
	return result


# --- Орбитальный удар ----------------------------------------------------------------------

func _sources() -> Array:
	var result := []
	for option: Dictionary in options():
		if option["command"] == "orbital_strike" and not result.has(int(option["from"])):
			result.append(int(option["from"]))
	return result


func _targets_from(source: int) -> Array:
	var result := []
	for option: Dictionary in options():
		if option["command"] == "orbital_strike" and int(option["from"]) == source:
			result.append(int(option["target"]))
	return result


func _show_strike() -> void:
	var sources := _sources()
	if not sources.has(_source):
		_source = sources[0] if sources.size() == 1 else -1
	var done := command_index("done")
	if done >= 0:
		add_option_action(done, "", tr("ui.no_strike_tip"))
	_refresh_strike()


func _refresh_strike() -> void:
	ctx.map.clear_highlight()
	ctx.map.add_highlight({"areas": _sources()}, "source")
	if _source >= 0:
		ctx.map.add_highlight({"areas": [_source]}, "selected")
		ctx.map.add_highlight({"areas": _targets_from(_source)}, "danger")
		ctx.bar.set_info(tr("ui.pick_strike_target"))
	else:
		ctx.bar.set_info(tr("ui.pick_strike_source"))


func _pick_strike_area(area: int) -> void:
	if _source >= 0 and _targets_from(_source).has(area):
		submit(find_option({"command": "orbital_strike", "from": _source, "target": area}))
		return
	if _sources().has(area):
		_source = area
		_refresh_strike()
		return
	# Цель, до которой можно ударить только из одной пустоты: сразу удар.
	var from := []
	for source: int in _sources():
		if _targets_from(source).has(area):
			from.append(source)
	if from.size() == 1:
		submit(find_option({"command": "orbital_strike", "from": from[0], "target": area}))
