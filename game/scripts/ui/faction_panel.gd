class_name FactionPanel
extends PanelContainer
## Открытая информация о фракции по запросу: своей или соперника.
##
## Три вкладки: «Сводка» (запасы, жетоны, уровень командования, цели, приказы на колоде
## событий), «Колоды» (состав боевой колоды и размер колоды событий) и «Справочник»
## (отряды значками с уровнем, ценой, уровнем командования, силой, здоровьем и боевым
## духом, постройки значками, способность фракции). Счётчики сводки — со значками ресурсов.
## Показывается только то, что открыто в виде партии: рука в бою, порядок карт и лица
## приказов соперника сюда не попадают никогда.

const TAB_OVERVIEW := 0
const TAB_DECKS := 1
const TAB_REFERENCE := 2
const DIM := Color(0.66, 0.7, 0.78)

var seat := -1

var _title: Label
var _tabs: TabContainer
var _view: Dictionary = {}
var _names: Names
var _content: Dictionary = {}


## Непрозрачная подложка для окон поверх карты: надписи карты не просвечивают.
static func opaque_style() -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.05, 0.06, 0.09, 0.99)
	style.border_color = Color(0.25, 0.29, 0.38)
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.set_content_margin_all(12)
	return style


func _ready() -> void:
	visible = false
	add_theme_stylebox_override("panel", opaque_style())
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	add_child(column)
	var header := HBoxContainer.new()
	_title = Label.new()
	_title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_title.add_theme_font_size_override("font_size", 20)
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(_title)
	var close := Button.new()
	close.text = "ui.close"
	close.pressed.connect(func() -> void: visible = false)
	header.add_child(close)
	column.add_child(header)
	_tabs = TabContainer.new()
	_tabs.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_tabs.custom_minimum_size = Vector2(560, 380)
	column.add_child(_tabs)
	for key: String in ["Overview", "Decks", "Reference"]:
		var scroll := ScrollContainer.new()
		scroll.name = key
		scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
		var pad := MarginContainer.new()
		pad.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for side: String in ["left", "right", "top", "bottom"]:
			pad.add_theme_constant_override("margin_" + side, 8)
		scroll.add_child(pad)
		_tabs.add_child(scroll)
	for index in 3:
		_tabs.set_tab_title(index, tr(["ui.tab_overview", "ui.tab_decks", "ui.tab_reference"][index]))


## Открыть панель места на вкладке. Повторное нажатие той же кнопки закрывает панель.
func open(for_seat: int, tab: int, view: Dictionary, names: Names, content: Dictionary) -> void:
	if visible and seat == for_seat and _tabs.current_tab == tab:
		visible = false
		return
	seat = for_seat
	_view = view
	for index in 3:
		_tabs.set_tab_hidden(index, false)
	_names = names
	_content = content
	_rebuild()
	_tabs.current_tab = tab
	visible = true


## Справочник фракции без партии (подготовка партии): только вкладка «Справочник».
func open_reference(faction: String, content: Dictionary) -> void:
	seat = -1
	_content = content
	if _names == null:
		_names = Names.new()
	_title.text = tr("faction." + faction)
	_title.modulate = SectorMap.FACTION_COLORS.get(faction, Color.WHITE).lightened(0.4)
	_fill(TAB_REFERENCE, _reference(faction))
	for index in 3:
		_tabs.set_tab_title(index, tr(["ui.tab_overview", "ui.tab_decks", "ui.tab_reference"][index]))
		_tabs.set_tab_hidden(index, index != TAB_REFERENCE)
	_tabs.current_tab = TAB_REFERENCE
	visible = true


## Обновить, если панель открыта: вид партии сменился.
func refresh(view: Dictionary) -> void:
	_view = view
	if visible and seat >= 0:
		var tab := _tabs.current_tab
		_rebuild()
		_tabs.current_tab = tab


func _rebuild() -> void:
	var player: Dictionary = _view["players"][seat]
	var own := seat == int(_view["viewer"])
	_title.text = _names.seat(seat)
	_title.modulate = SectorMap.FACTION_COLORS.get(String(player["faction"]), Color.WHITE).lightened(0.4)
	for index in 3:
		_tabs.set_tab_title(index, tr(["ui.tab_overview", "ui.tab_decks", "ui.tab_reference"][index]))
	_fill(TAB_OVERVIEW, _overview(player, own))
	_fill(TAB_DECKS, _decks(player, own))
	_fill(TAB_REFERENCE, _reference(String(player["faction"])))


func _fill(tab: int, content: Control) -> void:
	var pad := _tabs.get_child(tab).get_child(0)
	for child in pad.get_children():
		pad.remove_child(child)
		child.queue_free()
	pad.add_child(content)


func _overview(player: Dictionary, own: bool) -> Control:
	var grid := GridContainer.new()
	grid.name = "Stats"
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 10)
	grid.add_theme_constant_override("v_separation", 6)
	var assets: Dictionary = player["assets"]
	var rows := [
		["ui.materiel", int(player["materiel"]), "", "materiel"],
		["asset.forge", int(assets["forge"]), "asset_text.forge", "forge"],
		["asset.cache", int(assets["cache"]), "asset_text.cache", "cache"],
		["asset.reinforcement", int(assets["reinforcement"]), "asset_text.reinforcement", "reinforcement"],
		["ui.command_level", int(player["command_level"]), "ui.command_level_tip", "command"],
		["ui.objectives", int(player["objectives_collected"]), "", "objective"],
		["ui.worlds", int(player["friendly_worlds"]), "", "worlds"],
		["ui.orders_in_hand", int(player["orders_in_hand"]), "", "orders"],
		["ui.orders_on_event_deck", (player["event_deck_orders"] as Array).size(), "ui.orders_on_event_deck_tip", ""],
	]
	for row: Array in rows:
		var icon := Hud.stat_icon(String(row[3]), 20.0)
		icon.name = "Icon_" + String(row[3])
		grid.add_child(icon)
		var name_label := _cell(tr(String(row[0])), DIM)
		if not String(row[2]).is_empty():
			name_label.tooltip_text = tr(String(row[2]))
			name_label.mouse_filter = Control.MOUSE_FILTER_PASS
		grid.add_child(name_label)
		grid.add_child(_cell(str(row[1])))
	if bool(player.get("eliminated", false)):
		grid.add_child(Hud.stat_icon("", 20.0))
		grid.add_child(_cell(tr("ui.eliminated"), Color(1, 0.5, 0.4)))
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 10)
	# Замысел и улучшения приказов открыты всем. Замысел — картой справа от сводки.
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 28)
	top.add_child(grid)
	var scheme: Variant = player.get("scheme")
	if scheme != null:
		var holder := VBoxContainer.new()
		holder.add_theme_constant_override("separation", 4)
		holder.add_child(_cell(tr("ui.scheme_title"), DIM))
		holder.add_child(SchemeChip.make(String(scheme), _names))
		top.add_child(holder)
	column.add_child(top)
	var upgrades: Array = player.get("order_upgrades", [])
	if not upgrades.is_empty():
		column.add_child(_cell(tr("ui.order_upgrades_title"), DIM))
		var flow := HFlowContainer.new()
		flow.add_theme_constant_override("h_separation", 6)
		flow.add_theme_constant_override("v_separation", 6)
		for owned: Dictionary in upgrades:
			flow.add_child(UpgradeChip.make(String(owned["upgrade"]), _names, bool(owned.get("used", false))))
		column.add_child(flow)
	return column


func _decks(player: Dictionary, own: bool) -> Control:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	column.add_child(_heading(Texts.fmt("ui.combat_deck_info", {"count": int(player["combat_deck_size"])})))
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 10)
	grid.add_theme_constant_override("v_separation", 8)
	for entry: Dictionary in player.get("combat_cards", []):
		var row := HBoxContainer.new()
		row.add_child(_cell("%d×" % int(entry["count"]), DIM))
		row.add_child(CardFace.combat(_card(String(entry["card"])), CardFace.Layout.CHIP))
		grid.add_child(row)
	column.add_child(grid)
	var note := _cell(tr("ui.combat_deck_note"), DIM)
	note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	note.custom_minimum_size.x = 520
	column.add_child(note)
	# Замысел в игре открыт всем: картой, наведение — крупно.
	var scheme: Variant = player.get("scheme")
	if scheme != null:
		column.add_child(_heading(tr("ui.scheme_title")))
		column.add_child(SchemeChip.make(String(scheme), _names))
	column.add_child(_heading(Texts.fmt("ui.event_deck_info", {"count": int(player["event_deck_size"])})))
	var orders: Array = player["event_deck_orders"]
	if own and not orders.is_empty():
		var kinds: Array[String] = []
		for kind: String in orders:
			kinds.append(_names.order(kind))
		column.add_child(_cell(Texts.fmt("ui.event_deck_orders", {"orders": ", ".join(kinds)})))
	else:
		column.add_child(_cell(Texts.fmt("ui.event_deck_order_count", {"count": orders.size()}), DIM))
	return column


func _reference(faction: String) -> Control:
	var data := _faction(faction)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	column.add_child(_heading(tr("ui.units")))
	var grid := GridContainer.new()
	grid.name = "Units"
	grid.columns = 8
	grid.add_theme_constant_override("h_separation", 14)
	grid.add_theme_constant_override("v_separation", 4)
	var tint: Color = SectorMap.FACTION_COLORS.get(faction, Color.WHITE).lightened(0.35)
	for key: String in ["", "ui.col_unit", "ui.col_class", "ui.col_level", "ui.col_cost",
			"ui.col_strength", "ui.col_health", "ui.col_morale"]:
		if key.is_empty():
			grid.add_child(Control.new())
			continue
		var head := _cell(tr(key), DIM)
		head.tooltip_text = tr(key + "_tip") if Texts.has(key + "_tip") else ""
		head.mouse_filter = Control.MOUSE_FILTER_PASS
		# Цена, сила, здоровье и дух — значком перед словом: цена платится материалами.
		var icon: Control = null
		match key:
			"ui.col_cost":
				icon = Icons.resource("materiel", 16.0, Glyph.COLORS["materiel"])
			"ui.col_strength":
				icon = Icons.resource("strength", 16.0, Glyph.COLORS["strength"])
			"ui.col_health":
				icon = Icons.resource("health", 16.0, Glyph.COLORS["health"])
			"ui.col_morale":
				icon = Icons.face("morale", 16.0)
		if icon != null:
			var cell := HBoxContainer.new()
			cell.name = "Head_" + key.trim_prefix("ui.col_")
			cell.add_theme_constant_override("separation", 3)
			cell.tooltip_text = head.tooltip_text
			cell.mouse_filter = Control.MOUSE_FILTER_PASS
			head.mouse_filter = Control.MOUSE_FILTER_IGNORE
			icon.name = "Icon"
			cell.add_child(icon)
			cell.add_child(head)
			grid.add_child(cell)
			continue
		grid.add_child(head)
	var units: Array = data.get("unit", []).duplicate()
	units.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		return [String(a["class"]), int(a["level"])] < [String(b["class"]), int(b["level"])])
	for unit: Dictionary in units:
		var icon := Icons.unit(String(unit["id"]), String(unit["class"]), 30.0, tint, int(unit["level"]))
		icon.name = "Icon_" + String(unit["id"])
		icon.tooltip_text = tr("unit_blurb." + String(unit["id"]))
		icon.mouse_filter = Control.MOUSE_FILTER_PASS
		grid.add_child(icon)
		var name_cell := _cell(_names.unit_kind(String(unit["id"])))
		# Образ отряда — по наведению, в таблице только цифры.
		name_cell.tooltip_text = tr("unit_blurb." + String(unit["id"]))
		name_cell.mouse_filter = Control.MOUSE_FILTER_PASS
		grid.add_child(name_cell)
		grid.add_child(_cell(tr("ui.class_" + String(unit["class"])), DIM))
		grid.add_child(_cell(str(int(unit["level"]))))
		grid.add_child(_cost_cell(String(unit["id"]), int(unit["cost"]), bool(unit.get("forge", false))))
		grid.add_child(_cell(str(int(unit["strength"]))))
		grid.add_child(_cell(str(int(unit["health"]))))
		grid.add_child(_cell(str(int(unit["morale"]))))
	column.add_child(grid)
	column.add_child(_heading(tr("ui.structures")))
	var costs: Dictionary = data.get("structure_costs", {})
	var bastion: Dictionary = data.get("bastion", {})
	var structures := GridContainer.new()
	structures.columns = 3
	structures.add_theme_constant_override("h_separation", 14)
	structures.add_theme_constant_override("v_separation", 4)
	for kind: String in ["bastion", "city", "factory"]:
		structures.add_child(Icons.structure(kind, 26.0, tint))
		var label := _cell(tr("structure." + kind))
		label.tooltip_text = tr("structure_text." + kind) if Texts.has("structure_text." + kind) else ""
		label.mouse_filter = Control.MOUSE_FILTER_PASS
		structures.add_child(label)
		var line := HBoxContainer.new()
		line.name = "Structure_" + kind
		line.add_theme_constant_override("separation", 4)
		var coin := Icons.resource("materiel", 16.0, Glyph.COLORS["materiel"])
		coin.tooltip_text = tr("ui.col_cost")
		coin.mouse_filter = Control.MOUSE_FILTER_PASS
		line.add_child(coin)
		line.add_child(_cell(str(int(costs.get(kind, 0)))))
		if kind == "bastion":
			line.add_child(_cell(" · " + Texts.fmt("ui.bastion_stats", {"strength": int(bastion.get("strength", 0)),
				"health": int(bastion.get("health", 0)), "morale": int(bastion.get("morale", 0))}), DIM))
		structures.add_child(line)
	column.add_child(structures)
	column.add_child(_heading(tr("ability." + faction)))
	var ability := _cell(tr("ability_text." + faction))
	ability.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	ability.custom_minimum_size.x = 520
	column.add_child(ability)
	return column


## Цена отряда: число материалов и, если отряду нужна кузня, «+» и её значок. Слово
## «кузня» — в подсказке. Узел — `Cost_<вид>`, значок кузни в нём — `Forge`.
func _cost_cell(kind: String, cost: int, forge: bool) -> Control:
	var cell := HBoxContainer.new()
	cell.name = "Cost_" + kind
	cell.add_theme_constant_override("separation", 3)
	cell.add_child(_cell(str(cost)))
	if forge:
		cell.add_child(_cell("+", DIM))
		var icon := Icons.resource("forge", 16.0, Glyph.COLORS["forge"])
		icon.name = "Forge"
		cell.add_child(icon)
		cell.tooltip_text = tr("asset.forge")
		cell.mouse_filter = Control.MOUSE_FILTER_PASS
	return cell


func _faction(id: String) -> Dictionary:
	for item: Dictionary in _content.get("factions", []):
		if String(item["id"]) == id:
			return item
	return {}


func _card(id: String) -> Dictionary:
	for item: Dictionary in _content.get("combat_cards", []):
		if String(item["id"]) == id:
			return item
	return {"id": id}


func _heading(text: String) -> Label:
	var label := _cell(text, Color(0.96, 0.92, 0.8))
	label.add_theme_font_size_override("font_size", 16)
	return label


func _cell(text: String, color := Color(0.9, 0.92, 0.96)) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.add_theme_color_override("font_color", color)
	return label
