class_name NetPanel
extends PanelContainer
## Сетевая игра в главном меню: создать стол (настройки, порт, пароль) или подключиться
## (адрес, порт, имя, пароль). Две вкладки, под каждой только её поля; зерно спрятано
## в «Дополнительно», как в подготовке одиночной партии. Ошибка — одной строкой, когда она
## есть. Сама сеть — в [LobbyPanel] и в мосте: панель только собирает настройки.

## Нажата «Назад».
signal back_pressed
## Создать стол: `{"name", "room": {...}, "port", "password"}` или продолжить
## сохранённую сетевую партию: `{"name", "resume": true, "port", "password"}`.
signal host_requested(options: Dictionary)
## Подключиться: `{"name", "address", "port", "password"}`.
signal join_requested(options: Dictionary)

const DEFAULT_PORT := 7777
const MODES := ["preset", "full"]
## Часы хода: выкл. или секунды на решение и запас на партию.
const TIMERS := [{}, {"decision_secs": 60, "reserve_secs": 300}, {"decision_secs": 120, "reserve_secs": 600}]
const TIMER_KEYS := ["net.timer_off", "net.timer_fast", "net.timer_slow"]
const SETTINGS_PATH := "user://network.cfg"

var players := 2
## Есть ли сохранённая сетевая партия хозяина: показать «Продолжить».
var can_resume := false

var _host_tab: Button
var _join_tab: Button
var _host_page: VBoxContainer
var _join_page: VBoxContainer
var _name: LineEdit
var _count: Label
var _mode: OptionButton
var _timer: OptionButton
var _host_port: LineEdit
var _host_password: LineEdit
var _seed: LineEdit
var _advanced: Control
var _advanced_button: Button
var _address: LineEdit
var _join_port: LineEdit
var _join_password: LineEdit
var _error: Label
var _go: Button
var _resume: Button


func _ready() -> void:
	custom_minimum_size = Vector2(440, 0)
	var pad := MarginContainer.new()
	for side: String in ["left", "right"]:
		pad.add_theme_constant_override("margin_" + side, 18)
	pad.add_theme_constant_override("margin_top", 14)
	pad.add_theme_constant_override("margin_bottom", 16)
	add_child(pad)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 10)
	pad.add_child(column)
	var heading := Label.new()
	heading.text = "net.title"
	heading.add_theme_font_size_override("font_size", 22)
	heading.add_theme_color_override("font_color", Color(0.96, 0.92, 0.8))
	column.add_child(heading)

	var tabs := HBoxContainer.new()
	tabs.add_theme_constant_override("separation", 6)
	var group := ButtonGroup.new()
	_host_tab = _tab("net.host", group)
	_join_tab = _tab("net.join", group)
	tabs.add_child(_host_tab)
	tabs.add_child(_join_tab)
	column.add_child(tabs)
	_name = _line("net.name_hint")
	_name.max_length = 20
	column.add_child(_row("net.name", _name))

	_host_page = VBoxContainer.new()
	_host_page.add_theme_constant_override("separation", 10)
	column.add_child(_host_page)
	var counter := HBoxContainer.new()
	counter.add_theme_constant_override("separation", 8)
	var minus := Button.new()
	minus.name = "Minus"
	minus.text = "−"
	minus.custom_minimum_size = Vector2(34, 32)
	minus.pressed.connect(func() -> void: set_players(players - 1))
	_count = Label.new()
	_count.custom_minimum_size.x = 24
	_count.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_count.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	var plus := Button.new()
	plus.name = "Plus"
	plus.text = "+"
	plus.custom_minimum_size = Vector2(34, 32)
	plus.pressed.connect(func() -> void: set_players(players + 1))
	counter.add_child(minus)
	counter.add_child(_count)
	counter.add_child(plus)
	_host_page.add_child(_row("net.players", counter))
	_mode = OptionButton.new()
	_mode.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_host_page.add_child(_row("ui.setup_mode", _mode))
	_timer = OptionButton.new()
	_timer.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_host_page.add_child(_row("net.timer", _timer))
	_host_port = _line("")
	_host_port.text = str(DEFAULT_PORT)
	_host_page.add_child(_row("net.port", _host_port))
	_host_password = _line("net.password_hint")
	_host_password.secret = true
	_host_page.add_child(_row("net.password", _host_password))
	_advanced_button = Button.new()
	_advanced_button.flat = true
	_advanced_button.toggle_mode = true
	_advanced_button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_advanced_button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_advanced_button.toggled.connect(func(on: bool) -> void:
		_advanced.visible = on
		_refresh_advanced())
	_host_page.add_child(_advanced_button)
	_seed = _line("ui.seed_hint")
	_advanced = _row("ui.seed", _seed)
	_advanced.visible = false
	_host_page.add_child(_advanced)

	_join_page = VBoxContainer.new()
	_join_page.add_theme_constant_override("separation", 10)
	column.add_child(_join_page)
	_address = _line("net.address_hint")
	_join_page.add_child(_row("net.address", _address))
	_join_port = _line("")
	_join_port.text = str(DEFAULT_PORT)
	_join_page.add_child(_row("net.port", _join_port))
	_join_password = _line("net.password_hint")
	_join_password.secret = true
	_join_page.add_child(_row("net.password", _join_password))

	_error = Label.new()
	_error.visible = false
	_error.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_error.custom_minimum_size.x = 400
	_error.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_error.add_theme_color_override("font_color", Color(1, 0.6, 0.5))
	column.add_child(_error)
	_resume = Button.new()
	_resume.text = "net.resume"
	_resume.tooltip_text = "net.resume_tip"
	_resume.custom_minimum_size = Vector2(0, 38)
	_resume.pressed.connect(_on_resume)
	column.add_child(_resume)
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 10)
	var back := Button.new()
	back.text = "ui.back"
	back.custom_minimum_size = Vector2(120, 44)
	back.pressed.connect(func() -> void: back_pressed.emit())
	_go = Button.new()
	_go.name = "GoButton"
	_go.custom_minimum_size = Vector2(0, 44)
	_go.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_go.pressed.connect(_on_go)
	buttons.add_child(back)
	buttons.add_child(_go)
	column.add_child(buttons)
	_host_tab.pressed.connect(_refresh)
	_join_tab.pressed.connect(_refresh)
	_load_fields()
	_host_tab.button_pressed = true
	refresh_texts()


func _tab(key: String, group: ButtonGroup) -> Button:
	var button := Button.new()
	button.text = key
	button.toggle_mode = true
	button.button_group = group
	button.custom_minimum_size = Vector2(150, 34)
	return button


func _line(placeholder: String) -> LineEdit:
	var line := LineEdit.new()
	line.custom_minimum_size = Vector2(0, 36)
	line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.placeholder_text = placeholder
	return line


func _row(key: String, field: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var label := Label.new()
	label.text = key
	label.custom_minimum_size.x = 130
	row.add_child(label)
	field.size_flags_horizontal = Control.SIZE_EXPAND_FILL if not field is HBoxContainer else 0
	row.add_child(field)
	return row


## Перестроить подписи списков (смена языка).
func refresh_texts() -> void:
	var mode := maxi(_mode.selected, 0)
	_mode.clear()
	for id: String in MODES:
		_mode.add_item(tr("ui.setup_" + id))
	_mode.select(mode)
	var timer := maxi(_timer.selected, 0)
	_timer.clear()
	for key: String in TIMER_KEYS:
		_timer.add_item(tr(key))
	_timer.select(timer)
	_refresh_advanced()
	_refresh()


func _refresh_advanced() -> void:
	_advanced_button.text = ("▾ " if _advanced.visible else "▸ ") + tr("ui.advanced")


func _refresh() -> void:
	var hosting := _host_tab.button_pressed
	_host_page.visible = hosting
	_join_page.visible = not hosting
	_go.text = tr("net.create" if hosting else "net.connect")
	_resume.visible = hosting and can_resume
	_count.text = str(players)
	show_error("")


## Открыть вкладку: `host` или `join`.
func open_tab(tab: String) -> void:
	_host_tab.button_pressed = tab == "host"
	_join_tab.button_pressed = tab != "host"
	_refresh()


func set_players(count: int) -> void:
	players = clampi(count, 2, 4)
	_count.text = str(players)


## Строка ошибки: пустой текст прячет её.
func show_error(text: String) -> void:
	_error.text = text
	_error.visible = not text.is_empty()


## Заполнить поля для тестов и снимков.
func fill(values: Dictionary) -> void:
	for key: String in values:
		match key:
			"name": _name.text = String(values[key])
			"address": _address.text = String(values[key])
			"port":
				_host_port.text = str(values[key])
				_join_port.text = str(values[key])
			"password":
				_host_password.text = String(values[key])
				_join_password.text = String(values[key])
			"timer": _timer.select(int(values[key]))
			"mode": _mode.select(MODES.find(values[key]))
			"players": set_players(int(values[key]))


func _port(line: LineEdit) -> int:
	var text := line.text.strip_edges()
	if not text.is_valid_int() or int(text) < 0 or int(text) > 65535:
		return -1
	return int(text)


func player_name() -> String:
	var text := _name.text.strip_edges()
	return text if not text.is_empty() else tr("net.default_name")


## Настройки стола по полям или пустой словарь при ошибке (она уже показана).
func host_options() -> Dictionary:
	var port := _port(_host_port)
	if port < 0:
		show_error(tr("net.bad_port"))
		return {}
	var room := {"players": players, "mode": MODES[maxi(_mode.selected, 0)]}
	var seed_text := _seed.text.strip_edges()
	if not seed_text.is_empty():
		if not seed_text.is_valid_int():
			show_error(tr("ui.seed_invalid"))
			return {}
		room["seed"] = absi(seed_text.to_int())
	var timer: Dictionary = TIMERS[maxi(_timer.selected, 0)]
	if not timer.is_empty():
		room["timer"] = timer
	return {"name": player_name(), "room": room, "port": port, "password": _host_password.text}


func join_options() -> Dictionary:
	var port := _port(_join_port)
	var address := _address.text.strip_edges()
	if address.is_empty():
		show_error(tr("net.no_address"))
		return {}
	if port <= 0:
		show_error(tr("net.bad_port"))
		return {}
	return {"name": player_name(), "address": address, "port": port, "password": _join_password.text}


func _on_go() -> void:
	show_error("")
	var options := host_options() if _host_tab.button_pressed else join_options()
	if options.is_empty():
		return
	_save_fields()
	if _host_tab.button_pressed:
		host_requested.emit(options)
	else:
		join_requested.emit(options)


func _on_resume() -> void:
	var port := _port(_host_port)
	if port < 0:
		show_error(tr("net.bad_port"))
		return
	_save_fields()
	host_requested.emit({"name": player_name(), "resume": true, "port": port,
		"password": _host_password.text})


## Поля запоминаются между запусками (кроме паролей).
func _save_fields() -> void:
	var config := ConfigFile.new()
	config.load(SETTINGS_PATH)
	config.set_value("net", "name", _name.text)
	config.set_value("net", "address", _address.text)
	config.set_value("net", "host_port", _host_port.text)
	config.set_value("net", "join_port", _join_port.text)
	config.save(SETTINGS_PATH)


func _load_fields() -> void:
	var config := ConfigFile.new()
	if config.load(SETTINGS_PATH) != OK:
		return
	_name.text = String(config.get_value("net", "name", ""))
	_address.text = String(config.get_value("net", "address", ""))
	_host_port.text = String(config.get_value("net", "host_port", str(DEFAULT_PORT)))
	_join_port.text = String(config.get_value("net", "join_port", str(DEFAULT_PORT)))


## Токен места для сервера `address:port`: вернуться за стол после перезапуска игры.
static func token_for(address: String, port: int) -> String:
	var config := ConfigFile.new()
	if config.load(SETTINGS_PATH) != OK:
		return ""
	return String(config.get_value("tokens", "%s_%d" % [address.replace(":", "_"), port], ""))


static func remember_token(address: String, port: int, token: String) -> void:
	var config := ConfigFile.new()
	config.load(SETTINGS_PATH)
	config.set_value("tokens", "%s_%d" % [address.replace(":", "_"), port], token)
	config.save(SETTINGS_PATH)
