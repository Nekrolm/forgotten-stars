class_name TargetMode
extends InteractionMode
## Общая основа режимов, где вариант ответа указывает на что-то на карте или на постановке
## боя: отряд, жетон подкрепления, постройку, область, систему, кубик. Так устроены
## замыслы, улучшения приказов, выбор соперника и способности боевых карт.
##
## Каждый вариант даёт ключ цели ([method target_key]): `unit:<id>`, `token:<id>`,
## `structure:<id>`, `area:<id>`, `system:<id>`, `die:<грань>` — или пустой ключ, тогда
## вариант показывается кнопкой полосы. Цели подсвечиваются; щелчок по цели отправляет
## её вариант. Если у цели несколько вариантов, под заголовком появляются их кнопки.
## Перемещение отряда идёт в два щелчка: отряд, затем область (второй ключ —
## [method second_key]). Сам режим ничего не решает: цели берутся из вариантов ядра.

## Выбранная цель первого шага (отряд для перемещения или цель с несколькими вариантами).
var _picked := ""


func reset() -> void:
	_picked = ""


## Ключ цели варианта или пустая строка, если вариант — кнопка.
func target_key(option: Dictionary) -> String:
	var target: Variant = option.get("target")
	if target is Dictionary:
		match String(target.get("combatant", "")):
			"unit":
				return "unit:%d" % int(target["unit"])
			"reinforcement":
				return "token:%d" % int(target["token"])
			"bastion":
				return "structure:%d" % int(target["structure"])
	match String(option.get("command", "")):
		"move_unit", "destroy_unit", "retreat_unit":
			return "unit:%d" % int(option["unit"])
		"destroy_structure":
			return "structure:%d" % int(option["structure"])
		"choose_area", "swap_structure", "buy_unit", "place_units", "setup_unit":
			return "area:%d" % int(option["area"])
		"world_bounty":
			return "area:%d" % int(option["world"])
		"choose_system", "shift_order":
			return "system:%d" % int(option["system"])
		"convert_die":
			return "die:" + String(option["from"])
		"spend_die", "reroll_die", "lose_die":
			return "die:" + String(option["face"])
	return ""


## Второй шаг варианта: куда переходит отряд. Пустая строка — второго шага нет.
func second_key(option: Dictionary) -> String:
	if String(option.get("command", "")) == "move_unit":
		return "area:%d" % int(option["to"])
	return ""


## Подпись кнопки варианта. Переопределяется режимом (применить, не сейчас и т. п.).
func button_label(option: Dictionary) -> String:
	return ctx.labels.option_label(option, request, view)


func button_tooltip(option: Dictionary) -> String:
	return ctx.labels.option_tooltip(option)


## Стиль подсветки целей: `option` или `danger` (уничтожить своё).
func target_style() -> String:
	return "option"


## Есть ли у запроса цели на карте или на постановке.
func has_targets() -> bool:
	return options().any(func(option: Dictionary) -> bool: return not target_key(option).is_empty())


## Подсветить цели и добавить кнопки вариантов без цели. Вызывается из `show` режима
## после заголовка и своего содержимого полосы.
func show_targets() -> void:
	var keys := _first_keys()
	if not _picked.is_empty() and not keys.has(_picked):
		_picked = ""
	_open_stage_map(keys)
	_highlight(keys)
	_reveal(keys)
	_add_plain_buttons()
	_add_sub_choice()


func _first_keys() -> Array:
	var keys := []
	for option: Dictionary in options():
		var key := target_key(option)
		if not key.is_empty() and not keys.has(key):
			keys.append(key)
	return keys


func _candidates(key: String) -> Array[int]:
	return option_indices(func(option: Dictionary) -> bool: return target_key(option) == key)


func _seconds(key: String) -> Array:
	var result := []
	for index in _candidates(key):
		var second := second_key(options()[index])
		if not second.is_empty() and not result.has(second):
			result.append(second)
	return result


static func _kind(key: String) -> String:
	return key.get_slice(":", 0)


static func _id(key: String) -> int:
	return int(key.get_slice(":", 1))


## Бой на карте прячет всё, кроме своей области: если цель за её пределами, карта вокруг
## боя открывается.
func _open_stage_map(keys: Array) -> void:
	if not ctx.stage.is_active() or ctx.stage.is_map_open():
		return
	var systems := []
	var hidden := false
	var all_keys := keys.duplicate()
	if not _picked.is_empty():
		all_keys.append_array(_seconds(_picked))
	for key: String in all_keys:
		var area := -1
		match _kind(key):
			"area":
				area = _id(key)
			"unit":
				area = unit_area(_id(key))
		if area >= 0 and not ctx.map.is_area_shown(area):
			hidden = true
			var system := ctx.map.area_system(area)
			if not systems.has(system):
				systems.append(system)
	if hidden:
		var own := ctx.map.area_system(ctx.stage.area)
		if not systems.has(own):
			systems.append(own)
		ctx.stage.open_map(systems)


func _highlight(keys: Array) -> void:
	ctx.map.clear_highlight()
	if ctx.stage.is_active():
		ctx.stage.tray.clear_highlight()
		ctx.stage.clear_token_highlight()
	var refs := {"units": [], "structures": [], "areas": [], "systems": [], "stacks": []}
	var tokens := []
	var faces := []
	var second := _seconds(_picked) if not _picked.is_empty() else []
	for key: String in keys:
		if not second.is_empty() and key != _picked:
			continue
		match _kind(key):
			"unit":
				refs["units"].append(_id(key))
			"structure":
				refs["structures"].append(_id(key))
			"area":
				refs["areas"].append(_id(key))
			"system":
				refs["systems"].append(_id(key))
				refs["stacks"].append(_id(key))
			"token":
				tokens.append(_token_ref(_id(key)))
			"die":
				faces.append(key.get_slice(":", 1))
	var style := target_style()
	if not second.is_empty():
		ctx.map.highlight({"units": [_id(_picked)]}, "selected")
		var areas := []
		for key: String in second:
			areas.append(_id(key))
		ctx.map.add_highlight({"areas": areas}, "option")
		ctx.bar.set_info(tr("ui.pick_area"))
		return
	ctx.map.highlight(refs, style)
	if not _picked.is_empty():
		var picked := {"units": [], "areas": [], "structures": [], "systems": []}
		match _kind(_picked):
			"unit":
				picked["units"].append(_id(_picked))
			"area":
				picked["areas"].append(_id(_picked))
			"structure":
				picked["structures"].append(_id(_picked))
			"system":
				picked["systems"].append(_id(_picked))
		ctx.map.add_highlight(picked, "selected")
	if ctx.stage.is_active():
		ctx.stage.highlight_tokens(tokens.filter(func(t: Array) -> bool: return t[0] >= 0),
			SectorMap.STYLE_COLORS[style])
		if not faces.is_empty():
			var side := _dice_side(faces)
			if side >= 0:
				ctx.stage.tray.highlight(side, faces)


## Вне боя: если ни одной цели не видно, камера переезжает так, чтобы они попали в кадр.
func _reveal(keys: Array) -> void:
	if ctx.stage.is_active():
		return
	var points := []
	for key: String in keys:
		match _kind(key):
			"unit":
				var area := unit_area(_id(key))
				if area >= 0:
					points.append(ctx.map.area_center(area))
			"area":
				points.append(ctx.map.area_center(_id(key)))
			"system":
				points.append(ctx.map.system_center(_id(key)))
	ctx.map.reveal_points(points)


## Жетон подкрепления: `[место, номер]`. Место ищется по жетонам на постановке.
func _token_ref(id: int) -> Array:
	var seat := int(request.get("seat", human()))
	if ctx.stage.token_node(seat, id) != null:
		return [seat, id]
	for other: int in ctx.stage.seats:
		if other >= 0 and ctx.stage.token_node(other, id) != null:
			return [other, id]
	return [-1, id]


## Сторона лотка, на которой есть кубики этих граней: сначала своя.
func _dice_side(faces: Array) -> int:
	var own := ctx.stage.side_of(int(request.get("seat", human())))
	var sides := [own, 1 - own] if own >= 0 else [0, 1]
	for side: int in sides:
		if side < 0:
			continue
		for face: String in ctx.stage.tray.faces(side):
			if faces.has(face):
				return side
	return own


func _add_plain_buttons() -> void:
	var seen := {}
	for index in options().size():
		var option: Dictionary = options()[index]
		if not target_key(option).is_empty():
			continue
		var label := button_label(option)
		if seen.has(label):
			continue
		seen[label] = true
		add_option_action(index, label, button_tooltip(option))


## Кнопки вариантов выбранной цели, если их у неё несколько.
func _add_sub_choice() -> void:
	for child in ctx.bar.content().get_children():
		if child.get_meta("sub_choice", false):
			ctx.bar.content().remove_child(child)
			child.queue_free()
	if _picked.is_empty() or not _seconds(_picked).is_empty():
		return
	var seen := {}
	for index in _candidates(_picked):
		var option: Dictionary = options()[index]
		var label := button_label(option)
		if seen.has(label):
			continue
		seen[label] = true
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.text = label
		button.tooltip_text = button_tooltip(option)
		button.custom_minimum_size = Vector2(120, 36)
		button.set_meta("sub_choice", true)
		button.pressed.connect(func() -> void: submit(index))
		ctx.bar.content().add_child(button)


## Щелчок по цели с этим ключом.
func pick_key(key: String) -> void:
	if not _picked.is_empty() and not _seconds(_picked).is_empty() and _kind(key) == "area":
		for index in _candidates(_picked):
			if second_key(options()[index]) == key:
				_picked = ""
				submit(index)
				return
	var candidates := _candidates(key)
	if candidates.is_empty():
		return
	if candidates.size() == 1 and second_key(options()[candidates[0]]).is_empty():
		_picked = ""
		submit(candidates[0])
		return
	_picked = key
	_refresh_targets()


func _refresh_targets() -> void:
	_highlight(_first_keys())
	_add_sub_choice()
	_open_stage_map(_first_keys())


func pick_unit(unit: int) -> void:
	var key := "unit:%d" % unit
	if not _candidates(key).is_empty():
		pick_key(key)
		return
	super.pick_unit(unit)


func pick_area(area: int) -> void:
	var key := "area:%d" % area
	if not _picked.is_empty() and _seconds(_picked).has(key):
		pick_key(key)
		return
	if not _candidates(key).is_empty():
		pick_key(key)
		return
	var system_key := "system:%d" % area_system(area)
	if not _candidates(system_key).is_empty():
		pick_key(system_key)
		return
	# Щелчок по области с единственным отрядом-целью выбирает этот отряд.
	var units := []
	for key_value: String in _first_keys():
		if _kind(key_value) == "unit" and unit_area(_id(key_value)) == area:
			units.append(key_value)
	if units.size() == 1:
		pick_key(units[0])


func pick_stack(system: int) -> void:
	pick_key("system:%d" % system)


func pick_structure(id: int) -> void:
	pick_key("structure:%d" % id)


func pick_token(_seat: int, id: int) -> void:
	pick_key("token:%d" % id)


func pick_die(target: Dictionary) -> void:
	pick_key("die:" + String(target.get("face", "")))


func cancel() -> bool:
	if _picked.is_empty():
		return false
	_picked = ""
	_refresh_targets()
	if not has_targets():
		return true
	ctx.bar.set_info(tr("ui.pick_target"))
	return true


## Цели для тестов: кнопки и всё, что можно выбрать на карте и на постановке.
func mode_targets() -> Array:
	var result := button_targets()
	var keys := _first_keys()
	if not _picked.is_empty() and not _seconds(_picked).is_empty():
		for key: String in _seconds(_picked):
			result.append({"type": "area", "id": _id(key)})
		return result
	for key: String in keys:
		match _kind(key):
			"unit":
				result.append({"type": "unit", "id": _id(key)})
			"structure":
				result.append({"type": "structure", "id": _id(key)})
			"area":
				result.append({"type": "area", "id": _id(key)})
			"system":
				result.append({"type": "stack", "id": _id(key)})
			"token":
				var ref := _token_ref(_id(key))
				result.append({"type": "token", "seat": ref[0], "id": _id(key)})
			"die":
				result.append({"type": "die", "seat": int(request.get("seat", human())),
					"face": key.get_slice(":", 1), "index": 0, "id": 0})
	return result
