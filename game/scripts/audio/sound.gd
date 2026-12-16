class_name Sound
extends Node
## Звук игры: эффекты, звуки интерфейса и музыка с плавной сменой петель.
##
## Узел создаётся сам при первом обращении и живёт в корне дерева, поэтому музыка не
## обрывается при смене сцен. Шины: `Master` → `Music`, `SFX`, `UI` (раскладка
## `res://default_bus_layout.tres`, громкости — в настройках). Звуки находятся по
## соглашению о путях (подробнее в `docs/audio.md`):
##
## - эффект `<id>` — `res://assets/audio/sfx/<id>.ogg` (или `.wav`, `.mp3`); варианты
##   `<id>_1`, `<id>_2`, … выбираются случайно;
## - музыка `<track>` — `res://assets/audio/music/<track>.ogg` (`.wav`, `.mp3`), играет петлёй:
##   `menu`, `map`, бой на мире `combat_ground`, бой в пустоте `combat_void` ([method combat_track]).
##
## Нет файла — нет звука, без ошибок. Что звучит на какое событие — [SoundMap]. Без графики
## (тесты `--headless`) звуки не играются, но пути проверяются.

const SFX_DIR := "res://assets/audio/sfx/"
const MUSIC_DIR := "res://assets/audio/music/"
const EXTENSIONS := ["ogg", "wav", "mp3"]
const BUSES := ["Music", "SFX", "UI"]
## Сколько эффектов звучит одновременно.
const VOICES := 14
## Один и тот же эффект не повторяется чаще, секунды: пачка событий не сливается в треск.
const MIN_GAP := 0.06
const CROSSFADE := 2.0
const MUSIC_DB := -4.0

## Петли боя: наземного (на мире) и в пустоте. Если файла нет, играет общая `combat`.
const COMBAT_GROUND := "combat_ground"
const COMBAT_VOID := "combat_void"
const COMBAT_FALLBACK := "combat"

static var _node: Sound
static var _cache: Dictionary = {}
## Петля, которую просили последней (и без графики, где звук не играет: по ней тесты
## проверяют смену музыки).
static var _wanted := ""

var _voices: Array[AudioStreamPlayer] = []
var _ui_voices: Array[AudioStreamPlayer] = []
var _next_voice := 0
var _next_ui := 0
var _last_played: Dictionary = {}
var _music: Array[AudioStreamPlayer] = []
var _music_index := 0
var _track := ""
var _time := 0.0


## Узел звука (создаётся при первом обращении).
static func node() -> Sound:
	if _node != null and is_instance_valid(_node):
		return _node
	var tree := Engine.get_main_loop() as SceneTree
	ensure_buses()
	_node = Sound.new()
	_node.name = "Sound"
	if tree != null:
		tree.root.add_child.call_deferred(_node)
	return _node


## Шины звука есть всегда: раскладка из файла или, если её нет, создаются здесь.
static func ensure_buses() -> void:
	for bus: String in BUSES:
		if AudioServer.get_bus_index(bus) < 0:
			AudioServer.add_bus()
			var index := AudioServer.bus_count - 1
			AudioServer.set_bus_name(index, bus)
			AudioServer.set_bus_send(index, "Master")


## Играть ли звук вообще: без графики — нет.
static func enabled() -> bool:
	return not Presentation.is_headless()


## Путь к файлу звука или пустая строка. `kind` — `sfx` или `music`.
static func resolve(kind: String, id: String) -> String:
	var dir := SFX_DIR if kind == "sfx" else MUSIC_DIR
	for ext: String in EXTENSIONS:
		var path := "%s%s.%s" % [dir, id, ext]
		if ResourceLoader.exists(path):
			return path
	return ""


## Все варианты эффекта: сам `<id>` и `<id>_1`, `<id>_2`, …
static func variants(id: String) -> Array[AudioStream]:
	if _cache.has(id):
		return _cache[id]
	var found: Array[AudioStream] = []
	var base := resolve("sfx", id)
	if not base.is_empty():
		found.append(load(base))
	for index in range(1, 9):
		var path := resolve("sfx", "%s_%d" % [id, index])
		if path.is_empty():
			break
		found.append(load(path))
	_cache[id] = found
	return found


static func music_stream(track: String) -> AudioStream:
	var key := "music:" + track
	if _cache.has(key):
		return _cache[key]
	var path := resolve("music", track)
	var stream: AudioStream = load(path) if not path.is_empty() else null
	if stream is AudioStreamOggVorbis:
		(stream as AudioStreamOggVorbis).loop = true
	elif stream is AudioStreamWAV:
		var wav := stream as AudioStreamWAV
		wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
		wav.loop_end = int(wav.get_length() * wav.mix_rate)
	elif stream is AudioStreamMP3:
		(stream as AudioStreamMP3).loop = true
	_cache[key] = stream
	return stream


## Сыграть эффект на шине `SFX`. `volume_db` — поправка громкости.
static func play(id: String, volume_db := 0.0) -> void:
	if id.is_empty() or not enabled():
		return
	node()._play(id, volume_db, false)


## Звук интерфейса (шина `UI`).
static func ui(id: String) -> void:
	if not enabled():
		return
	node()._play(id, 0.0, true)


## Сменить музыку: прежняя петля плавно затихает, новая вступает. Пустая — тишина.
static func music(track: String) -> void:
	_wanted = track
	if not enabled():
		return
	node()._set_music(track)


## Петля, которая играет (или играла бы с графикой) сейчас.
static func current_music() -> String:
	return _wanted


## Петля боя по месту: на мире — наземная, в пустоте — космическая; без файла — общая.
static func combat_track(on_world: bool) -> String:
	var track := COMBAT_GROUND if on_world else COMBAT_VOID
	return track if not resolve("music", track).is_empty() else COMBAT_FALLBACK


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	for index in VOICES:
		_voices.append(_make_player("SFX"))
	for index in 3:
		_ui_voices.append(_make_player("UI"))
	for index in 2:
		var player := _make_player("Music")
		player.volume_db = -80.0
		_music.append(player)
	get_tree().node_added.connect(_on_node_added)
	_hook_existing(get_tree().root)
	if not _track.is_empty():
		var track := _track
		_track = ""
		_set_music(track)


func _make_player(bus: String) -> AudioStreamPlayer:
	var player := AudioStreamPlayer.new()
	player.bus = bus
	add_child(player)
	return player


func _process(delta: float) -> void:
	_time += delta


func _play(id: String, volume_db: float, on_ui: bool) -> void:
	if not is_inside_tree():
		return
	if _time - float(_last_played.get(id, -10.0)) < MIN_GAP:
		return
	var streams := variants(id)
	if streams.is_empty():
		return
	_last_played[id] = _time
	var player: AudioStreamPlayer
	if on_ui:
		player = _ui_voices[_next_ui]
		_next_ui = (_next_ui + 1) % _ui_voices.size()
	else:
		player = _voices[_next_voice]
		_next_voice = (_next_voice + 1) % _voices.size()
	player.stream = streams[randi() % streams.size()]
	player.volume_db = volume_db
	# Небольшой разброс высоты: повторы не звучат одинаково.
	player.pitch_scale = randf_range(0.96, 1.04) if not on_ui else 1.0
	player.play()


func _set_music(track: String) -> void:
	if track == _track:
		return
	_track = track
	if _music.is_empty():
		return
	var old := _music[_music_index]
	_music_index = (_music_index + 1) % _music.size()
	var fresh := _music[_music_index]
	if old.playing:
		var fade := create_tween()
		fade.tween_property(old, "volume_db", -60.0, CROSSFADE)
		fade.tween_callback(old.stop)
	var stream := music_stream(track) if not track.is_empty() else null
	if stream == null:
		return
	fresh.stream = stream
	fresh.volume_db = -50.0
	fresh.play()
	var rise := create_tween()
	rise.tween_property(fresh, "volume_db", MUSIC_DB, CROSSFADE).set_trans(Tween.TRANS_SINE)


# --- Звуки интерфейса: каждая кнопка щёлкает и откликается на наведение ---------------------

func _hook_existing(root: Node) -> void:
	for button in root.find_children("*", "BaseButton", true, false):
		_on_node_added(button)


func _on_node_added(added: Node) -> void:
	if not added is BaseButton or added.has_meta("sound_hooked"):
		return
	added.set_meta("sound_hooked", true)
	var button := added as BaseButton
	button.pressed.connect(func() -> void: Sound.ui("ui_click"))
	button.mouse_entered.connect(func() -> void:
		if not button.disabled:
			Sound.ui("ui_hover"))
