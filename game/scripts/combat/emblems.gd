class_name Emblems
extends RefCounted
## Эмблемы фракций для заставки перед боем.
##
## Эмблема фракции `faction` ищется по порядку: `res://assets/emblems/<faction>.glb`
## (`.gltf`, `.tscn`) — объёмная модель, начало координат в центре, лицом к +Z, высота
## любая (приводится к [constant HEIGHT]); затем картинка `<faction>.png` (`.svg`, `.webp`)
## — плоская эмблема на прозрачном фоне. Если файлов нет, эмблема собирается из
## примитивов цвета фракции: свой знак у каждой фракции на шестигранной плите.

const DIR := "res://assets/emblems/"
const HEIGHT := 2.3
const MODEL_EXTENSIONS := ["glb", "gltf", "tscn"]
const IMAGE_EXTENSIONS := ["png", "svg", "webp"]


static func make(faction: String, color: Color) -> Node3D:
	for extension: String in MODEL_EXTENSIONS:
		var path := "%s%s.%s" % [DIR, faction, extension]
		if ResourceLoader.exists(path):
			var scene := load(path) as PackedScene
			if scene != null:
				var model := scene.instantiate() as Node3D
				Models.paint(model, color)
				var box := Models.measure(model)
				var factor := HEIGHT / maxf(box.size.y, 0.01)
				model.scale = Vector3.ONE * factor
				model.position = -box.get_center() * factor
				var holder := Node3D.new()
				holder.add_child(model)
				return holder
	for extension: String in IMAGE_EXTENSIONS:
		var path := "%s%s.%s" % [DIR, faction, extension]
		if ResourceLoader.exists(path):
			var texture := load(path) as Texture2D
			if texture != null:
				var sprite := Sprite3D.new()
				sprite.texture = texture
				sprite.pixel_size = HEIGHT / float(maxi(texture.get_height(), 1))
				sprite.shaded = false
				sprite.alpha_cut = SpriteBase3D.ALPHA_CUT_DISCARD
				var holder := Node3D.new()
				holder.add_child(sprite)
				return holder
	return _procedural(faction, color)


static func _procedural(faction: String, color: Color) -> Node3D:
	var root := Node3D.new()
	var metal := _mat(color.darkened(0.25), 0.7, 0.35)
	var trim := _mat(Color(0.78, 0.68, 0.45), 0.8, 0.3)
	var light := _glow(color.lightened(0.55))
	# Шестигранная плита и обод.
	var plate := _part(root, _cylinder(1.05, 1.05, 0.18, 6), Vector3.ZERO, metal)
	plate.rotation = Vector3(PI / 2.0, 0, PI / 6.0)
	var rim := _part(root, _torus(1.04, 1.14, 6), Vector3(0, 0, 0.04), trim)
	rim.rotation = Vector3(PI / 2.0, 0, PI / 6.0)
	match faction:
		"wardens":
			# Фонарь-маяк: башня, свет наверху, перекладина.
			_part(root, _box(Vector3(0.36, 1.2, 0.2)), Vector3(0, -0.2, 0.18), trim)
			_part(root, _box(Vector3(0.9, 0.12, 0.2)), Vector3(0, 0.28, 0.18), trim)
			_part(root, _sphere(0.24), Vector3(0, 0.62, 0.2), light)
			_part(root, _box(Vector3(0.12, 0.3, 0.12)), Vector3(0, 0.9, 0.2), trim)
		"choir":
			# Маска-резонатор в двух кольцах и три острия.
			var mask := _part(root, _sphere(0.36), Vector3(0, -0.05, 0.2), _mat(Color(0.82, 0.72, 0.5), 0.6, 0.4))
			mask.scale = Vector3(0.85, 1.1, 0.45)
			for radius: float in [0.55, 0.78]:
				var ring := _part(root, _torus(radius, radius + 0.06, 24), Vector3(0, -0.05, 0.16), light)
				ring.rotation.x = PI / 2.0
			for index in 3:
				var spike := _part(root, _cylinder(0.0, 0.07, 0.5, 6), Vector3((index - 1) * 0.3, 0.75 - absf(index - 1) * 0.08, 0.16), trim)
				spike.rotation.z = (1 - index) * 0.35
		"remnant":
			# Осколок света и два малых.
			var shard := _part(root, _sphere(0.5, 4, 2), Vector3(0, 0, 0.25), light)
			shard.scale = Vector3(0.45, 1.5, 0.35)
			for index in 2:
				var small := _part(root, _sphere(0.25, 4, 2), Vector3((index * 2 - 1) * 0.48, -0.25, 0.2), _glow(color.lightened(0.3)))
				small.scale = Vector3(0.4, 1.3, 0.3)
				small.rotation.z = (index * 2 - 1) * 0.5
		"clans":
			# Шестерня и скрещённые ключи.
			var gear := _part(root, _torus(0.42, 0.62, 16), Vector3(0, 0, 0.18), trim)
			gear.rotation.x = PI / 2.0
			for index in 8:
				var angle := TAU * index / 8.0
				var tooth := _part(root, _box(Vector3(0.18, 0.22, 0.14)), Vector3(cos(angle) * 0.7, sin(angle) * 0.7, 0.18), trim)
				tooth.rotation.z = angle
			for index in 2:
				var bar := _part(root, _box(Vector3(0.14, 1.5, 0.1)), Vector3(0, 0, 0.3), _mat(color.lightened(0.2), 0.6, 0.4))
				bar.rotation.z = (index * 2 - 1) * 0.75
			_part(root, _sphere(0.16), Vector3(0, 0, 0.32), light)
		_:
			var star := _part(root, _sphere(0.45, 5, 2), Vector3(0, 0, 0.2), light)
			star.scale = Vector3(1.0, 1.0, 0.3)
	root.scale = Vector3.ONE * (HEIGHT / 2.3)
	return root


static func _part(root: Node3D, mesh: Mesh, at: Vector3, material: Material) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.position = at
	part.material_override = material
	root.add_child(part)
	return part


static func _mat(color: Color, metallic: float, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.metallic = metallic
	material.roughness = roughness
	return material


static func _glow(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.emission_enabled = true
	material.emission = color
	material.emission_energy_multiplier = 2.2
	return material


static func _box(size: Vector3) -> BoxMesh:
	var box := BoxMesh.new()
	box.size = size
	return box


static func _cylinder(top: float, bottom: float, height: float, segments := 16) -> CylinderMesh:
	var cylinder := CylinderMesh.new()
	cylinder.top_radius = top
	cylinder.bottom_radius = bottom
	cylinder.height = height
	cylinder.radial_segments = segments
	cylinder.rings = 1
	return cylinder


static func _sphere(radius: float, segments := 16, rings := 8) -> SphereMesh:
	var sphere := SphereMesh.new()
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = segments
	sphere.rings = rings
	return sphere


static func _torus(inner: float, outer: float, segments := 24) -> TorusMesh:
	var torus := TorusMesh.new()
	torus.inner_radius = inner
	torus.outer_radius = outer
	torus.rings = segments
	torus.ring_segments = 6
	return torus
