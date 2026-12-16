class_name EventQueue
extends Node
## Очередь показа событий.
##
## Клиент кладёт сюда события в том порядке, в каком их отдал мост, а после каждой пачки —
## свежий вид партии. Очередь по одному отдаёт события слушателям (`event_presented`)
## и ждёт, пока идёт их анимация; вид партии отдаётся сигналом `view_synced`, когда очередь
## до него дошла. Состояние от анимаций не зависит: карта всегда перестраивается по виду
## партии, а анимации только показывают переход. Очередь можно ускорить (`speed`) или
## пропустить (`skip`): тогда события отдаются сразу, с `instant = true`.

## Событие пора показать. `duration` — сколько секунд при скорости 1 на это отведено,
## `instant` — показать без анимации.
signal event_presented(event: Dictionary, duration: float, instant: bool)
## Очередь дошла до вида партии после пачки событий.
signal view_synced(view: Dictionary)
## Очередь опустела.
signal drained
## Показ пропущен ([method skip]): долгие анимации (заставка боя, перелёт) обрываются.
signal skipped

## Сколько секунд при скорости 1 занимает показ события. Не указанные события идут сразу.
const DURATIONS := {
	# Подготовка поля: ходы ботов видны короткими подсказками.
	"system_placed": 0.5,
	"structure_placed": 0.15,
	"objective_placed": 0.3,
	"storm_placed": 0.4,
	"round_started": 0.6,
	"phase_started": 0.5,
	"order_placed": 0.35,
	"order_revealed": 0.6,
	"order_restarted": 0.3,
	"order_deferred": 0.4,
	"asset_gained": 0.35,
	"unit_purchased": 0.4,
	"structure_purchased": 0.4,
	"unit_moved": 0.5,
	# Бой: камера перелетает к области, затем бросок, карты, урон, итог.
	"combat_started": 1.2,
	"dice_rolled": 0.8,
	"reinforcements_committed": 0.4,
	"execution_round_started": 0.5,
	"combat_card_revealed": 0.9,
	"die_gained": 0.45,
	"dice_lost": 0.35,
	"die_rerolled": 0.5,
	"die_converted": 0.35,
	"combat_token_gained": 0.12,
	"damage_assessed": 0.4,
	"damage_suffered": 0.35,
	"unit_routed": 0.3,
	"combatant_rallied": 0.3,
	"morale_compared": 0.6,
	"combat_decided": 1.6,
	"units_retreated": 0.6,
	"retreat_impossible": 0.8,
	"combat_ended": 0.6,
	"unit_destroyed": 0.4,
	"structure_destroyed": 0.4,
	"structure_captured": 0.6,
	"orbital_strike_started": 1.0,
	"orbital_strike_ended": 1.2,
	"objective_collected": 0.6,
	"materiel_gained": 0.4,
	"units_rallied": 0.4,
	"storm_moved": 0.6,
	"first_player_passed": 0.6,
	"player_eliminated": 0.8,
	"game_ended": 0.5,
}

## Множитель скорости показа.
var speed := 1.0

var _items: Array[Dictionary] = []
var _wait := 0.0
var _had_items := false
var _hold := 0.0


## Положить пачку событий и вид партии после них.
func push(events: Array, view: Dictionary) -> void:
	for event: Dictionary in events:
		_items.append({"event": event})
	_items.append({"view": view})


func is_busy() -> bool:
	return not _items.is_empty() or _wait > 0.0


## Показать всё, что осталось, без анимаций.
func skip() -> void:
	_wait = 0.0
	skipped.emit()
	while not _items.is_empty():
		_present(_items.pop_front(), true)
	_had_items = false
	drained.emit()


## Задержать очередь: показ текущего события (или вида партии) займёт не меньше `seconds`
## (при скорости 1). Зовётся из обработчика события, пока оно показывается: так заставка
## боя и перелёт камеры успевают пройти до следующего события и решения.
func hold(seconds: float) -> void:
	_hold = maxf(_hold, seconds)
	_wait = maxf(_wait, seconds)


## Отпустить задержку: следующее событие показывается сразу (пропуск заставки щелчком).
func release() -> void:
	_wait = 0.0
	_hold = 0.0


func _process(delta: float) -> void:
	if _wait > 0.0:
		_wait -= delta * speed
		if _wait > 0.0:
			return
		_wait = 0.0
	while not _items.is_empty():
		var duration := _present(_items.pop_front(), false)
		if duration > 0.0:
			_wait = duration
			return
	if _had_items:
		_had_items = false
		drained.emit()


func _present(item: Dictionary, instant: bool) -> float:
	_had_items = true
	_hold = 0.0
	if item.has("view"):
		view_synced.emit(item["view"])
		return 0.0 if instant else _hold
	var event: Dictionary = item["event"]
	var duration: float = DURATIONS.get(String(event.get("event", "")), 0.0)
	event_presented.emit(event, duration / maxf(speed, 0.01), instant)
	return 0.0 if instant else maxf(duration, _hold)
