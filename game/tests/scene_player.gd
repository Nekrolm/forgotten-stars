class_name ScenePlayer
extends RefCounted
## «Игрок» для тестов экрана партии: играет партию щелчками через режимы взаимодействия.
##
## На каждом шаге выбирается случайная цель из тех, что режим сейчас предлагает
## (`InteractionMode.targets`): область, отряд, стопка, метка шторма, кубик, жетон
## подкрепления, постройка или кнопка (полосы или руки карт) — то же, что сделал бы щелчок
## мышью. Общая панель решения в обычной партии не нужна: если она открылась, это ошибка.
## Помнит, какие виды решений и какие формы вопросов способностей карт дошли до человека
## и на каком месте он сидел.

const MAX_FRAMES := 40000
## Сколько кадров подряд режим может не предлагать целей, пока ждёт ответа ядра.
const MAX_IDLE := 200
## Как часто «игрок» берёт ход назад и сколько раз за партию.
const UNDO_CHANCE := 0.15
const MAX_UNDOS := 8
const STEP_KINDS := ["move_ships", "move_ground_units", "deploy_units", "deploy_structure"]
## Виды решений, которые показывает общая панель, и «игрок» отвечает в ней случайной
## кнопкой. Своего режима нет только у будущих видов; для остальных панель — ошибка.
const PANEL_KINDS: Array[String] = []

var failures: Array[String] = []
## Вид решения → места человека, до которых он дошёл.
var kinds := {}
## Команды в вопросах способностей боевых карт (`card_ability`): какие формы встретились.
var ability_shapes := {}
## Кто показал запросы каждого вида: имя режима или `panel`.
var handled := {}
var restarts := 0
## Где карты показаны лицом и проверены: `buy_upgrades` (колода в лавке), `move_storm` (взятая
## карта события), `use_scheme` (замысел в окне применения), `held_scheme` (замысел в своей
## панели).
var card_views := {}
## Пробовать «Начать заново» (по разу за партию).
var try_restart := true
## Нажимать ли иногда «Отменить» и сколько раз это сделано. После отмены партия должна
## вернуться ровно к предыдущему запросу с прежней расстановкой фигур.
var try_undo := false
var undos := 0
## Сколько раз завершающий шаг был подтверждён кнопкой «Применить».
var confirms := 0
## Пропускать показ на каждом кадре (1.0) или изредка, с такой вероятностью на кадр: тогда
## анимации идут в темпе очереди, а пропуск приходится на случайные моменты.
var skip_chance := 1.0
## Вызывается сразу после каждого пропуска (проверка, что картина совпадает с видом партии).
var after_skip := Callable()
## Остановиться на первом запросе этого вида и сохранить партию в [member saved].
var save_at := ""
var saved := ""
var saved_kind := ""


## Сыграть партию до конца (или до `until`, если он вернёт `true`). Возвращает число
## действий. `game` — уже созданный и добавленный в дерево экран партии.
func play(tree: SceneTree, game: Node, rng_seed: int, until := Callable()) -> int:
	var client: GameClient = game.get_node("GameClient")
	var hud: Hud = game.get_node("Hud")
	var panel := hud.decision_panel
	var game_over := hud.get_node("%GameOver") as Control
	var rng := RandomNumberGenerator.new()
	rng.seed = rng_seed
	var seat := client.human_seat()
	var actions := 0
	var idle := 0
	var order_start_units := ""
	var restart_pending := ""
	var last_request := {}
	var last_checked := {}
	var restarted := false
	# Шаги человека, которые ядро может отменить: запрос и расстановка перед каждым.
	var undo_stack: Array = []
	var undo_expected: Array = []
	var skip_rng := RandomNumberGenerator.new()
	skip_rng.seed = rng_seed + 1
	for frame in MAX_FRAMES:
		await tree.process_frame
		if skip_chance >= 1.0 or skip_rng.randf() < skip_chance:
			var busy := client.queue.is_busy()
			client.queue.skip()
			if busy and after_skip.is_valid():
				after_skip.call()
		if game_over.visible:
			break
		if until.is_valid() and until.call():
			break
		if client.request.is_empty():
			continue
		var request := client.request
		var kind := String(request["decision"])
		if request != last_request:
			last_request = request
			if not kinds.has(kind):
				kinds[kind] = []
			if not kinds[kind].has(seat):
				kinds[kind].append(seat)
			if kind == "card_ability":
				for option: Dictionary in request["options"]:
					ability_shapes[String(option["command"])] = true
			if kind in STEP_KINDS and not client.can_restart_order:
				order_start_units = units_key(client.view)
			if not restart_pending.is_empty():
				if units_key(client.view) != restart_pending:
					failures.append("restart did not return the pieces to the start of the order")
				restart_pending = ""
			if not client.can_undo:
				undo_stack.clear()
			if not undo_expected.is_empty():
				if JSON.stringify(request) != undo_expected[0] or units_key(client.view) != undo_expected[1]:
					failures.append("undo did not return to the previous step (now %s)" % kind)
				undo_expected = []
			if kind == save_at and saved.is_empty():
				saved = client.session.save()
				saved_kind = kind
		if panel.visible and kind in PANEL_KINDS:
			var count: int = request["options"].size()
			panel.option_chosen.emit(rng.randi_range(0, count - 1))
			actions += 1
			continue
		if panel.visible:
			failures.append("the fallback decision panel opened for %s" % kind)
			break
		var mode: InteractionMode = game.current_mode
		if mode == null or not mode.is_ready():
			idle += 1
			if idle > MAX_IDLE:
				failures.append("no mode answers %s" % kind)
				break
			continue
		if not hud.mode_bar.visible:
			failures.append("mode bar hidden for %s" % kind)
		if request != last_checked:
			last_checked = request
			_check_cards(kind, request, client, hud)
		if try_restart and not restarted and client.can_restart_order and rng.randf() < 0.5:
			var restart := _restart_button(hud)
			if restart == null:
				failures.append("restart is allowed but has no button in %s" % kind)
			else:
				restarted = true
				restarts += 1
				restart_pending = order_start_units
				restart.pressed.emit()
				continue
		if try_undo and undos < MAX_UNDOS and client.can_undo and not undo_stack.is_empty() \
				and not mode.is_confirming() and rng.randf() < UNDO_CHANCE:
			var undo := hud.mode_bar.find_child("Undo", true, false) as Button
			if undo == null or undo.disabled:
				failures.append("undo is allowed but has no button in %s" % kind)
			else:
				undos += 1
				undo_expected = undo_stack.pop_back()
				undo.pressed.emit()
				continue
		var targets := mode.targets()
		if targets.is_empty():
			idle += 1
			if idle > MAX_IDLE:
				failures.append("mode %s offers nothing for %s" % [mode.mode_name(), kind])
				break
			continue
		idle = 0
		var target: Dictionary = targets[rng.randi_range(0, targets.size() - 1)]
		# Приказы чаще исполняются, чем откладываются: так партия доходит до большего
		# числа решений.
		if kind == "execute_or_defer" and rng.randf() < 0.8:
			target = targets[0]
		var before := [JSON.stringify(request), units_key(client.view)]
		if mode.is_confirming():
			confirms += 1
		if target["type"] == "button":
			(target["button"] as BaseButton).pressed.emit()
		else:
			mode.pick(target)
		actions += 1
		# Запрос закрылся: ответ ушёл в ядро, и этот шаг теперь можно отменить.
		if client.request.is_empty():
			undo_stack.append(before)
		if failures.size() > 20:
			break
	for kind: String in game.handled:
		handled[kind] = game.handled[kind]
	return actions


## Карты лицом ([CardFace]) там, где решение от них зависит: колода в лавке, взятая карта
## события при ходе шторма, замысел в окне применения и замысел в своей панели.
func _check_cards(kind: String, request: Dictionary, client: GameClient, hud: Hud) -> void:
	var bar := hud.mode_bar.content()
	match kind:
		"buy_upgrades":
			var deck := bar.find_child("Deck", true, false)
			var shown := _face_ids(deck) if deck != null else []
			var player: Dictionary = client.view["players"][client.human_seat()]
			for entry: Dictionary in player.get("combat_cards", []):
				if not shown.has(String(entry["card"])):
					failures.append("the shop shows no card face for deck card %s" % entry["card"])
			card_views[kind] = true
		"move_storm":
			var drawn := bar.find_child("DrawnCard", true, false) as CardFace
			if drawn == null or drawn.card != String(request["card"]) or drawn.type != "event":
				failures.append("the storm decision does not show the drawn card %s" % request["card"])
			card_views[kind] = true
		"use_scheme":
			if not _face_ids(bar).has(String(request["card"])):
				failures.append("the scheme prompt does not show the card %s" % request["card"])
			card_views[kind] = true
	var scheme: Variant = client.view["players"][client.human_seat()].get("scheme")
	if scheme != null:
		var slot := hud.find_child("SchemeSlot", true, false)
		if slot == null or not _face_ids(slot).has(String(scheme)):
			failures.append("the own panel does not show the held scheme %s as a card" % scheme)
		card_views["held_scheme"] = true


## Идентификаторы карт ([CardFace]) внутри узла.
static func _face_ids(node: Node) -> Array:
	var ids: Array = []
	for button in node.find_children("*", "Button", true, false):
		if button is CardFace and not (button as CardFace).back:
			ids.append((button as CardFace).card)
	return ids


func _restart_button(hud: Hud) -> Button:
	for button: Button in hud.mode_bar.actions():
		if button.get_meta("restart", false) and not button.disabled:
			return button
	return null


## Положение фигур для сравнения: номер, вид и область каждого отряда.
static func units_key(view: Dictionary) -> String:
	var parts: Array[String] = []
	for unit: Dictionary in view["units"]:
		parts.append("%d:%s:%d" % [int(unit["id"]), unit["kind"], int(unit["area"])])
	parts.sort()
	return ",".join(parts)
