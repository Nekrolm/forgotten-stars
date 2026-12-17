class_name ModeContext
extends RefCounted
## Всё, с чем работают режимы взаимодействия: клиент партии, карта, полоса режима,
## подписи и данные игры. Ответ режим отдаёт через [method choose], чтобы экран партии
## знал, кто ответил на запрос.

var client: GameClient
var map: SectorMap
var hud: Hud
var bar: ModeBar
var labels: Labels
var names: Names
## Постановка боя на карте и интерфейс боя (часть 3).
var stage: CombatStage
var combat_hud: CombatHud
## Данные игры из моста (`StarsSession.content()`): фракции, карты событий.
var content: Dictionary = {}
## Ответ на текущий запрос вариантом с этим номером. Задаёт экран партии.
var choose: Callable
## Начать текущий приказ заново. Задаёт экран партии.
var restart_order: Callable
## Отменить последнее действие. Задаёт экран партии.
var undo: Callable


## Данные фракции по идентификатору.
func faction(id: String) -> Dictionary:
	for item: Dictionary in content.get("factions", []):
		if String(item.get("id", "")) == id:
			return item
	return {}


## Данные карты события по идентификатору.
func event_card(id: String) -> Dictionary:
	for item: Dictionary in content.get("event_cards", []):
		if String(item.get("id", "")) == id:
			return item
	return {}


## Данные улучшения приказа по идентификатору: к какому приказу оно относится и т. п.
func order_upgrade(id: String) -> Dictionary:
	for item: Dictionary in content.get("order_upgrades", []):
		if String(item.get("id", "")) == id:
			return item
	return {}
