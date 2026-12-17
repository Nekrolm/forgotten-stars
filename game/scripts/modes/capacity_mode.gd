extends InteractionMode
## Проверка вместимости (`destroy_excess`): область сверх вместимости отмечена красным,
## отряды, которые можно убрать, подсвечены; щелчок по отряду убирает его. Ядро спрашивает
## по одному отряду, пока лишние не кончатся.


func mode_name() -> String:
	return "capacity"


func _units() -> Array:
	var result := []
	for option: Dictionary in options():
		if option.has("unit"):
			result.append(int(option["unit"]))
	return result


func show() -> void:
	open_bar()
	ctx.bar.set_info(tr("ui.pick_unit_to_destroy"))
	var area := int(request["area"])
	ctx.map.ensure_visible(ctx.map.area_center(area))
	ctx.map.highlight({"areas": [area]}, "danger")
	ctx.map.add_highlight({"units": _units()}, "option")


func pick_unit(unit: int) -> void:
	for option: Dictionary in options():
		if int(option.get("unit", -1)) == unit:
			submit(find_option(option))
			return


func pick_area(area: int) -> void:
	# Если все варианты — отряды одного вида и состояния, любой из них подходит.
	if area == int(request["area"]) and _units().size() == 1:
		pick_unit(_units()[0])


func hover_text(target: Dictionary) -> String:
	if target.get("type") == "unit" and _units().has(int(target["id"])):
		return Texts.fmt("ui.destroy_this", {"unit": ctx.names.unit(int(target["id"]))})
	return ""


func mode_targets() -> Array:
	var result := []
	for unit: int in _units():
		result.append({"type": "unit", "id": unit})
	return result
