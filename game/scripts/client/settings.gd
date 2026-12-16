class_name Settings
extends RefCounted
## Настройки игрока: скорость показа, заставка боя, графика, язык, звук, управление.
## Хранятся в `user://settings.cfg` (ConfigFile), применяются сразу при изменении.
##
## Значения по разделам — [constant DEFAULTS]. [method apply] переносит их туда, где они
## действуют: [Presentation] (качество, заставка), окно (вертикальная синхронизация, режим
## окна, масштаб интерфейса), язык ([Texts]), громкость шин звука, действия клавиатуры
## ([constant ACTIONS]). Скорость показа и пауза ботов читаются экраном партии.

const PATH := "user://settings.cfg"
const DEFAULTS := {
	"game": {"anim_speed": 1.0, "bot_pause": 0.35, "versus_intro": true},
	"graphics": {"quality": "high", "vsync": true, "window_mode": "windowed", "ui_scale": 1.0},
	"interface": {"locale": "", "hints": true, "first_game": true},
	"audio": {"master": 0.8, "music": 0.55, "sfx": 0.8, "ui": 0.5},
	"controls": {"camera_sensitivity": 1.0, "edge_scroll": false},
	"keys": {},
}
const QUALITIES := ["high", "low"]
const WINDOW_MODES := ["windowed", "maximized", "fullscreen"]
const UI_SCALES := [0.85, 1.0, 1.15, 1.3]
const ANIM_SPEEDS := [0.5, 0.75, 1.0, 1.5, 2.0]
const BOT_PAUSES := [0.0, 0.2, 0.35, 0.6, 1.0]
## Действия клавиатуры, которые можно переназначить, и клавиши по умолчанию (основная
## и запасная). Камера, пропуск показа, журнал, обзор, справочник.
const ACTIONS := {
	"camera_forward": [KEY_W, KEY_UP],
	"camera_back": [KEY_S, KEY_DOWN],
	"camera_left": [KEY_A, KEY_LEFT],
	"camera_right": [KEY_D, KEY_RIGHT],
	"camera_rotate_left": [KEY_Q, KEY_NONE],
	"camera_rotate_right": [KEY_E, KEY_NONE],
	"camera_zoom_in": [KEY_R, KEY_EQUAL],
	"camera_zoom_out": [KEY_F, KEY_MINUS],
	"camera_overview": [KEY_HOME, KEY_NONE],
	"skip_show": [KEY_SPACE, KEY_NONE],
	"toggle_log": [KEY_L, KEY_NONE],
	"open_reference": [KEY_F1, KEY_NONE],
}

## Путь файла (тесты подменяют его).
static var path := PATH
static var _values: Dictionary = {}
static var _loaded := false


static func value(section: String, key: String) -> Variant:
	_ensure()
	return _values.get(section, {}).get(key, DEFAULTS.get(section, {}).get(key))


## Изменить значение: применить и сохранить.
static func set_value(section: String, key: String, new_value: Variant) -> void:
	_ensure()
	if not _values.has(section):
		_values[section] = {}
	_values[section][key] = new_value
	apply()
	save()


## Вернуть все настройки к значениям по умолчанию: применить и сохранить.
static func reset_to_defaults() -> void:
	reset()
	apply()
	save()


static func reset() -> void:
	_values = {}
	for section: String in DEFAULTS:
		_values[section] = (DEFAULTS[section] as Dictionary).duplicate()
	_loaded = true


static func _ensure() -> void:
	if not _loaded:
		load_settings()


## Прочитать файл настроек (нет файла — значения по умолчанию).
static func load_settings() -> void:
	reset()
	var config := ConfigFile.new()
	if config.load(path) != OK:
		return
	for section: String in DEFAULTS:
		if not config.has_section(section):
			continue
		for key: String in config.get_section_keys(section):
			var stored: Variant = config.get_value(section, key)
			var default: Variant = DEFAULTS[section].get(key)
			# Чужие типы (испорченный файл) не принимаются.
			if section == "keys" or default == null or typeof(stored) == typeof(default) \
					or (typeof(default) == TYPE_FLOAT and typeof(stored) == TYPE_INT):
				_values[section][key] = stored


static func save() -> void:
	var config := ConfigFile.new()
	for section: String in _values:
		for key: String in _values[section]:
			config.set_value(section, key, _values[section][key])
	config.save(path)


## Перенести настройки туда, где они действуют.
static func apply() -> void:
	_ensure()
	Presentation.quality = String(value("graphics", "quality"))
	Presentation.versus_enabled = bool(value("game", "versus_intro"))
	var locale := String(value("interface", "locale"))
	if not locale.is_empty() and Texts.locale() != locale:
		Texts.set_locale(locale)
	_apply_audio()
	apply_actions()
	if Presentation.is_headless():
		return
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED if bool(value("graphics", "vsync"))
		else DisplayServer.VSYNC_DISABLED)
	var mode := String(value("graphics", "window_mode"))
	var wanted := DisplayServer.WINDOW_MODE_WINDOWED
	match mode:
		"maximized":
			wanted = DisplayServer.WINDOW_MODE_MAXIMIZED
		"fullscreen":
			wanted = DisplayServer.WINDOW_MODE_FULLSCREEN
	if DisplayServer.window_get_mode() != wanted:
		DisplayServer.window_set_mode(wanted)
	var tree := Engine.get_main_loop() as SceneTree
	if tree != null:
		tree.root.content_scale_factor = float(value("graphics", "ui_scale"))


static func _apply_audio() -> void:
	Sound.ensure_buses()
	for pair: Array in [["Master", "master"], ["Music", "music"], ["SFX", "sfx"], ["UI", "ui"]]:
		var index := AudioServer.get_bus_index(String(pair[0]))
		if index < 0:
			continue
		var level := clampf(float(value("audio", String(pair[1]))), 0.0, 1.0)
		AudioServer.set_bus_mute(index, level <= 0.001)
		AudioServer.set_bus_volume_db(index, linear_to_db(maxf(level, 0.001)))


## Громкость шины, как её видит игрок (0–1).
static func bus_level(bus: String) -> float:
	return float(value("audio", bus))


# --- Клавиши -------------------------------------------------------------------------------

## Клавиша действия: переназначенная игроком или по умолчанию.
static func key_for(action: String) -> Key:
	var keys: Dictionary = _values.get("keys", {}) if _loaded else {}
	if keys.has(action):
		return int(keys[action]) as Key
	return ACTIONS[action][0]


static func set_key(action: String, key: Key) -> void:
	_ensure()
	_values["keys"][action] = int(key)
	apply_actions()
	save()


## Завести действия клавиатуры в InputMap: основная клавиша (своя или по умолчанию)
## и запасная.
static func apply_actions() -> void:
	for action: String in ACTIONS:
		if not InputMap.has_action(action):
			InputMap.add_action(action)
		InputMap.action_erase_events(action)
		var keys: Array = [key_for(action), ACTIONS[action][1]]
		for key: Key in keys:
			if key == KEY_NONE:
				continue
			var event := InputEventKey.new()
			event.keycode = key
			InputMap.action_add_event(action, event)


static func key_name(action: String) -> String:
	return OS.get_keycode_string(key_for(action))
