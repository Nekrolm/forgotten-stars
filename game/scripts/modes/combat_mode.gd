extends InteractionMode
## Бой и орбитальный удар: подкрепления (`commit_reinforcements`), выбор боевой карты
## (`choose_combat_card`), распределение урона (`assign_damage`, и в бою, и при ударе),
## отступление (`retreat`) и вопросы способностей боевых карт (`card_ability`).
##
## Всё выбирается прямо на постановке боя ([CombatStage]): карта — щелчком по руке внизу,
## урон — щелчком по своему отряду, жетону подкрепления или бастиону, кубик для переворота
## или платы — щелчком по кубику в лотке, место для отступления — щелчком по подсвеченной
## области (постановка на время открывает карту вокруг). Кнопки полосы повторяют те же
## варианты, когда их немного, и дают «Применить», «Отказаться», «Не платить».

const DIRECT_COMMANDS := ["assign_damage", "rally_unit", "rout_unit", "retreat_unit"]


func mode_name() -> String:
	return "combat"


func setup(context: ModeContext) -> void:
	super.setup(context)
	ctx.combat_hud.card_pressed.connect(_on_card_pressed)


func decision() -> String:
	return String(request.get("decision", ""))


func show() -> void:
	ctx.combat_hud.set_hand_enabled(false)
	ctx.stage.tray.clear_highlight()
	ctx.stage.clear_token_highlight()
	ctx.map.clear_highlight()
	match decision():
		"commit_reinforcements":
			_show_reinforcements()
		"choose_combat_card":
			_show_card_choice()
		"assign_damage":
			_show_targets(tr("ui.pick_damage_target"))
		"retreat":
			_show_retreat()
		"card_ability":
			_show_ability()


func suspend() -> void:
	super.suspend()
	_clear_stage()


func finish() -> void:
	super.finish()
	_clear_stage()


func _clear_stage() -> void:
	ctx.combat_hud.set_hand_enabled(false)
	ctx.stage.tray.clear_highlight()
	ctx.stage.clear_token_highlight()
	if ctx.stage.is_map_open():
		ctx.stage.close_map()


# --- Подкрепления --------------------------------------------------------------------------

func _show_reinforcements() -> void:
	open_bar()
	var stock := int(own_player()["assets"]["reinforcement"])
	ctx.bar.set_info(Texts.fmt("ui.reinforcement_stock", {"count": stock}))
	for index in options().size():
		var count := int(options()[index].get("count", 0))
		var label := tr("ui.no_reinforcements") if count == 0 \
			else ctx.labels.option_label(options()[index], request, view)
		add_option_action(index, label, tr("ui.reinforce_tip") if count > 0 else "")


# --- Выбор карты ---------------------------------------------------------------------------

func _show_card_choice() -> void:
	open_bar()
	ctx.bar.set_info(tr("ui.pick_card_hint"))
	ctx.combat_hud.set_hand_enabled(true)


func _on_card_pressed(card: String) -> void:
	if not is_ready() or decision() != "choose_combat_card":
		return
	submit(find_option({"command": "play_combat_card", "card": card}))


# --- Урон и цели в бою ---------------------------------------------------------------------

## Подсветить участников боя из вариантов (отряды, жетоны, бастион) и дать кнопки.
func _show_targets(hint: String) -> void:
	open_bar()
	ctx.bar.set_info(hint)
	var refs := {"units": [], "structures": []}
	var tokens: Array = []
	for option: Dictionary in options():
		var target := _target_of(option)
		match String(target.get("combatant", "")):
			"unit":
				refs["units"].append(int(target["unit"]))
			"bastion":
				refs["structures"].append(int(target["structure"]))
			"reinforcement":
				tokens.append([_target_seat(option), int(target["token"])])
	var style := "danger" if decision() == "assign_damage" else "option"
	ctx.map.highlight(refs, style)
	ctx.stage.highlight_tokens(tokens, SectorMap.STYLE_COLORS[style])
	_add_buttons(DIRECT_COMMANDS)


## Участник боя, на которого указывает вариант (у отступления отряда — отряд).
func _target_of(option: Dictionary) -> Dictionary:
	if option.get("target") is Dictionary:
		return option["target"]
	if String(option.get("command", "")) == "retreat_unit":
		return {"combatant": "unit", "unit": option["unit"]}
	return {}


## Чей это участник: урон и плата — свои, у «соперник приводит в дрожь» тоже свои.
func _target_seat(_option: Dictionary) -> int:
	return int(request.get("seat", human()))


func pick_unit(unit: int) -> void:
	for option: Dictionary in options():
		var target := _target_of(option)
		if String(target.get("combatant", "")) == "unit" and int(target["unit"]) == unit:
			submit(find_option(option))
			return
	super.pick_unit(unit)


func pick_token(seat: int, id: int) -> void:
	if seat != int(request.get("seat", -1)):
		return
	for option: Dictionary in options():
		var target := _target_of(option)
		if String(target.get("combatant", "")) == "reinforcement" and int(target["token"]) == id:
			submit(find_option(option))
			return


func pick_structure(id: int) -> void:
	for option: Dictionary in options():
		var target := _target_of(option)
		if String(target.get("combatant", "")) == "bastion" and int(target["structure"]) == id:
			submit(find_option(option))
			return


# --- Отступление ---------------------------------------------------------------------------

func _show_retreat() -> void:
	ctx.stage.open_map()
	open_bar()
	ctx.bar.set_info(tr("ui.pick_area"))
	var areas := []
	for option: Dictionary in options():
		areas.append(int(option["to"]))
	ctx.map.highlight({"areas": areas}, "option")
	_add_buttons(["retreat"])


func pick_area(area: int) -> void:
	for option: Dictionary in options():
		var command := String(option.get("command", ""))
		if command == "retreat" and int(option["to"]) == area:
			submit(find_option(option))
			return
		if command == "place_units" and int(option["area"]) == area:
			submit(find_option(option))
			return


# --- Способности карт ----------------------------------------------------------------------

func _show_ability() -> void:
	var commands := _commands()
	if commands.has("place_units"):
		var areas := []
		for option: Dictionary in options():
			if option.has("area"):
				areas.append(int(option["area"]))
		var hidden := areas.any(func(area: int) -> bool: return not ctx.map.is_area_shown(area))
		if hidden:
			ctx.stage.open_map([ctx.map.area_system(ctx.stage.area)])
		open_bar()
		ctx.bar.set_info(tr("ui.pick_area"))
		ctx.map.highlight({"areas": areas}, "option")
		_add_buttons(["place_units", "execute", "done"])
		return
	if commands.has("convert_die") or commands.has("spend_die"):
		open_bar()
		ctx.bar.set_info(tr("ui.pick_die"))
		var faces := []
		for option: Dictionary in options():
			for field: String in ["from", "face"]:
				if option.has(field) and String(option["command"]) in ["convert_die", "spend_die"]:
					faces.append(String(option[field]))
		ctx.stage.tray.highlight(ctx.stage.side_of(int(request["seat"])), faces)
		# Плата бывает и отрядом: «привести в дрожь свой отряд».
		if commands.has("rout_unit"):
			_highlight_fighters()
		_add_buttons(["convert_die", "spend_die", "rout_unit", "execute", "done"])
		return
	if commands.any(func(command: String) -> bool: return command in DIRECT_COMMANDS):
		_show_targets(tr("ui.pick_unit_hint"))
		_add_buttons(["execute", "done"])
		return
	open_bar()
	_add_buttons(["choose_alternative", "execute", "done"])


func _highlight_fighters() -> void:
	var refs := {"units": []}
	var tokens := []
	for option: Dictionary in options():
		var target := _target_of(option)
		match String(target.get("combatant", "")):
			"unit":
				refs["units"].append(int(target["unit"]))
			"reinforcement":
				tokens.append([int(request["seat"]), int(target["token"])])
	ctx.map.add_highlight(refs, "option")
	ctx.stage.highlight_tokens(tokens, SectorMap.STYLE_COLORS["option"])


func pick_die(target: Dictionary) -> void:
	if int(target.get("seat", -1)) != int(request.get("seat", -2)):
		return
	var face := String(target.get("face", ""))
	for command: String in ["convert_die", "spend_die"]:
		var index := find_option({"command": command, "from": face}) if command == "convert_die" \
			else find_option({"command": command, "face": face})
		if index >= 0:
			submit(index)
			return


func _commands() -> Array:
	var result := []
	for option: Dictionary in options():
		var command := String(option.get("command", ""))
		if not result.has(command):
			result.append(command)
	return result


## Кнопки полосы для вариантов этих команд, по порядку команд. Одинаковые подписи —
## одна кнопка (неразличимые отряды).
func _add_buttons(commands: Array) -> void:
	var seen := {}
	for command: String in commands:
		for index in options().size():
			var option: Dictionary = options()[index]
			if String(option.get("command", "")) != command:
				continue
			var label := _button_label(option)
			if seen.has(label):
				continue
			seen[label] = true
			add_option_action(index, label, _button_tip(option))


func _button_label(option: Dictionary) -> String:
	match String(option.get("command", "")):
		"execute":
			return tr("ui.apply_ability")
		"done":
			if decision() == "card_ability" and int(request.get("owner", -1)) != int(request.get("seat", -1)):
				return tr("ui.dont_pay")
			if decision() == "card_ability" and _commands().has("convert_die"):
				return tr("ui.stop")
	return ctx.labels.option_label(option, request, view)


func _button_tip(option: Dictionary) -> String:
	if String(option.get("command", "")) == "choose_alternative":
		return ctx.labels.decision_tooltip(request)
	return ""


func hover_text(target: Dictionary) -> String:
	match String(target.get("type", "")):
		"die":
			return Texts.fmt("ui.die_of", {"face": ctx.names.face(String(target.get("face", "")))})
		"token":
			return ctx.names.combatant({"combatant": "reinforcement", "token": target["id"]})
	return ""


func cancel() -> bool:
	return false


func targets() -> Array:
	var result := button_targets()
	match decision():
		"choose_combat_card":
			for tile in ctx.combat_hud.hand_buttons():
				if not (tile as BaseButton).disabled:
					result.append({"type": "button", "button": tile})
		"retreat":
			for option: Dictionary in options():
				result.append({"type": "area", "id": int(option["to"])})
	for option: Dictionary in options():
		var command := String(option.get("command", ""))
		var target := _target_of(option)
		match String(target.get("combatant", "")):
			"unit":
				result.append({"type": "unit", "id": int(target["unit"])})
			"reinforcement":
				result.append({"type": "token", "seat": int(request["seat"]), "id": int(target["token"])})
			"bastion":
				result.append({"type": "structure", "id": int(target["structure"])})
		if command == "place_units":
			result.append({"type": "area", "id": int(option["area"])})
		if command in ["convert_die", "spend_die"]:
			var face := String(option["from"] if command == "convert_die" else option["face"])
			var side := ctx.stage.side_of(int(request["seat"]))
			var dice: Array = ctx.stage.tray.faces(side) if side >= 0 else []
			var index := dice.find(face)
			if index >= 0:
				result.append({"type": "die", "seat": int(request["seat"]), "index": index,
					"id": index, "face": face})
	return result
