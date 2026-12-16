#!/usr/bin/env python3
"""Лист значков для просмотра: все `game/assets/icons/**.svg` в 64, 32, 24 и 16 точек.

    python3 tools/assets/icon_sheet.py /tmp/icons.png

Значки рисуются тем же программным растром, что и картинки карт (Godot не нужен): путь SVG
из отрезков `M…L…Z`, какой пишет `icons.py`, закрашивается по правилу чётности. В 16 точек
значок сначала рисуется вчетверо крупнее и усредняется — так он выглядит в интерфейсе."""

import os
import re
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np  # noqa: E402

import render  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "game", "assets", "icons"))
SIZES = (64, 32, 24, 16)
TINTS = {"faces/offence": (0.92, 0.32, 0.22), "faces/defence": (0.32, 0.56, 0.96), "faces/morale": (0.96, 0.8, 0.3)}


def loops_of(path: str) -> list:
    text = open(path, encoding="utf-8").read()
    data = re.search(r' d="([^"]*)"', text).group(1)
    return [[tuple(float(v) for v in point.split()) for point in loop.split("L")] for loop in data.replace("Z", "").split("M")[1:]]


def draw(loops: list, size: int) -> np.ndarray:
    """Покрытие 0…1 значка в квадрате size×size."""
    big = size * 4
    xs, ys = render.grid(big, big)
    mask = np.zeros((big, big), dtype=bool)
    for loop in loops:
        mask ^= render.polygon_mask(xs, ys, [(x * big / 64, y * big / 64) for x, y in loop])
    return render.downsample(mask.astype(np.float64), 4)


def main() -> int:
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/icons.png"
    names = sorted(os.path.relpath(os.path.join(folder, name), ROOT)[:-4] for folder, _, files in os.walk(ROOT)
                   for name in files if name.endswith(".svg"))
    columns = 10
    cell_w, cell_h = 150, 76
    rows = (len(names) + columns - 1) // columns
    canvas = np.zeros((rows * cell_h + 8, columns * cell_w + 8, 3))
    canvas[:] = (0.075, 0.08, 0.11)
    for index, name in enumerate(names):
        loops = loops_of(os.path.join(ROOT, name + ".svg"))
        tint = np.asarray(TINTS.get(name, (0.92, 0.92, 0.9)))
        x, y = 8 + (index % columns) * cell_w, 8 + (index // columns) * cell_h
        for size in SIZES:
            cover = draw(loops, size)[..., None]
            area = canvas[y + 64 - size:y + 64, x:x + size]
            area[:] = area * (1 - cover) + tint * cover
            x += size + 3
    render.write_png(out, (np.clip(canvas, 0, 1) * 255).astype(np.uint8))
    print(out + ":", ", ".join(names))
    return 0


if __name__ == "__main__":
    sys.exit(main())
