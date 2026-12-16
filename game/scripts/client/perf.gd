class_name Perf
extends RefCounted
## Замер времени по участкам кадра: отладочный, выключен по умолчанию.
##
## Включается переменной окружения `STARS_PERF=1` (или [member enabled] из теста). Участок
## отмечается парой `var t := Perf.now()` … `Perf.add("имя", t)`; выключенный замер стоит
## одного сравнения. Участки дольше [member slow_ms] запоминаются в [member slow] (имя,
## время, кадр), суммы по именам — в [member totals]. `tests/frame_timing.gd` печатает
## их вместе с долгими кадрами партии ботов.

static var enabled := OS.get_environment("STARS_PERF") == "1"
## Порог долгого участка, миллисекунды.
static var slow_ms := 30.0
## Долгие участки: `{"name", "ms", "frame"}`.
static var slow: Array = []
## Имя → `{"count", "ms", "max"}`.
static var totals: Dictionary = {}


## Отметка начала участка (микросекунды) или 0, если замер выключен.
static func now() -> int:
	return Time.get_ticks_usec() if enabled else 0


## Закрыть участок `name`, начатый в `start`.
static func add(name: String, start: int) -> void:
	if not enabled:
		return
	var ms := (Time.get_ticks_usec() - start) / 1000.0
	var entry: Dictionary = totals.get(name, {"count": 0, "ms": 0.0, "max": 0.0})
	entry["count"] = int(entry["count"]) + 1
	entry["ms"] = float(entry["ms"]) + ms
	entry["max"] = maxf(float(entry["max"]), ms)
	totals[name] = entry
	if ms >= slow_ms:
		slow.append({"name": name, "ms": ms, "frame": Engine.get_process_frames()})


static func reset() -> void:
	slow.clear()
	totals.clear()
