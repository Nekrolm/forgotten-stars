class_name ArenaFx
extends Node3D
## Эффекты боя из простых сеток и твинов: вспышки выстрелов, трассы и лучи, попадания,
## взрывы, дым, обломки, ударные кольца, всплывающие надписи. Узлы берутся из пула,
## одновременно живёт не больше [constant MAX_ACTIVE] эффектов: на программной отрисовке
## это дёшево. Без графики (тесты) эффекты не создаются вовсе.
##
## Эффекты только показывают: ничего из них не попадает в состояние партии.

const MAX_ACTIVE := 48

static var _meshes: Dictionary = {}
static var _additive: Dictionary = {}

var enabled := true
var _active := 0
var _pool: Array[MeshInstance3D] = []


func _ready() -> void:
	enabled = not Presentation.is_headless()


## Можно ли сейчас запустить ещё эффект.
func can_spawn() -> bool:
	return enabled and is_inside_tree() and _active < MAX_ACTIVE


func _take(mesh: Mesh, material: Material) -> MeshInstance3D:
	var node: MeshInstance3D
	if _pool.is_empty():
		node = MeshInstance3D.new()
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
	else:
		node = _pool.pop_back()
	node.mesh = mesh
	node.material_override = material
	node.visible = true
	node.scale = Vector3.ONE
	node.rotation = Vector3.ZERO
	node.transparency = 0.0
	_active += 1
	return node


func _give(node: MeshInstance3D) -> void:
	if not is_instance_valid(node):
		return
	node.visible = false
	_active -= 1
	_pool.append(node)


static func _mesh(kind: String) -> Mesh:
	if _meshes.has(kind):
		return _meshes[kind]
	var mesh: Mesh
	match kind:
		"sphere":
			var sphere := SphereMesh.new()
			sphere.radius = 0.5
			sphere.height = 1.0
			sphere.radial_segments = 10
			sphere.rings = 5
			mesh = sphere
		"tracer":
			var box := BoxMesh.new()
			box.size = Vector3(0.06, 0.06, 1.0)
			mesh = box
		"beam":
			var cylinder := CylinderMesh.new()
			cylinder.top_radius = 0.08
			cylinder.bottom_radius = 0.08
			cylinder.height = 1.0
			cylinder.radial_segments = 6
			cylinder.rings = 1
			mesh = cylinder
		"ring":
			var torus := TorusMesh.new()
			torus.inner_radius = 0.9
			torus.outer_radius = 1.0
			torus.rings = 24
			torus.ring_segments = 4
			mesh = torus
		"chunk":
			var chunk := BoxMesh.new()
			chunk.size = Vector3(0.22, 0.14, 0.3)
			mesh = chunk
		"disc":
			var disc := CylinderMesh.new()
			disc.top_radius = 1.0
			disc.bottom_radius = 1.0
			disc.height = 0.02
			disc.radial_segments = 16
			disc.rings = 1
			mesh = disc
	_meshes[kind] = mesh
	return mesh


## Светящийся материал (без освещения, складывается со светом сцены).
static func glow(color: Color, add := true) -> StandardMaterial3D:
	var key := "%s|%s" % [color.to_html(), add]
	if _additive.has(key):
		return _additive[key]
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = color
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	if add:
		material.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	_additive[key] = material
	return material


static func smoke_material(color: Color) -> StandardMaterial3D:
	var key := "smoke|%s" % color.to_html()
	if _additive.has(key):
		return _additive[key]
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.roughness = 1.0
	_additive[key] = material
	return material


# --- Выстрелы ------------------------------------------------------------------------------

## Вспышка у ствола.
func muzzle(at: Vector3, color: Color, size := 0.35) -> void:
	if not can_spawn():
		return
	var flash := _take(_mesh("sphere"), glow(color.lightened(0.5)))
	flash.position = at
	flash.scale = Vector3.ONE * size
	var tween := flash.create_tween()
	tween.tween_property(flash, "scale", Vector3.ONE * size * 0.2, 0.09)
	tween.tween_callback(_give.bind(flash))


## Трасса пули или снаряда от `from` к `to`; по прилёте — попадание.
func tracer(from: Vector3, to: Vector3, color: Color, ground := true, speed := 70.0) -> void:
	if not can_spawn() or from.distance_to(to) < 0.2:
		return
	var bolt := _take(_mesh("tracer"), glow(color))
	var length := minf(from.distance_to(to) * 0.3, 2.2)
	bolt.scale = Vector3(1.0, 1.0, length)
	bolt.look_at_from_position(from, to, Vector3.UP if absf((to - from).normalized().y) < 0.95 else Vector3.RIGHT)
	var time := from.distance_to(to) / speed
	var tween := bolt.create_tween()
	tween.tween_property(bolt, "position", to, time)
	tween.tween_callback(func() -> void:
		_give(bolt)
		impact(to, color, ground))


## Луч: вспыхивает сразу на всю длину и гаснет.
func beam(from: Vector3, to: Vector3, color: Color, width := 1.0) -> void:
	if not can_spawn():
		return
	var ray := _take(_mesh("beam"), glow(color))
	var length := from.distance_to(to)
	ray.position = (from + to) / 2.0
	ray.look_at_from_position(ray.position, to, Vector3.UP if absf((to - from).normalized().y) < 0.95 else Vector3.RIGHT)
	ray.rotate_object_local(Vector3.RIGHT, PI / 2.0)
	ray.scale = Vector3(width, length, width)
	var tween := ray.create_tween()
	tween.tween_property(ray, "scale", Vector3(0.05, length, 0.05), 0.28)
	tween.tween_callback(_give.bind(ray))
	impact(to, color, false)


## Попадание: короткая вспышка и клуб пыли (на земле) или искры (в космосе).
func impact(at: Vector3, color: Color, ground := true) -> void:
	if not can_spawn():
		return
	var flash := _take(_mesh("sphere"), glow(color.lerp(Color(1, 0.8, 0.5), 0.5)))
	flash.position = at
	flash.scale = Vector3.ONE * 0.2
	var tween := flash.create_tween()
	tween.tween_property(flash, "scale", Vector3.ONE * 0.7, 0.08)
	tween.tween_property(flash, "scale", Vector3.ONE * 0.05, 0.12)
	tween.tween_callback(_give.bind(flash))
	if ground:
		puff(at, Color(0.35, 0.3, 0.25, 0.6), 0.9)


## Клуб дыма или пыли: растёт, поднимается и тает.
func puff(at: Vector3, color: Color, size := 1.0, rise := 0.8, time := 0.9) -> void:
	if not can_spawn():
		return
	var cloud := _take(_mesh("sphere"), smoke_material(color))
	cloud.position = at
	cloud.scale = Vector3.ONE * size * 0.3
	var tween := cloud.create_tween().set_parallel(true)
	tween.tween_property(cloud, "scale", Vector3.ONE * size, time).set_ease(Tween.EASE_OUT)
	tween.tween_property(cloud, "position:y", at.y + rise, time)
	tween.tween_property(cloud, "transparency", 1.0, time).set_ease(Tween.EASE_IN)
	tween.chain().tween_callback(_give.bind(cloud))


## Взрыв: вспышка, огонь, дым и разлетающиеся обломки.
func explosion(at: Vector3, size := 1.0, ground := true) -> void:
	if not enabled or not is_inside_tree():
		return
	var flash := _take(_mesh("sphere"), glow(Color(1.0, 0.7, 0.3)))
	flash.position = at
	flash.scale = Vector3.ONE * size * 0.5
	var tween := flash.create_tween()
	tween.tween_property(flash, "scale", Vector3.ONE * size * 2.6, 0.18).set_ease(Tween.EASE_OUT)
	tween.tween_property(flash, "scale", Vector3.ONE * 0.1, 0.25)
	tween.tween_callback(_give.bind(flash))
	var rng := RandomNumberGenerator.new()
	rng.seed = hash(at)
	for index in 4:
		var offset := Vector3(rng.randf_range(-0.6, 0.6), rng.randf_range(0.0, 0.8), rng.randf_range(-0.6, 0.6)) * size
		puff(at + offset, Color(0.16, 0.14, 0.13, 0.75), size * rng.randf_range(1.2, 1.9), size * 1.6, 1.4)
	for index in 6:
		if not can_spawn():
			break
		var chunk := _take(_mesh("chunk"), smoke_material(Color(0.12, 0.1, 0.09)))
		chunk.position = at
		var dir := Vector3(rng.randf_range(-1, 1), rng.randf_range(0.4, 1.2), rng.randf_range(-1, 1)).normalized()
		var end := at + dir * size * rng.randf_range(1.5, 3.0)
		if ground:
			end.y = at.y
		var chunk_tween := chunk.create_tween().set_parallel(true)
		chunk_tween.tween_property(chunk, "position", end, 0.6)
		chunk_tween.tween_property(chunk, "rotation", Vector3(rng.randf() * 8, rng.randf() * 8, 0), 0.6)
		chunk_tween.chain().tween_callback(_give.bind(chunk))


## Ударное кольцо по земле: способность карты, сбор, бегство.
func shockwave(at: Vector3, radius: float, color: Color, time := 0.6) -> void:
	if not can_spawn():
		return
	var ring := _take(_mesh("ring"), glow(color))
	ring.position = at + Vector3(0, 0.1, 0)
	ring.scale = Vector3(0.2, 0.3, 0.2)
	var tween := ring.create_tween().set_parallel(true)
	tween.tween_property(ring, "scale", Vector3(radius, 0.3, radius), time).set_ease(Tween.EASE_OUT)
	tween.tween_property(ring, "transparency", 1.0, time).set_ease(Tween.EASE_IN)
	tween.chain().tween_callback(_give.bind(ring))


## Столб света над фигурой (сбор дрогнувших, новый отряд).
func pillar(at: Vector3, height: float, color: Color, time := 0.7) -> void:
	if not can_spawn():
		return
	var ray := _take(_mesh("beam"), glow(color))
	ray.position = at + Vector3(0, height / 2.0, 0)
	ray.scale = Vector3(6.0, height, 6.0)
	var tween := ray.create_tween().set_parallel(true)
	tween.tween_property(ray, "scale", Vector3(0.5, height, 0.5), time)
	tween.tween_property(ray, "transparency", 1.0, time)
	tween.chain().tween_callback(_give.bind(ray))


## Надпись над точкой: «−2», «бегство» и т. п. Тает за `time` секунд.
func float_text(at: Vector3, text: String, color: Color, time := 1.2) -> void:
	if not is_inside_tree():
		return
	var label := Label3D.new()
	label.text = text
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.fixed_size = true
	label.pixel_size = 0.0006
	label.font_size = 40
	label.outline_size = 14
	label.no_depth_test = true
	label.modulate = color
	label.position = at
	add_child(label)
	var tween := label.create_tween().set_parallel(true)
	tween.tween_property(label, "position:y", at.y + 1.6, time)
	tween.tween_property(label, "modulate:a", 0.0, time).set_delay(time * 0.5)
	tween.chain().tween_callback(label.queue_free)
