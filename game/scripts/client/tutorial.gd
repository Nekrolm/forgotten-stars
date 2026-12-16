class_name Tutorial
extends RefCounted
## Обучение: настройки обучающей партии, таблица подсказок и что уже показано.
##
## Обучающая партия — обычная партия на двоих по готовой раскладке с постоянным зерном
## против лёгкого бота. Правил здесь нет: подсказки только отзываются на те же запросы
## решений и события, что приходят в любой партии, и называют раздел справочника. Какой
## вариант подсветить, решает советчик в ядре (`StarsSession.suggest`), а игрок волен
## выбрать любой допустимый.
##
## Подсказка срабатывает на первый подходящий запрос или событие, поэтому если партия ушла
## от задуманного хода, подсказки всё равно приходят к месту: по виду решения и фазе.
##
## Две области показа:
## - `tutorial` — обучающая партия: все подсказки по порядку таблицы и подсветка совета;
## - `hints` — подсказки первой партии в обычной игре (настройка `interface.hints`):
##   только отмеченные `context`, без подсветки совета, каждая один раз.
##
## Что показано и пройдено ли обучение, хранится в `user://tutorial.cfg`.

const PATH := "user://tutorial.cfg"
## Обучающая партия: Конклав Стражей против Багрового Хора, человек ходит первым.
const CONFIG := {"seed": 20261216, "seats": ["human", "easy"], "factions": ["wardens", "choir"],
	"first_player": 0}

## Подсказки по порядку партии. Поля:
## - `id` — ключ текста `tutorial.<id>` и отметки «показано»;
## - `on` — `start`, `decision` (виды решений `kinds`), `event` (вид события `kinds`,
##   поля `where`; `mine` — событие касается человека), `game_over`;
## - `events` — у подсказки о решении: события, на которые она тоже срабатывает (урон
##   своим отрядам приходит и без решения, если распределять его не из чего);
## - `after` — показывать только после этой подсказки;
## - `anchor` — к чему привязать: `top` (верхняя строка), `bar` (полоса режима внизу),
##   `hand` (рука карт в бою), `combat` (середина боя), `panel` (своя панель), `suggest`
##   (подсвеченный совет на карте, иначе полоса), `center`;
## - `ref` — раздел справочника (`round`, `orders`, `combat`, `factions`, `cards`, `icons`);
## - `context` — показывать и в обычной партии как подсказку первой игры.
const HINTS := [
	{"id": "welcome", "on": "start", "anchor": "top", "ref": "round"},
	{"id": "planning", "on": "decision", "kinds": ["place_order"], "anchor": "suggest", "ref": "round",
		"context": true},
	{"id": "stack", "on": "decision", "kinds": ["place_order"], "after": "planning", "anchor": "suggest",
		"ref": "round", "context": true},
	{"id": "reveal", "on": "decision", "kinds": ["reveal_order"], "anchor": "suggest", "ref": "round",
		"context": true},
	{"id": "execute", "on": "decision", "kinds": ["execute_or_defer"], "anchor": "bar", "ref": "round",
		"context": true},
	{"id": "advance", "on": "decision", "kinds": ["move_ships", "move_ground_units"], "anchor": "suggest",
		"ref": "orders", "context": true},
	{"id": "strike", "on": "decision", "kinds": ["orbital_strike"], "anchor": "suggest", "ref": "orders"},
	{"id": "deploy", "on": "decision", "kinds": ["deploy_units", "deploy_structure"], "anchor": "bar",
		"ref": "orders", "context": true},
	{"id": "dominate", "on": "event", "kinds": ["order_revealed"], "where": {"kind": "dominate"},
		"mine": true, "anchor": "panel", "ref": "orders", "context": true},
	{"id": "strategize", "on": "event", "kinds": ["order_revealed"], "where": {"kind": "strategize"},
		"mine": true, "anchor": "panel", "ref": "orders", "context": true},
	{"id": "combat", "on": "decision", "kinds": ["commit_reinforcements", "choose_combat_card"],
		"anchor": "combat", "ref": "combat", "context": true},
	{"id": "reinforce", "on": "decision", "kinds": ["commit_reinforcements"], "after": "combat",
		"anchor": "bar", "ref": "combat"},
	{"id": "card", "on": "decision", "kinds": ["choose_combat_card"], "after": "combat", "anchor": "hand",
		"ref": "combat", "context": true},
	{"id": "damage", "on": "decision", "kinds": ["assign_damage"], "events": ["damage_suffered"],
		"anchor": "combat", "ref": "combat", "context": true},
	{"id": "morale", "on": "event", "kinds": ["combat_decided"], "where": {"by": "morale"},
		"anchor": "combat", "ref": "combat"},
	{"id": "retreat", "on": "decision", "kinds": ["retreat"], "anchor": "suggest", "ref": "combat",
		"context": true},
	{"id": "refresh", "on": "event", "kinds": ["phase_started"], "where": {"phase": "refresh"},
		"anchor": "top", "ref": "round", "context": true},
	{"id": "event_card", "on": "decision", "kinds": ["choose_event_card"], "anchor": "bar", "ref": "round",
		"context": true},
	{"id": "storm", "on": "decision", "kinds": ["move_storm"], "anchor": "suggest", "ref": "round",
		"context": true},
	{"id": "victory", "on": "event", "kinds": ["round_started"], "where": {"round": 2}, "anchor": "top",
		"ref": "round", "context": true},
	{"id": "done", "on": "game_over", "anchor": "top", "ref": "round"},
]

## Путь файла (тесты подменяют его).
static var path := PATH


static func _load() -> ConfigFile:
	var config := ConfigFile.new()
	config.load(path)
	return config


static func _store(section: String, key: String, value: Variant) -> void:
	var config := _load()
	config.set_value(section, key, value)
	config.save(path)


## Обучение пройдено или пропущено: само оно больше не предлагается.
static func is_completed() -> bool:
	return bool(_load().get_value("tutorial", "completed", false))


static func set_completed(done: bool) -> void:
	_store("tutorial", "completed", done)
	if done:
		set_in_progress(false)


## Автосохранение — обучающая партия («Продолжить» возвращает в обучение).
static func is_in_progress() -> bool:
	return bool(_load().get_value("tutorial", "in_progress", false))


static func set_in_progress(active: bool) -> void:
	_store("tutorial", "in_progress", active)


## Начать обучение заново: что показано, забывается.
static func restart() -> void:
	var config := _load()
	config.set_value("tutorial", "completed", false)
	config.set_value("seen", "tutorial", [])
	config.save(path)


## Снова показывать подсказки первой партии.
static func reset_hints() -> void:
	_store("seen", "hints", [])


static func seen(scope: String) -> Array:
	return _load().get_value("seen", scope, [])


static func mark_seen(scope: String, id: String) -> void:
	var list := seen(scope)
	if not list.has(id):
		list.append(id)
		_store("seen", scope, list)


static func hint(id: String) -> Dictionary:
	for entry: Dictionary in HINTS:
		if entry["id"] == id:
			return entry
	return {}


## Подсказки, которые срабатывают на этот повод. `trigger` — `start`, `game_over`,
## `{"decision": вид}` или событие ядра. `shown` — уже показанные; `human` — место человека.
## Подсказки идут в порядке таблицы; та, у которой `after` ещё не показана, ждёт.
static func matching(scope: String, trigger: Variant, shown: Array, human: int) -> Array:
	var result := []
	for entry: Dictionary in HINTS:
		if shown.has(entry["id"]) or (scope == "hints" and not entry.get("context", false)):
			continue
		if entry.has("after") and not shown.has(entry["after"]) and not result.has(entry["after"]):
			continue
		if _fires(entry, trigger, human):
			# Повтор того же повода (второй приказ в стопке) ждёт следующего раза.
			if entry.has("after") and result.has(entry["after"]):
				continue
			result.append(entry["id"])
	return result


static func _fires(entry: Dictionary, trigger: Variant, human: int) -> bool:
	var on := String(entry["on"])
	if trigger is String:
		return on == trigger
	var data: Dictionary = trigger
	if data.has("decision"):
		return on == "decision" and (entry["kinds"] as Array).has(String(data["decision"]))
	var name := String(data.get("event", ""))
	if (entry.get("events", []) as Array).has(name):
		return _concerns(data, human)
	if on != "event" or not (entry["kinds"] as Array).has(name):
		return false
	var where: Dictionary = entry.get("where", {})
	for field: String in where:
		var expected: Variant = where[field]
		var actual: Variant = data.get(field)
		if actual == null:
			return false
		if typeof(expected) == TYPE_INT:
			if int(actual) != int(expected):
				return false
		elif String(actual) != String(expected):
			return false
	return not entry.get("mine", false) or _concerns(data, human)


## Событие касается человека: его место в полях места, атакующего, защитника или владельца.
static func _concerns(data: Dictionary, human: int) -> bool:
	for field: String in ["seat", "attacker", "defender", "winner", "owner"]:
		if data.get(field) != null and int(data[field]) == human:
			return true
	return false
