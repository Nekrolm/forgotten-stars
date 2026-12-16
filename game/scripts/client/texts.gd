class_name Texts
extends RefCounted
## Локализация: тексты по ключам из `content/text/*.toml`, которые отдаёт мост.
##
## [method ensure_loaded] строит для каждого языка перевод Godot (`Translation`) с ключами
## вида `таблица.ключ`, например `unit.watcher` или `ui.new_game`. Дальше все строки берутся
## через `tr()`, а `Control` с текстом-ключом переводится сам. Подстановки в строках пишутся
## как `{имя}` и заполняются через [method fmt]. Выбранный язык хранится в настройках
## пользователя ([Settings]). См. `docs/client.md`, «Локализация».

static var _loaded := false


## Загрузить тексты всех языков из моста и включить сохранённый язык. Повторный вызов
## ничего не делает.
static func ensure_loaded() -> void:
	if _loaded or not ClassDB.class_exists("StarsSession"):
		return
	_loaded = true
	var locales: Array = JSON.parse_string(StarsSession.locales())
	for code: String in locales:
		var texts: Dictionary = JSON.parse_string(StarsSession.texts(code))
		var translation := Translation.new()
		translation.locale = code
		for key: String in texts:
			translation.add_message(key, texts[key])
		TranslationServer.add_translation(translation)
	var code := String(Settings.value("interface", "locale"))
	if code.is_empty():
		code = "ru" if OS.get_locale_language() == "ru" else "en"
	TranslationServer.set_locale(code)
	# Узлы, уже стоящие в дереве (меню), перевели свои ключи при входе, когда переводов ещё
	# не было. Смена языка их обновила бы, но если язык системы уже `en`, смены нет:
	# сообщаем о переводе сами, после `_ready` вызвавшей сцены, как и при смене языка.
	var tree := Engine.get_main_loop() as SceneTree
	if tree != null and tree.root != null:
		tree.root.propagate_notification.call_deferred(Node.NOTIFICATION_TRANSLATION_CHANGED)


static func locale() -> String:
	return TranslationServer.get_locale()


## Переключить язык. Выбор запоминают настройки ([Settings], раздел `interface`). Узлы
## узнают о смене через `NOTIFICATION_TRANSLATION_CHANGED`.
static func set_locale(code: String) -> void:
	TranslationServer.set_locale(code)


static func text(key: String) -> String:
	return String(TranslationServer.translate(key))


## Есть ли текст для ключа в текущем языке.
static func has(key: String) -> bool:
	return text(key) != key


## Текст по ключу с подстановками `{имя}`.
static func fmt(key: String, params: Dictionary = {}) -> String:
	var value := text(key)
	if params.is_empty():
		return value
	return value.format(params)
