class_name PlanetLook
extends RefCounted
## Облик мира, выведенный из его идентификатора: тип (биом), палитра, облака, кольца,
## небо и рельеф арены наземного боя. Одинаков при каждом запуске: зерно — хэш строки.
##
## Биомы: `terran` (моря, суша, шапки льда), `desert` (дюны, без морей), `ice` (лёд
## и замёрзшие моря), `volcanic` (тёмный камень, светящиеся трещины), `toxic` (ядовитые
## болота), `barren` (серый камень в кратерах), `rust` (ржавые пустоши полосами).
## Палитра нужна и карте (шейдер мира), и арене (земля, небо, туман, свет).

const BIOMES := ["terran", "desert", "ice", "volcanic", "toxic", "barren", "rust"]

## Палитры биомов: глубина, мелководье, низины, высоты, вершины/лёд, атмосфера, свечение;
## для арены — земля (`ground`), камень (`rock`), небо (`zenith`, `horizon`), солнце.
const PALETTES := {
	"terran": {"deep": Color(0.04, 0.1, 0.28), "shallow": Color(0.1, 0.32, 0.5),
		"low": Color(0.22, 0.4, 0.2), "high": Color(0.42, 0.36, 0.25), "peak": Color(0.92, 0.94, 0.97),
		"atmo": Color(0.35, 0.6, 1.0), "glow": Color(0, 0, 0), "sea": 0.48, "ice": 0.8,
		"ground": Color(0.3, 0.36, 0.2), "rock": Color(0.4, 0.38, 0.34),
		"zenith": Color(0.16, 0.32, 0.62), "horizon": Color(0.66, 0.74, 0.82),
		"sun": Color(1.0, 0.95, 0.85), "clouds": 0.55},
	"desert": {"deep": Color(0.35, 0.22, 0.12), "shallow": Color(0.5, 0.35, 0.2),
		"low": Color(0.78, 0.6, 0.36), "high": Color(0.62, 0.42, 0.25), "peak": Color(0.86, 0.76, 0.6),
		"atmo": Color(1.0, 0.75, 0.45), "glow": Color(0, 0, 0), "sea": 0.0, "ice": 0.97,
		"ground": Color(0.66, 0.5, 0.31), "rock": Color(0.5, 0.36, 0.24),
		"zenith": Color(0.42, 0.46, 0.6), "horizon": Color(0.92, 0.76, 0.56),
		"sun": Color(1.0, 0.9, 0.7), "clouds": 0.15},
	"ice": {"deep": Color(0.1, 0.22, 0.36), "shallow": Color(0.3, 0.5, 0.64),
		"low": Color(0.5, 0.58, 0.66), "high": Color(0.36, 0.42, 0.52), "peak": Color(0.86, 0.9, 0.95),
		"atmo": Color(0.6, 0.85, 1.0), "glow": Color(0, 0, 0), "sea": 0.38, "ice": 0.72,
		"ground": Color(0.72, 0.78, 0.84), "rock": Color(0.42, 0.47, 0.55),
		"zenith": Color(0.2, 0.32, 0.5), "horizon": Color(0.8, 0.86, 0.92),
		"sun": Color(0.92, 0.96, 1.0), "clouds": 0.45},
	"volcanic": {"deep": Color(0.08, 0.05, 0.05), "shallow": Color(0.2, 0.08, 0.04),
		"low": Color(0.14, 0.12, 0.12), "high": Color(0.26, 0.2, 0.18), "peak": Color(0.4, 0.34, 0.3),
		"atmo": Color(1.0, 0.4, 0.15), "glow": Color(1.0, 0.38, 0.06), "sea": 0.3, "ice": 1.2,
		"ground": Color(0.17, 0.14, 0.13), "rock": Color(0.1, 0.09, 0.09),
		"zenith": Color(0.12, 0.05, 0.05), "horizon": Color(0.55, 0.22, 0.1),
		"sun": Color(1.0, 0.6, 0.35), "clouds": 0.3},
	"toxic": {"deep": Color(0.12, 0.2, 0.05), "shallow": Color(0.35, 0.45, 0.08),
		"low": Color(0.4, 0.42, 0.16), "high": Color(0.3, 0.28, 0.18), "peak": Color(0.7, 0.75, 0.45),
		"atmo": Color(0.75, 1.0, 0.3), "glow": Color(0, 0, 0), "sea": 0.42, "ice": 1.2,
		"ground": Color(0.36, 0.38, 0.17), "rock": Color(0.3, 0.3, 0.22),
		"zenith": Color(0.3, 0.38, 0.18), "horizon": Color(0.75, 0.8, 0.45),
		"sun": Color(0.95, 1.0, 0.75), "clouds": 0.6},
	"barren": {"deep": Color(0.2, 0.2, 0.22), "shallow": Color(0.3, 0.3, 0.32),
		"low": Color(0.45, 0.44, 0.42), "high": Color(0.3, 0.29, 0.28), "peak": Color(0.65, 0.64, 0.62),
		"atmo": Color(0.6, 0.62, 0.7), "glow": Color(0, 0, 0), "sea": 0.0, "ice": 1.2,
		"ground": Color(0.42, 0.41, 0.39), "rock": Color(0.28, 0.27, 0.26),
		"zenith": Color(0.03, 0.03, 0.06), "horizon": Color(0.3, 0.3, 0.36),
		"sun": Color(1.0, 0.98, 0.95), "clouds": 0.0},
	"rust": {"deep": Color(0.25, 0.1, 0.06), "shallow": Color(0.4, 0.18, 0.1),
		"low": Color(0.6, 0.3, 0.16), "high": Color(0.42, 0.22, 0.14), "peak": Color(0.75, 0.55, 0.4),
		"atmo": Color(1.0, 0.55, 0.35), "glow": Color(0, 0, 0), "sea": 0.0, "ice": 1.2,
		"ground": Color(0.5, 0.27, 0.15), "rock": Color(0.33, 0.18, 0.12),
		"zenith": Color(0.3, 0.2, 0.22), "horizon": Color(0.85, 0.55, 0.38),
		"sun": Color(1.0, 0.85, 0.7), "clouds": 0.2},
}

const PLANET_SHADER := preload("res://shaders/planet.gdshader")
const CLOUD_SHADER := preload("res://shaders/planet_clouds.gdshader")
const RING_SHADER := preload("res://shaders/planet_ring.gdshader")

static var _cache: Dictionary = {}
static var _materials: Dictionary = {}


## Зерно мира: неотрицательный хэш идентификатора.
static func seed_of(world_id: String) -> int:
	return absi(world_id.hash())


## Облик мира: `biome`, цвета палитры (слегка сдвинутые по оттенку зерном), `seed`,
## `rings` (есть ли кольца), `clouds` (доля облаков).
static func of(world_id: String) -> Dictionary:
	if _cache.has(world_id):
		return _cache[world_id]
	var seed := seed_of(world_id)
	var biome: String = BIOMES[seed % BIOMES.size()]
	var base: Dictionary = PALETTES[biome]
	var look := {"biome": biome, "seed": seed}
	# Небольшой сдвиг оттенка и яркости: два мира одного биома всё же различаются.
	var shift := (float((seed / 7) % 100) / 100.0 - 0.5) * 0.06
	var light := 1.0 + (float((seed / 701) % 100) / 100.0 - 0.5) * 0.16
	for key: String in base:
		var value: Variant = base[key]
		if value is Color:
			var color := value as Color
			if color.s > 0.05 and key != "glow":
				color.h = fposmod(color.h + shift, 1.0)
			look[key] = Color(color.r * light, color.g * light, color.b * light, color.a).clamp()
		else:
			look[key] = value
	look["rings"] = (seed / 13) % 5 == 0 and biome != "volcanic"
	_cache[world_id] = look
	return look


## Материал поверхности мира для карты.
static func material(world_id: String) -> ShaderMaterial:
	var key := "surface:" + world_id
	if _materials.has(key):
		return _materials[key]
	var look := of(world_id)
	var material := ShaderMaterial.new()
	material.shader = PLANET_SHADER
	material.set_shader_parameter("color_deep", look["deep"])
	material.set_shader_parameter("color_shallow", look["shallow"])
	material.set_shader_parameter("color_low", look["low"])
	material.set_shader_parameter("color_high", look["high"])
	material.set_shader_parameter("color_peak", look["peak"])
	material.set_shader_parameter("color_atmo", look["atmo"])
	material.set_shader_parameter("color_glow", look["glow"])
	material.set_shader_parameter("sea_level", look["sea"])
	material.set_shader_parameter("ice_cap", look["ice"])
	material.set_shader_parameter("seed", float(int(look["seed"]) % 1000) * 0.137)
	material.set_shader_parameter("glow_amount", 1.6 if look["biome"] == "volcanic" else 0.0)
	material.set_shader_parameter("banding", 0.55 if look["biome"] == "rust" else 0.0)
	material.set_shader_parameter("noise_scale", 2.0 + float(int(look["seed"]) % 7) * 0.2)
	_materials[key] = material
	return material


static func cloud_material(world_id: String) -> ShaderMaterial:
	var key := "clouds:" + world_id
	if _materials.has(key):
		return _materials[key]
	var look := of(world_id)
	var material := ShaderMaterial.new()
	material.shader = CLOUD_SHADER
	var tint := (look["horizon"] as Color).lerp(Color.WHITE, 0.6)
	material.set_shader_parameter("cloud_color", tint)
	material.set_shader_parameter("coverage", float(look["clouds"]))
	material.set_shader_parameter("seed", float(int(look["seed"]) % 1000) * 0.071)
	_materials[key] = material
	return material


static func ring_material(world_id: String) -> ShaderMaterial:
	var key := "ring:" + world_id
	if _materials.has(key):
		return _materials[key]
	var look := of(world_id)
	var material := ShaderMaterial.new()
	material.shader = RING_SHADER
	material.set_shader_parameter("ring_color", (look["peak"] as Color).lerp(look["high"], 0.4))
	material.set_shader_parameter("seed", float(int(look["seed"]) % 97))
	_materials[key] = material
	return material


## Простой материал мира без шейдера (предпросмотр тайла, значки).
static func flat_color(world_id: String) -> Color:
	var look := of(world_id)
	return (look["low"] as Color).lerp(look["high"], 0.4)
