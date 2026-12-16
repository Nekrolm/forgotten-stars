"""Многоугольники граней кубика для клиента: `game/scripts/ui/face_shapes.gd`.

Заглушки клиента (`FaceIcon`, значки на кубике и фишках `DiceTray`) рисуют те же меч, щит
и птицу, что и файлы художника. Чтобы рисунки не разошлись, данные для GDScript не пишутся
руками, а берутся из `symbols.FACES`: квадрат −0,5…0,5 с осью Y вверх переводится в квадрат
0…1 с осью Y вниз, как у картинок: (x + 0,5, 0,5 − y).

Запуск: `python3 tools/assets/face_shapes.py` (перезаписывает файл);
`--check` — только сравнить файл с тем, что получился бы сейчас (код выхода 1 — разошлись)."""

import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import symbols  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), "..", ".."))
OUT = os.path.join(ROOT, "game", "scripts", "ui", "face_shapes.gd")


def render():
    lines = [
        "class_name FaceShapes",
        "extends RefCounted",
        "## Силуэты граней кубика: атака — меч, защита — щит, боевой дух — птица. Многоугольники",
        "## в квадрате 0…1, ось Y вниз (как у картинок), каждый — массив `Vector2`. Файл собирает",
        "## `tools/assets/face_shapes.py` из `tools/assets/symbols.py`; правки вручную затрутся.",
        "",
        "const POLYGONS := {",
    ]
    for face, make in symbols.FACES.items():
        lines.append(f'\t"{face}": [')
        for polygon in make():
            points = ", ".join(f"Vector2({x + 0.5:.4f}, {0.5 - y:.4f})" for x, y in polygon)
            lines.append(f"\t\t[{points}],")
        lines.append("\t],")
    lines.append("}")
    return "\n".join(lines) + "\n"


def main():
    text = render()
    if "--check" in sys.argv:
        current = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if current != text:
            print(f"{os.path.relpath(OUT, ROOT)} is stale: run python3 tools/assets/face_shapes.py", file=sys.stderr)
            sys.exit(1)
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print(os.path.relpath(OUT, ROOT))


if __name__ == "__main__":
    main()
