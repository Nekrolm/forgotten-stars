extends SceneTree
## Уведомления Godot для выпускного архива: лицензия движка, его сторонние компоненты
## и тексты их лицензий, как их отдаёт сам движок (`Engine.get_license_text`,
## `get_copyright_info`, `get_license_info`). Запуск из `tools/release.sh`:
## `godot --headless --script tools/godot-notices.gd > GODOT_LICENSES.txt`.


func _initialize() -> void:
	var out := PackedStringArray()
	out.append("This game uses Godot Engine, available under the following license:\n")
	out.append(Engine.get_license_text())
	out.append("\n\nGodot Engine includes the following third-party components:\n")
	for info: Dictionary in Engine.get_copyright_info():
		out.append("\n- " + String(info["name"]))
		for part: Dictionary in info["parts"]:
			for line: String in part["copyright"]:
				out.append("\n  (c) " + line)
			out.append("\n  License: " + String(part["license"]))
	out.append("\n\nFull license texts:\n")
	var licenses := Engine.get_license_info()
	for name: String in licenses:
		out.append("\n==== %s ====\n\n%s\n" % [name, licenses[name]])
	print("".join(out))
	quit()
