class_name PlanetSwatch
extends Control
## Маленький портрет мира в окошке-подсказке: круг цветом его облика ([PlanetLook]) со светом
## слева сверху, кольца — если они есть у мира на карте.

var look: Dictionary = {}


static func make(world_id: String, swatch_size: float) -> PlanetSwatch:
	var swatch := PlanetSwatch.new()
	swatch.look = PlanetLook.of(world_id)
	swatch.custom_minimum_size = Vector2(swatch_size, swatch_size)
	swatch.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return swatch


func _draw() -> void:
	if look.is_empty():
		return
	var c := size / 2.0
	var r := minf(size.x, size.y) * 0.36
	var base: Color = look["low"]
	var rings := bool(look.get("rings", false))
	if rings:
		draw_arc(c, r * 1.45, PI * 1.05, PI * 1.95, 24, Color(look["high"], 0.7), 1.5)
	# Шар: тёмный край, светлая середина, блик со стороны света.
	draw_circle(c, r, base.darkened(0.45))
	draw_circle(c + Vector2(-r, -r) * 0.12, r * 0.86, base.darkened(0.15))
	draw_circle(c + Vector2(-r, -r) * 0.25, r * 0.6, base)
	draw_circle(c + Vector2(-r, -r) * 0.38, r * 0.3, (look["high"] as Color).lightened(0.15))
	draw_arc(c, r, 0.0, TAU, 32, Color(look["atmo"], 0.8), 1.5)
	if rings:
		draw_arc(c, r * 1.45, PI * 0.05, PI * 0.95, 24, Color(look["high"], 0.9), 1.5)
