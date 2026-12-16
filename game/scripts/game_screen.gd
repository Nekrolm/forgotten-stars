extends Node
## Экран партии: связывает клиент партии, карту сектора и интерфейс.
##
## Партия берётся из [Launch]: новая или продолжение. Если сцена запущена напрямую,
## начинается новая партия со случайным зерном за первую фракцию раскладки.

@onready var client: GameClient = $GameClient
@onready var map: SectorMap = $SectorMap
@onready var hud: Hud = $Hud


func _ready() -> void:
	Texts.ensure_loaded()
	get_viewport().physics_object_picking = true
	map.names = client.names
	client.view_changed.connect(_on_view_changed)
	client.event_presented.connect(_on_event_presented)
	client.decision_requested.connect(_on_decision_requested)
	client.decision_closed.connect(hud.decision_panel.close)
	client.bot_thinking.connect(hud.set_thinking)
	client.game_over.connect(func(result: Dictionary) -> void:
		hud.show_game_over(result, client.names))
	client.failed.connect(hud.toast)
	var panel := hud.decision_panel
	panel.option_chosen.connect(_on_option_chosen)
	panel.option_hovered.connect(map.highlight)
	panel.option_unhovered.connect(map.clear_highlight)
	hud.speed_changed.connect(func(speed: float) -> void: client.queue.speed = speed)
	hud.skip_pressed.connect(client.queue.skip)
	hud.overview_pressed.connect(func() -> void: map.rig.overview())
	hud.menu_pressed.connect(_on_menu)
	map.area_hovered.connect(_on_area_hovered)
	hud.set_thinking(false)
	_start()


func _start() -> void:
	var error := ""
	if not Launch.save_text.is_empty():
		error = client.resume(Launch.save_text)
	else:
		var config := Launch.config
		if config.is_empty():
			config = {"seed": randi(), "seats": ["human", "random"]}
		error = client.start_new(config)
	if not error.is_empty():
		hud.toast(error)


func _on_view_changed(view: Dictionary) -> void:
	map.show_view(view, false)
	hud.update_view(view, client.names)


func _on_event_presented(event: Dictionary, line: String, duration: float, instant: bool) -> void:
	map.present_event(event, duration, instant)
	if not line.is_empty():
		hud.add_log(line, event)


func _on_decision_requested(request: Dictionary) -> void:
	hud.update_view(client.view, client.names)
	hud.decision_panel.show_request(request, client.view, client.labels)


func _on_option_chosen(index: int) -> void:
	map.clear_highlight()
	client.choose(index)


func _on_area_hovered(area: int) -> void:
	if area < 0 or client.shown_view.is_empty():
		hud.show_info("")
		return
	hud.show_info(_area_info(area, client.shown_view))


## Короткая справка об области под мышью: название, вместимость, доход, владелец.
func _area_info(area: int, view: Dictionary) -> String:
	var names := client.names
	var parts: Array[String] = [names.area(area)]
	var def: Dictionary = names.area_data(area).get("def", {})
	var info: Dictionary = view["areas"][area]
	parts.append(Texts.fmt("ui.capacity", {"count": int(info["capacity"])}))
	if int(def.get("materiel", 0)) > 0:
		parts.append(Texts.fmt("ui.income", {"count": int(def["materiel"])}))
	var owners: Array = info["owners"]
	if owners.is_empty():
		parts.append(tr("ui.uncontrolled"))
	elif owners.size() > 1:
		parts.append(tr("ui.contested"))
	else:
		parts.append(Texts.fmt("ui.controlled_by", {"who": names.seat(int(owners[0]))}))
	var units := 0
	for unit: Dictionary in view.get("units", []):
		if int(unit["area"]) == area:
			units += 1
	if units > 0:
		parts.append(Texts.fmt("ui.units_here", {"count": units}))
	for token: Dictionary in view.get("objectives", []):
		if int(token["area"]) == area:
			parts.append(Texts.fmt("ui.objective_of", {"who": names.seat(int(token["owner"]))}))
	return " · ".join(parts)


func _on_menu() -> void:
	if client.is_running() and client.autosave:
		client.save_to(GameClient.AUTOSAVE_PATH)
	get_tree().change_scene_to_file(Launch.MENU_SCENE)
