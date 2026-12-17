class_name GameClient
extends Node
## Клиент партии: держит сессию моста, копию вида партии и очередь показа событий.
##
## Клиент ничего не решает сам. Он забирает у моста события и вид партии глазами человека,
## кладёт их в очередь показа ([EventQueue]), продвигает ботов по одному ходу с короткой
## паузой и, когда очередь пуста и ход за человеком, отдаёт запрос решения интерфейсу.
## Ответ человека — номер варианта из этого запроса ([method choose]).
##
## Сессия бывает двух видов с одними и теми же методами: `StarsSession` (партия в этом
## процессе, боты ходят по одному с паузой) и `StarsNetClient` (партия на сервере, см.
## [method attach_remote]). У сетевой события приходят пачками с видом партии после них:
## клиент каждый кадр опрашивает сеть и кладёт пачки в ту же очередь показа.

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
## Сбой, после которого партию не продолжить: ошибка ядра или непонятный ответ моста.
signal fatal(message: String)
## Сетевая партия: короткое сообщение о людях за столом и о связи (`kind`, `seat`, `name`).
signal net_notice(notice: Dictionary)
## Сетевая партия: кто за местами сейчас (`[{"seat", "name", "human", "connected", "bot"}]`).
signal presence_changed(presence: Array)
## Сетевая партия: связь `lost` (идёт переподключение), `back` или `closed` (с причиной).
signal connection_changed(state: String, reason: String)

const AUTOSAVE_PATH := "user://autosave.json"

## Пауза перед ходом бота при скорости 1, секунды.
@export var bot_delay := 0.35
## Записывать сохранение после каждого ответа человека.
@export var autosave := true

## `StarsSession` или `StarsNetClient`: методы у них общие.
var session: RefCounted
## Партия идёт на сервере ([method attach_remote]).
var remote := false
## Сетевая партия: кто за местами и часы хода.
var presence: Array = []
var timers: Array = []
var names := Names.new()
var labels := Labels.new(names)
## Последний вид партии от моста. Карта показывает `shown_view`, до которого дошла очередь.
var view: Dictionary = {}
var shown_view: Dictionary = {}
## Текущий запрос к человеку или пустой словарь.
var request: Dictionary = {}
## Можно ли сейчас начать текущий приказ человека заново ([method restart_order]).
var can_restart_order := false
## Можно ли сейчас отменить последнее действие человека ([method undo]).
var can_undo := false
## Номера вариантов запроса, после которых отменить будет уже нечего (ход перейдёт
## дальше): интерфейс просит подтвердить такой вариант.
var final_options: Array = []
var queue: EventQueue

var _content: Dictionary = {}
## Номер запроса, показанного человеку (сетевая партия): запрос с другим номером — новый.
var _request_serial := -1
var _bot_wait := 0.0
var _game_over_sent := false
var _thinking := false
var _fatal_sent := false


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


## Играть партию на сервере через клиента сети, уже прошедшего лобби. События и виды
## партии приходят пачками из [method _poll_remote].
func attach_remote(net: StarsNetClient) -> String:
	session = net
	remote = true
	autosave = false
	_game_over_sent = false
	request = {}
	_poll_remote()
	var current: Variant = JSON.parse_string(net.view())
	if current is Dictionary and shown_view.is_empty():
		view = current
		names.update(view)
		shown_view = view
		view_changed.emit(shown_view)
	presence = JSON.parse_string(net.presence())
	presence_changed.emit(presence)
	return ""


## Ответ моста как словарь. Непонятный ответ (сбой ядра) — сигнал [signal fatal]
## и пустой словарь.
func _parse(text: String) -> Dictionary:
	var parsed: Variant = JSON.parse_string(text)
	if parsed is Dictionary:
		var error: Variant = parsed.get("error")
		if error is Dictionary and String(error.get("kind", "")) == "internal":
			_fail(String(error.get("message", "")))
		return parsed
	_fail("unreadable answer from the rules core")
	return {}


func _fail(message: String) -> void:
	if _fatal_sent:
		return
	_fatal_sent = true
	set_process(false)
	fatal.emit(message)


func _after_start(answer_text: String) -> String:
	var answer: Dictionary = _parse(answer_text)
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
	var started := Perf.now()
	var fresh := _parse(session.view())
	Perf.add("bridge.view", started)
	if fresh.is_empty():
		return
	view = fresh
	names.update(view)


## Ответить на текущий запрос вариантом с номером `index` из `request.options`.
func choose(index: int) -> bool:
	if request.is_empty():
		return false
	var started := Perf.now()
	var answer: Dictionary = _parse(session.submit_option(index))
	Perf.add("bridge.submit", started)
	if _fatal_sent:
		return false
	if not answer.get("ok", false):
		failed.emit(Texts.fmt("ui.rejected", {"message": answer.get("error", {}).get("message", "")}))
		return false
	request = {}
	decision_closed.emit()
	# В сетевой партии события ответа придут пачкой с сервера.
	if remote:
		return true
	_refresh_view()
	queue.push(answer["events"], view)
	if autosave:
		save_to(AUTOSAVE_PATH)
	return true


## Начать текущий приказ человека заново: ядро отменяет его перемещения и покупки.
func restart_order() -> bool:
	if request.is_empty() or not can_restart_order:
		return false
	return _take_back(session.restart_order())


## Отменить последнее действие человека: выкладку при подготовке поля, перемещение
## или покупку. Ядро возвращает партию на шаг назад.
func undo() -> bool:
	if request.is_empty() or not can_undo:
		return false
	return _take_back(session.undo())


## Ответ моста на отмену: запрос закрывается, свежий вид и события идут в очередь показа.
func _take_back(answer_text: String) -> bool:
	var answer: Dictionary = _parse(answer_text)
	if _fatal_sent:
		return false
	if not answer.get("ok", false):
		failed.emit(Texts.fmt("ui.rejected", {"message": answer.get("error", {}).get("message", "")}))
		return false
	request = {}
	can_restart_order = false
	can_undo = false
	final_options = []
	decision_closed.emit()
	if remote:
		return true
	_refresh_view()
	queue.push(answer["events"], view)
	if autosave:
		save_to(AUTOSAVE_PATH)
	return true


## Сделать один ход бота. Возвращает ответ моста как словарь.
func step_bot() -> Dictionary:
	var started := Perf.now()
	var answer: Dictionary = _parse(session.step_bot())
	Perf.add("bridge.step_bot", started)
	if answer.get("progress") == "applied":
		_refresh_view()
		queue.push(answer["events"], view)
	elif answer.get("progress") == "error":
		_fail(String(answer.get("message", "")))
	return answer


func status() -> Dictionary:
	var started := Perf.now()
	var answer := _parse(session.status())
	Perf.add("bridge.status", started)
	return answer


func save_to(path: String) -> bool:
	# Сетевую партию сохраняет сервер.
	if remote:
		return false
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(session.save())
	return true


func _process(delta: float) -> void:
	if remote and session != null:
		_poll_remote()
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
	_set_thinking(remote and bool(state.get("others_to_move", false)))
	if state.get("human_to_move", false):
		var pending: Variant = JSON.parse_string(session.request())
		if pending is Dictionary:
			request = pending
			_request_serial = int(state.get("serial", -1))
			can_restart_order = bool(state.get("can_restart_order", false))
			can_undo = bool(state.get("can_undo", false))
			final_options = []
			for index: Variant in state.get("final_options", []):
				final_options.append(int(index))
			decision_requested.emit(request)


## Сетевая партия: прочитать сеть, разослать сообщения о людях и связи, положить пачки
## событий в очередь показа. Открытый запрос, который сервер уже закрыл (ответил бот,
## когда вышло время, или запрос сменился), снимается.
func _poll_remote() -> void:
	var polled: Variant = JSON.parse_string(session.poll())
	if not polled is Dictionary:
		return
	for notice: Dictionary in polled.get("notices", []):
		match String(notice.get("kind", "")):
			"connection_lost":
				connection_changed.emit("lost", "")
			"reconnected":
				connection_changed.emit("back", "")
			"closed":
				connection_changed.emit("closed", String(notice.get("reason", "")))
			_:
				net_notice.emit(notice)
	if polled.get("presence_changed", false):
		presence = JSON.parse_string(session.presence())
		presence_changed.emit(presence)
	if polled.get("timers_changed", false) or not timers.is_empty():
		timers = JSON.parse_string(session.timers())
	var updates: Array = JSON.parse_string(session.take_updates())
	for update: Dictionary in updates:
		view = update["view"]
		names.update(view)
		queue.push(update["events"], view)
	if not request.is_empty():
		var state := status()
		if not state.get("human_to_move", false) or int(state.get("serial", -1)) != _request_serial:
			request = {}
			decision_closed.emit()


func _set_thinking(active: bool) -> void:
	if active != _thinking:
		_thinking = active
		bot_thinking.emit(active)


func _on_event_presented(event: Dictionary, duration: float, instant: bool) -> void:
	event_presented.emit(event, labels.log_line(event), duration, instant)


func _on_view_synced(synced: Dictionary) -> void:
	shown_view = synced
	view_changed.emit(shown_view)
