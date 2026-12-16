extends SceneTree
## Лицо карты для каждой карты игры: все виды карт во всех размерах на обоих языках
## строятся без ошибок, текст помещается в карту, название не обрезается многоточием,
## в тексте нет сырых ключей и неизвестных меток значков.
## Запуск: godot --headless --path game --script res://tests/cards.gd

const LOCALES := ["ru", "en"]

var failures: Array[String] = []
var checked := 0


func _initialize() -> void:
	create_timer(120.0).timeout.connect(func() -> void:
		printerr("FAIL: cards test timed out")
		quit(1))
	var started := Time.get_ticks_msec()
	var content: Dictionary = JSON.parse_string(StarsSession.content())
	Models.set_levels(content)
	CardFace.set_content(content)
	Texts.ensure_loaded()
	var previous := Texts.locale()
	for locale: String in LOCALES:
		Texts.set_locale(locale)
		for pair: Array in [["combat", "combat_cards"], ["event", "event_cards"], ["upgrade", "order_upgrades"]]:
			for item: Dictionary in content[pair[1]]:
				for layout: int in CardFace.Layout.values():
					await _check(String(pair[0]), String(item["id"]), layout, locale)
		await _check_backs(content, locale)
	Texts.set_locale(previous)
	for failure in failures:
		printerr("FAIL: ", failure)
	if failures.is_empty():
		print("cards test passed in %d ms (%d faces)" % [Time.get_ticks_msec() - started, checked])
	quit(1 if not failures.is_empty() else 0)


func _check(type: String, id: String, layout: int, locale: String) -> void:
	var face := CardFace.of(type, id, layout)
	var where := "%s %s %s/%s" % [locale, type, id, CardFace.Layout.keys()[layout]]
	root.add_child(face)
	for _i in 3:
		await process_frame
	checked += 1
	var expected: Vector2 = CardFace.SIZES[layout]
	if not face.size.is_equal_approx(expected):
		failures.append("%s: size %s, not %s" % [where, face.size, expected])
	# Всё содержимое помещается в карту: рамка не растёт, обрезать нечего.
	var content := face.get_child(0) as Control
	var needed := content.get_combined_minimum_size()
	if needed.y > face.size.y + 0.5 or needed.x > face.size.x + 0.5:
		failures.append("%s: content needs %s in %s" % [where, needed, face.size])
	for label: RichTextLabel in face.text_labels():
		var text := label.get_parsed_text()
		if text.strip_edges().is_empty():
			failures.append("%s: empty text" % where)
		_raw_keys(where, text)
		if label.get_global_rect().end.y > face.get_global_rect().end.y + 0.5:
			failures.append("%s: text runs past the card bottom" % where)
	var title := face.find_child("Title", true, false) as Label
	if title.text.is_empty() or _raw(title.text):
		failures.append("%s: title '%s'" % [where, title.text])
	elif title.autowrap_mode != TextServer.AUTOWRAP_OFF:
		if title.get_line_count() > title.max_lines_visible:
			failures.append("%s: title '%s' takes %d lines" % [where, title.text, title.get_line_count()])
	else:
		var font := title.get_theme_font("font")
		var width := font.get_string_size(title.text, HORIZONTAL_ALIGNMENT_LEFT, -1,
			title.get_theme_font_size("font_size")).x
		if width > title.size.x + 0.5:
			failures.append("%s: title '%s' truncated (%.0f > %.0f)" % [where, title.text, width, title.size.x])
	var type_label := face.find_child("Type", true, false) as Label
	if type_label != null and _raw(type_label.text):
		failures.append("%s: type line '%s'" % [where, type_label.text])
	# Подсказка — увеличенная карта, у полного вида её нет.
	var tooltip: Object = face._make_custom_tooltip(face.tooltip_text)
	if layout == CardFace.Layout.FULL:
		if tooltip != null:
			failures.append("%s: full card has a zoom tooltip" % where)
	elif not tooltip is Control or (tooltip as Control).find_children("*", "CardFace", true, false).is_empty():
		failures.append("%s: no zoomed card in the tooltip" % where)
	if tooltip is Node:
		(tooltip as Node).free()
	face.free()


func _check_backs(content: Dictionary, locale: String) -> void:
	for faction: Dictionary in content["factions"]:
		var back := CardFace.card_back(String(faction["id"]))
		root.add_child(back)
		await process_frame
		if not back.back or back.get_child_count() != 0:
			failures.append("%s back %s: shows a face" % [locale, faction["id"]])
		back.free()


func _raw(text: String) -> bool:
	return RegEx.create_from_string("^[a-z_]+\\.[a-z_0-9]+$").search(text.strip_edges()) != null


## Сырой ключ или неразобранная метка значка в тексте.
func _raw_keys(where: String, text: String) -> void:
	if _raw(text):
		failures.append("%s: raw key '%s'" % [where, text])
	var mark := RegEx.create_from_string("\\[[a-z_]+\\]").search(text)
	if mark != null:
		failures.append("%s: unknown mark %s" % [where, mark.get_string()])
