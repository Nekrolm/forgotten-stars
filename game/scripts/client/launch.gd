class_name Launch
extends RefCounted
## Что запускать при переходе из главного меню в партию: новая партия или продолжение.
##
## Сцены меняются через `change_scene_to_file`, поэтому настройки передаются через
## статические поля, а не через узлы.

const GAME_SCENE := "res://scenes/game.tscn"
const MENU_SCENE := "res://scenes/main_menu.tscn"
## Автосохранение сетевой партии у хозяина (пишет сервер).
const NET_SAVE := "user://net_autosave.json"

## Настройки новой партии для `StarsSession.start` или пустой словарь.
static var config: Dictionary = {}
## Текст сохранения для `StarsSession.resume` или пустая строка.
static var save_text := ""
## Сетевая партия: клиент, прошедший лобби, и сервер, если эта игра его держит.
static var net: StarsNetClient
static var net_host: StarsNetHost
## Партия — обучение: экран партии показывает подсказки и совет ([Tutor]).
static var tutorial := false
## Самопроверка выпущенной сборки (`-- --self-test`): человек отвечает советом ядра,
## показ пропускается, по концу партии игра выходит с кодом 0.
static var self_test := false


static func new_game(settings: Dictionary) -> void:
	config = settings
	save_text = ""
	tutorial = false
	end_network()


## Обучающая партия ([Tutorial]).
static func tutorial_game() -> void:
	new_game(Tutorial.CONFIG.duplicate())
	tutorial = true


static func continue_game(text: String) -> void:
	config = {}
	save_text = text
	end_network()


## Перейти в сетевую партию: клиент уже в партии (лобби позади).
static func network_game(client: StarsNetClient, host: StarsNetHost) -> void:
	config = {}
	save_text = ""
	tutorial = false
	net = client
	net_host = host


## Уйти из сетевой партии: клиент прощается, свой сервер останавливается с сохранением.
static func end_network() -> void:
	if net != null:
		net.leave()
	if net_host != null:
		net_host.stop()
	net = null
	net_host = null
