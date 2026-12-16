class_name EventRefs
extends RefCounted
## На что на карте указывает событие: системы, области и отряды. Журнал подсвечивает их
## при наведении на строку и наводит на них камеру по щелчку. Только чтение полей события.


static func of(event: Dictionary, _view: Dictionary) -> Dictionary:
	var refs := {"systems": [], "areas": [], "units": []}
	for field: String in ["area", "to", "from", "target", "world"]:
		var value: Variant = event.get(field)
		if typeof(value) == TYPE_FLOAT or typeof(value) == TYPE_INT:
			refs["areas"].append(int(value))
		elif value is Dictionary and value.has("unit"):
			refs["units"].append(int(value["unit"]))
	if event.has("system"):
		refs["systems"].append(int(event["system"]))
	var unit: Variant = event.get("unit")
	if typeof(unit) == TYPE_FLOAT or typeof(unit) == TYPE_INT:
		refs["units"].append(int(unit))
	for field: String in ["units", "ships"]:
		if event.get(field) is Array:
			for value in event[field]:
				refs["units"].append(int(value))
	return refs


## Точка карты, к которой стоит навести камеру, или `null`.
static func point(event: Dictionary, map: SectorMap) -> Variant:
	var refs := of(event, map.view)
	if not refs["areas"].is_empty():
		return map.area_center(int(refs["areas"][0]))
	if not refs["systems"].is_empty():
		return map.system_center(int(refs["systems"][0]))
	for unit: int in refs["units"]:
		var node := map.unit_node(unit)
		if node != null:
			return node.global_position
	return null
