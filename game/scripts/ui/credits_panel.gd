class_name CreditsPanel
extends PanelContainer
## «Об игре»: версия и титры из файла данных `res://data/credits.cfg` (разделы, заголовки
## и строки на двух языках). Тот же файл `tools/release.sh` превращает в CREDITS.txt
## выпускного архива.

const PATH := "res://data/credits.cfg"

signal closed

var _body: VBoxContainer


func _ready() -> void:
	add_theme_stylebox_override("panel", FactionPanel.opaque_style())
	custom_minimum_size = Vector2(560, 0)


func open() -> void:
	_build()
	visible = true
	_center.call_deferred()


func _center() -> void:
	reset_size()
	var screen := get_viewport().get_visible_rect().size
	position = ((screen - size) / 2.0).round()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready() and visible:
		_build.call_deferred()


## Разделы титров на языке: `[{"title", "lines"}]`.
static func sections(locale: String) -> Array:
	var config := ConfigFile.new()
	if config.load(PATH) != OK:
		return []
	var language := "ru" if locale.begins_with("ru") else "en"
	var result := []
	for id: String in config.get_value("credits", "sections", []):
		result.append({"title": String(config.get_value(id, "title_" + language, id)),
			"lines": config.get_value(id, "lines_" + language, [])})
	return result


func _build() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var pad := MarginContainer.new()
	for side in ["left", "right", "top", "bottom"]:
		pad.add_theme_constant_override("margin_" + side, 18)
	add_child(pad)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	pad.add_child(column)
	var header := HBoxContainer.new()
	column.add_child(header)
	var title := Label.new()
	title.text = tr("ui.credits")
	title.add_theme_font_override("font", UiStyle.title_font())
	title.add_theme_font_size_override("font_size", 24)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	var close := Button.new()
	close.name = "CloseButton"
	close.text = tr("ui.close")
	close.pressed.connect(func() -> void:
		visible = false
		closed.emit())
	header.add_child(close)
	var version := Label.new()
	version.name = "Version"
	version.text = Texts.fmt("ui.game_version", {"version": StarsCore.version()})
	version.add_theme_color_override("font_color", UiStyle.DIM)
	column.add_child(version)
	var scroll := ScrollContainer.new()
	scroll.custom_minimum_size = Vector2(0, 380)
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	column.add_child(scroll)
	_body = VBoxContainer.new()
	_body.name = "Body"
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", 4)
	scroll.add_child(_body)
	for section: Dictionary in sections(Texts.locale()):
		var heading := Label.new()
		heading.text = String(section["title"])
		heading.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		heading.add_theme_color_override("font_color", UiStyle.ACCENT)
		heading.add_theme_font_size_override("font_size", 18)
		_body.add_child(heading)
		for line: String in section["lines"]:
			var label := Label.new()
			label.text = line
			label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			label.custom_minimum_size = Vector2(500, 0)
			_body.add_child(label)
		var gap := Control.new()
		gap.custom_minimum_size = Vector2(0, 6)
		_body.add_child(gap)


func section_count() -> int:
	return 0 if _body == null else _body.get_child_count()
