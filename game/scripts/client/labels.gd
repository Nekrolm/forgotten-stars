class_name Labels
extends RefCounted
## Подписи для запросов решений, вариантов ответа и событий журнала.
##
## Здесь только перевод данных ядра в текст и в ссылки на объекты карты. Какие варианты
## допустимы, решает ядро: панель решения показывает ровно то, что пришло в запросе.

## События, которые в журнал не попадают: слишком мелкие или повторяют соседние строки.
const QUIET_EVENTS := [
	"order_resolved", "combat_deck_shuffled", "own_combat_cards_drawn", "own_combat_card_chosen",
	"card_unit_ability", "damage_suffered", "execution_round_ended", "own_event_cards_drawn",
	"event_deck_shuffled",
]

var names: Names


func _init(with_names: Names) -> void:
	names = with_names


# --- Запрос решения ------------------------------------------------------------------------

## Заголовок запроса решения.
func decision_title(request: Dictionary) -> String:
	var kind := String(request.get("decision", ""))
	var key := "decision." + kind
	if not Texts.has(key):
		return tr("decision.other")
	var params := {}
	for field: String in request:
		var value: Variant = request[field]
		match field:
			"system":
				params["system"] = names.system(int(value))
			"area", "from":
				params["area"] = names.area(int(value))
			"world":
				params["world"] = names.area(int(value))
			"kind":
				params["order"] = names.order(String(value))
			"card":
				params["card"] = names.combat_card(String(value)) if kind == "card_ability" \
					else names.event_card(String(value))
			"effect":
				params["effect"] = effect(value)
			"upgrade":
				params["upgrade"] = names.order_upgrade(String(value))
			"by":
				params["who"] = names.seat(int(value))
			"tile":
				params["tile"] = names.tile(String(value))
			"seat", "options", "decision", "last":
				pass
			_:
				params[field] = _plain(value)
	return Texts.fmt(key, params)


## Подсказка к заголовку: полный текст карты, если запрос про карту.
func decision_tooltip(request: Dictionary) -> String:
	match String(request.get("decision", "")):
		"card_ability":
			return tr("combat_card_text." + String(request["card"]))
		"move_storm", "resolve_event", "use_scheme":
			return tr("event_text." + String(request["card"]))
		"faction_ability":
			var faction: String = names.factions[names.human] if names.human >= 0 else ""
			return tr("ability_text." + faction)
		"use_order_upgrade", "destroy_for_upgrade":
			return tr("order_upgrade_text." + String(request["upgrade"]))
	return ""


## Краткое описание эффекта боевой карты.
func effect(value: Variant) -> String:
	if typeof(value) != TYPE_DICTIONARY:
		return ""
	var tag := String(value.get("effect", ""))
	var params := {}
	for field: String in ["count", "up_to"]:
		if value.get(field) != null:
			params[field] = int(value[field])
	for field: String in ["token", "face", "to"]:
		if value.has(field):
			params[field] = names.face(String(value[field]))
	if value.has("die"):
		params["die"] = tr("ui.die_rolled") if value["die"] == "rolled" else names.face(String(value["die"]))
	var text := Texts.fmt("effect." + tag, params)
	if value.has("then") and tag in ["may", "if", "spend_dice", "trigger", "destroy_own_unit"]:
		text += ": " + effect(value["then"])
	if value.has("each") and tag in ["for_each_die", "spend_any_dice"]:
		text += ": " + effect(value["each"])
	return text


# --- Варианты ответа -----------------------------------------------------------------------

## Подпись варианта ответа.
func option_label(option: Dictionary, request: Dictionary, view: Dictionary) -> String:
	var command := String(option.get("command", ""))
	var p := {}
	match command:
		"place_order":
			p["system"] = names.system(int(option["system"]))
		"reveal_order":
			p["system"] = names.system(int(option["system"]))
			p["order"] = names.order(_own_top_order(view, int(option["system"])))
		"buy_unit":
			p["unit"] = names.unit_kind(String(option["unit"]))
			p["area"] = names.area(int(option["area"]))
		"buy_structure":
			p["structure"] = tr("structure." + String(option["structure"]))
			p["area"] = names.area(int(option["area"]))
		"choose_asset":
			p["asset"] = tr("asset." + String(option["kind"]))
		"move_unit":
			var unit := names.unit_info(int(option["unit"]))
			p["unit"] = names.unit(int(option["unit"]))
			p["from"] = names.area(int(unit.get("area", -1)))
			p["to"] = names.area(int(option["to"]))
		"destroy_unit", "retreat_unit":
			p["unit"] = names.unit(int(option["unit"]), true)
		"reinforce":
			p["count"] = int(option["count"])
		"play_combat_card":
			p["card"] = names.combat_card(String(option["card"]))
		"assign_damage", "rally_unit", "rout_unit", "destroy_own", "target_enemy":
			p["target"] = names.combatant(option["target"], _combat_area(request, view))
		"retreat":
			p["area"] = names.area(int(option["to"]))
		"orbital_strike":
			p["from"] = names.area(int(option["from"]))
			p["target"] = names.area(int(option["target"]))
		"replace_unit":
			p["unit"] = names.unit(int(option["unit"]), true)
			p["with"] = names.unit_kind(String(option["with"]))
		"choose_event_card", "use_scheme":
			p["card"] = names.event_card(String(option["card"]))
		"choose_system":
			p["system"] = names.system(int(option["system"]))
		"swap_structure":
			p["area"] = names.area(int(option["area"]))
			p["from"] = tr("structure." + String(option["from"]))
			p["to"] = tr("structure." + String(option["to"]))
		"add_event_token":
			p["order"] = names.order(String(option["kind"]))
		"destroy_structure":
			p["structure"] = tr("structure." + _structure_kind(view, int(option["structure"])))
		"discard_card":
			p["card"] = names.combat_card(String(option["card"]))
		"buy_combat_upgrade":
			p["card"] = names.combat_card(String(option["card"]))
			p["replace"] = names.combat_card(String(option["replace"]))
			p["cost"] = _offer_cost(request.get("combat", []), String(option["card"]))
		"buy_order_upgrade":
			p["upgrade"] = names.order_upgrade(String(option["upgrade"]))
			p["cost"] = _offer_cost(request.get("orders", []), String(option["upgrade"]))
		"move_storm":
			p["storm"] = names.border(option["storm"])
			p["direction"] = tr("direction." + String(option["direction"]))
		"place_units":
			p["count"] = int(option["count"])
			p["unit"] = names.unit_kind(String(option["unit"]))
			p["area"] = names.area(int(option["area"]))
		"world_bounty":
			p["world"] = names.area(int(option["world"]))
			var take: Dictionary = option["take"]
			p["take"] = Texts.fmt("bounty." + String(take["take"]),
				{"asset": tr("asset." + String(take.get("kind", "")))})
		"choose_alternative":
			var alternatives: Array = request.get("effect", {}).get("options", [])
			var index := int(option["index"])
			p["effect"] = effect(alternatives[index]) if index < alternatives.size() \
				else str(index + 1)
		"convert_die":
			p["face"] = names.face(String(option["from"]))
		"spend_die", "lose_die", "reroll_die", "gain_die":
			p["face"] = names.face(String(option["face"]))
		"pay_dice":
			var faces: Array[String] = []
			for face: String in option["dice"]:
				faces.append(names.face(face))
			p["dice"] = ", ".join(faces)
		"choose_player":
			p["who"] = names.seat(int(option["player"]))
		"choose_area":
			p["area"] = names.area(int(option["area"]))
		"execute_as":
			p["order"] = names.order(String(option["kind"]))
		"shift_order":
			p["system"] = names.system(int(option["system"]))
			p["place"] = tr("ui.stack_top") if option["top"] else tr("ui.stack_bottom")
		"setup_tile":
			p["tile"] = names.tile(String(option["tile"]))
		"setup_cell":
			p["cell"] = names.cell(int(option["x"]), int(option["y"]))
		"setup_orientation":
			p["side"] = tr("ui.side_" + String(option["side"]))
			p["degrees"] = int(option["rotation"]) * 90
		"setup_unit":
			p["unit"] = names.unit_kind(String(option["unit"]))
			p["area"] = names.area(int(option["area"]))
		"setup_structure":
			p["structure"] = tr("structure." + String(option["structure"]))
			p["area"] = names.area(int(option["area"]))
		"setup_objective":
			p["who"] = names.seat(int(option["owner"]))
			p["area"] = names.area(int(option["area"]))
		"setup_storm":
			p["storm"] = names.border(option["border"])
		"done":
			match String(request.get("decision", "")):
				"orbital_strike":
					return tr("command.no_strike")
				"card_ability", "resolve_event", "faction_ability", "use_scheme":
					return tr("command.decline")
				"use_order_upgrade":
					return tr("command.decline")
	var text := Texts.fmt("command." + command, p)
	var extras: Array[String] = []
	if option.get("cache", false):
		extras.append(tr("ui.cache_discount"))
	if option.get("forge_for_level", false):
		extras.append(tr("ui.forge_for_level"))
	if option.get("scheme", false):
		extras.append(tr("ui.scheme_discount"))
	if not extras.is_empty():
		text += " (" + ", ".join(extras) + ")"
	return text


## Подсказка к варианту: текст карты, если вариант про карту.
func option_tooltip(option: Dictionary) -> String:
	match String(option.get("command", "")):
		"play_combat_card":
			return tr("combat_card_text." + String(option["card"]))
		"choose_event_card", "use_scheme":
			return tr("event_text." + String(option["card"]))
		"buy_combat_upgrade", "discard_card":
			return tr("combat_card_text." + String(option["card"]))
		"buy_order_upgrade":
			return tr("order_upgrade_text." + String(option["upgrade"]))
	return ""


## Ключ и заголовок группы, в которую панель кладёт вариант. Пустой ключ — общие действия
## (исполнить, отложить, готово), они идут кнопками внизу панели.
func option_group(option: Dictionary) -> Array:
	var command := String(option.get("command", ""))
	match command:
		"execute", "defer", "done":
			return ["", tr("group.actions")]
		"place_order":
			var kind := String(option["kind"])
			return ["order:" + kind, Texts.fmt("group.order", {"order": names.order(kind)})]
		"buy_unit":
			var unit := String(option["unit"])
			return ["unit:" + unit, Texts.fmt("group.unit", {"unit": names.unit_kind(unit)})]
		"buy_structure":
			var structure := String(option["structure"])
			return ["structure:" + structure,
				Texts.fmt("group.structure", {"structure": tr("structure." + structure)})]
		"move_unit":
			var id := int(option["unit"])
			return ["move:%d" % id, Texts.fmt("group.move", {"unit": names.unit(id, true)})]
		"buy_combat_upgrade":
			var card := String(option["card"])
			return ["combat:" + card,
				Texts.fmt("group.combat_upgrade", {"card": names.combat_card(card)})]
		"buy_order_upgrade":
			return ["order_upgrades", tr("group.order_upgrades")]
		"setup_unit":
			var kind := String(option["unit"])
			return ["unit:" + kind, Texts.fmt("group.unit", {"unit": names.unit_kind(kind)})]
		"setup_structure":
			var kind := String(option["structure"])
			return ["structure:" + kind,
				Texts.fmt("group.structure", {"structure": tr("structure." + kind)})]
		"setup_objective":
			var owner := int(option["owner"])
			return ["objective:%d" % owner,
				Texts.fmt("group.objective", {"who": names.seat(owner)})]
	return ["options", tr("group.options")]


## На что на карте указывает вариант: системы, области и отряды для подсветки.
func option_refs(option: Dictionary, request: Dictionary, view: Dictionary) -> Dictionary:
	var refs := {"systems": [], "areas": [], "units": []}
	for field in ["system"]:
		if option.has(field):
			refs["systems"].append(int(option[field]))
	for field in ["area", "to", "from", "target", "world"]:
		if option.has(field) and typeof(option[field]) == TYPE_FLOAT:
			refs["areas"].append(int(option[field]))
	if option.has("unit") and typeof(option["unit"]) == TYPE_FLOAT:
		refs["units"].append(int(option["unit"]))
	if option.has("target") and typeof(option["target"]) == TYPE_DICTIONARY:
		var target: Dictionary = option["target"]
		if target.has("unit"):
			refs["units"].append(int(target["unit"]))
		else:
			refs["areas"].append(_combat_area(request, view))
	if refs["systems"].is_empty() and refs["areas"].is_empty() and refs["units"].is_empty():
		for field in ["system"]:
			if request.has(field):
				refs["systems"].append(int(request[field]))
		for field in ["area", "from", "world"]:
			if request.has(field):
				refs["areas"].append(int(request[field]))
	return refs


## Цена улучшения из лавки запроса.
static func _offer_cost(offers: Array, id: String) -> int:
	for offer: Dictionary in offers:
		if String(offer.get("id", "")) == id:
			return int(offer.get("cost", 0))
	return 0


## Вид постройки по её номеру в виде партии.
static func _structure_kind(view: Dictionary, id: int) -> String:
	for structure: Dictionary in view.get("structures", []):
		if int(structure.get("id", -1)) == id:
			return String(structure.get("kind", ""))
	return ""


## Числа из JSON приходят дробными; в тексте они целые.
static func _plain(value: Variant) -> Variant:
	return int(value) if typeof(value) == TYPE_FLOAT else value


func _own_top_order(view: Dictionary, system: int) -> String:
	for stack: Dictionary in view.get("order_stacks", []):
		if int(stack["system"]) == system and not stack["tokens"].is_empty():
			var top: Dictionary = stack["tokens"].back()
			if top.get("kind") != null:
				return String(top["kind"])
	return ""


func _combat_area(request: Dictionary, view: Dictionary) -> int:
	if request.has("area"):
		return int(request["area"])
	var combat: Variant = view.get("combat")
	if combat is Dictionary:
		return int(combat["area"])
	var strike: Variant = view.get("orbital_strike")
	if strike is Dictionary and strike.has("target"):
		return int(strike["target"])
	return -1


# --- Журнал --------------------------------------------------------------------------------

## Строка журнала для события или пустая строка, если событие в журнал не идёт.
func log_line(event: Dictionary) -> String:
	var kind := String(event.get("event", ""))
	if kind in QUIET_EVENTS:
		return ""
	if kind == "reinforcements_committed" and int(event["count"]) == 0:
		return ""
	if kind == "damage_assessed" and int(event["damage"]) == 0:
		return ""
	if kind == "materiel_gained" and int(event.get("gained", 0)) == 0:
		return ""
	var key := "log." + kind
	if kind == "unit_placed" and event.get("source", {}).get("source", "") == "setup":
		key = "log.unit_set_up"
	if not Texts.has(key):
		return ""
	return Texts.fmt(key, event_params(event))


## Подстановки для строки журнала. Поля событий переводятся по имени, с поправками там,
## где одно имя поля означает разное.
func event_params(event: Dictionary) -> Dictionary:
	var kind := String(event.get("event", ""))
	var p := {}
	for field: String in event:
		var value: Variant = event[field]
		match field:
			"seat", "owner", "first_player":
				p["who"] = names.seat(int(value))
			"system":
				p["system"] = names.system(int(value))
			"area", "target":
				if value is Dictionary:
					p["target"] = names.combatant(value, int(event.get("area", -1)))
				else:
					p[field] = names.area(int(value))
			"phase":
				p["phase"] = tr("phase." + String(value))
			"face":
				p["face"] = names.face(String(value))
			"faces":
				var faces: Array[String] = []
				for face: String in value:
					faces.append(names.face(face))
				p["faces"] = ", ".join(faces)
			"units", "ships":
				p["count"] = (value as Array).size()
			"structures":
				p["structures"] = (value as Array).size()
			"by":
				p["by"] = tr("victory." + String(value))
			"cause":
				p["cause"] = tr("cause." + String(value))
			"direction":
				p["direction"] = tr("direction." + String(value))
			"card":
				var is_event := kind.begins_with("event_card") or kind.begins_with("scheme") \
					or kind == "storm_stayed"
				p["card"] = names.event_card(String(value)) if is_event \
					else names.combat_card(String(value))
			"kind":
				if kind.begins_with("order") or kind == "own_order_placed":
					p["order"] = names.order(String(value))
				elif kind.begins_with("structure"):
					p["structure"] = tr("structure." + String(value))
				elif kind.begins_with("asset"):
					p["asset"] = tr("asset." + String(value))
				else:
					p["unit"] = names.unit_kind(String(value))
			"unit":
				if not event.has("kind"):
					p["unit"] = names.unit(int(value))
			"visibility", "event", "structure":
				pass
			_:
				if typeof(value) != TYPE_DICTIONARY and typeof(value) != TYPE_ARRAY:
					p[field] = _plain(value)
	match kind:
		"unit_moved":
			p["unit"] = names.unit(int(event["unit"]))
			p["from"] = names.area(int(event["from"]))
			p["to"] = names.area(int(event["to"]))
		"units_retreated":
			p["to"] = names.area(int(event["to"]))
		"combat_started":
			p["attacker"] = names.seat(int(event["attacker"]))
			p["defender"] = names.seat(int(event["defender"]))
		"combat_decided":
			p["who"] = names.seat(int(event["winner"]))
		"structure_captured":
			p["who"] = names.seat(int(event["to"]))
		"combat_icons_borrowed":
			p["to"] = names.seat(int(event["to"]))
		"units_withdrawn":
			p["from"] = names.area(int(event["from"]))
			p["to"] = names.area(int(event["to"]))
		"order_shifted":
			p["place"] = tr("ui.stack_top") if event["top"] else tr("ui.stack_bottom")
		"die_rerolled", "die_converted":
			p["from"] = names.face(String(event["from"]))
			p["to"] = names.face(String(event["to"]))
		"unit_replaced":
			p["old"] = names.unit_kind(String(event["old_kind"]))
		"combat_upgrade_purchased":
			p["replaced"] = names.combat_card(String(event["replaced"]))
		"storm_move_cancelled":
			p["storm"] = names.border(event["storm"])
		"order_upgrade_used":
			p["upgrade"] = names.order_upgrade(String(event["upgrade"]))
		"structure_swapped":
			p["from"] = tr("structure." + String(event["from"]))
			p["to"] = tr("structure." + String(event["to"]))
		"event_token_added":
			p["order"] = names.order(String(event["kind"]))
		"order_upgrade_purchased":
			p["upgrade"] = names.order_upgrade(String(event["upgrade"]))
		"faction_ability_used":
			p["ability"] = tr("ability." + String(event["faction"]))
		"systems_dealt":
			var tiles: Array[String] = []
			for tile: String in event["tiles"]:
				tiles.append(names.tile(tile))
			p["tiles"] = ", ".join(tiles)
		"objective_placed", "objectives_returned":
			p["who"] = names.seat(int(event["seat"]))
			p["owner"] = names.seat(int(event["owner"]))
		"storm_placed":
			p["storm"] = names.border(event["border"])
		"game_ended":
			var result: Dictionary = event["result"]
			var winners: Array[String] = []
			for seat in result["winners"]:
				winners.append(names.seat(int(seat)))
			p["who"] = ", ".join(winners)
			p["reason"] = tr("end_reason." + String(result["reason"]))
	return p
