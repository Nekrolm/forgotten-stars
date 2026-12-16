class_name Tutor
extends Control
## Подсказки обучения и первой партии поверх экрана партии: одна короткая подсказка за раз,
## привязанная к тому, о чём она (полоса режима, рука карт, своя панель, совет на карте).
##
## Тутор ничего не решает и ничего не выбирает за игрока. Он слушает те же запросы решений
## и события, что и весь экран ([GameClient]), и по таблице [constant Tutorial.HINTS]
## показывает подсказку; кнопка «?» открывает нужный раздел справочника. В обучающей
## партии он ещё подсвечивает совет: вариант, который выбрал бы за игрока советчик ядра
## (`StarsSession.suggest`), — область или отряд на карте, кнопку полосы или карту руки.
## Игрок может идти своим путём: подсказки привязаны к видам решений и фазам, поэтому
## приходят к месту и тогда, когда партия ушла от задуманного.
##
## Подсказка о решении уходит, когда на решение ответили; подсказка о событии — по кнопке
## или через [constant EVENT_SECONDS]. Новая подсказка не сменяет прежнюю раньше
## [member min_show] секунд, чтобы её успели прочесть; «Понятно» показывает следующую сразу.

signal finished
## Обучение пропущено кнопкой.
signal skipped

const EVENT_SECONDS := 12.0
const WIDTH := 380.0
const MARGIN := 12.0
const PULSE := Color(0.45, 1.0, 0.62)

## `tutorial` (обучающая партия), `hints` (подсказки первой партии) или пусто (выключен).
var scope := ""
## Сколько секунд подсказка держится, прежде чем её сменит следующая (если её не убрали
## раньше кнопкой). Тесты ставят 0.
var min_show := 7.0
## Показанные подсказки по порядку (для тестов).
var history: Array[String] = []
## Номер варианта текущего запроса, который советует ядро, или -1.
var suggested := -1

var _client: GameClient
var _map: SectorMap
var _hud: Hud
var _stage: CombatStage
var _current: Dictionary = {}
var _current_time := 0.0
var _queue: Array = []
var _shown: Array = []
var _bubble: PanelContainer
var _text: Label
var _hint_line: Label
var _more: Button
var _ok: Button
var _skip: Button
var _anchor_point := Vector2.ZERO
var _has_marker := false
var _suggest_refs: Dictionary = {}
var _pulsing: Array = []
var _time := 0.0


func setup(new_scope: String, client: GameClient, map: SectorMap, hud: Hud, stage: CombatStage) -> void:
	scope = new_scope
	_client = client
	_map = map
	_hud = hud
	_stage = stage
	_shown = Tutorial.seen(scope)
	name = "Tutor"
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_build()
	map.highlights_cleared.connect(_on_highlights_cleared)


func is_active() -> bool:
	return not scope.is_empty()


func current_id() -> String:
	return String(_current.get("id", ""))


func _build() -> void:
	_bubble = PanelContainer.new()
	_bubble.name = "Bubble"
	_bubble.visible = false
	_bubble.mouse_filter = Control.MOUSE_FILTER_STOP
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.06, 0.08, 0.13, 0.96)
	style.border_color = PULSE.darkened(0.15)
	style.set_border_width_all(2)
	style.set_corner_radius_all(8)
	style.content_margin_left = 14
	style.content_margin_right = 14
	style.content_margin_top = 10
	style.content_margin_bottom = 10
	_bubble.add_theme_stylebox_override("panel", style)
	add_child(_bubble)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 6)
	_bubble.add_child(column)
	_text = Label.new()
	_text.name = "Text"
	_text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_text.custom_minimum_size = Vector2(WIDTH, 0)
	_text.add_theme_font_size_override("font_size", 17)
	column.add_child(_text)
	_hint_line = Label.new()
	_hint_line.name = "Suggestion"
	_hint_line.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_hint_line.custom_minimum_size = Vector2(WIDTH, 0)
	_hint_line.add_theme_font_size_override("font_size", 14)
	_hint_line.add_theme_color_override("font_color", PULSE)
	_hint_line.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	column.add_child(_hint_line)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	column.add_child(row)
	_skip = Button.new()
	_skip.name = "SkipButton"
	_skip.flat = true
	_skip.add_theme_font_size_override("font_size", 13)
	_skip.add_theme_color_override("font_color", UiStyle.DIM)
	_skip.pressed.connect(skip)
	row.add_child(_skip)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	_more = Button.new()
	_more.name = "MoreButton"
	_more.text = "?"
	_more.custom_minimum_size = Vector2(36, 0)
	_more.pressed.connect(_open_reference)
	row.add_child(_more)
	_ok = Button.new()
	_ok.name = "OkButton"
	_ok.custom_minimum_size = Vector2(110, 0)
	_ok.pressed.connect(dismiss)
	row.add_child(_ok)


# --- Поводы -------------------------------------------------------------------------------

func on_start() -> void:
	_trigger("start")


func on_decision(request: Dictionary) -> void:
	if not is_active():
		return
	_drop_stale()
	_update_suggestion(request)
	_trigger({"decision": String(request.get("decision", ""))})
	_refresh_suggestion_line()


func on_decision_closed() -> void:
	_clear_suggestion()
	if not _current.is_empty() and _current.get("via") == "decision":
		dismiss()
	_drop_stale()


func on_event(event: Dictionary) -> void:
	_trigger(event)


func on_game_over() -> void:
	if not is_active():
		return
	_clear_suggestion()
	_queue.clear()
	if scope == "tutorial":
		Tutorial.set_completed(true)
		_force("done")
	finished.emit()


func _trigger(trigger: Variant) -> void:
	if not is_active():
		return
	var human := _client.human_seat()
	var via := "decision" if trigger is Dictionary and trigger.has("decision") else "event"
	for id: String in Tutorial.matching(scope, trigger, _shown + _queued_ids(), human):
		var entry := Tutorial.hint(id).duplicate()
		# Чем вызвана: подсказка о решении уходит с ответом, о событии — по времени.
		entry["via"] = via
		entry["queued_at"] = _time
		_queue.append(entry)
	_advance()


func _queued_ids() -> Array:
	var ids := []
	if not _current.is_empty():
		ids.append(_current["id"])
	for entry: Dictionary in _queue:
		ids.append(entry["id"])
	return ids


## Подсказки о решении, на которое уже ответили, больше не нужны.
func _drop_stale() -> void:
	var kind := String(_client.request.get("decision", ""))
	_queue = _queue.filter(func(entry: Dictionary) -> bool:
		return entry["via"] != "decision" or (entry["kinds"] as Array).has(kind))


func _advance() -> void:
	# Подсказка о событии, которая прождала в очереди дольше своего показа, устарела.
	_queue = _queue.filter(func(entry: Dictionary) -> bool:
		return entry["via"] == "decision" or _time - float(entry.get("queued_at", _time)) < EVENT_SECONDS)
	if _queue.is_empty():
		return
	if not _current.is_empty() and _current_time < min_show:
		return
	_show(_queue.pop_front())


func _force(id: String) -> void:
	var entry := Tutorial.hint(id).duplicate()
	entry["via"] = "event"
	_show(entry)


func _show(entry: Dictionary) -> void:
	_current = entry
	_current_time = 0.0
	var id := String(entry["id"])
	history.append(id)
	if not _shown.has(id):
		_shown.append(id)
		Tutorial.mark_seen(scope, id)
	_text.text = tr("tutorial." + id)
	_ok.text = tr("tutorial.ok")
	_more.tooltip_text = tr("tutorial.more")
	_skip.text = tr("tutorial.skip" if scope == "tutorial" else "tutorial.hide_hints")
	_skip.visible = id != "done"
	_refresh_suggestion_line()
	_bubble.visible = true
	_bubble.reset_size()
	_place()


func _refresh_suggestion_line() -> void:
	var text := ""
	if scope == "tutorial" and suggested >= 0 and not _client.request.is_empty() \
			and not _current.is_empty() and _current.get("via") == "decision":
		var option: Dictionary = _client.request["options"][suggested]
		var label := _client.labels.option_label(option, _client.request, _client.view)
		# Приказ выбирается на лотке, а система на карте: совет называет и то и другое.
		if option.has("kind") and String(option.get("command", "")) == "place_order":
			label = "%s → %s" % [_client.names.order(String(option["kind"])), label]
		text = Texts.fmt("tutorial.suggestion", {"option": label})
	_hint_line.text = text
	_hint_line.visible = not text.is_empty()
	if _bubble.visible:
		_bubble.reset_size()


## Убрать подсказку (кнопка «Понятно»); следующая из очереди показывается сразу.
func dismiss() -> void:
	_current = {}
	_bubble.visible = false
	_has_marker = false
	queue_redraw()
	_current_time = min_show
	_advance()


## Пропустить обучение (или выключить подсказки первой партии): больше не показывать.
func skip() -> void:
	if scope == "tutorial":
		Tutorial.set_completed(true)
		skipped.emit()
	else:
		Settings.set_value("interface", "hints", false)
	_queue.clear()
	_clear_suggestion()
	dismiss()
	scope = ""


func _open_reference() -> void:
	_hud.open_rules(String(_current.get("ref", "")))


# --- Совет -------------------------------------------------------------------------------

func _update_suggestion(request: Dictionary) -> void:
	_clear_suggestion()
	if scope != "tutorial" or _client.session == null or not _client.session.has_method("suggest"):
		return
	suggested = int(_client.session.suggest())
	if suggested < 0 or suggested >= (request.get("options", []) as Array).size():
		suggested = -1
		return
	var option: Dictionary = request["options"][suggested]
	_suggest_refs = _client.labels.option_refs(option, request, _client.view)
	_apply_suggestion()
	_find_pulse_targets.call_deferred(option)


func _apply_suggestion() -> void:
	if _suggest_refs.is_empty():
		return
	_map.add_highlight(_suggest_refs, "suggest")


## Режим перерисовал подсветку (сменился выбор): совет возвращается поверх.
func _on_highlights_cleared() -> void:
	if suggested >= 0 and not _client.request.is_empty():
		_apply_suggestion.call_deferred()


## Кнопка полосы или карта руки, которая отправит совет: они мягко пульсируют.
func _find_pulse_targets(option: Dictionary) -> void:
	_pulsing.clear()
	if suggested < 0:
		return
	for button in _hud.mode_bar.find_children("*", "BaseButton", true, false):
		if int(button.get_meta("option", -1)) == suggested \
				or String(button.get_meta("order_kind", "-")) == String(option.get("kind", "")):
			_pulsing.append(button)
	if String(option.get("command", "")) == "play_combat_card":
		for tile: CardFace in _hud.combat_hud.hand_buttons():
			if tile.card == String(option.get("card", "")):
				_pulsing.append(tile)


func _clear_suggestion() -> void:
	for node in _pulsing:
		if is_instance_valid(node):
			(node as CanvasItem).modulate = Color.WHITE
	_pulsing.clear()
	suggested = -1
	_suggest_refs = {}


# --- Место на экране ---------------------------------------------------------------------

func _process(delta: float) -> void:
	_time += delta
	if not _current.is_empty():
		_current_time += delta
		var expired: bool = _current.get("via") != "decision" and _current.get("id") != "done" \
			and _current_time > EVENT_SECONDS
		if expired or (not _queue.is_empty() and _current_time >= min_show):
			dismiss()
	if not _current.is_empty():
		# Справочник и настройки поверх: подсказка ждёт, пока их закроют.
		var covered := _hud.rules_reference.visible or _hud.settings_panel.visible
		_bubble.visible = not covered
		if _bubble.visible:
			_place()
	var wave := 0.5 + 0.5 * sin(_time * 5.0)
	for node in _pulsing:
		if is_instance_valid(node):
			(node as CanvasItem).modulate = Color.WHITE.lerp(PULSE, 0.55 * wave)
	if _has_marker:
		queue_redraw()


func _place() -> void:
	var screen := get_viewport_rect().size
	var bubble_size := _bubble.get_combined_minimum_size()
	var anchor := String(_current.get("anchor", "center"))
	var point := Vector2(screen.x / 2.0, screen.y / 2.0)
	var below := false
	_has_marker = false
	if anchor == "suggest":
		var spot: Variant = _suggest_point()
		if spot != null:
			point = spot
			_anchor_point = spot
			_has_marker = true
		else:
			anchor = "bar"
	match anchor:
		"top":
			point = Vector2(screen.x / 2.0, 64.0)
			below = true
		"bar", "hand":
			point = Vector2(screen.x / 2.0, _bottom_top(screen) - MARGIN)
		"combat":
			point = Vector2(screen.x / 2.0, screen.y * 0.2)
			below = true
		"panel":
			var panel := _hud.get_node_or_null("%PlayerPanel") as Control
			if panel != null and panel.is_visible_in_tree():
				var rect := panel.get_global_rect()
				point = Vector2(rect.end.x + MARGIN + bubble_size.x / 2.0, rect.position.y)
				below = true
		"suggest":
			# Сбоку от цели, чтобы не закрывать её: справа, а если не помещается — слева.
			var side := point.x + 48.0
			if side + bubble_size.x > screen.x - MARGIN:
				side = point.x - 48.0 - bubble_size.x
			_bubble.position = Vector2(side, clampf(point.y - bubble_size.y / 2.0, 56.0,
				maxf(56.0, screen.y - bubble_size.y - MARGIN))).round()
			_bubble.size = bubble_size
			queue_redraw()
			return
		_:
			point.y -= bubble_size.y / 2.0
			below = true
	var position_now := Vector2(point.x - bubble_size.x / 2.0,
		point.y if below else point.y - bubble_size.y)
	position_now.x = clampf(position_now.x, MARGIN, maxf(MARGIN, screen.x - bubble_size.x - MARGIN))
	position_now.y = clampf(position_now.y, 56.0, maxf(56.0, screen.y - bubble_size.y - MARGIN))
	_bubble.position = position_now.round()
	_bubble.size = bubble_size
	queue_redraw()


## Верх нижних панелей: полосы режима и руки карт в бою.
func _bottom_top(screen: Vector2) -> float:
	var top := screen.y - 40.0
	for node: Control in [_hud.mode_bar, _hud.combat_hud.get_node_or_null("%Hand")]:
		if node != null and node.is_visible_in_tree() and node.get_global_rect().size.y > 0.0:
			top = minf(top, node.get_global_rect().position.y)
	return top


## Где на экране совет: первая подсвеченная цель. На арене боя и за кадром — нигде.
func _suggest_point() -> Variant:
	if _suggest_refs.is_empty() or (_stage != null and _stage.is_active()):
		return null
	var camera := get_viewport().get_camera_3d()
	if camera == null:
		return null
	var world_point: Variant = null
	for unit: int in _suggest_refs.get("units", []):
		var node := _map.unit_node(unit)
		if node != null:
			world_point = node.global_position
			break
	if world_point == null:
		for area: int in _suggest_refs.get("areas", []):
			world_point = _map.area_center(area)
			break
	if world_point == null:
		for system: int in _suggest_refs.get("systems", []):
			world_point = _map.system_center(system)
			break
	if world_point == null or camera.is_position_behind(world_point):
		return null
	var screen_point := camera.unproject_position(world_point)
	if not get_viewport_rect().has_point(screen_point):
		return null
	return screen_point


func _draw() -> void:
	if not _has_marker or not _bubble.visible:
		return
	var wave := 0.5 + 0.5 * sin(_time * 4.0)
	var color := PULSE
	color.a = 0.5 + 0.4 * wave
	draw_arc(_anchor_point, 22.0 + 6.0 * wave, 0.0, TAU, 40, color, 3.0, true)
	var bubble_rect := _bubble.get_rect()
	var from := Vector2(clampf(_anchor_point.x, bubble_rect.position.x, bubble_rect.end.x),
		clampf(_anchor_point.y, bubble_rect.position.y, bubble_rect.end.y))
	if from.distance_to(_anchor_point) > 30.0:
		draw_line(from, _anchor_point - (_anchor_point - from).normalized() * 26.0, color, 2.0, true)
