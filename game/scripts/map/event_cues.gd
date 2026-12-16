class_name EventCues
extends RefCounted
## Подсказки к событиям поверх анимаций карты: камера подлетает к системе раскрытого
## приказа (своего и соперника), над системой всплывает, что получено или куда ушёл
## жетон. Так за ходом соперника можно следить без журнала. Только показ: состояние
## карты задаёт вид партии.

## Расстояние камеры, когда она подлетает к системе раскрытого приказа.
const REVEAL_DISTANCE := 34.0


static func present(event: Dictionary, map: SectorMap, client: GameClient) -> void:
	var kind := String(event.get("event", ""))
	var seat := int(event.get("seat", -1))
	var color := map.faction_color(seat).lightened(0.45)
	match kind:
		"order_revealed":
			map.rig.focus(map.system_center(int(event["system"])), REVEAL_DISTANCE)
		"order_deferred":
			map.float_text(map.system_center(int(event["system"])),
				TranslationServer.translate("ui.cue_to_event_deck"), color)
		"order_resolved":
			if bool(event.get("to_event_deck", false)):
				map.float_text(map.system_center(int(event["system"])),
					TranslationServer.translate("ui.cue_to_event_deck"), color)
		"asset_gained":
			var active: Variant = client.shown_view.get("active_order")
			if active is Dictionary:
				map.float_text(map.system_center(int(active["system"])),
					"+" + TranslationServer.translate("asset." + String(event["kind"])), color)
