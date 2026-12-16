class_name Launch
extends RefCounted
## Что запускать при переходе из главного меню в партию: новая партия или продолжение.
##
## Сцены меняются через `change_scene_to_file`, поэтому настройки передаются через
## статические поля, а не через узлы.

const GAME_SCENE := "res://scenes/game.tscn"
const MENU_SCENE := "res://scenes/main_menu.tscn"

## Настройки новой партии для `StarsSession.start` или пустой словарь.
static var config: Dictionary = {}
## Текст сохранения для `StarsSession.resume` или пустая строка.
static var save_text := ""


static func new_game(settings: Dictionary) -> void:
	config = settings
	save_text = ""


static func continue_game(text: String) -> void:
	config = {}
	save_text = text
