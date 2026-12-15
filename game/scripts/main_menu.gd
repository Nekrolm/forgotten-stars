extends Node3D
## Заготовка главного меню: планета, корабль-заглушка и проверка связи с ядром правил.

const FACE_LABELS := {
	"offence": "атака",
	"defence": "защита",
	"morale": "боевой дух",
}

@onready var _planet: MeshInstance3D = $Planet
@onready var _ship_pivot: Node3D = $ShipPivot
@onready var _version_label: Label = %VersionLabel
@onready var _roll_button: Button = %RollButton
@onready var _roll_result: Label = %RollResult


func _ready() -> void:
	_version_label.text = "Ядро правил %s" % StarsCore.version()
	_roll_button.pressed.connect(_on_roll_pressed)


func _process(delta: float) -> void:
	_planet.rotate_y(delta * 0.05)
	_ship_pivot.rotate_y(delta * 0.12)


func _on_roll_pressed() -> void:
	var faces: Array = JSON.parse_string(StarsCore.roll_dice(randi(), 5))
	var names: Array[String] = []
	for face: String in faces:
		names.append(FACE_LABELS.get(face, face))
	_roll_result.text = ", ".join(names)
