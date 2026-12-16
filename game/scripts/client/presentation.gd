class_name Presentation
extends RefCounted
## Настройки подачи: качество эффектов и пропуск заставки перед боем.
##
## `quality`: `high` — полные эффекты арены (непрерывный огонь, дым, обломки), `low` — арена
## строится проще (грубее рельеф, меньше камней), огонь между строями редкий. Без графики
## (тесты `--headless`) всегда `low`: эффекты не создаются вовсе, анимации не запускаются.
## Экран настроек (часть 2 этапа M5) меняет эти значения; здесь только место, где они живут.

static var quality := "high"
## Показывать заставку «один против другого» перед боем.
static var versus_enabled := true


## Без графики или в простом качестве.
static func is_low() -> bool:
	return quality == "low" or is_headless()


static func is_headless() -> bool:
	return DisplayServer.get_name() == "headless"
