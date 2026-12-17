extends InteractionMode
## Выбор приказа в операциях (`reveal_order`) и решение по раскрытому приказу
## (`execute_or_defer`).
##
## Свои верхние приказы подсвечены кольцом вокруг стопки и показаны лицом; щелчок по стопке
## или по системе раскрывает приказ, после чего камера подлетает к системе (см.
## [EventCues]). Затем две кнопки: исполнить или положить жетон на колоду событий.


func mode_name() -> String:
	return "order"


func show() -> void:
	match String(request["decision"]):
		"reveal_order":
			_show_reveal()
		"execute_or_defer":
			_show_execute()


func _systems() -> Array:
	var result := []
	for option: Dictionary in options():
		if option.has("system"):
			result.append(int(option["system"]))
	return result


func _show_reveal() -> void:
	open_bar()
	ctx.bar.set_info(tr("ui.pick_stack"))
	var systems := _systems()
	ctx.map.show_faces(systems)
	ctx.map.highlight({"stacks": systems})
	# Замысел вместо раскрытия приказа: карточка замысла и кнопка рядом.
	for index in options().size():
		var option: Dictionary = options()[index]
		if String(option.get("command", "")) == "use_scheme":
			var card := String(option["card"])
			ctx.bar.add_chip(SchemeChip.make(card, ctx.names, true))
			add_option_action(index, Texts.fmt("ui.scheme_instead", {"card": ctx.names.event_card(card)}),
				tr("ui.scheme_instead_tip"))


func _show_execute() -> void:
	open_bar()
	add_upgrade_chips(String(request["kind"]))
	var system := int(request["system"])
	ctx.map.show_faces([])
	ctx.map.highlight({"systems": [system]}, "source")
	ctx.map.ensure_visible(ctx.map.system_center(system))
	for index in options().size():
		match String(options()[index]["command"]):
			"execute":
				add_option_action(index, Texts.fmt("ui.execute_order",
					{"order": ctx.names.order(String(request["kind"]))}), tr("order_text." + String(request["kind"])))
			"defer":
				add_option_action(index, tr("ui.defer_order"), tr("ui.defer_tip"))
			_:
				add_option_action(index)


func pick_area(area: int) -> void:
	pick_stack(area_system(area))


func pick_stack(system: int) -> void:
	if String(request["decision"]) != "reveal_order":
		return
	for index in options().size():
		if int(options()[index].get("system", -1)) == system:
			submit(index)
			return


func hover_text(target: Dictionary) -> String:
	if String(request.get("decision", "")) != "reveal_order" or target.is_empty():
		return ""
	var system := int(target["id"]) if target["type"] == "stack" else area_system(int(target.get("area", -1)))
	for option: Dictionary in options():
		if int(option.get("system", -1)) == system:
			return ctx.labels.option_label(option, request, view)
	return ""


func mode_targets() -> Array:
	if String(request["decision"]) == "reveal_order":
		var result := button_targets()
		for system: int in _systems():
			result.append({"type": "stack", "id": system})
		return result
	return button_targets()
