class_name CardFace
extends Button
## Лицо карты — одно оформление для всех карт игры: боевые карты и боевые улучшения,
## карты событий (тактики и замыслы), улучшения приказов. Его используют рука и стол боя,
## лавка, выбор карты события, замысел, улучшения приказов, колоды и справочник.
##
## Рамка цвета фракции со знаком фракции, название, строка вида карты, значки уровня
## и цены, картинка ([CardArt]: файл `assets/cards/<id>` или узор), столбец значков граней
## (атака, защита, дух), текст. У полного вида текст боевой карты в двух частях: общая
## способность и способность отряда со значками нужных отрядов. Наведение показывает
## увеличенную карту (полный вид) во всплывающей подсказке.
##
## Размеры ([enum Layout]): `FULL` — увеличенная карта и выбор карты события; `HAND` — рука
## боя (короткий текст со значками); `MINI` — лавка и списки (без текста); `CHIP` — стол
## боя, колода, замысел в панели (название и значки).

enum Layout { FULL, HAND, MINI, CHIP }

const SIZES := [Vector2(248, 352), Vector2(156, 214), Vector2(128, 164), Vector2(138, 46)]
## Боевая карта на руке ниже: короткий текст значками, а рука не закрывает кубики боя.
const COMBAT_HAND_SIZE := Vector2(150, 176)
const BACK_SIZE := Vector2(20, 30)
const CHOSEN_COLOR := Color(1.0, 0.85, 0.3)
const TITLE_COLOR := Color(0.98, 0.94, 0.84)
const TEXT_COLOR := Color(0.88, 0.89, 0.93)
const DIM_COLOR := Color(0.64, 0.66, 0.74)
const PAPER := Color(0.075, 0.08, 0.11, 0.98)
## Наименьшая высота картинки; картинка забирает всё место, которое не занял текст.
const ART_HEIGHTS := [44.0, 26.0, 30.0, 0.0]
## Название переносится не больше чем на столько строк; в узкой карточке оно в одну строку
## и при нехватке места набирается мельче (до [constant TITLE_MIN_SIZE]).
const TITLE_LINES := [3, 2, 2, 1]
const TITLE_MIN_SIZE := 9
const TITLE_SIZES := [17, 13, 12, 12]
const TEXT_SIZES := [13, 11, 11, 11]
const ICON_SIZES := [20.0, 14.0, 14.0, 12.0]
const FACE_ORDER := ["offence", "defence", "morale"]
## Указатель шторма на карте события: стрелки направлений.
const STORM_ARROWS := {
	"north": "↑", "north_east": "↗", "east": "→", "south_east": "↘",
	"south": "↓", "south_west": "↙", "west": "←", "north_west": "↖",
}

## Идентификатор карты.
var card := ""
## Вид карты: `combat`, `event`, `upgrade` (улучшение приказа).
var type := ""
var faction := ""
var layout := Layout.HAND
## Рубашка карты соперника: лицо не показывается никогда.
var back := false
## Карта выбрана (лежит лицом вниз на столе) — золотая рамка.
var chosen := false
## Строка под увеличенной картой в подсказке (почему недоступно и т. п.).
var note := ""
## Запись карты из `StarsSession.content()`.
var data: Dictionary = {}

var _color := Color(0.5, 0.55, 0.7)
var _marked := false
var _texts: Array = []
var _title: Control

## Карты игры по видам: `combat`, `event`, `upgrade` → идентификатор → запись. Заполняет
## [method set_content]; по нему карточки строятся по одному идентификатору.
static var catalog: Dictionary = {"combat": {}, "event": {}, "upgrade": {}}


## Запомнить карты из `StarsSession.content()`.
static func set_content(content: Dictionary) -> void:
	for pair: Array in [["combat", "combat_cards"], ["event", "event_cards"], ["upgrade", "order_upgrades"]]:
		var table := {}
		for item: Dictionary in content.get(pair[1], []):
			table[String(item["id"])] = item
		catalog[pair[0]] = table


## Карта по виду и идентификатору (данные из [member catalog]).
static func of(card_type: String, card_id: String, card_layout := Layout.HAND) -> CardFace:
	var item: Dictionary = (catalog.get(card_type, {}) as Dictionary).get(card_id, {"id": card_id})
	return _create(card_type, item, card_layout)


## Боевая карта или боевое улучшение (`combat_cards`).
static func combat(card_data: Dictionary, card_layout := Layout.HAND) -> CardFace:
	return _create("combat", card_data, card_layout)


## Карта события (`event_cards`).
static func event(card_data: Dictionary, card_layout := Layout.FULL) -> CardFace:
	return _create("event", card_data, card_layout)


## Улучшение приказа (`order_upgrades`).
static func order_upgrade(upgrade_data: Dictionary, card_layout := Layout.MINI) -> CardFace:
	return _create("upgrade", upgrade_data, card_layout)


## Рубашка карты фракции (рука соперника). `is_chosen` — карта выбрана и лежит лицом вниз.
static func card_back(faction_id: String, is_chosen := false, back_size := BACK_SIZE) -> CardFace:
	var face := CardFace.new()
	face.back = true
	face.faction = faction_id
	face.chosen = is_chosen
	face._color = SectorMap.FACTION_COLORS.get(faction_id, Color(0.5, 0.55, 0.7))
	face.custom_minimum_size = back_size
	face.clip_contents = true
	face.focus_mode = Control.FOCUS_NONE
	face.mouse_filter = Control.MOUSE_FILTER_PASS
	face.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	var empty := StyleBoxEmpty.new()
	for state: String in ["normal", "hover", "pressed", "disabled", "focus", "hover_pressed"]:
		face.add_theme_stylebox_override(state, empty)
	return face


## Карта, которая только показывается (не кнопка выбора): наведение увеличивает её.
static func shown(card_type: String, card_id: String, card_layout := Layout.HAND) -> CardFace:
	var face := of(card_type, card_id, card_layout)
	face.disabled = true
	face.mouse_filter = Control.MOUSE_FILTER_PASS
	return face


## Уменьшенная карта: обёртка размером `factor` от карты, внутри карта в масштабе. Щелчок
## и наведение (увеличенная карта) работают как у самой карты; `count` больше 1 — значок
## «×N» в углу (копии в колоде).
static func shrink(face: CardFace, factor: float, count := 1) -> Control:
	var holder := Control.new()
	holder.name = "Card_" + face.card
	holder.mouse_filter = Control.MOUSE_FILTER_IGNORE
	holder.custom_minimum_size = (face.card_size() * factor).floor()
	face.scale = Vector2(factor, factor)
	face.size = face.card_size()
	holder.add_child(face)
	if count > 1:
		var badge := Label.new()
		badge.name = "Count"
		badge.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		badge.mouse_filter = Control.MOUSE_FILTER_IGNORE
		badge.text = "×%d" % count
		badge.add_theme_font_size_override("font_size", 13)
		badge.add_theme_color_override("font_color", TITLE_COLOR)
		badge.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.9))
		badge.add_theme_constant_override("outline_size", 4)
		badge.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT)
		badge.grow_horizontal = Control.GROW_DIRECTION_BEGIN
		badge.grow_vertical = Control.GROW_DIRECTION_BEGIN
		badge.offset_right = -4
		badge.offset_bottom = -1
		holder.add_child(badge)
	return holder


## Карта внутри обёртки [method shrink] (или сам узел, если это карта).
static func face_of(node: Node) -> CardFace:
	if node is CardFace:
		return node
	for child in node.get_children():
		if child is CardFace:
			return child
	return null


static func _create(card_type: String, card_data: Dictionary, card_layout: Layout) -> CardFace:
	var face := CardFace.new()
	face.type = card_type
	face.data = card_data
	face.card = String(card_data.get("id", ""))
	face.faction = String(card_data.get("faction", ""))
	face.layout = card_layout
	face._color = SectorMap.FACTION_COLORS.get(face.faction, Color(0.5, 0.55, 0.7))
	face._build()
	return face


## Размер карты: по размеру вида, боевая карта на руке — [constant COMBAT_HAND_SIZE].
func card_size() -> Vector2:
	return COMBAT_HAND_SIZE if type == "combat" and layout == Layout.HAND else SIZES[layout]


## Название карты.
func title_text() -> String:
	match type:
		"combat":
			return tr("combat_card." + card)
		"event":
			return tr("event." + card)
	return tr("order_upgrade." + card)


## Полный текст карты.
func full_text() -> String:
	match type:
		"combat":
			return tr("combat_card_text." + card)
		"event":
			return tr("event_text." + card)
	return tr("order_upgrade_text." + card)


## Строка вида карты.
func type_text() -> String:
	match type:
		"combat":
			return tr("ui.card_type_upgrade") if data.has("level") and data["level"] != null \
				else tr("ui.card_type_combat")
		"event":
			return tr("ui.card_type_" + String(data.get("kind", "tactic")))
	return tr("order." + String(data.get("order", "")))


func _build() -> void:
	auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	custom_minimum_size = card_size()
	focus_mode = Control.FOCUS_NONE
	clip_contents = true
	tooltip_text = full_text() if layout != Layout.FULL else ""
	_apply_style()
	var margin := MarginContainer.new()
	margin.mouse_filter = Control.MOUSE_FILTER_IGNORE
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var pad := 8 if layout == Layout.FULL else 5
	for side: String in ["left", "right", "top", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, pad if side != "top" else pad - 1)
	add_child(margin)
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_theme_constant_override("separation", 4 if layout == Layout.FULL else 2)
	margin.add_child(column)
	_title = _title_row()
	_title.resized.connect(queue_redraw)
	column.add_child(_title)
	if layout == Layout.CHIP:
		column.add_child(_chip_row())
		return
	# У карт событий и улучшений приказов на руке текст длинный: картинка уступает ему место.
	var art_min: float = ART_HEIGHTS[layout] if type == "combat" or layout != Layout.HAND else 0.0
	var art := CardArt.make(card, faction, Vector2(0, art_min))
	art.name = "Art"
	art.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(art)
	_add_badges(art)
	column.add_child(_type_row())
	var body := HBoxContainer.new()
	body.mouse_filter = Control.MOUSE_FILTER_IGNORE
	# Свободное место делят картинка и текст; текст прижат к верху своей части.
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.size_flags_stretch_ratio = 0.01 if layout == Layout.MINI else (0.6 if layout == Layout.HAND else 1.2)
	body.add_theme_constant_override("separation", 5)
	column.add_child(body)
	var icons := _icon_column()
	if icons != null:
		body.add_child(icons)
	if layout == Layout.MINI:
		return
	var text_column := VBoxContainer.new()
	text_column.name = "Text"
	text_column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	text_column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text_column.add_theme_constant_override("separation", 4)
	body.add_child(text_column)
	if type == "combat" and layout == Layout.HAND:
		text_column.add_child(_rich(tr("combat_card_short." + card), TEXT_SIZES[layout]))
	elif type == "combat":
		_combat_text(text_column)
	else:
		text_column.add_child(_rich(full_text(), TEXT_SIZES[layout] - (1 if layout == Layout.HAND else 0)))
		if type == "event":
			text_column.add_child(_storm_row())


func _title_row() -> HBoxContainer:
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 4)
	var mark := FactionMark.make(faction, 15.0 if layout == Layout.FULL else 11.0)
	row.add_child(mark)
	var title := Label.new()
	title.name = "Title"
	title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	title.mouse_filter = Control.MOUSE_FILTER_IGNORE
	title.text = title_text()
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.add_theme_font_size_override("font_size", TITLE_SIZES[layout])
	title.add_theme_color_override("font_color", TITLE_COLOR)
	title.add_theme_font_override("font", UiStyle.title_font())
	if TITLE_LINES[layout] > 1:
		title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		title.max_lines_visible = TITLE_LINES[layout]
	row.add_child(title)
	if TITLE_LINES[layout] == 1:
		# Ширина названия известна заранее: карточка фиксированного размера.
		var room: float = card_size().x - 10.0 - 11.0 - 4.0
		var font_size: int = TITLE_SIZES[layout]
		while font_size > TITLE_MIN_SIZE and UiStyle.title_font().get_string_size(title.text,
				HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x > room:
			font_size -= 1
		title.add_theme_font_size_override("font_size", font_size)
		title.clip_text = true
	return row


func _type_row() -> HBoxContainer:
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 4)
	if type == "upgrade":
		row.add_child(Icons.order(String(data.get("order", "")), 13.0 if layout != Layout.FULL else 16.0,
			_color.lightened(0.45)))
	var label := Label.new()
	label.name = "Type"
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.text = type_text()
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	label.clip_text = true
	label.add_theme_font_size_override("font_size", 12 if layout == Layout.FULL else 10)
	label.add_theme_color_override("font_color", _color.lightened(0.45))
	row.add_child(label)
	return row


## Значки уровня и цены в правом верхнем углу картинки.
func _add_badges(art: Control) -> void:
	var row := HBoxContainer.new()
	row.name = "Badges"
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 3)
	row.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT)
	row.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	row.offset_left = -4
	row.offset_right = -3
	row.offset_top = 3
	var level: Variant = data.get("level")
	if level != null:
		row.add_child(_badge("command", str(int(level)), Color(0.8, 0.84, 0.95)))
	var cost: Variant = data.get("cost")
	if cost != null:
		row.add_child(_badge("materiel", str(int(cost)), Glyph.COLORS["materiel"]))
	if row.get_child_count() == 0:
		row.free()
		return
	art.add_child(row)


## Значки уровня и цены: значок и число на тёмной плашке.
func _badge(icon: String, value: String, color: Color) -> Control:
	var panel := PanelContainer.new()
	panel.name = "Badge_" + icon
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.02, 0.02, 0.03, 0.85)
	style.border_color = color.darkened(0.3)
	style.set_border_width_all(1)
	style.set_corner_radius_all(8)
	style.content_margin_left = 4
	style.content_margin_right = 5
	style.content_margin_top = 0
	style.content_margin_bottom = 0
	panel.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 2)
	var size_px := 13.0 if layout == Layout.FULL else 10.0
	row.add_child(Icons.resource(icon, size_px, color))
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.text = value
	label.add_theme_font_size_override("font_size", 13 if layout == Layout.FULL else 11)
	label.add_theme_color_override("font_color", color.lightened(0.2))
	row.add_child(label)
	panel.add_child(row)
	return panel


## Столбец значков граней (постоянные значки боевой карты).
func _icon_column() -> Control:
	if type != "combat":
		return null
	var values: Dictionary = data.get("icons", {})
	# Без текста (лавка) значки идут строкой, с текстом — столбцом слева от него.
	var column: BoxContainer = HBoxContainer.new() if layout == Layout.MINI else VBoxContainer.new()
	column.name = "Icons"
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_theme_constant_override("separation", 2)
	for face: String in FACE_ORDER:
		for _i in int(values.get(face, 0)):
			column.add_child(Icons.face(face, ICON_SIZES[layout]))
	if column.get_child_count() == 0:
		column.free()
		return null
	return column


## Узкая карточка: знаки граней или вид приказа одной строкой.
func _chip_row() -> HBoxContainer:
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 2)
	match type:
		"combat":
			var values: Dictionary = data.get("icons", {})
			for face: String in FACE_ORDER:
				for _i in int(values.get(face, 0)):
					row.add_child(Icons.face(face, ICON_SIZES[layout]))
		"upgrade":
			row.add_child(Icons.order(String(data.get("order", "")), 12.0, _color.lightened(0.45)))
			row.add_child(_small(type_text()))
		"event":
			row.add_child(_small(type_text()))
	return row


func _small(text: String) -> Label:
	var label := Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.text = text
	label.add_theme_font_size_override("font_size", 10)
	label.add_theme_color_override("font_color", _color.lightened(0.45))
	return label


## Полный текст боевой карты: общая способность, затем значки отрядов и их способность.
func _combat_text(column: VBoxContainer) -> void:
	var unit: Variant = data.get("unit")
	var has_unit := unit is Dictionary and not (unit["requires"] as Array).is_empty()
	var parts := CardText.split(full_text(), not (data.get("general", []) as Array).is_empty(), has_unit)
	if not String(parts["general"]).is_empty():
		var general := _rich(String(parts["general"]), TEXT_SIZES[layout])
		general.name = "General"
		column.add_child(general)
	if not has_unit:
		return
	var divider := HSeparator.new()
	divider.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var line := StyleBoxLine.new()
	line.color = _color.darkened(0.2)
	line.thickness = 1
	divider.add_theme_stylebox_override("separator", line)
	column.add_child(divider)
	var units := HBoxContainer.new()
	units.name = "Units"
	units.mouse_filter = Control.MOUSE_FILTER_IGNORE
	units.add_theme_constant_override("separation", 3)
	for kind: String in unit["requires"]:
		var icon: Control
		if kind == "bastion":
			icon = Icons.structure(kind, 18.0, _color.lightened(0.35))
		else:
			icon = Icons.unit(kind, String(Models.classes.get(kind, "ground")), 18.0, _color.lightened(0.35))
		units.add_child(icon)
	units.add_child(_small(String(parts["units"])))
	(units.get_child(units.get_child_count() - 1) as Label).autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	(units.get_child(units.get_child_count() - 1) as Label).size_flags_horizontal = Control.SIZE_EXPAND_FILL
	column.add_child(units)
	var ability := _rich(String(parts["unit"]), TEXT_SIZES[layout])
	ability.name = "UnitAbility"
	column.add_child(ability)


func _storm_row() -> Label:
	var arrows: Array = []
	for direction in data.get("storm", []):
		arrows.append(STORM_ARROWS.get(String(direction), "?"))
	var label := _small(Texts.fmt("ui.card_storm", {"arrows": " ".join(arrows)}))
	label.name = "Storm"
	label.add_theme_font_size_override("font_size", 12)
	return label


func _rich(text: String, font_size: int) -> RichTextLabel:
	var label := RichTextLabel.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.bbcode_enabled = false
	label.fit_content = true
	label.scroll_active = false
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.add_theme_font_size_override("normal_font_size", font_size)
	label.add_theme_color_override("default_color", TEXT_COLOR)
	label.add_theme_constant_override("line_separation", 0)
	CardText.fill(label, text, font_size + 2)
	_texts.append(label)
	return label


## Тексты карты (для проверки, что они помещаются).
func text_labels() -> Array:
	return _texts


## Выделить карту золотой рамкой: выбрана, только что раскрыта или доступна для выбора.
func mark(selected: bool) -> void:
	_marked = selected
	_apply_style()


func _apply_style() -> void:
	if back:
		return
	var border := CHOSEN_COLOR if _marked else _color.darkened(0.1)
	var width := 3 if layout == Layout.FULL else 2
	var normal := _style(PAPER, border, width)
	add_theme_stylebox_override("normal", normal)
	add_theme_stylebox_override("disabled", normal)
	add_theme_stylebox_override("hover", _style(PAPER.lightened(0.06), CHOSEN_COLOR.darkened(0.15) if not _marked
		else CHOSEN_COLOR, width))
	add_theme_stylebox_override("pressed", _style(Color(0.16, 0.14, 0.08, 0.98), CHOSEN_COLOR, width))
	add_theme_stylebox_override("hover_pressed", get_theme_stylebox("pressed"))
	add_theme_stylebox_override("focus", StyleBoxEmpty.new())


static func _style(background: Color, border: Color, width: int) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = background
	style.border_color = border
	style.set_border_width_all(width)
	style.set_corner_radius_all(7)
	style.set_content_margin_all(0)
	style.shadow_color = Color(0, 0, 0, 0.35)
	style.shadow_size = 3
	return style


func _draw() -> void:
	if back:
		_draw_back()
		return
	# Полоса цвета фракции под названием: карта читается как своя на любом фоне.
	var band := 3.0 if layout == Layout.FULL else 2.0
	if layout == Layout.CHIP or _title == null:
		return
	var y := (_title.get_parent() as Control).position.y + _title.position.y + _title.size.y + 1.0
	draw_rect(Rect2(6, y, size.x - 12, band), Color(_color, 0.55))


## Рубашка: тёмное поле цвета фракции, ромбовидная сетка и знак фракции в центре.
func _draw_back() -> void:
	var rect := Rect2(Vector2.ZERO, size)
	var radius := minf(size.x, size.y) * 0.18
	var style := _style(_color.darkened(0.7), CHOSEN_COLOR if chosen else _color.darkened(0.2),
		2 if size.x > 40 else 1)
	style.set_corner_radius_all(int(radius))
	style.shadow_size = 0
	draw_style_box(style, rect)
	var step := maxf(size.x / 4.0, 5.0)
	var line := Color(_color, 0.25)
	var x := -size.y
	while x < size.x:
		draw_line(Vector2(x, 0), Vector2(x + size.y, size.y), line, 1.0)
		draw_line(Vector2(x + size.y, 0), Vector2(x, size.y), line, 1.0)
		x += step
	var side := minf(size.x, size.y) * 0.6
	var points := FactionMark.outline_points(faction)
	var origin := size / 2.0 - Vector2(side, side) / 2.0
	for index in points.size():
		points[index] = origin + points[index] * side
	if points.size() >= 3:
		draw_colored_polygon(points, _color.lightened(0.35))


## Наведение показывает увеличенную карту; у рубашки — обычная подсказка.
func _make_custom_tooltip(for_text: String) -> Object:
	if back:
		if for_text.is_empty():
			return null
		var plain := Label.new()
		plain.text = for_text
		return plain
	if layout == Layout.FULL:
		return null
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 6)
	var zoomed := _create(type, data, Layout.FULL)
	zoomed.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(zoomed)
	if not note.is_empty():
		var label := Label.new()
		label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		label.text = note
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(SIZES[Layout.FULL].x, 0)
		label.add_theme_color_override("font_color", Color(1.0, 0.72, 0.55))
		box.add_child(label)
	return box
