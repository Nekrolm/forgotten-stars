class_name NewGamePanel
extends PanelContainer
## Подготовка партии: своя фракция (коротко о ней и справочник по кнопке «?»), от одного
## до трёх соперников (у каждого своя фракция или случайная и свой бот), карта сектора —
## готовая раскладка или собирают игроки; зерно — в свёрнутом разделе «Дополнительно».
##
## Одну фракцию дважды выбрать нельзя: занятые фракции в чужих списках неактивны.
## «Случайная» берёт любую свободную фракцию при старте. Правил здесь нет: настройки
## уходят в мост как есть, раскладку под число игроков выбирает ядро.

## Нажата «Назад».
signal back_pressed
## Партию пора начинать: настройки для `StarsSession.start`.
signal start_requested(config: Dictionary)
## Открыть справочник фракции.
signal reference_requested(faction: String)

## Уровни сложности соперника. Тестовые боты («random», «aggressive») в меню не
## показываются, их можно задать прямо в настройках партии.
const BOTS := ["easy", "normal", "hard"]
## Уровень по умолчанию — «обычный».
const DEFAULT_BOT := 1
const MODES := ["preset", "full"]
const MAX_OPPONENTS := 3
const RANDOM := ""

var factions: Array = []
## Соперники: `{"faction": id или "", "bot": индекс в BOTS}`.
var opponents: Array = [{"faction": RANDOM, "bot": DEFAULT_BOT}]

@onready var _faction: OptionButton = %FactionOption
@onready var _blurb: Label = %Blurb
@onready var _rows: VBoxContainer = %OpponentRows
@onready var _count: Label = %CountLabel
@onready var _mode: OptionButton = %ModeOption
@onready var _seed: LineEdit = %SeedEdit
@onready var _error: Label = %ErrorLabel


func _ready() -> void:
	%BackButton.pressed.connect(func() -> void: back_pressed.emit())
	%StartButton.pressed.connect(_on_start)
	%ReferenceButton.pressed.connect(func() -> void:
		reference_requested.emit(own_faction()))
	%MinusButton.pressed.connect(func() -> void: set_opponent_count(opponents.size() - 1))
	%PlusButton.pressed.connect(func() -> void: set_opponent_count(opponents.size() + 1))
	%AdvancedButton.toggled.connect(func(on: bool) -> void:
		%Advanced.visible = on
		_refresh_advanced())
	_faction.item_selected.connect(func(_index: int) -> void: _refresh())


## Список фракций из данных игры. Вызывается до показа.
func setup(faction_ids: Array) -> void:
	factions = faction_ids.duplicate()
	refresh_texts()


func own_faction() -> String:
	return String(factions[maxi(_faction.selected, 0)]) if not factions.is_empty() else ""


## Перестроить подписи (смена языка).
func refresh_texts() -> void:
	var own := maxi(_faction.selected, 0)
	_faction.clear()
	for faction: String in factions:
		_faction.add_icon_item(FactionMark.texture(faction), tr("faction." + faction))
	if not factions.is_empty():
		_faction.select(mini(own, factions.size() - 1))
	var mode := maxi(_mode.selected, 0)
	_mode.clear()
	for id: String in MODES:
		_mode.add_item(tr("ui.setup_" + id))
		_mode.set_item_tooltip(_mode.item_count - 1, tr("ui.setup_" + id + "_tip"))
	_mode.select(mode)
	_seed.placeholder_text = tr("ui.seed_hint")
	_refresh_advanced()
	_refresh()


func _refresh_advanced() -> void:
	%AdvancedButton.text = ("▾ " if %Advanced.visible else "▸ ") + tr("ui.advanced")


func set_opponent_count(count: int) -> void:
	count = clampi(count, 1, mini(MAX_OPPONENTS, factions.size() - 1))
	while opponents.size() < count:
		opponents.append({"faction": RANDOM, "bot": DEFAULT_BOT})
	while opponents.size() > count:
		opponents.pop_back()
	_refresh()


## Выбрать фракцию соперника (`""` — случайная) и уровень бота. Для тестов и снимков.
func set_opponent(index: int, faction: String, bot := DEFAULT_BOT) -> void:
	if index < 0 or index >= opponents.size():
		return
	opponents[index] = {"faction": faction, "bot": bot}
	_refresh()


func _refresh() -> void:
	if factions.is_empty():
		return
	var own := own_faction()
	_blurb.text = tr("faction_blurb." + own)
	# Своя фракция у соперника сбрасывается на случайную; занятые фракции повторить нельзя.
	var taken := [own]
	for opponent: Dictionary in opponents:
		var faction := String(opponent["faction"])
		if faction != RANDOM and taken.has(faction):
			opponent["faction"] = RANDOM
		elif faction != RANDOM:
			taken.append(faction)
	_count.text = str(opponents.size())
	%MinusButton.disabled = opponents.size() <= 1
	%PlusButton.disabled = opponents.size() >= mini(MAX_OPPONENTS, factions.size() - 1)
	for child in _rows.get_children():
		_rows.remove_child(child)
		child.queue_free()
	for index in opponents.size():
		_rows.add_child(_opponent_row(index, taken))
	_error.text = ""
	_error.visible = false


func _opponent_row(index: int, taken: Array) -> Control:
	var opponent: Dictionary = opponents[index]
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var number := Label.new()
	number.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	number.text = "%d." % (index + 1)
	number.custom_minimum_size.x = 26
	number.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(number)
	var spacer := Control.new()
	spacer.custom_minimum_size.x = 96
	row.add_child(spacer)
	var faction := OptionButton.new()
	faction.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	faction.custom_minimum_size = Vector2(0, 34)
	faction.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	faction.add_item(tr("ui.random_faction"))
	var selected := 0
	for id_index in factions.size():
		var id := String(factions[id_index])
		faction.add_icon_item(FactionMark.texture(id), tr("faction." + id))
		var item := faction.item_count - 1
		if id == String(opponent["faction"]):
			selected = item
		elif taken.has(id):
			faction.set_item_disabled(item, true)
	faction.select(selected)
	faction.item_selected.connect(func(item: int) -> void:
		set_opponent(index, RANDOM if item == 0 else String(factions[item - 1]), int(opponent["bot"])))
	row.add_child(faction)
	var bot := OptionButton.new()
	bot.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	bot.custom_minimum_size = Vector2(130, 34)
	for id: String in BOTS:
		bot.add_item(tr("ui.bot_" + id))
		bot.set_item_tooltip(bot.item_count - 1, tr("ui.bot_" + id + "_tip"))
	bot.select(int(opponent["bot"]))
	bot.item_selected.connect(func(item: int) -> void: opponents[index]["bot"] = item)
	row.add_child(bot)
	return row


## Настройки партии по выбору. Случайные фракции берутся из свободных.
func config() -> Dictionary:
	var seed_text := _seed.text.strip_edges()
	var seed_value := randi() if seed_text.is_empty() else absi(seed_text.to_int())
	var chosen := [own_faction()]
	for opponent: Dictionary in opponents:
		if String(opponent["faction"]) != RANDOM:
			chosen.append(String(opponent["faction"]))
	var free := factions.filter(func(id: String) -> bool: return not chosen.has(id))
	free.shuffle()
	var result_factions := [own_faction()]
	var seats := ["human"]
	for opponent: Dictionary in opponents:
		var faction := String(opponent["faction"])
		if faction == RANDOM:
			faction = String(free.pop_back())
		result_factions.append(faction)
		seats.append(BOTS[int(opponent["bot"])])
	return {"seed": seed_value, "seats": seats, "factions": result_factions,
		"mode": MODES[maxi(_mode.selected, 0)]}


func _on_start() -> void:
	var seed_text := _seed.text.strip_edges()
	if not seed_text.is_empty() and not seed_text.is_valid_int():
		_error.text = tr("ui.seed_invalid")
		_error.visible = true
		return
	start_requested.emit(config())
