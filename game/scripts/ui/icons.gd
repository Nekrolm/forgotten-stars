class_name Icons
extends RefCounted
## Значки интерфейса: картинка из `res://assets/icons/<раздел>/<имя>.png` (или `.svg`,
## `.webp`), если художник её положил, иначе нарисованная заглушка ([Glyph], [FaceIcon],
## знак [OrderToken]). Файл всегда важнее заглушки; все места интерфейса, где рисуется
## значок, берут его здесь (или картинку через [method texture]).
##
## Разделы:
## - `units/<вид отряда>` (заглушка — пешка или корабль по классу);
## - `structures/<вид постройки>` (`bastion`, `city`, `factory`);
## - `resources/<ресурс>` (`capacity`, `materiel`, `forge`, `cache`, `reinforcement`,
##   `any`, `objective`, `command`, `strength`, `health`, `control`, `storm`) — [constant RESOURCES];
## - `orders/<вид приказа>` (`advance`, `deploy`, `dominate`, `strategize`);
## - `faces/<грань>` (`offence`, `defence`, `morale`) — значки кубиков и жетонов боя.
## Картинка квадратная, на прозрачном фоне, светлая (белая): интерфейс красит её через
## `modulate` — цветом фракции, своим цветом вида или, у граней, постоянным цветом грани
## ([constant FaceIcon.COLORS], как на кубиках), чтобы атака, защита и дух читались
## одинаково на столе и в интерфейсе.

const CATEGORIES := ["units", "structures", "resources", "orders", "faces"]
## Значки ресурсов и счётчиков, которые просит интерфейс.
const RESOURCES := ["capacity", "materiel", "forge", "cache", "reinforcement", "any", "objective", "command",
	"strength", "health", "control", "storm"]

static var _cache: Dictionary = {}


## Забыть найденные картинки (тесты подменяют корни [Assets]).
static func clear_cache() -> void:
	_cache.clear()


## Картинка значка или `null`, если файла нет.
static func texture(category: String, icon_name: String) -> Texture2D:
	var key := category + "/" + icon_name
	if _cache.has(key):
		return _cache[key]
	var found := Assets.texture("icons/" + key)
	_cache[key] = found
	return found


## Значок: картинка, а без неё — заглушка `glyph`, окрашенная в `tint`.
static func make(category: String, icon_name: String, glyph: String, size: float,
		tint := Color(0, 0, 0, 0)) -> Control:
	var picture := texture(category, icon_name)
	if picture == null:
		return Glyph.make(glyph, size, tint)
	return _rect(picture, size, tint)


## Значок грани кубика или боевого жетона (`token` — в кружке жетона). Картинка
## художника красится постоянным цветом грани ([method face_color]).
static func face(face_name: String, size := 16.0, token := false) -> Control:
	var picture := texture("faces", face_name)
	if picture == null:
		return FaceIcon.make(face_name, size, token)
	if not token:
		return _rect(picture, size, face_color(face_name))
	# Жетон: тот же кружок, что у нарисованного значка, а знак — картинка.
	var holder := FaceIcon.make(face_name, size, true)
	holder.symbol = false
	var rect := _rect(picture, size * 0.62, face_color(face_name))
	rect.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	holder.add_child(rect)
	return holder


## Постоянный цвет грани: им красится картинка значка грани.
static func face_color(face_name: String) -> Color:
	return FaceIcon.COLORS.get(face_name, Color.WHITE)


## Значок цели. Без фракции — общий значок (`resources/objective`: рамка с точкой), с
## фракцией — рамка со знаком этой фракции ([ObjectiveIcon]).
static func objective(faction: String, size: float, tint: Color) -> Control:
	if faction.is_empty():
		return resource("objective", size, tint)
	return ObjectiveIcon.make(faction, size, tint)


## Значок вида отряда; заглушка — по классу (`ground`, `ship`). В правом нижнем углу —
## уровень отряда (требование к уровню командования, из данных игры: [member Models.levels]);
## `level` задаёт его явно, `-1` — взять из данных. Узел значка уровня — `Level`.
static func unit(kind: String, unit_class: String, size: float, tint := Color(0, 0, 0, 0),
		level := -1) -> Control:
	var picture := make("units", kind, "ship" if unit_class == "ship" else "ground", size, tint)
	var shown := level if level >= 0 else int(Models.levels.get(kind, -1))
	if shown < 0:
		return picture
	var holder := Control.new()
	holder.custom_minimum_size = Vector2(size, size)
	holder.mouse_filter = Control.MOUSE_FILTER_IGNORE
	holder.set_meta("level", shown)
	picture.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	holder.add_child(picture)
	holder.add_child(level_badge(shown, size))
	return holder


## Значок уровня в правом нижнем углу значка размером `size`: тёмный кружок с цифрой.
static func level_badge(level: int, size: float) -> Label:
	var badge := Label.new()
	badge.name = "Level"
	badge.text = str(level)
	badge.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	badge.mouse_filter = Control.MOUSE_FILTER_IGNORE
	badge.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	badge.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	var font_size := clampi(roundi(size * 0.42), 9, 15)
	badge.add_theme_font_size_override("font_size", font_size)
	badge.add_theme_color_override("font_color", Color(1.0, 0.93, 0.7))
	badge.add_theme_constant_override("line_spacing", 0)
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.04, 0.05, 0.08, 0.92)
	style.border_color = Color(1.0, 0.85, 0.45, 0.85)
	style.set_border_width_all(1)
	style.set_corner_radius_all(font_size)
	style.content_margin_left = 2.0
	style.content_margin_right = 2.0
	style.content_margin_top = -1.0
	style.content_margin_bottom = -1.0
	badge.add_theme_stylebox_override("normal", style)
	var side := float(font_size) + 3.0
	badge.custom_minimum_size = Vector2(side, side)
	badge.set_anchors_preset(Control.PRESET_BOTTOM_RIGHT)
	badge.offset_left = -side + 3.0
	badge.offset_top = -side + 3.0
	badge.offset_right = 3.0
	badge.offset_bottom = 3.0
	badge.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	badge.grow_vertical = Control.GROW_DIRECTION_BEGIN
	return badge


## Положить значок внутрь кнопки слева от текста: поля кнопки раздвигаются на ширину значка.
static func put_in_button(button: Button, icon: Control, size: float) -> void:
	for state: String in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		var box := button.get_theme_stylebox(state)
		if box == null:
			continue
		var wider := box.duplicate() as StyleBox
		wider.content_margin_left = maxf(box.get_margin(SIDE_LEFT), 4.0) + size + 6.0
		button.add_theme_stylebox_override(state, wider)
	icon.set_anchors_preset(Control.PRESET_CENTER_LEFT)
	icon.offset_left = 7.0
	icon.offset_right = 7.0 + size
	icon.offset_top = -size / 2.0
	icon.offset_bottom = size / 2.0
	button.add_child(icon)


static func structure(kind: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	return make("structures", kind, kind, size, tint)


## Значок ресурса и счётчика (снабжение, жетоны, цель, вместимость, доход, командование).
static func resource(resource_name: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	var glyph := resource_name if resource_name != "capacity" else "capacity"
	return make("resources", resource_name, glyph, size, tint)


## Значок вида приказа.
static func order(kind: String, size: float, tint := Color(0, 0, 0, 0)) -> Control:
	return make("orders", kind, kind, size, tint)


static func _rect(picture: Texture2D, size: float, tint := Color(0, 0, 0, 0)) -> TextureRect:
	var rect := TextureRect.new()
	rect.texture = picture
	rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rect.custom_minimum_size = Vector2(size, size)
	rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if tint.a > 0.0:
		rect.modulate = tint
	return rect
