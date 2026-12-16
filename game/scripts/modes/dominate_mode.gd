extends InteractionMode
## Господство: жетон за мир со значком «на выбор» (`choose_asset`) и способность фракции
## (`faction_ability`).
##
## Ресурсы со своих миров ядро выдаёт само; карта показывает их всплывающей надписью над
## системой (см. [EventCues]), а полоса — текущие жетоны. Для жетона на выбор подсвечен
## мир и есть кнопка на каждый вид из вариантов. Способность: подсвечены отряды, к которым
## её можно применить; щелчок по отряду применяет замену (или показывает виды на выбор),
## а для переброски подсвечивает миры, куда отряд можно перевести.

var _unit := -1


func mode_name() -> String:
	return "dominate"


func reset() -> void:
	_unit = -1


func show() -> void:
	var player := own_player()
	var assets: Dictionary = player["assets"]
	var info := Texts.fmt("ui.assets_info", {
		"forge": int(assets["forge"]),
		"cache": int(assets["cache"]),
		"reinforcement": int(assets["reinforcement"]),
		"materiel": int(player["materiel"]),
	})
	if String(request["decision"]) == "choose_asset":
		open_bar()
		ctx.bar.set_info(info)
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
	ctx.bar.set_info(info)
	ctx.map.ensure_visible(ctx.map.system_center(int(request["system"])))
	var done := command_index("done")
	if done >= 0:
		add_option_action(done, tr("command.decline"), "")
	if not _units().has(_unit):
		_unit = -1
	_refresh()


## Отряды, к которым можно применить способность.
func _units() -> Array:
	var result := []
	for option: Dictionary in options():
		if option.has("unit") and not result.has(int(option["unit"])):
			result.append(int(option["unit"]))
	return result


func _unit_options(unit: int) -> Array:
	return options().filter(func(option: Dictionary) -> bool:
		return option.has("unit") and int(option["unit"]) == unit)


func _refresh() -> void:
	ctx.map.clear_highlight()
	ctx.bar.clear_content()
	var others := _units().filter(func(unit: int) -> bool: return unit != _unit)
	ctx.map.add_highlight({"units": others}, "option")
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
	var choices := _unit_options(unit)
	# Единственная замена применяется сразу.
	if choices.size() == 1 and String(choices[0]["command"]) == "replace_unit":
		submit(find_option(choices[0]))
		return
	_unit = unit
	_refresh()


func pick_area(area: int) -> void:
	if String(request["decision"]) == "choose_asset":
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
	if _unit < 0:
		return false
	_unit = -1
	_refresh()
	return true


func targets() -> Array:
	var result := button_targets()
	if String(request["decision"]) == "faction_ability":
		for unit: int in _units():
			result.append({"type": "unit", "id": unit})
		if _unit >= 0:
			for option: Dictionary in _unit_options(_unit):
				if option["command"] == "move_unit":
					result.append({"type": "area", "id": int(option["to"])})
	return result
