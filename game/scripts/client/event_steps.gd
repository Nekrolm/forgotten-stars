class_name EventSteps
extends RefCounted
## Как показывается каждый вид события: звук ([Sound]) и шаг анимации карты и интерфейса
## ([MapAnimator]). Таблица полна: в ней есть каждый вид из `StarsSession.content()["event_kinds"]`
## (это проверяет тест `tests/animations.gd`), поэтому новый вид события ядра не потеряется.
##
## `sound` — имя эффекта (пусто — без звука), `anim` — шаг [MapAnimator] (метод
## `_anim_<имя>`; пусто — анимации карты нет, событие показывают журнал, постановка боя или
## подсказки). `combat` — событие показывает постановка боя ([CombatStage]).

const STEPS := {
	# Подготовка поля.
	"game_started": {"sound": "", "anim": ""},
	"systems_dealt": {"sound": "card_draw", "anim": ""},
	"system_placed": {"sound": "build", "anim": "tile_slide"},
	"structure_placed": {"sound": "build", "anim": "drop_in"},
	"objective_placed": {"sound": "asset", "anim": "objective_drop"},
	"forces_returned": {"sound": "", "anim": ""},
	"objectives_returned": {"sound": "", "anim": ""},
	"storm_placed": {"sound": "storm", "anim": "storm_appear"},
	"setup_finished": {"sound": "phase", "anim": ""},
	# Раунд и планирование.
	"round_started": {"sound": "round_banner", "anim": "round_banner"},
	"phase_started": {"sound": "phase", "anim": ""},
	"order_placed": {"sound": "order_place", "anim": "token_fly_in"},
	"own_order_placed": {"sound": "", "anim": ""},
	"turn_skipped": {"sound": "", "anim": ""},
	# Операции.
	"order_revealed": {"sound": "order_reveal", "anim": "token_flip"},
	"order_deferred": {"sound": "order_defer", "anim": "token_to_deck"},
	"order_restarted": {"sound": "", "anim": ""},
	"step_undone": {"sound": "", "anim": ""},
	"order_resolved": {"sound": "", "anim": "token_resolve"},
	"unit_purchased": {"sound": "purchase", "anim": "materialise"},
	"structure_purchased": {"sound": "build", "anim": "rise"},
	"combat_upgrade_purchased": {"sound": "card_play", "anim": "upgrade_card"},
	"order_upgrade_purchased": {"sound": "card_play", "anim": "upgrade_card"},
	"order_upgrade_used": {"sound": "asset", "anim": ""},
	"structure_swapped": {"sound": "build", "anim": "rise_area"},
	"event_token_added": {"sound": "order_defer", "anim": "token_to_deck"},
	"scheme_entered": {"sound": "scheme", "anim": "scheme_card"},
	"scheme_discarded": {"sound": "card_draw", "anim": ""},
	"scheme_used": {"sound": "scheme", "anim": "scheme_card"},
	"storm_move_cancelled": {"sound": "storm", "anim": ""},
	"asset_gained": {"sound": "asset", "anim": "asset_fly"},
	"asset_lost": {"sound": "rout", "anim": ""},
	"materiel_lost": {"sound": "rout", "anim": ""},
	"asset_at_limit": {"sound": "", "anim": ""},
	"unit_moved": {"sound": "move_ship", "anim": "move_path"},
	"area_contested": {"sound": "hit", "anim": ""},
	# Бой: показывает постановка боя.
	"combat_started": {"sound": "combat_start", "anim": "", "combat": true},
	"dice_rolled": {"sound": "dice_throw", "anim": "", "combat": true},
	"reinforcements_committed": {"sound": "asset", "anim": "", "combat": true},
	"combat_cards_drawn": {"sound": "card_draw", "anim": "", "combat": true},
	"own_combat_cards_drawn": {"sound": "", "anim": "", "combat": true},
	"execution_round_started": {"sound": "phase", "anim": "", "combat": true},
	"combat_card_chosen": {"sound": "", "anim": "", "combat": true},
	"own_combat_card_chosen": {"sound": "", "anim": "", "combat": true},
	"combat_card_revealed": {"sound": "card_play", "anim": "", "combat": true},
	"combat_token_gained": {"sound": "dice_land", "anim": "", "combat": true},
	"combat_card_played_for_icons": {"sound": "card_play", "anim": "", "combat": true},
	"combat_icons_borrowed": {"sound": "card_play", "anim": "", "combat": true},
	"reinforcement_placed": {"sound": "purchase", "anim": "", "combat": true},
	"face_down_card_seen": {"sound": "", "anim": "", "combat": true},
	"card_unit_ability": {"sound": "", "anim": "", "combat": true},
	"combat_card_discarded": {"sound": "card_draw", "anim": "", "combat": true},
	"damage_step_repeated": {"sound": "", "anim": "", "combat": true},
	"card_ability_declined": {"sound": "", "anim": "", "combat": true},
	"die_gained": {"sound": "dice_land", "anim": "", "combat": true},
	"dice_lost": {"sound": "", "anim": "", "combat": true},
	"die_rerolled": {"sound": "dice_throw", "anim": "", "combat": true},
	"die_converted": {"sound": "dice_land", "anim": "", "combat": true},
	"combat_tokens_lost": {"sound": "", "anim": "", "combat": true},
	"combatant_rallied": {"sound": "asset", "anim": "", "combat": true},
	"reinforcement_destroyed": {"sound": "destroy", "anim": "", "combat": true},
	"damage_assessed": {"sound": "", "anim": "", "combat": true},
	"damage_suffered": {"sound": "hit", "anim": "", "combat": true},
	"unit_routed": {"sound": "rout", "anim": "", "combat": true},
	"execution_round_ended": {"sound": "", "anim": "", "combat": true},
	"morale_compared": {"sound": "", "anim": "", "combat": true},
	"combat_decided": {"sound": "capture", "anim": "", "combat": true},
	"units_retreated": {"sound": "move_ship", "anim": "retreat"},
	"retreat_impossible": {"sound": "", "anim": ""},
	"structure_captured": {"sound": "capture", "anim": "capture"},
	"structure_destroyed": {"sound": "destroy", "anim": "destroy"},
	"combat_deck_shuffled": {"sound": "", "anim": ""},
	"combat_ended": {"sound": "", "anim": "", "combat": true},
	"units_withdrawn": {"sound": "move_ship", "anim": "retreat"},
	"order_shifted": {"sound": "order_place", "anim": ""},
	"strike_aimed": {"sound": "", "anim": "", "combat": true},
	"orbital_strike_started": {"sound": "combat_start", "anim": "", "combat": true},
	"orbital_strike_ended": {"sound": "hit", "anim": "", "combat": true},
	"unit_destroyed": {"sound": "destroy", "anim": "destroy"},
	"faction_ability_used": {"sound": "scheme", "anim": ""},
	"unit_replaced": {"sound": "purchase", "anim": "materialise"},
	"unit_placed": {"sound": "purchase", "anim": "drop_in"},
	"materiel_spent": {"sound": "", "anim": ""},
	# Обновление.
	"materiel_gained": {"sound": "income", "anim": "income"},
	"objective_collected": {"sound": "objective", "anim": "objective_fly"},
	"units_rallied": {"sound": "asset", "anim": "rally"},
	"orders_returned": {"sound": "card_draw", "anim": ""},
	"event_cards_drawn": {"sound": "card_draw", "anim": "event_draw"},
	"own_event_cards_drawn": {"sound": "", "anim": ""},
	"event_card_chosen": {"sound": "card_play", "anim": ""},
	"event_card_revealed": {"sound": "card_play", "anim": "event_card"},
	"storm_moved": {"sound": "storm", "anim": "storm_slide"},
	"storm_stayed": {"sound": "", "anim": ""},
	"event_card_resolved": {"sound": "", "anim": ""},
	"event_deck_shuffled": {"sound": "card_draw", "anim": ""},
	"first_player_passed": {"sound": "first_player", "anim": "first_player"},
	"player_eliminated": {"sound": "destroy", "anim": ""},
	"round_ended": {"sound": "", "anim": ""},
	"game_ended": {"sound": "", "anim": ""},
}


static func step(kind: String) -> Dictionary:
	return STEPS.get(kind, {})


## Звук события: по таблице, с уточнениями по данным события (наземный отряд шагает,
## корабль летит; победа или поражение в конце партии).
static func sound_for(event: Dictionary, map: SectorMap, human: int) -> String:
	var kind := String(event.get("event", ""))
	match kind:
		"unit_moved":
			return "move_ground" if map != null and map.is_world(int(event["to"])) else "move_ship"
		"game_ended":
			var winners: Array = event.get("result", {}).get("winners", [])
			return "victory" if winners.has(float(human)) or winners.has(human) else "defeat"
		"materiel_gained":
			return "income" if int(event.get("gained", 0)) > 0 else ""
	return String(step(kind).get("sound", ""))


## События, на которые отряды фракции отвечают боевым кличем: боевая карта легла на стол.
const CRY_EVENTS := ["combat_card_revealed", "combat_card_played_for_icons"]


## Боевой клич к событию: `cry_<фракция>` того, чья карта легла на стол (варианты `_1`,
## `_2` выбираются случайно); звучит вместе с основным звуком. `factions` — фракции по местам.
static func cry_for(event: Dictionary, factions: Array) -> String:
	if not CRY_EVENTS.has(String(event.get("event", ""))):
		return ""
	var seat := int(event.get("seat", -1))
	if seat < 0 or seat >= factions.size():
		return ""
	return "cry_" + String(factions[seat])


## Все имена звуков, на которые ссылается таблица (для проверки путей).
static func sound_ids() -> Array[String]:
	var ids: Array[String] = ["move_ground", "victory", "defeat", "ui_click", "ui_hover"]
	for kind: String in STEPS:
		var id := String(STEPS[kind]["sound"])
		if not id.is_empty() and not ids.has(id):
			ids.append(id)
	return ids
