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

## Сколько секунд при скорости 1 занимает показ события. Не указанные события идут сразу.
const DURATIONS := {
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
	"combat_started": 0.9,
	"dice_rolled": 0.5,
	"combat_card_revealed": 0.5,
	"combat_decided": 0.7,
	"units_retreated": 0.5,
	"unit_destroyed": 0.4,
	"structure_destroyed": 0.4,
	"structure_captured": 0.4,
	"orbital_strike_started": 0.7,
	"objective_collected": 0.5,
	"storm_moved": 0.6,
	"player_eliminated": 0.8,
	"game_ended": 0.5,
}

## Множитель скорости показа.
var speed := 1.0

var _items: Array[Dictionary] = []
var _wait := 0.0
var _had_items := false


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
	while not _items.is_empty():
		_present(_items.pop_front(), true)
	_had_items = false
	drained.emit()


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
	if item.has("view"):
		view_synced.emit(item["view"])
		return 0.0
	var event: Dictionary = item["event"]
	var duration: float = DURATIONS.get(String(event.get("event", "")), 0.0)
	event_presented.emit(event, duration / maxf(speed, 0.01), instant)
	return 0.0 if instant else duration
