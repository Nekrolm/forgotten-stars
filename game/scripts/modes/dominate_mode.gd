extends InteractionMode
## Господство: жетон за мир со значком «на выбор» (`choose_asset`) и способность фракции
## (`faction_ability`).
##
## Ресурсы со своих миров ядро выдаёт само; карта показывает их всплывающей надписью над
## системой (см. [EventCues]), а полоса — текущие жетоны. Для жетона на выбор подсвечен
## мир и есть кнопка на каждый вид из вариантов. Способность: подсвечены отряды, к которым
## её можно применить; щелчок по отряду выбирает его и показывает кнопки замены (замену
## применяет только кнопка: она стоит снабжения), а для переброски и переноса подсвечивает
## миры, куда отряд можно перевести. Для сборки на месте подсвечены миры, где можно купить
## отряд; щелчок по миру показывает кнопки покупки (покупка стоит снабжения).

var _unit := -1
var _area := -1


func mode_name() -> String:
	return "dominate"


func reset() -> void:
	_unit = -1
	_area = -1


func show() -> void:
	var player := own_player()
	var assets: Dictionary = player["assets"]
	var counters := [
		["materiel", int(player["materiel"]), tr("ui.materiel")],
		["forge", int(assets["forge"]), tr("asset.forge")],
		["cache", int(assets["cache"]), tr("asset.cache")],
		["reinforcement", int(assets["reinforcement"]), tr("asset.reinforcement")],
	]
	if String(request["decision"]) == "choose_asset":
		open_bar()
		ctx.bar.add_counters(counters)
		var world := int(request["world"])
		ctx.map.highlight({"areas": [world]}, "selected")
		ctx.map.ensure_visible(ctx.map.area_center(world))
		for index in options().size():
			var option: Dictionary = options()[index]
			var kind := String(option.get("kind", ""))
			var button := Button.new()
			button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			button.text = ctx.labels.option_label(option, request, view)
			button.custom_minimum_size = Vector2(140, 40)
			button.tooltip_text = tr("asset_text." + kind) if not kind.is_empty() else ""
			button.pressed.connect(func() -> void: submit(index))
			ctx.bar.content().add_child(button)
		return
	var faction := String(player["faction"])
	open_bar(tr("ability." + faction))
	add_upgrade_chips("dominate")
	ctx.bar.add_counters(counters)
	ctx.map.ensure_visible(ctx.map.system_center(int(request["system"])))
	var done := command_index("done")
	if done >= 0:
		add_option_action(done, tr("command.decline"), "")
	if not _units().has(_unit):
		_unit = -1
	if not _buy_areas().has(_area):
		_area = -1
	_refresh()


## Отряды, к которым можно применить способность. У покупки в поле `unit` вид, а не отряд.
func _units() -> Array:
	var result := []
	for option: Dictionary in options():
		if _on_unit(option) and not result.has(int(option["unit"])):
			result.append(int(option["unit"]))
	return result


func _on_unit(option: Dictionary) -> bool:
	return String(option.get("command", "")) in ["move_unit", "replace_unit"]


func _unit_options(unit: int) -> Array:
	return options().filter(func(option: Dictionary) -> bool:
		return _on_unit(option) and int(option["unit"]) == unit)


## Миры, где способность покупает отряд.
func _buy_areas() -> Array:
	var result := []
	for option: Dictionary in options():
		if String(option.get("command", "")) == "buy_unit" and not result.has(int(option["area"])):
			result.append(int(option["area"]))
	return result


func _refresh() -> void:
	ctx.map.clear_highlight()
	ctx.bar.clear_content()
	var others := _units().filter(func(unit: int) -> bool: return unit != _unit)
	ctx.map.add_highlight({"units": others}, "option")
	var buy_areas := _buy_areas()
	if not buy_areas.is_empty():
		ctx.map.add_highlight({"areas": buy_areas.filter(func(a: int) -> bool: return a != _area)}, "option")
		if _area < 0:
			ctx.bar.set_title(tr("ability." + String(own_player()["faction"])) + ": " + tr("ui.pick_world"))
			return
		ctx.map.add_highlight({"areas": [_area]}, "selected")
		for index in options().size():
			var option: Dictionary = options()[index]
			if String(option.get("command", "")) != "buy_unit" or int(option["area"]) != _area:
				continue
			var button := Button.new()
			button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			button.text = ctx.labels.option_label(option, request, view)
			button.custom_minimum_size = Vector2(160, 40)
			button.pressed.connect(func() -> void: submit(index))
			ctx.bar.content().add_child(button)
		ctx.bar.set_title(tr("ability." + String(own_player()["faction"])) + ": " + ctx.names.area(_area))
		return
	if _unit < 0:
		ctx.bar.set_title(tr("ability." + String(own_player()["faction"])) + ": " + tr("ui.pick_unit"))
		return
	ctx.map.add_highlight({"units": [_unit]}, "selected")
	var areas := []
	for option: Dictionary in _unit_options(_unit):
		match String(option["command"]):
			"move_unit":
				areas.append(int(option["to"]))
			"replace_unit":
				var index := find_option(option)
				var button := Button.new()
				button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
				button.text = ctx.labels.option_label(option, request, view)
				button.custom_minimum_size = Vector2(160, 40)
				button.pressed.connect(func() -> void: submit(index))
				ctx.bar.content().add_child(button)
	ctx.map.add_highlight({"areas": areas}, "option")
	ctx.bar.set_title(tr("ability." + String(own_player()["faction"])) + ": " + ctx.names.unit(_unit, true))


func pick_unit(unit: int) -> void:
	if String(request["decision"]) != "faction_ability" or not _units().has(unit):
		super.pick_unit(unit)
		return
	# Замена стоит снабжения: даже единственная применяется только кнопкой полосы.
	_unit = unit
	_refresh()


func pick_area(area: int) -> void:
	if String(request["decision"]) == "choose_asset":
		return
	if _buy_areas().has(area):
		# Покупка стоит снабжения: даже единственная применяется только кнопкой полосы.
		_area = area
		_refresh()
		return
	if _unit >= 0:
		for option: Dictionary in _unit_options(_unit):
			if option["command"] == "move_unit" and int(option["to"]) == area:
				submit(find_option(option))
				return
	# Щелчок по области с подходящим отрядом выбирает первый из них.
	for unit: int in _units():
		if unit_area(unit) == area and unit != _unit:
			pick_unit(unit)
			return


func cancel() -> bool:
	if _unit < 0 and _area < 0:
		return false
	_unit = -1
	_area = -1
	_refresh()
	return true


func mode_targets() -> Array:
	var result := button_targets()
	if String(request["decision"]) == "faction_ability":
		for unit: int in _units():
			result.append({"type": "unit", "id": unit})
		if _unit >= 0:
			for option: Dictionary in _unit_options(_unit):
				if option["command"] == "move_unit":
					result.append({"type": "area", "id": int(option["to"])})
		for area: int in _buy_areas():
			if area != _area:
				result.append({"type": "area", "id": area})
	return result
