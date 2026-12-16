class_name LobbyPanel
extends PanelContainer
## Лобби сетевой партии: места столом (метка фракции, кто сидит, готов ли), свой выбор
## фракции и готовность; у хозяина ещё вид места (игрок или бот нужного уровня),
## закрепление фракции, «убрать игрока» и «Начать». Свободное место занимается кнопкой.
## Почему начать нельзя, говорит подсказка неактивной кнопки. Хозяину показан адрес,
## который нужно сообщить игрокам.
##
## Правил здесь нет: лобби присылает сервер, панель только показывает его и отправляет
## действия (`StarsNetClient.lobby_action`). Опрос сети — каждый кадр, пока панель видна.

## Партия началась: клиент уже в партии.
signal game_started
## Лобби закрыто: сервер отказал, остановился, игрока убрали или он ушёл сам.
## `reason` — вид причины (`password`, `kicked`, ...) или пустая строка.
signal closed(reason: String, message: String)

## Вид места у хозяина: свободно для игрока или бот уровня.
const KINDS := ["open", "easy", "normal", "hard"]
const RANDOM := ""

var client: StarsNetClient
var host: StarsNetHost
var lobby: Dictionary = {}
## Куда подключались: для запоминания токена места.
var target := {}

var _rows: VBoxContainer
var _address: Label
var _unseated: Label
var _status: Label
var _ready_button: Button
var _start: Button
var _seated_once := false
var _key := ""


func _ready() -> void:
	custom_minimum_size = Vector2(560, 0)
	var pad := MarginContainer.new()
	for side: String in ["left", "right"]:
		pad.add_theme_constant_override("margin_" + side, 18)
	pad.add_theme_constant_override("margin_top", 14)
	pad.add_theme_constant_override("margin_bottom", 16)
	add_child(pad)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 10)
	pad.add_child(column)
	var heading := Label.new()
	heading.text = "net.lobby"
	heading.add_theme_font_size_override("font_size", 22)
	heading.add_theme_color_override("font_color", Color(0.96, 0.92, 0.8))
	column.add_child(heading)
	_address = Label.new()
	_address.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_address.add_theme_color_override("font_color", Color(0.68, 0.72, 0.8))
	_address.add_theme_font_size_override("font_size", 14)
	_address.mouse_filter = Control.MOUSE_FILTER_PASS
	column.add_child(_address)
	_rows = VBoxContainer.new()
	_rows.name = "Seats"
	_rows.add_theme_constant_override("separation", 6)
	column.add_child(_rows)
	_unseated = Label.new()
	_unseated.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_unseated.add_theme_color_override("font_color", Color(0.68, 0.72, 0.8))
	_unseated.add_theme_font_size_override("font_size", 14)
	column.add_child(_unseated)
	_status = Label.new()
	_status.visible = false
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.custom_minimum_size.x = 500
	_status.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_status.add_theme_color_override("font_color", Color(1, 0.6, 0.5))
	column.add_child(_status)
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 10)
	var leave := Button.new()
	leave.name = "LeaveButton"
	leave.text = "net.leave"
	leave.custom_minimum_size = Vector2(120, 44)
	leave.pressed.connect(func() -> void:
		close_lobby()
		closed.emit("", ""))
	_ready_button = Button.new()
	_ready_button.name = "ReadyButton"
	_ready_button.text = "net.ready"
	_ready_button.toggle_mode = true
	_ready_button.custom_minimum_size = Vector2(140, 44)
	_ready_button.toggled.connect(func(on: bool) -> void: action({"action": "set_ready", "ready": on}))
	_start = Button.new()
	_start.name = "StartButton"
	_start.text = "ui.start"
	_start.custom_minimum_size = Vector2(0, 44)
	_start.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_start.pressed.connect(func() -> void: action({"action": "start"}))
	buttons.add_child(leave)
	buttons.add_child(_ready_button)
	buttons.add_child(_start)
	column.add_child(buttons)
	set_process(false)


## Показать лобби клиента; `server` — свой сервер, если эта игра держит стол.
func open(net: StarsNetClient, server: StarsNetHost, where: Dictionary) -> void:
	client = net
	host = server
	target = where
	lobby = {}
	_key = ""
	_seated_once = false
	_status.visible = false
	for child in _rows.get_children():
		child.queue_free()
	_address.visible = host != null
	if host != null:
		_address.text = Texts.fmt("net.your_address", {"address": _local_addresses(host.port())})
		_address.tooltip_text = tr("net.address_tip")
	_refresh_buttons()
	set_process(true)


## Закрыть лобби: уйти со стола, свой сервер остановить.
func close_lobby() -> void:
	set_process(false)
	if client != null:
		client.leave()
	if host != null:
		host.stop()
	client = null
	host = null


## Отдать клиента и сервер дальше (в партию), не закрывая их.
func release() -> void:
	set_process(false)
	client = null
	host = null


func action(message: Dictionary) -> void:
	if client == null:
		return
	var answer: Dictionary = JSON.parse_string(client.lobby_action(JSON.stringify(message)))
	if not answer.get("ok", false):
		show_status(String(answer.get("error", {}).get("message", "")))


func show_status(text: String) -> void:
	_status.text = text
	_status.visible = not text.is_empty()


func _process(_delta: float) -> void:
	poll()


## Прочитать сеть: лобби, ошибки, отказ, начало партии.
func poll() -> void:
	if client == null:
		return
	var polled: Variant = JSON.parse_string(client.poll())
	if not polled is Dictionary:
		return
	for notice: Dictionary in polled.get("notices", []):
		match String(notice.get("kind", "")):
			"welcome":
				if not target.is_empty() and host == null:
					NetPanel.remember_token(String(target["address"]), int(target["port"]), client.token())
			"error":
				var key := "net.error_" + String(notice.get("error", "")).replace(".", "_")
				show_status(tr(key) if Texts.has(key) else String(notice.get("message", "")))
			"closed":
				var reason := String(notice.get("reason", ""))
				var message := String(notice.get("message", ""))
				close_lobby()
				closed.emit(reason, message)
				return
	if client.is_started():
		set_process(false)
		game_started.emit()
		return
	if polled.get("lobby_changed", false):
		var next: Variant = JSON.parse_string(client.lobby())
		if next is Dictionary:
			lobby = next
			_seat_host()
			_rebuild()


## Хозяин садится на первое свободное место сам.
func _seat_host() -> void:
	if _seated_once or host == null or _own_seat() >= 0:
		return
	for seat: Dictionary in lobby.get("seats", []):
		if seat["kind"] == "open":
			_seated_once = true
			action({"action": "take_seat", "seat": int(seat["seat"])})
			return


func is_host() -> bool:
	return client != null and client.is_host()


func _own_seat() -> int:
	for seat: Dictionary in lobby.get("seats", []):
		if seat.get("player") != null and int(seat["player"]) == int(lobby.get("you", -1)):
			return int(seat["seat"])
	return -1


func _rebuild() -> void:
	var key := JSON.stringify(lobby) + str(is_host())
	if key == _key:
		return
	_key = key
	for child in _rows.get_children():
		_rows.remove_child(child)
		child.queue_free()
	var taken := []
	for seat: Dictionary in lobby.get("seats", []):
		if seat.get("faction") != null:
			taken.append(String(seat["faction"]))
	for seat: Dictionary in lobby.get("seats", []):
		_rows.add_child(_seat_row(seat, taken))
	var unseated: Array[String] = []
	for member: Dictionary in lobby.get("members", []):
		if member.get("seat") == null:
			unseated.append(String(member["name"]))
	_unseated.visible = not unseated.is_empty()
	_unseated.text = Texts.fmt("net.unseated", {"names": ", ".join(unseated)})
	_refresh_buttons()


func _refresh_buttons() -> void:
	var own := _own_seat()
	_ready_button.visible = own >= 0
	if own >= 0:
		var seat: Dictionary = lobby["seats"][own]
		_ready_button.set_pressed_no_signal(bool(seat.get("ready", false)))
	_start.visible = is_host()
	var blocker: Variant = lobby.get("blocker")
	_start.disabled = blocker != null or lobby.is_empty()
	_start.tooltip_text = tr("net.blocker_" + String(blocker)) if blocker != null else ""


func _seat_row(seat: Dictionary, taken: Array) -> Control:
	var index := int(seat["seat"])
	var kind := String(seat["kind"])
	var mine := seat.get("player") != null and int(seat["player"]) == int(lobby.get("you", -1))
	var row := HBoxContainer.new()
	row.name = "Seat_%d" % index
	row.add_theme_constant_override("separation", 8)
	var number := Label.new()
	number.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	number.text = "%d." % (index + 1)
	number.custom_minimum_size.x = 24
	number.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(number)
	row.add_child(_faction_control(seat, taken, mine))
	# Кто за местом.
	if is_host():
		var choice := OptionButton.new()
		choice.name = "Kind"
		choice.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		choice.custom_minimum_size = Vector2(130, 34)
		var selected := 0
		for item in KINDS.size():
			var id: String = KINDS[item]
			choice.add_item(tr("net.seat_open" if id == "open" else "ui.bot_" + id))
			if kind == "bot" and String(seat.get("bot", "")) == id:
				selected = item
		if kind == "human":
			choice.add_item(String(seat.get("name", "")))
			selected = choice.item_count - 1
			choice.set_item_disabled(selected, true)
		choice.select(selected)
		choice.item_selected.connect(func(item: int) -> void:
			if item >= KINDS.size():
				return
			var id: String = KINDS[item]
			var occupant := {"kind": "open"} if id == "open" else {"kind": "bot", "bot": id}
			action({"action": "set_seat", "seat": index, "occupant": occupant}))
		row.add_child(choice)
	var who := Label.new()
	who.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	who.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	who.clip_text = true
	match kind:
		"human":
			who.text = String(seat.get("name", "")) + ("  " + tr("net.you") if mine else "")
		"bot":
			who.text = "" if is_host() else tr("ui.bot_" + String(seat.get("bot", "")))
			who.add_theme_color_override("font_color", Color(0.68, 0.72, 0.8))
		_:
			who.text = "" if is_host() else tr("net.seat_open")
			who.add_theme_color_override("font_color", Color(0.55, 0.58, 0.66))
	row.add_child(who)
	if kind == "open" and _own_seat() != index:
		var take := Button.new()
		take.name = "Take"
		take.text = "net.take_seat"
		take.custom_minimum_size = Vector2(0, 32)
		take.pressed.connect(func() -> void: action({"action": "take_seat", "seat": index}))
		row.add_child(take)
	if kind == "human":
		var ready := Label.new()
		ready.text = "net.ready_mark" if seat.get("ready", false) else "net.not_ready_mark"
		ready.add_theme_color_override("font_color",
			Color(0.55, 0.9, 0.6) if seat.get("ready", false) else Color(0.55, 0.58, 0.66))
		ready.custom_minimum_size.x = 70
		row.add_child(ready)
		if is_host() and not mine:
			var kick := Button.new()
			kick.name = "Kick"
			kick.text = "×"
			kick.tooltip_text = "net.kick_tip"
			kick.custom_minimum_size = Vector2(32, 32)
			kick.pressed.connect(func() -> void: action({"action": "kick", "seat": index}))
			row.add_child(kick)
	return row


## Фракция места: у своего незакреплённого места и у хозяина — список (занятые неактивны,
## «случайная» — любая свободная при старте), у остальных — метка и название.
func _faction_control(seat: Dictionary, taken: Array, mine: bool) -> Control:
	var index := int(seat["seat"])
	var faction := String(seat["faction"]) if seat.get("faction") != null else RANDOM
	var locked := bool(seat.get("locked", false))
	var box := HBoxContainer.new()
	box.add_theme_constant_override("separation", 4)
	var editable := is_host() or (mine and not locked)
	if not editable:
		var mark := TextureRect.new()
		mark.custom_minimum_size = Vector2(26, 26)
		mark.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		mark.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		if faction != RANDOM:
			mark.texture = FactionMark.texture(faction)
		box.add_child(mark)
		var label := Label.new()
		label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		label.custom_minimum_size.x = 150
		label.text = tr("faction." + faction) if faction != RANDOM else tr("ui.random_faction")
		if locked:
			label.tooltip_text = tr("net.locked_tip")
			label.mouse_filter = Control.MOUSE_FILTER_PASS
		box.add_child(label)
		return box
	var option := OptionButton.new()
	option.name = "Faction"
	option.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	option.custom_minimum_size = Vector2(180, 34)
	option.add_item(tr("ui.random_faction"))
	var factions: Array = lobby.get("factions", [])
	var selected := 0
	for item in factions.size():
		var id := String(factions[item])
		option.add_icon_item(FactionMark.texture(id, 18), tr("faction." + id))
		if id == faction:
			selected = option.item_count - 1
		elif taken.has(id):
			option.set_item_disabled(option.item_count - 1, true)
	option.select(selected)
	option.item_selected.connect(func(item: int) -> void:
		var chosen: Variant = null if item == 0 else String(factions[item - 1])
		if mine and not is_host():
			action({"action": "set_faction", "faction": chosen})
		else:
			action({"action": "assign_faction", "seat": index, "faction": chosen, "locked": locked}))
	box.add_child(option)
	if is_host():
		var lock := CheckBox.new()
		lock.name = "Lock"
		lock.tooltip_text = "net.lock_tip"
		lock.button_pressed = locked
		lock.toggled.connect(func(on: bool) -> void:
			action({"action": "assign_faction", "seat": index,
				"faction": null if faction == RANDOM else faction, "locked": on}))
		box.add_child(lock)
	return box


## Адреса этого компьютера в локальной сети с портом: их хозяин сообщает игрокам.
static func _local_addresses(port: int) -> String:
	var found: Array[String] = []
	for address: String in IP.get_local_addresses():
		if address.count(".") == 3 and not address.begins_with("127.") and not address.begins_with("169.254."):
			found.append("%s:%d" % [address, port])
	if found.is_empty():
		found.append("127.0.0.1:%d" % port)
	return ", ".join(found.slice(0, 3))
