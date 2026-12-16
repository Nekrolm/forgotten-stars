class_name GameClient
extends Node
## Клиент партии: держит сессию моста, копию вида партии и очередь показа событий.
##
## Клиент ничего не решает сам. Он забирает у моста события и вид партии глазами человека,
## кладёт их в очередь показа ([EventQueue]), продвигает ботов по одному ходу с короткой
## паузой и, когда очередь пуста и ход за человеком, отдаёт запрос решения интерфейсу.
## Ответ человека — номер варианта из этого запроса ([method choose]).

## Вид партии, до которого дошла очередь показа. Карта и интерфейс рисуют по нему.
signal view_changed(view: Dictionary)
## Ядро ждёт решения человека, очередь показа пуста.
signal decision_requested(request: Dictionary)
## Запрос решения больше не актуален: человек ответил.
signal decision_closed
## Событие дошло до показа. `line` — строка журнала или пустая строка.
signal event_presented(event: Dictionary, line: String, duration: float, instant: bool)
## Ход бота: можно показать, что соперник думает.
signal bot_thinking(active: bool)
## Партия окончена и всё показано.
signal game_over(result: Dictionary)
## Мост отклонил ответ или не смог начать партию.
signal failed(message: String)

const AUTOSAVE_PATH := "user://autosave.json"

## Пауза перед ходом бота при скорости 1, секунды.
@export var bot_delay := 0.35
## Записывать сохранение после каждого ответа человека.
@export var autosave := true

var session: StarsSession
var names := Names.new()
var labels := Labels.new(names)
## Последний вид партии от моста. Карта показывает `shown_view`, до которого дошла очередь.
var view: Dictionary = {}
var shown_view: Dictionary = {}
## Текущий запрос к человеку или пустой словарь.
var request: Dictionary = {}
## Можно ли сейчас начать текущий приказ человека заново ([method restart_order]).
var can_restart_order := false
var queue: EventQueue

var _content: Dictionary = {}
var _bot_wait := 0.0
var _game_over_sent := false
var _thinking := false


func _init() -> void:
	queue = EventQueue.new()
	queue.name = "EventQueue"
	add_child(queue)
	queue.event_presented.connect(_on_event_presented)
	queue.view_synced.connect(_on_view_synced)


## Начать новую партию. Настройки как у `StarsSession.start`. Возвращает текст ошибки
## или пустую строку.
func start_new(config: Dictionary) -> String:
	session = StarsSession.new()
	return _after_start(session.start(JSON.stringify(config)))


## Продолжить партию из текста сохранения.
func resume(save_text: String) -> String:
	session = StarsSession.new()
	return _after_start(session.resume(save_text))


func _after_start(answer_text: String) -> String:
	var answer: Dictionary = JSON.parse_string(answer_text)
	if not answer.get("ok", false):
		var message := String(answer.get("error", {}).get("message", answer_text))
		failed.emit(message)
		return message
	_game_over_sent = false
	request = {}
	_refresh_view()
	shown_view = view
	view_changed.emit(shown_view)
	queue.push(JSON.parse_string(session.take_events()), view)
	return ""


## Данные игры из моста (`StarsSession.content()`): фракции, отряды, карты.
func content() -> Dictionary:
	if _content.is_empty():
		_content = JSON.parse_string(StarsSession.content())
	return _content


func is_running() -> bool:
	return session != null and session.is_started()


func human_seat() -> int:
	return session.human_seat() if session != null else -1


func _refresh_view() -> void:
	view = JSON.parse_string(session.view())
	names.update(view)


## Ответить на текущий запрос вариантом с номером `index` из `request.options`.
func choose(index: int) -> bool:
	if request.is_empty():
		return false
	var answer: Dictionary = JSON.parse_string(session.submit_option(index))
	if not answer.get("ok", false):
		failed.emit(Texts.fmt("ui.rejected", {"message": answer.get("error", {}).get("message", "")}))
		return false
	request = {}
	decision_closed.emit()
	_refresh_view()
	queue.push(answer["events"], view)
	if autosave:
		save_to(AUTOSAVE_PATH)
	return true


## Начать текущий приказ человека заново: ядро отменяет его перемещения и покупки.
func restart_order() -> bool:
	if request.is_empty() or not can_restart_order:
		return false
	var answer: Dictionary = JSON.parse_string(session.restart_order())
	if not answer.get("ok", false):
		failed.emit(Texts.fmt("ui.rejected", {"message": answer.get("error", {}).get("message", "")}))
		return false
	request = {}
	can_restart_order = false
	decision_closed.emit()
	_refresh_view()
	queue.push(answer["events"], view)
	if autosave:
		save_to(AUTOSAVE_PATH)
	return true


## Сделать один ход бота. Возвращает ответ моста как словарь.
func step_bot() -> Dictionary:
	var answer: Dictionary = JSON.parse_string(session.step_bot())
	if answer.get("progress") == "applied":
		_refresh_view()
		queue.push(answer["events"], view)
	elif answer.get("progress") == "error":
		failed.emit(String(answer.get("message", "")))
	return answer


func status() -> Dictionary:
	return JSON.parse_string(session.status())


func save_to(path: String) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(session.save())
	return true


func _process(delta: float) -> void:
	if not is_running() or queue.is_busy() or not request.is_empty():
		return
	var state := status()
	if state.get("finished", false):
		_set_thinking(false)
		if not _game_over_sent:
			_game_over_sent = true
			game_over.emit(view.get("result", {}))
		return
	if state.get("bot_to_move", false):
		_set_thinking(true)
		_bot_wait += delta * queue.speed
		if _bot_wait < bot_delay:
			return
		_bot_wait = 0.0
		step_bot()
		return
	_set_thinking(false)
	if state.get("human_to_move", false):
		var pending: Variant = JSON.parse_string(session.request())
		if pending is Dictionary:
			request = pending
			can_restart_order = bool(state.get("can_restart_order", false))
			decision_requested.emit(request)


func _set_thinking(active: bool) -> void:
	if active != _thinking:
		_thinking = active
		bot_thinking.emit(active)


func _on_event_presented(event: Dictionary, duration: float, instant: bool) -> void:
	event_presented.emit(event, labels.log_line(event), duration, instant)


func _on_view_synced(synced: Dictionary) -> void:
	shown_view = synced
	view_changed.emit(shown_view)
