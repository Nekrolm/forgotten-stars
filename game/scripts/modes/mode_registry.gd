class_name ModeRegistry
extends RefCounted
## Реестр режимов взаимодействия: какой режим отвечает на какой вид решения.
##
## На каждый режим один экземпляр: он живёт, пока идут запросы его видов, и может
## отвечать на них подряд. Свой режим есть у каждого вида решения ядра; общая панель
## решения остаётся запасным путём для вида без режима. Новый режим добавляется строкой
## в [constant MODES].

## Скрипт режима → виды решений (`DecisionKind` ядра), которые он показывает.
const MODES := {
	"res://scripts/modes/planning_mode.gd": ["place_order"],
	"res://scripts/modes/order_mode.gd": ["reveal_order", "execute_or_defer"],
	"res://scripts/modes/advance_mode.gd": ["move_ships", "move_ground_units", "orbital_strike"],
	"res://scripts/modes/deploy_mode.gd": ["deploy_units", "deploy_structure"],
	"res://scripts/modes/dominate_mode.gd": ["choose_asset", "faction_ability"],
	"res://scripts/modes/capacity_mode.gd": ["destroy_excess"],
	"res://scripts/modes/event_mode.gd": ["choose_event_card", "move_storm", "resolve_event"],
	"res://scripts/modes/setup_mode.gd": [
		"setup_tile", "setup_cell", "setup_orientation", "setup_forces", "setup_objective",
		"setup_storm",
	],
	"res://scripts/modes/shop_mode.gd": ["buy_upgrades"],
	"res://scripts/modes/scheme_mode.gd": ["use_scheme"],
	"res://scripts/modes/upgrade_mode.gd": ["use_order_upgrade", "destroy_for_upgrade"],
	"res://scripts/modes/choice_mode.gd": ["choose_player", "lose_asset"],
	"res://scripts/modes/combat_mode.gd": [
		"commit_reinforcements", "choose_combat_card", "assign_damage", "retreat", "card_ability",
	],
}

var _by_kind: Dictionary = {}


func _init(context: ModeContext) -> void:
	for path: String in MODES:
		var mode: InteractionMode = load(path).new()
		mode.setup(context)
		for kind: String in MODES[path]:
			_by_kind[kind] = mode


## Режим для вида решения или `null`, если вид показывает общая панель.
func mode_for(kind: String) -> InteractionMode:
	return _by_kind.get(kind)


## Все виды решений, у которых есть свой режим.
func kinds() -> Array:
	return _by_kind.keys()
