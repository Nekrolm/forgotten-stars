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


func _ready() -> void:
	Texts.ensure_loaded()
	Settings.apply()
	%NewGameButton.pressed.connect(_show_setup.bind(true))
	%SettingsButton.pressed.connect(func() -> void: _settings.open())
	%RulesButton.pressed.connect(func() -> void: _rules.open(_content))
	%QuitButton.pressed.connect(func() -> void: get_tree().quit())
	_continue.pressed.connect(_on_continue)
	_build_network()
	# Пока открыты настройки или справочник, заголовок и пункты меню не мешают читать.
	for overlay: Control in [_settings, _rules]:
		overlay.visibility_changed.connect(func() -> void:
			$UI/Margin.visible = not (_settings.visible or _rules.visible))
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
	_version_label.text = Texts.fmt("ui.core_version", {"version": StarsCore.version()})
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
		elif _rules.visible:
			_rules.visible = false
		elif _reference.visible:
			_reference.visible = false
		elif _setup.visible or _net.visible:
			show_page("main")


func _on_start(config: Dictionary) -> void:
	Launch.new_game(config)
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


func _on_continue() -> void:
	var text := FileAccess.get_file_as_string(GameClient.AUTOSAVE_PATH)
	if text.is_empty():
		return
	Launch.continue_game(text)
	get_tree().change_scene_to_file(Launch.GAME_SCENE)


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
