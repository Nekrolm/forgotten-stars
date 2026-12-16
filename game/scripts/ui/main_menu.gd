extends Node3D
## Главное меню: новая партия (своя фракция, фракция и бот соперника, зерно), продолжение
## сохранённой партии, язык, выход. Фон — медленно вращающиеся планета и корабль-заглушка.
##
## Партия идёт по раскладке дуэли; любая пара фракций подстраивает её под себя в ядре.
## Человек сидит на месте 0, соперник на месте 1.

const BOTS := ["random", "aggressive"]

var _factions: Array = []

@onready var _planet: MeshInstance3D = $Planet
@onready var _ship_pivot: Node3D = $ShipPivot
@onready var _version_label: Label = %VersionLabel
@onready var _main: Control = %MainButtons
@onready var _setup: Control = %SetupPanel
@onready var _continue: Button = %ContinueButton
@onready var _faction: OptionButton = %FactionOption
@onready var _rival: OptionButton = %RivalOption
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
	for faction: Dictionary in content.get("factions", []):
		_factions.append(String(faction["id"]))
	_show_setup(false)
	_refresh_texts()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_refresh_texts()


func _refresh_texts() -> void:
	_version_label.text = Texts.fmt("ui.core_version", {"version": StarsCore.version()})
	for pair: Array in [[_faction, 0], [_rival, 1]]:
		var option: OptionButton = pair[0]
		var index := option.selected if option.selected >= 0 else int(pair[1])
		option.clear()
		for faction: String in _factions:
			option.add_item(tr("faction." + faction))
		option.select(mini(index, _factions.size() - 1))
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
	if _faction.selected == _rival.selected:
		_error.text = tr("ui.same_faction")
		return
	var factions := [_factions[_faction.selected], _factions[_rival.selected]]
	var seats := ["human", BOTS[_bot.selected]]
	Launch.new_game({"seed": absi(seed_value), "seats": seats, "factions": factions})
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
