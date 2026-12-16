extends SceneTree
## Замер долгих кадров партии против ботов: человек играет щелчками через режимы
## ([ScenePlayer]), показ идёт с анимациями, участки кадра меряет [Perf]. Печатает кадры
## дольше порога с тем, что в них происходило (запрос, события, долгие участки), и суммы по
## участкам. В проверки не входит: инструмент для поиска подтормаживаний.
##
##   STARS_PERF=1 xvfb-run -a -s "-screen 0 1600x900x24" godot --path game \
##     --rendering-driver opengl3 --resolution 1600x900 --script res://tests/frame_timing.gd
##
## Переменные: `TIMING_SEATS` (через запятую, по умолчанию `human,hard`), `TIMING_SEED`,
## `TIMING_SPEED` (скорость показа, по умолчанию 3), `TIMING_ROUNDS` (остановиться после
## этого раунда, по умолчанию вся партия), `TIMING_LIMIT_MS` (порог долгого кадра, 100),
## `TIMING_WARMUP=0` — без прогрева ([Warmup]) для сравнения. `TIMING_FROM` — до этого события показ пропускается (например `combat_started`: мерить
## только бой), `TIMING_STOP` — после этого события замер кончается (например `combat_ended`).

var _long: Array = []
var _events: Array = []
var _last := 0
var _frames := 0
var _limit_ms := 100.0
var _client: GameClient
var _worst := 0.0
var _counts := {}
## Первые кадры партии (прогрев) пишутся всегда, даже если замер начнётся позже.
const STARTUP_FRAMES := 8
var _startup: Array = []
var _startup_frames := 0
var _all: Array = []
var _measuring := true
## Счётчики компиляции конвейеров (холст, сетка, поверхность, при рисовании, специализация):
## компиляция «при рисовании» останавливает кадр, остальные идут заранее или в фоне.
const PIPELINES := {"canvas": RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_CANVAS,
	"mesh": RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_MESH,
	"surface": RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SURFACE,
	"draw": RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_DRAW,
	"spec": RenderingServer.RENDERING_INFO_PIPELINE_COMPILATIONS_SPECIALIZATION}
var _pipelines := {}
var _pipeline_frames := {}


func _initialize() -> void:
	Perf.enabled = true
	Texts.ensure_loaded()
	var seats := Array(_env("TIMING_SEATS", "human,hard").split(","))
	var seed_value := int(_env("TIMING_SEED", "7"))
	var speed := float(_env("TIMING_SPEED", "3"))
	var rounds := int(_env("TIMING_ROUNDS", "0"))
	_limit_ms = float(_env("TIMING_LIMIT_MS", "100"))
	if _env("TIMING_WARMUP", "1") == "0":
		Warmup.disabled = true
	create_timer(1700.0).timeout.connect(func() -> void:
		_report("timed out")
		quit(1))
	Launch.new_game({"seed": seed_value, "seats": seats})
	var started := Time.get_ticks_usec()
	var game: Node = load("res://scenes/game.tscn").instantiate()
	root.add_child(game)
	print("timing: game scene built in %.0f ms" % ((Time.get_ticks_usec() - started) / 1000.0))
	await process_frame
	_client = game.get_node("GameClient")
	_client.autosave = false
	_client.event_presented.connect(func(event: Dictionary, _line: String, _d: float, _i: bool) -> void:
		_events.append(String(event.get("event", "")))
		_counts[String(event.get("event", ""))] = int(_counts.get(String(event.get("event", "")), 0)) + 1)
	var screen := game
	screen.set("_hud_speed", speed)
	screen.call("apply_settings")
	_client.bot_delay = 0.05
	RenderingServer.viewport_set_measure_render_time(root.get_viewport_rid(), true)
	process_frame.connect(_on_frame)
	_last = Time.get_ticks_usec()
	var player := ScenePlayer.new()
	player.try_restart = false
	var from := _env("TIMING_FROM", "")
	var stop := _env("TIMING_STOP", "")
	_measuring = from.is_empty()
	player.skip_chance = 0.0 if _measuring else 1.0
	var stopped := [false]
	_client.event_presented.connect(func(event: Dictionary, _line: String, _d: float, _i: bool) -> void:
		var kind := String(event.get("event", ""))
		if kind == from and not _measuring:
			_measuring = true
			player.skip_chance = 0.0
			_last = Time.get_ticks_usec()
		elif kind == stop and _measuring:
			stopped[0] = true)
	var until := func() -> bool:
		return stopped[0] or (rounds > 0 and int(_client.shown_view.get("round", 0)) > rounds)
	await player.play(self, game, seed_value, until)
	_report("done")
	print("timing: events seen ", _counts)
	quit(0)


func _env(name: String, fallback: String) -> String:
	var value := OS.get_environment(name)
	return fallback if value.is_empty() else value


func _on_frame() -> void:
	var now := Time.get_ticks_usec()
	var ms := (now - _last) / 1000.0
	_last = now
	_startup_frames += 1
	if _startup_frames <= STARTUP_FRAMES:
		_startup.append("%.0f" % ms)
	# Из чего сложился кадр: обработка (скрипты, анимации) и подготовка рисования на ЦП.
	var process_ms := Performance.get_monitor(Performance.TIME_PROCESS) * 1000.0
	var render_ms := RenderingServer.viewport_get_measured_render_time_cpu(root.get_viewport_rid()) \
		+ RenderingServer.get_frame_setup_time_cpu()
	var compiled: Array = []
	for kind: String in PIPELINES:
		var count := RenderingServer.get_rendering_info(PIPELINES[kind])
		var delta := count - int(_pipelines.get(kind, 0))
		_pipelines[kind] = count
		if delta > 0 and _measuring:
			compiled.append("%s+%d" % [kind, delta])
			if kind == "draw":
				_pipeline_frames[_frames] = delta
	if not _measuring:
		_events.clear()
		return
	_frames += 1
	_all.append(ms)
	_worst = maxf(_worst, ms)
	if ms >= _limit_ms and _frames > 3:
		var frame := Engine.get_process_frames()
		var parts: Array = []
		for entry: Dictionary in Perf.slow:
			if int(entry["frame"]) >= frame - 1:
				parts.append("%s %.0f" % [entry["name"], entry["ms"]])
		_long.append([ms, "%7.0f ms  frame %d  round %s  request %s  events %s  process %.0f render %.0f  slow [%s]  pipelines [%s]" % [ms, frame,
			_client.shown_view.get("round", "?"), _client.request.get("decision", "-"),
			",".join(_events.slice(-6)), process_ms, render_ms, ", ".join(parts), " ".join(compiled)]])
	_events.clear()


func _report(state: String) -> void:
	print("timing: %s after %d frames, worst frame %.0f ms, frames over %.0f ms: %d" % [state, _frames,
		_worst, _limit_ms, _long.size()])
	print("timing: first frames of the game, ms: ", ", ".join(_startup))
	if not _all.is_empty():
		_all.sort()
		print("timing: median frame %.0f ms, 90%% %.0f ms" % [_all[_all.size() / 2], _all[_all.size() * 9 / 10]])
	# Самые долгие кадры первыми: на программном рисовании все кадры долгие, важны выбросы.
	_long.sort_custom(func(a: Array, b: Array) -> bool: return float(a[0]) > float(b[0]))
	for line: Array in _long.slice(0, 40):
		print(line[1])
	var names := Perf.totals.keys()
	names.sort_custom(func(a: String, b: String) -> bool:
		return float(Perf.totals[a]["max"]) > float(Perf.totals[b]["max"]))
	print("timing: pipelines compiled ", _pipelines, ", frames with draw-time compilation: ",
		_pipeline_frames.size())
	print("timing: sections by worst time (count, total ms, max ms)")
	for name: String in names.slice(0, 30):
		var entry: Dictionary = Perf.totals[name]
		print("  %-40s %6d %9.0f %7.1f" % [name, int(entry["count"]), float(entry["ms"]), float(entry["max"])])
