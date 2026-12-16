extends Control
## Стартовая сцена: проверяет, что проект готов к запуску, и открывает главное меню.
##
## В свежем клоне нет `game/.godot/` (кэш классов `class_name`, список расширений,
## импортированные ресурсы) и не собрана библиотека расширения. Тогда каждый скрипт с
## типами проекта падает с ошибкой разбора, и вместо меню видна стена `SCRIPT ERROR`.
## Этот скрипт нарочно не ссылается ни на один класс проекта или расширения: он
## разбирается и без кэша, находит, чего не хватает, и пишет игроку, что запустить.
## Выпущенная сборка несёт пакет и библиотеку, проверка в ней проходит сразу.

const MENU_SCENE := "res://scenes/main_menu.tscn"
## Класс из расширения на Rust: есть только при загруженной библиотеке.
const EXTENSION_CLASS := &"StarsSession"
## Любой класс `class_name` проекта: есть в кэше только после импорта.
const PROJECT_CLASS := &"Texts"
## Импортированный ресурс: его `.import` в репозитории, сам файл появляется при импорте.
const IMPORT_PROBE := "res://icon.png.import"


func _ready() -> void:
	var problem := _problem()
	if problem.is_empty():
		get_tree().change_scene_to_file.call_deferred(MENU_SCENE)
		return
	var text := _message(problem)
	printerr(text)
	if DisplayServer.get_name() == "headless":
		get_tree().quit(1)
		return
	_show(text)


## Чего не хватает: «library», «import» или пустая строка, если всё на месте.
func _problem() -> String:
	if not ClassDB.class_exists(EXTENSION_CLASS):
		return "library"
	var known := false
	for entry: Dictionary in ProjectSettings.get_global_class_list():
		if entry.get("class") == PROJECT_CLASS:
			known = true
			break
	if not known or not _imported():
		return "import"
	return ""


## Импортированный файл пробного ресурса существует.
func _imported() -> bool:
	var config := ConfigFile.new()
	if config.load(IMPORT_PROBE) != OK:
		return false
	for key in config.get_section_keys("remap"):
		if key.begins_with("path") and FileAccess.file_exists(String(config.get_value("remap", key))):
			return true
	return false


## Сообщение на двух языках, родной язык системы первым. Класс текстов проекта здесь
## недоступен, поэтому строки записаны прямо в скрипте.
func _message(problem: String) -> String:
	var en := "Forgotten Stars is not built yet: "
	var ru := "Forgotten Stars ещё не собрана: "
	if problem == "library":
		en += "the game library (Rust extension) is not built or not loaded."
		ru += "библиотека игры (расширение на Rust) не собрана или не загружена."
	else:
		en += "the project has not been imported by Godot."
		ru += "проект не импортирован в Godot."
	en += "\nRun tools/run.sh (Windows: tools\\run.ps1) from the repository root:" \
		+ " it builds the library, imports the project and starts the game.\nSee README.md."
	ru += "\nЗапустите tools/run.sh (Windows: tools\\run.ps1) из корня репозитория:" \
		+ " он соберёт библиотеку, импортирует проект и запустит игру.\nПодробнее в README.ru.md."
	if OS.get_locale_language() == "ru":
		return ru + "\n\n" + en
	return en + "\n\n" + ru


func _show(text: String) -> void:
	var background := ColorRect.new()
	background.color = Color(0.05, 0.06, 0.1)
	background.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(background)
	var label := Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	label.offset_left = 80
	label.offset_right = -80
	add_child(label)
