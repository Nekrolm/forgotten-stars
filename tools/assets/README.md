# Сборка моделей

Все модели отрядов и построек строятся из кода: редактор трёхмерной графики не нужен, а
любую правку можно прочитать в сравнении версий. Описание облика и соглашений — в
[docs/art.md](../../docs/art.md).

## Запуск

```sh
pip install -r tools/assets/requirements.txt   # нужен только numpy
python3 tools/assets/build.py                  # собрать всё
python3 tools/assets/build.py watcher city     # собрать названные модели
```

Сборка занимает около секунды и детерминирована: повторный запуск даёт те же файлы байт
в байт. Команда печатает таблицу: число треугольников, размер файла, габариты; модели
вне рамок 500–5000 треугольников отмечены.

Файлы пишутся в `game/assets/models/units/<id>.glb` и
`game/assets/models/structures/<kind>.glb`. После сборки Godot должен их переимпортировать:
`godot --headless --path game --import` (первый раз на свежем клоне — `tools/godot-import.sh`).
Файлы `.glb` и `.glb.import` хранятся в репозитории.

## Состав

| Файл | Что в нём |
|---|---|
| `kit.py` | Примитивы (`box`, `cyl`, `lathe`, `rod`, `tube`, `prism`, `hull`, `shard`, `torus`, `chain`…), преобразования, нормали со сглаживанием по углу, класс `Model`, запись двоичного glTF 2.0 без сторонних библиотек |
| `materials.py` | Таблица материалов (цвета в sRGB) |
| `figure.py` | Скелет двуногой фигуры (`biped`) и продольная пластина (`fin`) |
| `wardens.py`, `choir.py`, `remnant.py`, `clans.py` | Отряды фракций; словарь `UNITS` связывает идентификатор отряда с функцией |
| `structures.py` | Постройки; словарь `STRUCTURES` |
| `build.py` | Сборка и таблица |

## Проверка глазами

```sh
xvfb-run -a -s "-screen 0 1600x900x24" godot --path game --rendering-driver opengl3 \
  --resolution 1600x900 --script res://tests/model_gallery.gd -- /tmp/m6-shots/models
```

Галерея загружает модели через `Models`, как игра, и сохраняет общий план, вид сверху с
«расстояния стола», ряды фракций и листы отдельных моделей (три четверти, сбоку, сзади).
`GALLERY_ONLY=wardens,structures` ограничивает листы. Белая точка над моделью — `Anchor_Top`.
В `tools/check.sh` галерея не входит.
