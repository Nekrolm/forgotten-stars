class_name SettingsPanel
extends PanelContainer
## Экран настроек (из главного меню и из партии): игра (скорость показа, пауза ходов ботов,
## заставка перед боем, язык), графика (качество, вертикальная синхронизация, окно,
## масштаб интерфейса), звук (громкость общая, музыки, эффектов, интерфейса), управление
## (чувствительность камеры, сдвиг у края экрана, клавиши). Каждое изменение сразу
## применяется и сохраняется ([Settings]). Внизу — снова показать подсказки первой партии
## и сбросить все настройки (второе нажатие подтверждает).

signal closed

var _tabs: TabContainer
var _waiting_key := ""
var _key_buttons: Dictionary = {}


func _ready() -> void:
	add_theme_stylebox_override("panel", FactionPanel.opaque_style())
	set_anchors_preset(Control.PRESET_CENTER)
	custom_minimum_size = Vector2(620, 0)
	_build()


func open() -> void:
	_build()
	visible = true
	_center.call_deferred()


func _center() -> void:
	reset_size()
	var screen := get_viewport().get_visible_rect().size
	position = (screen - size) / 2.0


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready() and visible:
		_build.call_deferred()


func _build() -> void:
	var tab := _tabs.current_tab if _tabs != null else 0
	for child in get_children():
		remove_child(child)
		child.queue_free()
	_key_buttons.clear()
	var pad := MarginContainer.new()
	for side in ["left", "right", "top", "bottom"]:
		pad.add_theme_constant_override("margin_" + side, 16)
	add_child(pad)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 10)
	pad.add_child(column)
	var header := HBoxContainer.new()
	var title := Label.new()
	title.text = tr("settings.title")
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
	column.add_child(header)
	_tabs = TabContainer.new()
	_tabs.custom_minimum_size = Vector2(0, 330)
	column.add_child(_tabs)
	_tabs.add_child(_game_tab())
	_tabs.add_child(_graphics_tab())
	_tabs.add_child(_audio_tab())
	_tabs.add_child(_controls_tab())
	for index in _tabs.get_tab_count():
		_tabs.set_tab_title(index, tr(["settings.tab_game", "settings.tab_graphics", "settings.tab_audio",
			"settings.tab_controls"][index]))
	_tabs.current_tab = clampi(tab, 0, _tabs.get_tab_count() - 1)
	var footer := HBoxContainer.new()
	footer.add_theme_constant_override("separation", 10)
	column.add_child(footer)
	var replay := Button.new()
	replay.name = "ResetHintsButton"
	replay.text = tr("settings.reset_hints")
	replay.tooltip_text = tr("settings.reset_hints_tip")
	replay.pressed.connect(func() -> void:
		Tutorial.reset_hints()
		Settings.set_value("interface", "hints", true)
		_build())
	footer.add_child(replay)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	footer.add_child(spacer)
	var reset := Button.new()
	reset.name = "ResetButton"
	reset.text = tr("settings.reset")
	reset.pressed.connect(func() -> void:
		# Второе нажатие подтверждает: настройки сбрасываются все сразу.
		if not reset.has_meta("armed"):
			reset.set_meta("armed", true)
			reset.text = tr("settings.reset_confirm")
			return
		Settings.reset_to_defaults()
		_build())
	footer.add_child(reset)


func _grid(tab_name: String) -> GridContainer:
	var grid := GridContainer.new()
	grid.name = tab_name
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 24)
	grid.add_theme_constant_override("v_separation", 10)
	return grid


func _row(grid: GridContainer, key: String, control: Control, tip := "") -> void:
	var label := Label.new()
	label.text = tr(key)
	label.custom_minimum_size.x = 230
	label.tooltip_text = tip
	label.mouse_filter = Control.MOUSE_FILTER_PASS if not tip.is_empty() else Control.MOUSE_FILTER_IGNORE
	grid.add_child(label)
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_child(control)


func _choice(section: String, key: String, values: Array, labels: Array) -> OptionButton:
	var button := OptionButton.new()
	button.name = "%s_%s" % [section, key]
	var current: Variant = Settings.value(section, key)
	for index in values.size():
		button.add_item(String(labels[index]))
		var same: bool = is_equal_approx(float(values[index]), float(current)) \
			if typeof(current) in [TYPE_FLOAT, TYPE_INT] else values[index] == current
		if same:
			button.select(index)
	button.item_selected.connect(func(index: int) -> void: Settings.set_value(section, key, values[index]))
	return button


func _toggle(section: String, key: String) -> CheckButton:
	var button := CheckButton.new()
	button.name = "%s_%s" % [section, key]
	button.button_pressed = bool(Settings.value(section, key))
	button.toggled.connect(func(on: bool) -> void: Settings.set_value(section, key, on))
	return button


func _slider(section: String, key: String, low: float, high: float, step: float) -> HSlider:
	var slider := HSlider.new()
	slider.name = "%s_%s" % [section, key]
	slider.min_value = low
	slider.max_value = high
	slider.step = step
	slider.value = float(Settings.value(section, key))
	slider.custom_minimum_size = Vector2(220, 24)
	slider.value_changed.connect(func(value: float) -> void: Settings.set_value(section, key, value))
	return slider


func _game_tab() -> Control:
	var grid := _grid("Game")
	_row(grid, "settings.anim_speed", _choice("game", "anim_speed", Settings.ANIM_SPEEDS,
		Settings.ANIM_SPEEDS.map(func(v: float) -> String: return "%s×" % str(v))))
	_row(grid, "settings.bot_pause", _choice("game", "bot_pause", Settings.BOT_PAUSES,
		Settings.BOT_PAUSES.map(func(v: float) -> String: return Texts.fmt("settings.seconds", {"value": str(v)}))))
	_row(grid, "settings.versus_intro", _toggle("game", "versus_intro"), tr("settings.versus_intro_tip"))
	var locales := ["ru", "en"]
	var language := OptionButton.new()
	language.name = "interface_locale"
	for index in locales.size():
		language.add_item(tr("settings.locale_" + locales[index]))
		if Texts.locale().begins_with(locales[index]):
			language.select(index)
	language.item_selected.connect(func(index: int) -> void:
		Settings.set_value("interface", "locale", locales[index]))
	_row(grid, "settings.language", language)
	var hints := _toggle("interface", "hints")
	hints.toggled.connect(func(_on: bool) -> void: Settings.set_value("interface", "first_game", false))
	_row(grid, "settings.hints", hints, tr("settings.hints_tip"))
	return grid


func _graphics_tab() -> Control:
	var grid := _grid("Graphics")
	_row(grid, "settings.quality", _choice("graphics", "quality", Settings.QUALITIES,
		Settings.QUALITIES.map(func(v: String) -> String: return tr("settings.quality_" + v))),
		tr("settings.quality_tip"))
	_row(grid, "settings.vsync", _toggle("graphics", "vsync"))
	_row(grid, "settings.window_mode", _choice("graphics", "window_mode", Settings.WINDOW_MODES,
		Settings.WINDOW_MODES.map(func(v: String) -> String: return tr("settings.window_" + v))))
	_row(grid, "settings.ui_scale", _choice("graphics", "ui_scale", Settings.UI_SCALES,
		Settings.UI_SCALES.map(func(v: float) -> String: return "%d%%" % int(round(v * 100)))))
	return grid


func _audio_tab() -> Control:
	var grid := _grid("Audio")
	for key: String in ["master", "music", "sfx", "ui"]:
		_row(grid, "settings.volume_" + key, _slider("audio", key, 0.0, 1.0, 0.05))
	return grid


func _controls_tab() -> Control:
	var scroll := ScrollContainer.new()
	scroll.name = "Controls"
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	var grid := _grid("ControlsGrid")
	grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(grid)
	_row(grid, "settings.camera_sensitivity", _slider("controls", "camera_sensitivity", 0.4, 2.5, 0.1))
	_row(grid, "settings.edge_scroll", _toggle("controls", "edge_scroll"))
	for action: String in Settings.ACTIONS:
		var button := Button.new()
		button.name = "key_" + action
		button.text = Settings.key_name(action)
		button.tooltip_text = tr("settings.rebind_tip")
		button.pressed.connect(func() -> void: _wait_for_key(action))
		_key_buttons[action] = button
		_row(grid, "action." + action, button)
	return scroll


func _wait_for_key(action: String) -> void:
	_waiting_key = action
	for key: String in _key_buttons:
		(_key_buttons[key] as Button).text = Settings.key_name(key)
	(_key_buttons[action] as Button).text = tr("settings.press_key")


func _input(event: InputEvent) -> void:
	if _waiting_key.is_empty() or not visible:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		var key := (event as InputEventKey).keycode
		if key != KEY_ESCAPE:
			Settings.set_key(_waiting_key, key)
		var button: Button = _key_buttons.get(_waiting_key)
		if button != null:
			button.text = Settings.key_name(_waiting_key)
		_waiting_key = ""
		get_viewport().set_input_as_handled()
