class_name ArenaTerrain
extends RefCounted
## Рельеф арены наземного боя: плоское поле посередине, холмы и скалы по краям, горы
## на горизонте, воронки на поле. Всё выводится из идентификатора мира, поэтому арена
## одного мира всегда одинакова.
##
## Координаты арены: ось X — от левой стороны боя к правой, камера смотрит вдоль −Z,
## поле боя — примерно |x| < [constant FIELD_X], [constant FIELD_BACK] < z < [constant FIELD_FRONT].

const FIELD_X := 21.0
const FIELD_BACK := -15.0
const FIELD_FRONT := 12.0
## Размер сетки рельефа: от −EXTENT_X до EXTENT_X и от BACK_Z до FRONT_Z.
const EXTENT_X := 75.0
const BACK_Z := -95.0
const FRONT_Z := 34.0

static var _meshes: Dictionary = {}

var world_id := ""
var look: Dictionary = {}
var craters: Array = []
var _noise := FastNoiseLite.new()
var _ridge := FastNoiseLite.new()


func _init(world: String) -> void:
	world_id = world
	look = PlanetLook.of(world).duplicate()
	# Светлая земля (лёд, песок) под солнцем сливается со скалами и туманом: скалы темнее,
	# пятна на земле глубже. `glare` от 0 (тёмный мир) до 1 (лёд).
	var glare := smoothstep(0.4, 0.7, (look["ground"] as Color).get_luminance())
	look["glare"] = glare
	look["rock"] = (look["rock"] as Color).darkened(0.35 * glare)
	var seed := PlanetLook.seed_of(world)
	_noise.seed = seed
	_noise.frequency = 0.035
	_noise.fractal_octaves = 4
	_ridge.seed = seed + 17
	_ridge.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	_ridge.frequency = 0.012
	_ridge.fractal_type = FastNoiseLite.FRACTAL_RIDGED
	_ridge.fractal_octaves = 3
	var rng := RandomNumberGenerator.new()
	rng.seed = seed
	# Воронки на поле и у его краёв; середина у кубиков свободна.
	for _i in 9:
		var x := rng.randf_range(-FIELD_X + 2.0, FIELD_X - 2.0)
		var z := rng.randf_range(FIELD_BACK + 1.0, FIELD_FRONT - 4.0)
		if absf(x) < 8.0 and z > 1.0:
			continue
		craters.append(Vector4(x, z, rng.randf_range(1.4, 3.0), rng.randf_range(0.35, 0.7)))


## Высота земли в точке арены.
func height(x: float, z: float) -> float:
	var flat := _noise.get_noise_2d(x, z) * 0.22
	var side := smoothstep(FIELD_X, FIELD_X + 22.0, absf(x))
	var back := smoothstep(-FIELD_BACK, -FIELD_BACK + 30.0, -z)
	var edge := maxf(side, back)
	var hills := (0.5 + _noise.get_noise_2d(x * 0.6 + 40.0, z * 0.6) * 0.8) * 9.0 * edge
	var mountains := maxf(_ridge.get_noise_2d(x, z) + 0.3, 0.0) * 26.0 * smoothstep(-35.0, -75.0, z)
	var h := flat + hills + mountains
	for crater: Vector4 in craters:
		var d := Vector2(x - crater.x, z - crater.y).length()
		var r := crater.z
		if d < r * 1.8:
			if d < r:
				h -= crater.w * (1.0 - (d * d) / (r * r))
			h += crater.w * 0.45 * exp(-pow((d - r) / (r * 0.35), 2.0))
	# Под лотком с кубиками земля не выше лотка.
	var tray := 1.0 - smoothstep(0.0, 2.0, maxf(absf(x) - 6.0, absf(z - 4.6) - 2.4))
	return lerpf(h, minf(h, 0.0), tray)


## Воронка ли в этой точке (для цвета земли).
func scorch(x: float, z: float) -> float:
	var value := 0.0
	for crater: Vector4 in craters:
		var d := Vector2(x - crater.x, z - crater.y).length()
		value = maxf(value, 1.0 - smoothstep(crater.z * 0.6, crater.z * 1.3, d))
	return value


## Сетка рельефа с цветами вершин по высоте и крутизне. Сетка одного мира строится
## один раз и дальше берётся из кэша.
func mesh(low: bool) -> ArrayMesh:
	var key := "%s:%s" % [world_id, low]
	if _meshes.has(key):
		return _meshes[key]
	var columns := 48 if low else 96
	var rows := 36 if low else 76
	var heights := PackedFloat32Array()
	heights.resize((columns + 1) * (rows + 1))
	var points := PackedVector3Array()
	points.resize(heights.size())
	for row in rows + 1:
		var z := lerpf(BACK_Z, FRONT_Z, float(row) / rows)
		for column in columns + 1:
			# Сетка гуще посередине: там поле боя и воронки.
			var u := float(column) / columns * 2.0 - 1.0
			var x := signf(u) * pow(absf(u), 1.6) * EXTENT_X
			var index := row * (columns + 1) + column
			points[index] = Vector3(x, height(x, z), z)
	var ground: Color = look["ground"]
	var rock: Color = look["rock"]
	var peak: Color = look["peak"]
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for index in points.size():
		var p := points[index]
		var row := index / (columns + 1)
		var column := index % (columns + 1)
		var right := points[index + 1] if column < columns else p
		var up := points[index + columns + 1] if row < rows else p
		var slope := 0.0
		if column < columns and row < rows:
			var normal := (up - p).cross(right - p).normalized()
			slope = 1.0 - absf(normal.y)
		var spots := clampf(_noise.get_noise_2d(p.x * 3.0, p.z * 3.0) + 0.5, 0.0, 1.0)
		var tint := ground.lerp(ground.darkened(0.25 + 0.2 * float(look["glare"])), spots)
		tint = tint.lerp(rock, smoothstep(0.25 - 0.1 * float(look["glare"]), 0.6, slope))
		tint = tint.lerp(peak, smoothstep(14.0, 24.0, p.y) * (0.3 if look["biome"] in ["desert", "rust", "volcanic"] else 0.9))
		tint = tint.lerp(Color(0.08, 0.07, 0.06), scorch(p.x, p.z) * 0.55)
		tool.set_color(tint)
		tool.set_uv(Vector2(p.x, p.z) * 0.1)
		tool.add_vertex(p)
	for row in rows:
		for column in columns:
			var a := row * (columns + 1) + column
			var b := a + 1
			var c := a + columns + 1
			var d := c + 1
			tool.add_index(a)
			tool.add_index(b)
			tool.add_index(c)
			tool.add_index(b)
			tool.add_index(d)
			tool.add_index(c)
	tool.generate_normals()
	var result := tool.commit()
	_meshes[key] = result
	return result


static var _material: StandardMaterial3D


## Материал земли: цвета вершин и шумовая текстура мелких неровностей (в мировых
## координатах, без развёртки).
static func material() -> StandardMaterial3D:
	if _material != null:
		return _material
	_material = StandardMaterial3D.new()
	_material.vertex_color_use_as_albedo = true
	_material.roughness = 0.95
	var texture := NoiseTexture2D.new()
	texture.width = 256
	texture.height = 256
	texture.seamless = true
	var noise := FastNoiseLite.new()
	noise.seed = 3
	noise.frequency = 0.05
	noise.fractal_octaves = 4
	texture.noise = noise
	var ramp := Gradient.new()
	ramp.set_color(0, Color(0.62, 0.6, 0.58))
	ramp.set_color(1, Color(1.08, 1.06, 1.04).clamp())
	texture.color_ramp = ramp
	_material.albedo_texture = texture
	_material.uv1_triplanar = true
	_material.uv1_world_triplanar = true
	_material.uv1_scale = Vector3.ONE * 0.12
	return _material
