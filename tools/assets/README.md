# Сборка моделей

Все модели, эмблемы и значки строятся из кода: редактор трёхмерной графики не нужен, а
любую правку можно прочитать в сравнении версий. Описание облика и соглашений — в
[docs/art.md](../../docs/art.md).

## Запуск

```sh
pip install -r tools/assets/requirements.txt   # нужен только numpy
python3 tools/assets/build.py                  # собрать всё
python3 tools/assets/build.py watcher city     # собрать названные модели
```

Сборка занимает несколько секунд и детерминирована: повторный запуск даёт те же файлы байт
в байт. Команда печатает таблицу: число треугольников, размер файла, габариты, число
узлов и анимации; отряды вне рамок 500–6000 треугольников отмечены.

Имя в командной строке — полный ключ (`models/arena/tower`), его хвост (`tower`,
`wardens/bastion`) или папка (`units`, `arena`, `tokens`, `emblems`, `dice`). Полная сборка
и `build.py --icons` заново рисуют значки. Файлы пишутся в `game/assets/`: `models/units`,
`models/structures` (общие и по фракциям), `models/dice`, `models/tokens`, `models/arena`,
`emblems`, `icons`. После сборки Godot должен их переимпортировать:
`godot --headless --path game --import` (первый раз на свежем клоне — `tools/godot-import.sh`).
Файлы `.glb`, `.svg` и их `.import` хранятся в репозитории.

## Состав

| Файл | Что в нём |
|---|---|
| `kit.py` | Примитивы (`box`, `rbox`, `cyl`, `lathe`, `ring`, `rod`, `tube`, `prism`, `flat`, `hull`, `shard`, `torus`, `chain`…), преобразования, нормали со сглаживанием по углу, класс `Model` (части, узлы `begin`/`end`/`node`/`wrap`, анимации `animate`, `Anchor_Scale` через `nominal`), запись двоичного glTF 2.0 без сторонних библиотек: иерархия узлов, сетка на узел, дорожки смещения, поворота и масштаба |
| `materials.py` | Таблица материалов (цвета в sRGB) |
| `figure.py` | Скелет двуногой фигуры (`biped`) и продольная пластина (`fin`) |
| `motion.py` | Анимации: общие `idle`/`attack`/`rout`/`death` для всех отрядов (`standard`) и помощники `sway`, `bob`, `spin`, `pulse` для отдельных узлов |
| `wardens.py`, `choir.py`, `remnant.py`, `clans.py` | Отряды фракций; словарь `UNITS` |
| `structures.py`, `faction_structures.py` | Общие постройки (`STRUCTURES`) и постройки фракций (`ASSETS`) |
| `symbols.py` | Плоские знаки приказов, ресурсов, граней, построек |
| `tabletop.py` | Кубик, жетоны приказов и ресурсов, цель, шторм |
| `emblems.py` | Эмблемы фракций |
| `arena.py` | Детали арены боя |
| `icons.py` | Значки SVG: знаки из `symbols.py` и силуэты моделей отрядов |
| `build.py` | Сборка и таблица |

## Проверка глазами

```sh
xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
  --resolution 1600x900 --script res://tests/model_gallery.gd -- /tmp/m6-shots/models
```

Галерея загружает модели через `Models`, как игра, и сохраняет общий план, вид сверху с
«расстояния стола», ряды фракций и листы отдельных моделей (три четверти, сбоку, сзади).
`GALLERY_ONLY=wardens,structures` ограничивает листы. Белая точка над моделью — `Anchor_Top`.

Вторая галерея, `res://tests/asset_gallery.gd` (вызов тот же, каталог по умолчанию
`/tmp/m6-shots/assets2`), снимает кубики всеми гранями, жетоны с обеих сторон, эмблемы,
детали арены рядом с пехотинцем, постройки фракций, листы отрядов, ключевые позы
анимаций и лист значков в 64, 32, 24, 20 и 16 точек. `GALLERY_ONLY=dice,tokens,emblems,arena,structures,units,anim,icons`
ограничивает снимки; `GALLERY_PAINT=game` красит через `Models.paint`, иначе галерея
красит сама по соглашению о материалах. В `tools/check.sh` галереи не входят.
