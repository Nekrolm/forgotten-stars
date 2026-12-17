extends InteractionMode
## Подготовка поля по полной процедуре: выбор системы с руки (`setup_tile`), клетки
## (`setup_cell`), стороны и поворота (`setup_orientation`), стартовых сил (`setup_forces`),
## жетонов целей (`setup_objective`) и шторма (`setup_storm`).
##
## Рука систем — рисунки обеих сторон с портретами планет и теми же значками, что на
## плашках областей и в легенде ([TileMini]); щелчок выбирает. Клетки, куда можно
## положить систему, — призраки на растущем поле. Сторону и поворот показывает
## предпросмотр системы в выбранной клетке — планеты как на поле и плашки над ними:
## кнопки и клавиши Z, X (поворот), C (другая сторона), Enter (положить). Стартовые
## силы — лоток оставшихся фигур: выбор фигуры подсвечивает области,
## над ними видно, сколько своих отрядов уже стоит и сколько помещается; щелчок ставит.
## Жетоны целей — по владельцам, щелчок по подсвеченному миру кладёт. Шторм — призраки
## границ, граница под мышью загорается. Всё, что можно выбрать, берётся из вариантов ядра.
##
## Каждый шаг своего хода выкладки можно взять назад кнопкой «Отменить» (Ctrl+Z): выбор
## системы, клетку, выкладку, каждую фигуру и жетон. Последнее действие хода (после него
## ходит следующий игрок) сначала показывается на поле и ждёт кнопки «Применить».

const STRUCTURES := ["bastion", "city", "factory"]

## Выбранная фигура стартовых сил (`unit:<вид>` или `structure:<вид>`) или чей жетон цели.
var _item := ""
## Номер варианта стороны и поворота в предпросмотре и система, для которой он выбран:
## после отмены выкладки предпросмотр возвращается в том же положении.
var _orientation := 0
var _orientation_tile := ""
## Размер рисунка стороны системы в руке.
const TILE_SIDE := 108.0
var _buttons: Dictionary = {}


func mode_name() -> String:
	return "setup"


func reset() -> void:
	_item = ""
	_orientation = 0
	_orientation_tile = ""
	_buttons.clear()


func decision() -> String:
	return String(request.get("decision", ""))


func show() -> void:
	open_bar()
	ctx.map.clear_markers()
	ctx.map.clear_tile_preview()
	ctx.map.clear_badges()
	ctx.map.clear_highlight()
	match decision():
		"setup_tile":
			_show_tiles()
		"setup_cell":
			_show_cells()
		"setup_orientation":
			_show_orientation()
		"setup_forces":
			_show_forces()
		"setup_objective":
			_show_objectives()
		"setup_storm":
			_show_storms()
	add_undo_action()


func _setup() -> Dictionary:
	var setup: Variant = view.get("setup")
	return setup if setup is Dictionary else {}


func _hand() -> Dictionary:
	for hand: Dictionary in _setup().get("hands", []):
		if int(hand["seat"]) == human():
			return hand
	return {}


func _tile_def(id: String) -> Dictionary:
	for tile: Dictionary in _setup().get("tiles", []):
		if String(tile["id"]) == id:
			return tile
	return {}


func _system_cells() -> Array:
	var cells := []
	for system: Dictionary in view["board"]["systems"]:
		cells.append(Vector2i(int(system["pos"]["x"]), int(system["pos"]["y"])))
	return cells


## Рисунок системы: обе стороны рядом и название под ними.
func _tile_card(id: String, action := Callable()) -> Control:
	var def := _tile_def(id)
	var box: Control
	if action.is_valid():
		var button := Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.pressed.connect(action)
		button.tooltip_text = ctx.names.tile(id)
		box = button
	else:
		box = PanelContainer.new()
	box.name = "Tile_" + id.validate_node_name()
	box.custom_minimum_size = Vector2(TILE_SIDE * 2.0 + 6.0 + 12.0, TILE_SIDE + 30.0)
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.alignment = BoxContainer.ALIGNMENT_CENTER
	column.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 4)
	var sides := HBoxContainer.new()
	sides.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sides.alignment = BoxContainer.ALIGNMENT_CENTER
	sides.add_theme_constant_override("separation", 6)
	for side: String in ["a", "b"]:
		var mini := TileMini.make(def.get(side, {}), TILE_SIDE, int(_setup().get("void_capacity", 0)))
		mini.name = "Side_" + side
		sides.add_child(mini)
	column.add_child(sides)
	var name := Label.new()
	name.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	name.mouse_filter = Control.MOUSE_FILTER_IGNORE
	name.text = ctx.names.tile(id)
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	name.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	name.custom_minimum_size.x = TILE_SIDE * 2.0
	name.add_theme_font_size_override("font_size", 13)
	column.add_child(name)
	box.add_child(column)
	return box


# --- Система с руки ------------------------------------------------------------------------

func _show_tiles() -> void:
	ctx.bar.set_info(tr("ui.setup_pick_tile"))
	for index in options().size():
		var tile := String(options()[index]["tile"])
		ctx.bar.content().add_child(_tile_card(tile, func() -> void: submit(index)))


# --- Клетка --------------------------------------------------------------------------------

func _cells() -> Array:
	var result := []
	for option: Dictionary in options():
		if String(option.get("command", "")) == "setup_cell":
			result.append(Vector2i(int(option["x"]), int(option["y"])))
	return result


func _show_cells() -> void:
	ctx.bar.set_info(tr("ui.setup_pick_cell"))
	ctx.bar.content().add_child(_tile_card(String(request["tile"])))
	var cells := _cells()
	for index in cells.size():
		ctx.map.add_cell_marker("cell:%d" % index, cells[index], SectorMap.STYLE_COLORS["option"])
	ctx.map.frame_rect(SectorMap.cells_rect(_system_cells() + cells))


# --- Сторона и поворот ---------------------------------------------------------------------

func _show_orientation() -> void:
	var cell := Vector2i(int(request["x"]), int(request["y"]))
	var tile := String(request.get("tile", ""))
	var layouts: Array = request.get("layouts", [])
	if tile != _orientation_tile or _orientation >= layouts.size():
		_orientation = 0
	_orientation_tile = tile
	var turn_left := ctx.bar.add_action("⟲", tr("ui.setup_rotate_left_tip"), func() -> void: rotate(-1))
	turn_left.custom_minimum_size = Vector2(52, 36)
	var turn_right := ctx.bar.add_action("⟳", tr("ui.setup_rotate_right_tip"), func() -> void: rotate(1))
	turn_right.custom_minimum_size = Vector2(52, 36)
	ctx.bar.add_action(tr("ui.setup_flip"), tr("ui.setup_flip_tip"), flip)
	ctx.bar.add_action(tr("ui.setup_place"), tr("ui.setup_place_tip"), confirm)
	ctx.map.ensure_visible(SectorMap.cell_center(cell))
	_refresh_orientation()


func _refresh_orientation() -> void:
	var option: Dictionary = options()[_orientation]
	ctx.bar.set_info(Texts.fmt("ui.setup_orientation_info", {
		"side": tr("ui.side_" + String(option["side"])),
		"degrees": int(option["rotation"]) * 90,
	}))
	var layouts: Array = request.get("layouts", [])
	if _orientation < layouts.size():
		ctx.map.show_tile_preview(Vector2i(int(request["x"]), int(request["y"])), layouts[_orientation])


func _orientation_index(side: String, rotation: int) -> int:
	return find_option({"command": "setup_orientation", "side": side, "rotation": posmod(rotation, 4)})


## Повернуть призрак системы на четверть оборота (1 — по часовой стрелке).
func rotate(step: int) -> void:
	if not is_ready() or decision() != "setup_orientation":
		return
	var option: Dictionary = options()[_orientation]
	var index := _orientation_index(String(option["side"]), int(option["rotation"]) + step)
	if index >= 0:
		_orientation = index
		_refresh_orientation()


## Перевернуть призрак системы на другую сторону.
func flip() -> void:
	if not is_ready() or decision() != "setup_orientation":
		return
	var option: Dictionary = options()[_orientation]
	var other := "b" if String(option["side"]) == "a" else "a"
	var index := _orientation_index(other, int(option["rotation"]))
	if index >= 0:
		_orientation = index
		_refresh_orientation()


## Положить систему так, как показывает предпросмотр. Кнопка сама говорит «положить»,
## поэтому отдельного подтверждения нет.
func confirm() -> void:
	if decision() == "setup_orientation":
		submit_now(_orientation)


func handle_key(keycode: int) -> bool:
	if decision() != "setup_orientation":
		return false
	match keycode:
		KEY_Z:
			rotate(-1)
		KEY_X:
			rotate(1)
		KEY_C:
			flip()
		KEY_ENTER, KEY_KP_ENTER:
			confirm()
		_:
			return false
	return true


# --- Стартовые силы ------------------------------------------------------------------------

func _item_of(option: Dictionary) -> String:
	match String(option.get("command", "")):
		"setup_unit":
			return "unit:" + String(option["unit"])
		"setup_structure":
			return "structure:" + String(option["structure"])
		"setup_objective":
			return "objective:%d" % int(option["owner"])
	return ""


func _items() -> Array:
	var result := []
	for option: Dictionary in options():
		var item := _item_of(option)
		if not item.is_empty() and not result.has(item):
			result.append(item)
	return result


func _item_options(item: String) -> Array:
	return options().filter(func(option: Dictionary) -> bool: return _item_of(option) == item)


func _show_forces() -> void:
	var system := int(request["system"])
	ctx.map.ensure_visible(ctx.map.system_center(system))
	var hand := _hand()
	var available := _items()
	_buttons.clear()
	var faction := String(own_player()["faction"])
	var color: Color = SectorMap.FACTION_COLORS.get(faction, Color.WHITE).lightened(0.3)
	var units: Dictionary = hand.get("units", {})
	for kind: String in units:
		if int(units[kind]) > 0:
			_add_item_button("unit:" + kind, ctx.names.unit_kind(kind), int(units[kind]),
				Icons.unit(kind, _unit_class(kind), 18.0, color), available)
	var structures: Dictionary = hand.get("structures", {})
	for kind: String in structures:
		if int(structures[kind]) > 0:
			_add_item_button("structure:" + kind, tr("structure." + kind), int(structures[kind]),
				Icons.structure(kind, 18.0, color), available)
	if not available.has(_item):
		_item = ""
	if _item.is_empty() and available.size() == 1:
		_item = available[0]
	var done := command_index("done")
	if done >= 0:
		add_option_action(done, tr("ui.setup_forces_done"), tr("ui.setup_forces_done_tip"))
	_refresh_items()


func _unit_class(kind: String) -> String:
	for unit: Dictionary in ctx.faction(String(own_player()["faction"])).get("unit", []):
		if String(unit["id"]) == kind:
			return String(unit["class"])
	return "ground"


func _add_item_button(item: String, title: String, count: int, glyph: Control, available: Array) -> void:
	var button := Button.new()
	button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	ModeBar.style_toggle(button)
	button.text = "%s ×%d" % [title, count]
	button.icon = null
	button.custom_minimum_size = Vector2(0, 40)
	var usable := available.has(item)
	button.disabled = not usable
	button.set_meta("disabled_by_mode", not usable)
	button.tooltip_text = "" if usable else tr("ui.setup_no_room")
	button.pressed.connect(func() -> void: select_item(item))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	row.add_child(glyph)
	row.add_child(button)
	ctx.bar.content().add_child(row)
	_buttons[item] = button


## Выбрать фигуру стартовых сил или чей жетон цели положить.
func select_item(item: String) -> void:
	if not is_ready() or not _items().has(item):
		return
	_item = item
	_refresh_items()


func _refresh_items() -> void:
	for item: String in _buttons:
		(_buttons[item] as Button).set_pressed_no_signal(item == _item)
	ctx.map.clear_highlight()
	ctx.map.clear_badges()
	if _item.is_empty():
		ctx.bar.set_info(tr("ui.setup_pick_force") if decision() == "setup_forces" \
			else tr("ui.setup_pick_token"))
		return
	var areas := _item_areas(_item)
	ctx.map.highlight({"areas": areas})
	ctx.bar.set_info(tr("ui.pick_area"))
	if _item.begins_with("unit:"):
		var badges := {}
		for area: int in areas:
			badges[area] = "%d/%d" % [_own_units(area), int(view["areas"][area]["capacity"])]
		ctx.map.set_badges(badges)


func _item_areas(item: String) -> Array:
	var areas := []
	for option: Dictionary in _item_options(item):
		if not areas.has(int(option["area"])):
			areas.append(int(option["area"]))
	return areas


func _own_units(area: int) -> int:
	var count := 0
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) == area and int(unit["owner"]) == human():
			count += 1
	return count


# --- Жетоны целей --------------------------------------------------------------------------

func _show_objectives() -> void:
	var system := int(request["system"])
	ctx.map.ensure_visible(ctx.map.system_center(system))
	var hand := _hand()
	var held: Dictionary = hand.get("objectives", {})
	var available := _items()
	_buttons.clear()
	for owner_key: Variant in held:
		var owner := int(owner_key)
		var count := int(held[owner_key])
		if count <= 0:
			continue
		var color := ctx.map.faction_color(owner).lightened(0.3)
		_add_item_button("objective:%d" % owner, ctx.names.faction(owner), count,
			Icons.objective(ctx.map.faction_of(owner), 20.0, color), available)
	if not available.has(_item):
		_item = ""
	if _item.is_empty() and available.size() == 1:
		_item = available[0]
	_refresh_items()


# --- Шторм ---------------------------------------------------------------------------------

## Последнее действие хода на поле: фигура или жетон — подсветка области, шторм — сама
## граница цветом выбора.
func show_final(option: Dictionary) -> void:
	if String(option.get("command", "")) == "setup_storm":
		ctx.map.add_border_marker("storm:final", option["border"], SectorMap.STYLE_COLORS["selected"], false)
		return
	super.show_final(option)


func _show_storms() -> void:
	ctx.bar.set_info(tr("ui.setup_pick_storm"))
	for index in options().size():
		ctx.map.add_border_marker("storm:%d" % index, options()[index]["border"],
			SectorMap.STYLE_COLORS["option"])
	ctx.map.frame_rect(SectorMap.cells_rect(_system_cells()))


# --- Щелчки --------------------------------------------------------------------------------

func pick_marker(key: String) -> void:
	var parts := key.split(":")
	if parts.size() != 2:
		return
	var index := int(parts[1])
	match parts[0]:
		"cell":
			var cells := _cells()
			if index < cells.size():
				var cell: Vector2i = cells[index]
				submit(find_option({"command": "setup_cell", "x": cell.x, "y": cell.y}))
		"storm":
			if decision() == "setup_storm" and index < options().size():
				submit(index)


func pick_area(area: int) -> void:
	if not decision() in ["setup_forces", "setup_objective"]:
		if decision() == "setup_orientation":
			# Щелчок по призраку системы поворачивает её.
			rotate(1)
		return
	if _item.is_empty():
		var here := []
		for option: Dictionary in options():
			if option.has("area") and int(option["area"]) == area and not here.has(_item_of(option)):
				here.append(_item_of(option))
		if here.size() != 1:
			ctx.bar.set_info(tr("ui.setup_pick_force") if decision() == "setup_forces" \
				else tr("ui.setup_pick_token"))
			return
		_item = here[0]
	for option: Dictionary in _item_options(_item):
		if int(option["area"]) == area:
			submit(find_option(option))
			return


func cancel() -> bool:
	if _item.is_empty():
		return false
	_item = ""
	_refresh_items()
	return true


func hover_text(target: Dictionary) -> String:
	var area := int(target.get("area", -1))
	if area < 0 or _item.is_empty() or not _item_areas(_item).has(area):
		return ""
	if _item.begins_with("unit:"):
		return Texts.fmt("ui.setup_room", {"area": ctx.names.area(area), "used": _own_units(area),
			"capacity": int(view["areas"][area]["capacity"])})
	return ctx.names.area(area)


func mode_targets() -> Array:
	var result := button_targets()
	match decision():
		"setup_cell":
			for index in _cells().size():
				result.append({"type": "marker", "id": "cell:%d" % index})
		"setup_storm":
			for index in options().size():
				result.append({"type": "marker", "id": "storm:%d" % index})
		"setup_forces", "setup_objective":
			if not _item.is_empty():
				for area: int in _item_areas(_item):
					result.append({"type": "area", "id": area})
	return result
