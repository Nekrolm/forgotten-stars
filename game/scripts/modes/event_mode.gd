extends InteractionMode
## Шаг событий в фазе обновления: выбор взятой карты (`choose_event_card`), сдвиг шторма
## (`move_storm`) и способность карты (`resolve_event`).
##
## Карты показаны карточками: название, текст, указатель шторма. Шторм: подсвечены штормы,
## которые можно сдвинуть, и призраки границ, куда они встанут; щелчок по шторму выбирает
## его, щелчок по призраку сдвигает. Способность: подсвечены области из вариантов, щелчок
## по области применяет способность (если вариантов в области несколько — кнопки выбора).

const ARROWS := {
	"north": "↑", "north_east": "↗", "east": "→", "south_east": "↘",
	"south": "↓", "south_west": "↙", "west": "←", "north_west": "↖",
}

var _storm := -1
var _area := -1


func mode_name() -> String:
	return "event"


func reset() -> void:
	_storm = -1
	_area = -1


func show() -> void:
	open_bar()
	match String(request["decision"]):
		"choose_event_card":
			ctx.bar.set_info(tr("ui.pick_card"))
			for index in options().size():
				var card := String(options()[index].get("card", ""))
				ctx.bar.content().add_child(_card(card, func() -> void: submit(index)))
		"move_storm":
			_storm = 0 if _storms().size() == 1 else -1
			_refresh_storms()
		"resolve_event":
			var card := String(request["card"])
			ctx.bar.content().add_child(_card(card))
			# Замысел входит в игру и вытесняет прежний: прежний виден рядом.
			var scheme := String(ctx.event_card(card).get("kind", "")) == "scheme"
			var current: Variant = own_player().get("scheme")
			if scheme and current != null and String(current) != card:
				ctx.bar.add_chip(SchemeChip.make(String(current), ctx.names, true))
				ctx.bar.set_info(Texts.fmt("ui.scheme_replaces", {"card": ctx.names.event_card(String(current))}))
			for index in options().size():
				match String(options()[index]["command"]):
					"execute":
						add_option_action(index, tr("ui.scheme_enter") if scheme else tr("ui.apply_ability"),
							tr("ui.scheme_enter_tip") if scheme else "")
					"done":
						add_option_action(index, tr("command.decline"), "")
			_area = -1
			_refresh_ability()


## Карточка карты события: название, текст, указатель шторма. Если `action` задан,
## под текстом лежит кнопка на всю карточку: щелчок по карте выбирает её.
func _card(card: String, action := Callable()) -> Control:
	var box := PanelContainer.new()
	box.custom_minimum_size = Vector2(220, 0)
	if action.is_valid():
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.pressed.connect(action)
		box.add_child(button)
	var arrows: Array[String] = []
	var names: Array[String] = []
	for direction in ctx.event_card(card).get("storm", []):
		arrows.append(ARROWS.get(String(direction), "?"))
		names.append(tr("direction." + String(direction)))
	box.tooltip_text = Texts.fmt("ui.card_storm_tip", {"directions": ", ".join(names)})
	for child in box.get_children():
		(child as Control).tooltip_text = box.tooltip_text
	var pad := MarginContainer.new()
	pad.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for side in ["left", "right", "top", "bottom"]:
		pad.add_theme_constant_override("margin_" + side, 10)
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_theme_constant_override("separation", 4)
	pad.add_child(column)
	var title := _label(ctx.names.event_card(card), 17, ModeBar.SELECTED_COLOR)
	column.add_child(title)
	var text := _label(tr("event_text." + card), 14, Color(0.85, 0.87, 0.92))
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size = Vector2(200, 0)
	column.add_child(text)
	column.add_child(_label(Texts.fmt("ui.card_storm", {"arrows": " ".join(arrows)}), 14,
		Color(0.75, 0.6, 1.0)))
	box.add_child(pad)
	return box


func _label(text: String, size: int, color: Color) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.text = text
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", color)
	return label


# --- Шторм ---------------------------------------------------------------------------------

func _moves() -> Array:
	return request.get("moves", [])


## Штормы, которые можно сдвинуть, по порядку ходов.
func _storms() -> Array:
	var result := []
	for move: Dictionary in _moves():
		if not result.any(func(storm: Dictionary) -> bool: return same(storm, move["storm"])):
			result.append(move["storm"])
	return result


func _storm_at(index: int) -> Variant:
	var storms := _storms()
	return storms[index] if index >= 0 and index < storms.size() else null


func _refresh_storms() -> void:
	ctx.map.clear_markers()
	var storms := _storms()
	for index in storms.size():
		# Пока шторм не выбран, все кандидаты яркие; после выбора остальные бледнеют,
		# чтобы не путать их с призраками границ.
		if _storm < 0:
			ctx.map.add_border_marker("storm:%d" % index, storms[index], SectorMap.STYLE_COLORS["option"], false)
		elif index == _storm:
			ctx.map.add_border_marker("storm:%d" % index, storms[index], SectorMap.STYLE_COLORS["selected"], false)
		else:
			ctx.map.add_border_marker("storm:%d" % index, storms[index], SectorMap.STYLE_COLORS["source"])
	if _storm < 0:
		ctx.bar.set_info(tr("ui.pick_storm"))
		return
	ctx.bar.set_info(tr("ui.pick_storm_target"))
	var selected: Variant = _storm_at(_storm)
	for index in _moves().size():
		var move: Dictionary = _moves()[index]
		if same(move["storm"], selected):
			ctx.map.add_border_marker("move:%d" % index, move["to"], SectorMap.STYLE_COLORS["option"])


func pick_marker(key: String) -> void:
	var parts := key.split(":")
	if parts.size() != 2:
		return
	var index := int(parts[1])
	match parts[0]:
		"storm":
			_storm = index
			_refresh_storms()
		"move":
			var move: Dictionary = _moves()[index]
			submit(find_option({"command": "move_storm", "storm": move["storm"],
				"direction": move["direction"]}))


# --- Способность ---------------------------------------------------------------------------

func _option_area(option: Dictionary) -> int:
	if option.has("area"):
		return int(option["area"])
	if option.has("world"):
		return int(option["world"])
	if option.has("unit") and typeof(option["unit"]) == TYPE_FLOAT:
		return int(ctx.names.unit_info(int(option["unit"])).get("area", -1))
	return -1


func _ability_areas() -> Array:
	var result := []
	for option: Dictionary in options():
		var area := _option_area(option)
		if area >= 0 and not result.has(area):
			result.append(area)
	return result


func _refresh_ability() -> void:
	ctx.map.clear_highlight()
	var areas := _ability_areas()
	ctx.map.add_highlight({"areas": areas}, "option")
	if _area >= 0:
		ctx.map.add_highlight({"areas": [_area]}, "selected")
	if not areas.is_empty():
		ctx.bar.set_info(tr("ui.pick_area"))
	# Кнопки вариантов выбранной области, если их там несколько.
	for child in ctx.bar.content().get_children():
		if child.get_meta("area_choice", false):
			ctx.bar.content().remove_child(child)
			child.queue_free()
	if _area < 0:
		return
	for index in options().size():
		if _option_area(options()[index]) != _area:
			continue
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.text = ctx.labels.option_label(options()[index], request, view)
		button.custom_minimum_size = Vector2(150, 40)
		button.set_meta("area_choice", true)
		button.pressed.connect(func() -> void: submit(index))
		ctx.bar.content().add_child(button)


func pick_area(area: int) -> void:
	if String(request["decision"]) != "resolve_event":
		return
	var here := option_indices(func(option: Dictionary) -> bool: return _option_area(option) == area)
	if here.size() == 1:
		submit(here[0])
	elif here.size() > 1:
		_area = area
		_refresh_ability()


func cancel() -> bool:
	match String(request.get("decision", "")):
		"move_storm":
			if _storm >= 0 and _storms().size() > 1:
				_storm = -1
				_refresh_storms()
				return true
		"resolve_event":
			if _area >= 0:
				_area = -1
				_refresh_ability()
				return true
	return false


func targets() -> Array:
	var result := button_targets()
	match String(request["decision"]):
		"move_storm":
			for index in _storms().size():
				result.append({"type": "marker", "id": "storm:%d" % index})
			if _storm >= 0:
				for index in _moves().size():
					if same(_moves()[index]["storm"], _storm_at(_storm)):
						result.append({"type": "marker", "id": "move:%d" % index})
		"resolve_event":
			for area: int in _ability_areas():
				result.append({"type": "area", "id": area})
	return result
