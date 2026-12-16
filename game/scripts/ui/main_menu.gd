extends Node3D
## Главное меню: новая партия (своя фракция, соперник, зерно), продолжение сохранённой
## партии, язык, выход. Фон — медленно вращающиеся планета и корабль-заглушка.

const BOTS := ["random", "aggressive"]

var _factions: Array = []

@onready var _planet: MeshInstance3D = $Planet
@onready var _ship_pivot: Node3D = $ShipPivot
@onready var _version_label: Label = %VersionLabel
@onready var _main: Control = %MainButtons
@onready var _setup: Control = %SetupPanel
@onready var _continue: Button = %ContinueButton
@onready var _faction: OptionButton = %FactionOption
@onready var _bot: OptionButton = %BotOption
@onready var _seed: LineEdit = %SeedEdit
@onready var _error: Label = %ErrorLabel


func _ready() -> void:
	Texts.ensure_loaded()
	%NewGameButton.pressed.connect(_show_setup.bind(true))
	%BackButton.pressed.connect(_show_setup.bind(false))
	%StartButton.pressed.connect(_on_start)
	%LanguageButton.pressed.connect(_on_language)
	%QuitButton.pressed.connect(func() -> void: get_tree().quit())
	_continue.pressed.connect(_on_continue)
	var content: Dictionary = JSON.parse_string(StarsSession.content())
	for setup: Dictionary in content.get("setups", []):
		if setup["id"] == "duel":
			_factions = setup["factions"]
	_show_setup(false)
	_refresh_texts()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_refresh_texts()


func _refresh_texts() -> void:
	_version_label.text = Texts.fmt("ui.core_version", {"version": StarsCore.version()})
	var faction_index := maxi(_faction.selected, 0)
	_faction.clear()
	for faction: String in _factions:
		_faction.add_item(tr("faction." + faction))
	_faction.select(faction_index)
	var bot_index := maxi(_bot.selected, 0)
	_bot.clear()
	for bot: String in BOTS:
		_bot.add_item(tr("ui.bot_" + bot))
	_bot.select(bot_index)
	_seed.placeholder_text = tr("ui.seed_hint")
	_continue.disabled = not FileAccess.file_exists(GameClient.AUTOSAVE_PATH)


func _show_setup(visible_setup: bool) -> void:
	_main.visible = not visible_setup
	_setup.visible = visible_setup
	_error.text = ""


func _on_language() -> void:
	Texts.set_locale("en" if Texts.locale().begins_with("ru") else "ru")


func _on_start() -> void:
	var seed_text := _seed.text.strip_edges()
	var seed_value := randi() if seed_text.is_empty() else seed_text.to_int()
	if not seed_text.is_empty() and not seed_text.is_valid_int():
		_error.text = tr("ui.seed")
		return
	var human := _faction.selected
	var seats: Array = []
	for index in _factions.size():
		seats.append("human" if index == human else BOTS[_bot.selected])
	Launch.new_game({"seed": absi(seed_value), "seats": seats})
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
