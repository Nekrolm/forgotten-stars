class_name StormMotion
extends Node
## Движение шторма на карте поверх модели художника: медленное колыхание стены, пульс
## свечения и редкие вспышки-молнии, а позади — бегущая «завеса» из шейдера шторма.
## Работает и со статичной моделью. Если в модели есть клип `idle` (его запускает
## [method Tokens.storm]), у неё свои бегущие завесы и вихри: тогда своя завеса не ставится,
## а колыхание и пульс вдвое слабее ([constant ANIMATED_SCALE]), чтобы движение не двоилось.
##
## Пропорции модели не задаются: высота и длина завесы берутся из габаритов модели после
## приведения к размеру. Материалы со свечением копируются на этот экземпляр (переопределение
## поверхности), поэтому общий ресурс модели не меняется. Без графики узел ничего не делает.

## Период колыхания и пульса, секунды.
const SWAY_PERIOD := 7.0
const PULSE_PERIOD := 2.6
## Наклон стены при колыхании, радианы.
const SWAY_ANGLE := 0.035
## Доля колыхания и пульса у модели со своим клипом `idle`.
const ANIMATED_SCALE := 0.5

var _model: Node3D
var _materials: Array[StandardMaterial3D] = []
var _base_energy: Array[float] = []
var _phase := 0.0
var _time := 0.0
var _flash := 0.0
## 1 у статичной модели, [constant ANIMATED_SCALE] у модели со своим клипом.
var _strength := 1.0


## Добавить движение к модели шторма `model` (дочерней узлу шторма `storm`). `veil` —
## материал завесы (шейдер шторма) или `null`. Узел движения — `Motion`, завеса — `Veil`
## (только у модели без своего клипа `idle`).
static func attach(storm: Node3D, model: Node3D, veil: Material) -> StormMotion:
	var motion := StormMotion.new()
	motion.name = "Motion"
	motion._model = model
	motion._phase = float(absi(hash(storm.name)) % 1000) / 1000.0 * TAU
	storm.add_child(motion)
	var player := Models.animation_player(model)
	var animated := player != null and player.has_animation("idle")
	if animated:
		motion._strength = ANIMATED_SCALE
	for mesh: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
		if mesh.mesh == null:
			continue
		for index in mesh.mesh.get_surface_count():
			var material := mesh.get_active_material(index) as StandardMaterial3D
			if material == null or not material.emission_enabled:
				continue
			var copy := material.duplicate() as StandardMaterial3D
			mesh.set_surface_override_material(index, copy)
			motion._materials.append(copy)
			motion._base_energy.append(copy.emission_energy_multiplier)
	if veil != null and not animated:
		var box := model.transform * Models.measure(model)
		var sheet := MeshInstance3D.new()
		sheet.name = "Veil"
		var quad := QuadMesh.new()
		quad.size = Vector2(box.size.x * 1.02, box.size.y * 1.1)
		sheet.mesh = quad
		sheet.position = Vector3(box.get_center().x, box.position.y + box.size.y * 0.5, box.get_center().z)
		sheet.material_override = veil
		sheet.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		storm.add_child(sheet)
	motion.set_process(not Presentation.is_headless())
	return motion


## Материалы со свечением, которые пульсируют (для тестов).
func pulsing() -> int:
	return _materials.size()


func _process(delta: float) -> void:
	if _model == null or not is_instance_valid(_model):
		return
	_time += delta
	var sway := sin(_time * TAU / SWAY_PERIOD + _phase)
	_model.rotation.x = sway * SWAY_ANGLE * _strength
	# Редкая вспышка: короткий всплеск свечения, затухает за долю секунды.
	_flash = maxf(_flash - delta * 4.0, 0.0)
	if randf() < delta * 0.25:
		_flash = 1.0
	var pulse := 1.0 + (0.35 * sin(_time * TAU / PULSE_PERIOD + _phase * 1.7) + 1.6 * _flash) * _strength
	for index in _materials.size():
		_materials[index].emission_energy_multiplier = _base_energy[index] * maxf(pulse, 0.2)
