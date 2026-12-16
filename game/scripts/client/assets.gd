class_name Assets
extends RefCounted
## Поиск файлов художника по соглашению о путях (`docs/client.md`, «Файлы художника»).
##
## Путь задаётся без расширения относительно `res://assets/`, например
## `models/units/watcher` или `icons/orders/advance`. Сцена ищется с расширениями
## [constant SCENE_EXTENSIONS] по порядку, картинка — с [constant IMAGE_EXTENSIONS]. Если
## файла нет, вызывающий строит заглушку: всё, что кладёт художник, необязательно.
##
## [member overrides] — корни, которые просматриваются раньше `res://assets/`. Ими
## пользуются тесты: маленькие сцены, собранные в `user://`, подменяют файлы художника.
## [member overrides_only] убирает из поиска сам `res://assets/`: тогда тест не зависит от
## того, какие файлы художник уже положил.

const ROOT := "res://assets/"
const SCENE_EXTENSIONS := ["glb", "gltf", "tscn"]
const IMAGE_EXTENSIONS := ["png", "svg", "webp"]

## Дополнительные корни поиска (с косой чертой в конце), раньше [constant ROOT].
static var overrides: Array = []
## Искать только в [member overrides], без [constant ROOT].
static var overrides_only := false
static var _paths: Dictionary = {}


## Забыть найденные пути (после смены [member overrides]).
static func clear_cache() -> void:
	_paths.clear()


## Полный путь найденного файла или пустая строка.
static func find(relative: String, extensions: Array) -> String:
	var key := relative + "|" + ",".join(extensions)
	if _paths.has(key):
		return _paths[key]
	var found := ""
	var roots: Array = overrides if overrides_only else overrides + [ROOT]
	for root: String in roots:
		for extension: String in extensions:
			var path := "%s%s.%s" % [root, relative, extension]
			# Вне проекта (корни тестов) картинки не импортированы: ищутся как файлы.
			if ResourceLoader.exists(path) or (not root.begins_with("res://") and FileAccess.file_exists(path)):
				found = path
				break
		if not found.is_empty():
			break
	_paths[key] = found
	return found


## Первая найденная сцена из списка путей (по порядку) или `null`.
static func scene(candidates: Variant) -> PackedScene:
	var list: Array = candidates if candidates is Array else [candidates]
	for relative: String in list:
		var path := find(relative, SCENE_EXTENSIONS)
		if path.is_empty():
			continue
		var packed := load(path) as PackedScene
		if packed != null:
			return packed
	return null


## Экземпляр первой найденной сцены или `null`.
static func instantiate(candidates: Variant) -> Node3D:
	var packed := scene(candidates)
	if packed == null:
		return null
	return packed.instantiate() as Node3D


## Картинка или `null`.
static func texture(relative: String) -> Texture2D:
	var path := find(relative, IMAGE_EXTENSIONS)
	if path.is_empty():
		return null
	if path.begins_with("res://"):
		return load(path) as Texture2D
	# Вне проекта (корни тестов) картинка не импортирована: читается напрямую.
	var image := Image.load_from_file(path)
	return ImageTexture.create_from_image(image) if image != null else null
