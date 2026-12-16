class_name EventCues
extends RefCounted
## Подсказки к событиям поверх анимаций карты: камера подлетает к системе раскрытого
## приказа (своего и соперника), над системой всплывает, что получено или куда ушёл
## жетон; шаги фазы обновления (цели, доход, восстановление, штормы, первый игрок) —
## короткими надписями на карте и по центру экрана. Только показ: состояние карты
## задаёт вид партии.

## Расстояние камеры, когда она подлетает к системе раскрытого приказа.
const REVEAL_DISTANCE := 34.0


static func present(event: Dictionary, map: SectorMap, client: GameClient, hud: Hud) -> void:
	var kind := String(event.get("event", ""))
	var seat := int(event.get("seat", -1))
	var color := map.faction_color(seat).lightened(0.45)
	var names := client.names
	match kind:
		"round_started":
			hud.cue(Texts.fmt("ui.round", {"round": int(event["round"]), "max": Hud.ROUNDS}))
		"phase_started":
			hud.cue(TranslationServer.translate("phase." + String(event["phase"])))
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
		"objective_collected":
			map.float_text(map.area_center(int(event["area"])),
				TranslationServer.translate("ui.cue_objective"), color, 1.8)
		"materiel_gained":
			if int(event.get("gained", 0)) == 0:
				return
			hud.cue(Texts.fmt("ui.cue_materiel", {"who": names.faction(seat),
				"amount": int(event.get("gained", event.get("amount", 0)))}))
		"units_rallied":
			var areas := {}
			for unit in event.get("units", []):
				var info := names.unit_info(int(unit))
				if info.has("area"):
					areas[int(info["area"])] = true
			for area: int in areas:
				map.float_text(map.area_center(area), TranslationServer.translate("ui.cue_rallied"), color)
		"storm_moved":
			map.float_text(map.border_center(event["to"]), TranslationServer.translate("ui.cue_storm"),
				Color(0.8, 0.6, 1.0), 1.8)
		"system_placed":
			var cell := SectorMap.cell_center(Vector2i(int(event["x"]), int(event["y"])))
			map.ensure_visible(cell)
			if seat != client.human_seat():
				map.float_text(cell, names.tile(String(event["tile"])), color, 1.4)
		"objective_placed":
			if seat != client.human_seat():
				map.float_text(map.area_center(int(event["area"])),
					TranslationServer.translate("ui.cue_objective"),
					map.faction_color(int(event["owner"])).lightened(0.45), 1.0)
		"storm_placed":
			map.float_text(map.border_center(event["border"]),
				TranslationServer.translate("ui.cue_storm_placed"), Color(0.8, 0.6, 1.0), 1.4)
		"first_player_passed":
			hud.cue(Texts.fmt("ui.first_player", {"who": names.seat(seat)}))
		"player_eliminated":
			hud.cue(Texts.fmt("ui.cue_eliminated", {"who": names.seat(seat)}), 2.5)
