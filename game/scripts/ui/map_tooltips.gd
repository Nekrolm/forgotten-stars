class_name MapTooltips
extends RefCounted
## Короткие подсказки к объектам карты под мышью: область, отряд, стопка приказов.
## Только то, что открыто в виде партии; правила не объясняются.


## Подсказка к цели `SectorMap.target_at` или пустая строка.
static func text(target: Dictionary, view: Dictionary, names: Names) -> String:
	if target.is_empty() or view.is_empty():
		return ""
	match String(target.get("type", "")):
		"unit":
			return unit(int(target["id"]), view, names)
		"stack":
			return stack(int(target["id"]), view, names)
	var area := int(target.get("area", -1))
	return area_info(area, view, names) if area >= 0 else ""


## Область: название, вместимость, доход, владелец, отряды, цель.
static func area_info(area: int, view: Dictionary, names: Names) -> String:
	var parts: Array[String] = [names.area(area)]
	var def: Dictionary = names.area_data(area).get("def", {})
	var info: Dictionary = view["areas"][area]
	parts.append(Texts.fmt("ui.capacity", {"count": int(info["capacity"])}))
	if int(def.get("materiel", 0)) > 0:
		parts.append(Texts.fmt("ui.income", {"count": int(def["materiel"])}))
	var owners: Array = info["owners"]
	if owners.is_empty():
		parts.append(TranslationServer.translate("ui.uncontrolled"))
	elif owners.size() > 1:
		parts.append(TranslationServer.translate("ui.contested"))
	else:
		parts.append(Texts.fmt("ui.controlled_by", {"who": names.seat(int(owners[0]))}))
	var units := 0
	for unit_item: Dictionary in view.get("units", []):
		if int(unit_item["area"]) == area:
			units += 1
	if units > 0:
		parts.append(Texts.fmt("ui.units_here", {"count": units}))
	for token: Dictionary in view.get("objectives", []):
		if int(token["area"]) == area:
			parts.append(Texts.fmt("ui.objective_of", {"who": names.seat(int(token["owner"]))}))
	return " · ".join(parts)


## Отряд: вид, владелец, область, дрогнул ли.
static func unit(id: int, view: Dictionary, names: Names) -> String:
	for item: Dictionary in view.get("units", []):
		if int(item["id"]) != id:
			continue
		var parts: Array[String] = [names.unit_kind(String(item["kind"])),
			names.seat(int(item["owner"])), names.area(int(item["area"]))]
		if bool(item.get("routed", false)):
			parts.append(TranslationServer.translate("ui.routed"))
		return " · ".join(parts)
	return ""


## Стопка приказов: высота и чей приказ сверху; свой верхний — с видом (подсмотреть).
static func stack(system: int, view: Dictionary, names: Names) -> String:
	for item: Dictionary in view.get("order_stacks", []):
		if int(item["system"]) != system:
			continue
		var tokens: Array = item["tokens"]
		if tokens.is_empty():
			break
		var top: Dictionary = tokens.back()
		var who := names.seat(int(top["owner"]))
		if top.get("kind") != null:
			who = Texts.fmt("ui.stack_top_own", {"order": names.order(String(top["kind"]))})
		return Texts.fmt("ui.stack_info", {"system": names.system(system), "count": tokens.size(),
			"top": who})
	return Texts.fmt("ui.stack_empty", {"system": names.system(system)})
