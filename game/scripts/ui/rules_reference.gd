class_name RulesReference
extends PanelContainer
## Встроенный справочник правил — по запросу (главное меню, меню партии, F1). Слева
## разделы, справа короткие тексты своими словами: ход партии и фазы, приказы, бой,
## фракции (лист фракции — та же вкладка, что в [FactionPanel]), карты каждой фракции
## с текстами (боевые: базовые и улучшения; события: тактики и замыслы), значки.
## Все строки — по ключам `rules.*` и уже существующим ключам карт и фракций.

signal closed

const SECTIONS := ["round", "orders", "combat", "factions", "cards", "icons"]
const ORDERS := ["advance", "deploy", "dominate", "strategize"]
const FACTIONS := ["wardens", "choir", "remnant", "clans"]
const DIM := Color(0.68, 0.72, 0.8)

var content: Dictionary = {}
var section := "round"
var card_faction := "wardens"

var _list: VBoxContainer
var _body: VBoxContainer
var _scroll: ScrollContainer
var _title: Label


func _ready() -> void:
	add_theme_stylebox_override("panel", FactionPanel.opaque_style())
	custom_minimum_size = Vector2(860, 560)
	_build_frame()


func open(with_content: Dictionary, start := "") -> void:
	content = with_content
	if not start.is_empty():
		section = start
	visible = true
	_build_frame()
	show_section(section)
	_center.call_deferred()


func _center() -> void:
	var screen := get_viewport().get_visible_rect().size
	size = Vector2(minf(custom_minimum_size.x, screen.x - 40), minf(maxf(custom_minimum_size.y, screen.y * 0.72), screen.y - 90))
	position = ((screen - size) / 2.0).round()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready() and visible:
		_build_frame.call_deferred()
		show_section.call_deferred(section)


func _build_frame() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var pad := MarginContainer.new()
	for side in ["left", "right", "top", "bottom"]:
		pad.add_theme_constant_override("margin_" + side, 14)
	add_child(pad)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 10)
	pad.add_child(column)
	var header := HBoxContainer.new()
	_title = Label.new()
	_title.text = tr("rules.title")
	_title.add_theme_font_size_override("font_size", 24)
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(_title)
	var close := Button.new()
	close.name = "CloseButton"
	close.text = tr("ui.close")
	close.pressed.connect(func() -> void:
		visible = false
		closed.emit())
	header.add_child(close)
	column.add_child(header)
	var row := HBoxContainer.new()
	row.size_flags_vertical = Control.SIZE_EXPAND_FILL
	row.add_theme_constant_override("separation", 16)
	column.add_child(row)
	_list = VBoxContainer.new()
	_list.custom_minimum_size.x = 170
	_list.add_theme_constant_override("separation", 4)
	row.add_child(_list)
	var group := ButtonGroup.new()
	for id: String in SECTIONS:
		var button := Button.new()
		button.name = "Section_" + id
		button.text = tr("rules.section_" + id)
		button.toggle_mode = true
		button.button_group = group
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.button_pressed = id == section
		button.pressed.connect(show_section.bind(id))
		_list.add_child(button)
	_scroll = ScrollContainer.new()
	_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	row.add_child(_scroll)
	_body = VBoxContainer.new()
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", 8)
	_scroll.add_child(_body)


## Показать раздел (`round`, `orders`, `combat`, `factions`, `cards`, `icons`).
func show_section(id: String) -> void:
	section = id
	if _body == null:
		return
	for child in _body.get_children():
		_body.remove_child(child)
		child.queue_free()
	var button := _list.get_node_or_null("Section_" + id) as Button
	if button != null:
		button.set_pressed_no_signal(true)
	match id:
		"round":
			_heading(tr("rules.section_round"))
			_paragraph(tr("rules.round_intro"))
			for phase: String in ["planning", "operations", "refresh"]:
				_subheading(tr("phase." + phase))
				_paragraph(tr("rules.phase_" + phase))
			_subheading(tr("rules.victory_title"))
			_paragraph(tr("rules.victory"))
		"orders":
			_heading(tr("rules.section_orders"))
			for order: String in ORDERS:
				_subheading(tr("order." + order))
				_paragraph(tr("rules.order_" + order))
		"combat":
			_heading(tr("rules.section_combat"))
			_paragraph(tr("rules.combat_intro"))
			for step: String in ["prepare", "execute", "damage", "outcome", "retreat"]:
				_subheading(tr("rules.combat_" + step + "_title"))
				_paragraph(tr("rules.combat_" + step))
		"factions":
			_heading(tr("rules.section_factions"))
			for faction: String in FACTIONS:
				_faction_row(faction)
		"cards":
			_cards()
		"icons":
			_icons()
	_scroll.scroll_vertical = 0


func _heading(text: String) -> void:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", 20)
	label.add_theme_color_override("font_color", Color(0.95, 0.88, 0.7))
	_body.add_child(label)


func _subheading(text: String, color := Color(0.75, 0.85, 1.0)) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", 16)
	label.add_theme_color_override("font_color", color)
	_body.add_child(label)
	return label


func _paragraph(text: String, parent: Control = null) -> Label:
	var label := Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size.x = 200
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.add_theme_font_size_override("font_size", 14)
	label.add_theme_color_override("font_color", Color(0.85, 0.87, 0.92))
	(parent if parent != null else _body).add_child(label)
	return label


func _faction_row(faction: String) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	row.add_child(FactionMark.make(faction, 28.0))
	var column := VBoxContainer.new()
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var name_label := Label.new()
	name_label.text = tr("faction." + faction)
	name_label.add_theme_font_size_override("font_size", 16)
	name_label.add_theme_color_override("font_color", SectorMap.FACTION_COLORS[faction].lightened(0.4))
	column.add_child(name_label)
	_paragraph(tr("faction_blurb." + faction), column)
	var ability := _paragraph("%s: %s" % [tr("ability." + faction), tr("ability_text." + faction)], column)
	ability.add_theme_color_override("font_color", DIM)
	row.add_child(column)
	var sheet := Button.new()
	sheet.name = "Sheet_" + faction
	sheet.text = tr("rules.faction_sheet")
	sheet.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	sheet.pressed.connect(_open_sheet.bind(faction))
	row.add_child(sheet)
	_body.add_child(row)
	_body.add_child(HSeparator.new())


func _open_sheet(faction: String) -> void:
	var panel := get_node_or_null("../FactionSheet") as FactionPanel
	if panel == null:
		panel = FactionPanel.new()
		panel.name = "FactionSheet"
		get_parent().add_child(panel)
	panel.open_reference(faction, content)
	panel.reset_size()
	panel.position = position + Vector2(40, 40)


func _cards() -> void:
	_heading(tr("rules.section_cards"))
	var tabs := HBoxContainer.new()
	tabs.add_theme_constant_override("separation", 6)
	for faction: String in FACTIONS:
		var button := Button.new()
		button.name = "Cards_" + faction
		button.text = tr("faction_short." + faction)
		button.icon = FactionMark.texture(faction, 16)
		button.toggle_mode = true
		button.button_pressed = faction == card_faction
		button.pressed.connect(func() -> void:
			card_faction = faction
			show_section("cards"))
		tabs.add_child(button)
	_body.add_child(tabs)
	var cards: Array = content.get("combat_cards", []).filter(func(card: Dictionary) -> bool:
		return String(card.get("faction", "")) == card_faction)
	cards.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		return _number(a, "level") < _number(b, "level"))
	_subheading(tr("rules.combat_cards"))
	_body.add_child(_card_grid(cards))
	for kind: String in ["tactic", "scheme"]:
		_subheading(tr("rules.event_" + kind))
		for card: Dictionary in content.get("event_cards", []):
			if String(card.get("faction", "")) != card_faction or String(card.get("kind", "")) != kind:
				continue
			var row := VBoxContainer.new()
			var title := Label.new()
			title.text = tr("event." + String(card["id"]))
			title.add_theme_font_size_override("font_size", 14)
			title.add_theme_color_override("font_color", Color(0.85, 0.75, 1.0))
			row.add_child(title)
			_paragraph(tr("event_text." + String(card["id"])), row).add_theme_font_size_override("font_size", 13)
			_body.add_child(row)


func _card_grid(cards: Array) -> GridContainer:
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 8)
	for card: Dictionary in cards:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 8)
		row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(CardTile.face_up(card, true))
		var text := VBoxContainer.new()
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var level := _number(card, "level")
		var head := Label.new()
		head.text = tr("combat_card." + String(card["id"]))
		if level > 0:
			head.text += "  " + Texts.fmt("rules.card_level", {"level": level, "cost": _number(card, "cost")})
		head.add_theme_font_size_override("font_size", 14)
		text.add_child(head)
		_paragraph(tr("combat_card_short." + String(card["id"])), text).add_theme_font_size_override("font_size", 12)
		row.add_child(text)
		row.custom_minimum_size.x = 300
		grid.add_child(row)
	return grid


func _icons() -> void:
	_heading(tr("rules.section_icons"))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 14)
	grid.add_theme_constant_override("v_separation", 8)
	_body.add_child(grid)
	for face: String in ["offence", "defence", "morale"]:
		_icon_row(grid, FaceIcon.make(face, 22.0), tr("face." + face), tr("rules.icon_" + face))
	for asset: String in ["materiel", "forge", "cache", "reinforcement", "any", "capacity", "objective"]:
		_icon_row(grid, Icons.make("resources", asset, asset if asset != "capacity" else "dot", 22.0, Glyph.COLORS.get(asset, Color.WHITE)),
			tr("rules.icon_name_" + asset), tr("rules.icon_" + asset))
	for structure: String in ["bastion", "city", "factory"]:
		_icon_row(grid, Icons.make("structures", structure, structure, 22.0, Color(0.85, 0.87, 0.92)),
			tr("structure." + structure), tr("rules.icon_" + structure))
	for mark: Array in [["★", "first_player"], ["◆", "scheme"], ["▲", "upgrade"]]:
		var label := Label.new()
		label.text = String(mark[0])
		label.custom_minimum_size = Vector2(22, 22)
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		label.add_theme_color_override("font_color", Color(1.0, 0.85, 0.4))
		_icon_row(grid, label, tr("rules.icon_name_" + String(mark[1])), tr("rules.icon_" + String(mark[1])))
	for faction: String in FACTIONS:
		_icon_row(grid, FactionMark.make(faction, 22.0), tr("faction." + faction), tr("rules.icon_faction_mark"))


func _icon_row(grid: GridContainer, icon: Control, title: String, text: String) -> void:
	var holder := CenterContainer.new()
	holder.custom_minimum_size = Vector2(30, 26)
	holder.add_child(icon)
	grid.add_child(holder)
	var column := VBoxContainer.new()
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var head := Label.new()
	head.text = title
	head.add_theme_font_size_override("font_size", 14)
	column.add_child(head)
	var body := _paragraph(text, column)
	body.add_theme_font_size_override("font_size", 12)
	body.add_theme_color_override("font_color", DIM)
	grid.add_child(column)


static func _number(data: Dictionary, key: String) -> int:
	var value: Variant = data.get(key)
	return int(value) if value != null else 0
