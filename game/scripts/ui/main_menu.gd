extends Node3D
## Главное меню: новая партия, продолжение сохранённой партии, язык, выход. Фон —
## медленно вращающиеся планета и корабль-заглушка.
##
## «Новая игра» открывает подготовку партии ([NewGamePanel]): своя фракция, от одного
## до трёх соперников с фракциями и ботами, карта сектора, зерно. Справочник фракции
## открывается по кнопке «?» рядом с выбором фракции.

var _factions: Array = []
var _content: Dictionary = {}

@onready var _planet: MeshInstance3D = $Planet
@onready var _ship_pivot: Node3D = $ShipPivot
@onready var _version_label: Label = %VersionLabel
@onready var _main: Control = %MainButtons
@onready var _setup: NewGamePanel = %SetupPanel
@onready var _reference: FactionPanel = %Reference
@onready var _continue: Button = %ContinueButton


func _ready() -> void:
	Texts.ensure_loaded()
	%NewGameButton.pressed.connect(_show_setup.bind(true))
	%LanguageButton.pressed.connect(_on_language)
	%QuitButton.pressed.connect(func() -> void: get_tree().quit())
	_continue.pressed.connect(_on_continue)
	_setup.back_pressed.connect(_show_setup.bind(false))
	_setup.start_requested.connect(_on_start)
	_setup.reference_requested.connect(func(faction: String) -> void:
		_reference.open_reference(faction, _content))
	_content = JSON.parse_string(StarsSession.content())
	for faction: Dictionary in _content.get("factions", []):
		_factions.append(String(faction["id"]))
	_setup.setup(_factions)
	_show_setup(false)
	_refresh_texts()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_refresh_texts()


func _refresh_texts() -> void:
	_version_label.text = Texts.fmt("ui.core_version", {"version": StarsCore.version()})
	_setup.refresh_texts()
	_continue.disabled = not FileAccess.file_exists(GameClient.AUTOSAVE_PATH)


func _show_setup(visible_setup: bool) -> void:
	_main.visible = not visible_setup
	_setup.visible = visible_setup
	_reference.visible = false


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and (event as InputEventKey).keycode == KEY_ESCAPE:
		if _reference.visible:
			_reference.visible = false
		elif _setup.visible:
			_show_setup(false)


func _on_language() -> void:
	Texts.set_locale("en" if Texts.locale().begins_with("ru") else "ru")


func _on_start(config: Dictionary) -> void:
	Launch.new_game(config)
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


func _on_continue() -> void:
	var text := FileAccess.get_file_as_string(GameClient.AUTOSAVE_PATH)
	if text.is_empty():
		return
	Launch.continue_game(text)
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


func _process(delta: float) -> void:
	_planet.rotate_y(delta * 0.05)
	_ship_pivot.rotate_y(delta * 0.12)
