extends Node3D
## Главное меню: трёхмерная сцена (космос с туманностями, мир с облаками и спутником,
## на переднем плане корабль одной из фракций, медленный дрейф камеры) и пункты меню:
## продолжить, новая игра, сетевая игра, настройки, справочник правил, выход.
## «Сетевая игра» открывает [NetPanel] (создать стол или подключиться), затем лобби
## ([LobbyPanel]); когда партия начинается, клиент и свой сервер уходят в [Launch].
##
## Корабль — модель отряда через [Models] (файл художника, если он есть, иначе заглушка).
## «Новая игра» открывает подготовку партии ([NewGamePanel]); справочник фракции —
## по кнопке «?» рядом с выбором фракции.

## Корабли на переднем плане: вид отряда и фракция.
const SHIPS := [["cathedral_cruiser", "choir"], ["beacon_ship", "wardens"], ["nacre_spire", "remnant"],
	["chain_hulk", "clans"]]
const PLANET := "ghalmet"
const SHIP_LENGTH := 2.4

var _factions: Array = []
var _content: Dictionary = {}
var _time := 0.0
var _camera_base: Transform3D

@onready var _camera: Camera3D = $Camera
@onready var _planet: MeshInstance3D = $Planet
@onready var _moon: MeshInstance3D = $MoonPivot/Moon
@onready var _moon_pivot: Node3D = $MoonPivot
@onready var _ship_pivot: Node3D = $ShipPivot
@onready var _version_label: Label = %VersionLabel
@onready var _main: Control = %MainButtons
@onready var _setup: NewGamePanel = %SetupPanel
@onready var _reference: FactionPanel = %Reference
@onready var _continue: Button = %ContinueButton
@onready var _settings: SettingsPanel = %Settings
@onready var _rules: RulesReference = %Rules
var _net: NetPanel
var _lobby: LobbyPanel
var _credits: CreditsPanel
var _tutorial_button: Button
## Сообщение под пунктами меню (сохранение не открылось).
var _notice: Label


func _ready() -> void:
	Texts.ensure_loaded()
	Settings.apply()
	%NewGameButton.pressed.connect(_show_setup.bind(true))
	%SettingsButton.pressed.connect(func() -> void: _settings.open())
	%RulesButton.pressed.connect(func() -> void: _rules.open(_content))
	%QuitButton.pressed.connect(func() -> void: get_tree().quit())
	_continue.pressed.connect(_on_continue)
	_build_network()
	_build_extras()
	# Пока открыты настройки или справочник, заголовок и пункты меню не мешают читать.
	for overlay: Control in [_settings, _rules, _credits]:
		overlay.visibility_changed.connect(func() -> void:
			$UI/Margin.visible = not (_settings.visible or _rules.visible or _credits.visible))
	_setup.back_pressed.connect(_show_setup.bind(false))
	_setup.start_requested.connect(_on_start)
	_setup.reference_requested.connect(func(faction: String) -> void:
		_reference.open_reference(faction, _content))
	_content = JSON.parse_string(StarsSession.content())
	Models.set_levels(_content)
	CardFace.set_content(_content)
	for faction: Dictionary in _content.get("factions", []):
		_factions.append(String(faction["id"]))
	_setup.setup(_factions)
	_build_scene()
	_show_setup(false)
	_refresh_texts()
	Sound.music("menu")
	if "--self-test" in OS.get_cmdline_user_args():
		_self_test.call_deferred()


## Самопроверка выпущенной сборки: партия с советом ядра за человека до конца, затем
## выход (код 0 — партия доиграна). Запуск: `forgotten-stars --headless -- --self-test`.
func _self_test() -> void:
	get_tree().create_timer(600.0).timeout.connect(func() -> void:
		printerr("self-test: timed out")
		get_tree().quit(1))
	print("self-test: version %s, extension loaded" % StarsCore.version())
	Launch.new_game({"seed": 7, "seats": ["human", "easy"]})
	Launch.self_test = true
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


## Обучение, «Об игре» и строка сообщений меню.
func _build_extras() -> void:
	_tutorial_button = Button.new()
	_tutorial_button.name = "TutorialButton"
	_tutorial_button.text = "ui.tutorial"
	_tutorial_button.custom_minimum_size = Vector2(320, 44)
	_main.add_child(_tutorial_button)
	_tutorial_button.pressed.connect(start_tutorial)
	var credits_button := Button.new()
	credits_button.name = "CreditsButton"
	credits_button.text = "ui.credits"
	credits_button.custom_minimum_size = Vector2(320, 44)
	_main.add_child(credits_button)
	_main.move_child(credits_button, %QuitButton.get_index())
	_credits = CreditsPanel.new()
	_credits.name = "Credits"
	_credits.visible = false
	$UI.add_child(_credits)
	credits_button.pressed.connect(_credits.open)
	_notice = Label.new()
	_notice.name = "Notice"
	_notice.visible = false
	_notice.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_notice.custom_minimum_size = Vector2(320, 0)
	_notice.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_notice.add_theme_color_override("font_color", Color(1.0, 0.75, 0.6))
	_main.add_child(_notice)


## Обучение стоит сразу под «Новой игрой», пока его не прошли; потом — ниже, у настроек.
func _place_tutorial_button() -> void:
	var done := Tutorial.is_completed()
	var after: Control = %NewGameButton if not done else _main.get_node("NetworkButton")
	_main.move_child(_tutorial_button, after.get_index() + 1)
	_tutorial_button.theme_type_variation = &"" if done else &"MenuButtonMain"
	_tutorial_button.custom_minimum_size = Vector2(320, 44 if done else 52)


func start_tutorial() -> void:
	Tutorial.restart()
	Tutorial.set_in_progress(true)
	Launch.tutorial_game()
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


func credits_panel() -> CreditsPanel:
	return _credits


func show_notice(text: String) -> void:
	_notice.text = text
	_notice.visible = not text.is_empty()


func _build_scene() -> void:
	var environment := ($WorldEnvironment as WorldEnvironment).environment
	environment.background_mode = Environment.BG_SKY
	environment.sky = SectorMap.space_sky(0.55)
	_planet.material_override = PlanetLook.material(PLANET)
	var clouds := MeshInstance3D.new()
	clouds.name = "Clouds"
	var shell := SphereMesh.new()
	shell.radius = 3.08
	shell.height = 6.16
	shell.radial_segments = 64
	shell.rings = 32
	clouds.mesh = shell
	clouds.material_override = PlanetLook.cloud_material(PLANET)
	_planet.add_child(clouds)
	_moon.material_override = PlanetLook.material("naskeld")
	var pick: Array = SHIPS[randi() % SHIPS.size()]
	var color: Color = SectorMap.FACTION_COLORS.get(String(pick[1]), Color.WHITE)
	var model := Models.unit_model(String(pick[0]), "ship", color)
	var box := Models.measure(model)
	var factor := SHIP_LENGTH / maxf(maxf(box.size.z, box.size.x), 0.01)
	model.scale = Vector3.ONE * factor
	model.position = -box.get_center() * factor
	var ship := Node3D.new()
	ship.name = "Ship"
	ship.add_child(model)
	_ship_pivot.add_child(ship)
	# Свет двигателей за кормой.
	var engine := OmniLight3D.new()
	engine.light_color = color.lightened(0.5)
	engine.light_energy = 1.5
	engine.omni_range = 3.0
	engine.position = Vector3(0, 0, box.size.z * factor * 0.55)
	ship.add_child(engine)
	_camera_base = _camera.transform


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_refresh_texts()


func _refresh_texts() -> void:
	_version_label.text = Texts.fmt("ui.game_version", {"version": StarsCore.version()})
	_place_tutorial_button()
	_setup.refresh_texts()
	_net.refresh_texts()
	_continue.visible = FileAccess.file_exists(GameClient.AUTOSAVE_PATH)


func _show_setup(visible_setup: bool) -> void:
	show_page("setup" if visible_setup else "main")


## Какая часть меню видна: `main`, `setup`, `net` или `lobby`.
func show_page(page: String) -> void:
	_main.visible = page == "main"
	_setup.visible = page == "setup"
	_net.visible = page == "net"
	_lobby.visible = page == "lobby"
	_reference.visible = false
	if page == "net":
		_net.can_resume = FileAccess.file_exists(Launch.NET_SAVE)
		_net.refresh_texts()


func _build_network() -> void:
	var button := Button.new()
	button.name = "NetworkButton"
	button.text = "net.title"
	button.custom_minimum_size = Vector2(320, 44)
	_main.add_child(button)
	_main.move_child(button, %NewGameButton.get_index() + 1)
	button.pressed.connect(show_page.bind("net"))
	var column := _setup.get_parent()
	_net = NetPanel.new()
	_net.name = "NetPanel"
	_net.size_flags_horizontal = Control.SIZE_SHRINK_END
	column.add_child(_net)
	_lobby = LobbyPanel.new()
	_lobby.name = "LobbyPanel"
	_lobby.size_flags_horizontal = Control.SIZE_SHRINK_END
	column.add_child(_lobby)
	_net.back_pressed.connect(show_page.bind("main"))
	_net.host_requested.connect(host_game)
	_net.join_requested.connect(join_game)
	_lobby.closed.connect(_on_lobby_closed)
	_lobby.game_started.connect(_on_network_started)


func net_panel() -> NetPanel:
	return _net


func lobby_panel() -> LobbyPanel:
	return _lobby


## Создать стол: свой сервер в этом процессе и свой клиент к нему (с ключом хозяина).
func host_game(options: Dictionary) -> void:
	var host := StarsNetHost.new()
	var server := {"port": int(options["port"]), "password": String(options.get("password", "")),
		"autosave": ProjectSettings.globalize_path(Launch.NET_SAVE)}
	if options.get("resume", false):
		server["resume"] = ProjectSettings.globalize_path(Launch.NET_SAVE)
	else:
		server["room"] = options["room"]
	var answer: Dictionary = JSON.parse_string(host.start(JSON.stringify(server)))
	if not answer.get("ok", false):
		_net.show_error(Texts.fmt("net.host_failed", {"message": answer.get("error", {}).get("message", "")}))
		return
	var client := StarsNetClient.new()
	client.open(JSON.stringify({"address": "127.0.0.1", "port": int(answer["port"]),
		"name": String(options["name"]), "password": String(options.get("password", "")),
		"host_key": String(answer["host_key"])}))
	_lobby.open(client, host, {})
	show_page("lobby")


## Подключиться к чужому столу. Сохранённый токен места для этого адреса возвращает
## за стол, если партия там уже идёт.
func join_game(options: Dictionary) -> void:
	var settings := {"address": String(options["address"]), "port": int(options["port"]),
		"name": String(options["name"]), "password": String(options.get("password", ""))}
	var token := NetPanel.token_for(settings["address"], settings["port"])
	if not token.is_empty():
		settings["token"] = token
	var client := StarsNetClient.new()
	var answer: Dictionary = JSON.parse_string(client.open(JSON.stringify(settings)))
	if not answer.get("ok", false):
		_net.show_error(String(answer.get("error", {}).get("message", "")))
		return
	_lobby.open(client, null, settings)
	show_page("lobby")


func _on_lobby_closed(reason: String, message: String) -> void:
	show_page("net")
	if reason.is_empty() and message.is_empty():
		return
	var key := "net.closed_" + reason
	if not reason.is_empty() and Texts.has(key):
		_net.show_error(tr(key))
	else:
		_net.show_error(Texts.fmt("net.connect_failed", {"message": message}))


func _on_network_started() -> void:
	Launch.network_game(_lobby.client, _lobby.host)
	_lobby.release()
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and (event as InputEventKey).keycode == KEY_ESCAPE:
		if _settings.visible:
			_settings.visible = false
		elif _credits.visible:
			_credits.visible = false
		elif _rules.visible:
			_rules.visible = false
		elif _reference.visible:
			_reference.visible = false
		elif _setup.visible or _net.visible:
			show_page("main")


func _on_start(config: Dictionary) -> void:
	Tutorial.set_in_progress(false)
	Launch.new_game(config)
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


func _on_continue() -> void:
	var text := FileAccess.get_file_as_string(GameClient.AUTOSAVE_PATH)
	var problem := save_problem(text)
	if not problem.is_empty():
		show_notice(problem)
		return
	Launch.continue_game(text)
	Launch.tutorial = Tutorial.is_in_progress()
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


## Почему сохранение не открыть, понятными словами, или пустая строка. Сохранение другой
## версии правил открывается, только если журнал партии проигрывается и в этой версии;
## иначе игрок видит, из какой версии сохранение, а не ошибку разбора.
static func save_problem(text: String) -> String:
	if text.is_empty():
		return tr_static("ui.save_missing")
	var parsed: Variant = JSON.parse_string(text)
	if not parsed is Dictionary or not parsed.get("game") is Dictionary:
		return tr_static("ui.save_unreadable")
	var saved_version := String(parsed["game"].get("core_version", ""))
	var probe := StarsSession.new()
	var answer: Variant = JSON.parse_string(probe.resume(text))
	if answer is Dictionary and answer.get("ok", false):
		return ""
	if not saved_version.is_empty() and saved_version != StarsCore.version():
		return Texts.fmt("ui.save_other_version", {"saved": saved_version, "current": StarsCore.version()})
	return tr_static("ui.save_unreadable")


static func tr_static(key: String) -> String:
	return Texts.text(key)


func _process(delta: float) -> void:
	_time += delta
	_planet.rotate_y(delta * 0.03)
	_moon_pivot.rotate_y(delta * 0.05)
	# Корабль медленно идёт вперёд, чуть покачиваясь; камера дрейфует вокруг.
	var ship := _ship_pivot.get_node_or_null("Ship") as Node3D
	if ship != null:
		ship.position = Vector3(0, sin(_time * 0.6) * 0.08, 0)
		ship.rotation = Vector3(sin(_time * 0.4) * 0.03, 0, sin(_time * 0.5) * 0.05)
	var drift := Vector3(sin(_time * 0.05) * 0.8, sin(_time * 0.07) * 0.3, 0)
	_camera.transform = _camera_base.translated(drift).rotated_local(Vector3.UP, sin(_time * 0.04) * 0.03)
