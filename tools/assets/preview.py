"""Быстрый просмотр моделей без Godot: лист с видами каждой названной модели программным
рендером (`render.py`), с тем же запечённым затенением, что уходит в файл.

    python3 tools/assets/preview.py /tmp/wardens.png watcher plated_guard
    python3 tools/assets/preview.py /tmp/units.png units --tile 300

В строке модель: три четверти спереди, сбоку, три четверти сзади, сверху. Имена — как у
`build.py`. Цвет фракции берётся по модулю модели. Это черновой взгляд на форму и
затенение; как модель выглядит в игре, показывает галерея `game/tests/model_gallery.gd`."""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np  # noqa: E402

import build  # noqa: E402
import card_stage  # noqa: E402
import render  # noqa: E402

# Азимут и высота камеры: 0 — камера перед моделью.
VIEWS = [(35.0, 16.0), (90.0, 6.0), (215.0, 24.0), (20.0, 72.0)]
FACTIONS = {"wardens", "choir", "remnant", "clans"}


def shot(key: str, faction: str, view, tile: int, pose=None, t=0.0) -> np.ndarray:
    stage = card_stage.Stage("preview", faction, 1)
    stage.mood("day", tint=0.0)
    actor = stage.place(key, scale=1.0 / card_stage.K, pose=pose, t=t)
    low, high = actor.low, actor.high
    centre = (low + high) / 2
    radius = float(np.linalg.norm(high - low)) / 2
    hover = low[1] > 0.02
    if not hover:
        floor = stage.scene.material(card_stage.lin((0.36, 0.37, 0.4)), 0.0, 0.9)
        # Пол плитками: треугольник, зашедший за камеру, рендер отбрасывает целиком.
        s, n = radius * 9, 14
        edges = np.linspace(-s, s, n + 1)
        quads = []
        for x0, x1 in zip(edges[:-1], edges[1:]):
            for z0, z1 in zip(edges[:-1], edges[1:]):
                quads += [[[x0, 0, z0], [x1, 0, z1], [x1, 0, z0]], [[x0, 0, z0], [x0, 0, z1], [x1, 0, z1]]]
        quads = np.array(quads, dtype=np.float64) + np.array([centre[0], 0.0, centre[2]])
        stage.scene.add(quads, np.tile(np.array([0.0, 1.0, 0.0]), (len(quads), 3, 1)), floor)
    az, el = view
    stage.cam(focus=centre, dist=radius * 3.0, az=az, el=el, fov=36.0)
    stage.sun = (az + 50, 42)
    stage._setup_light()
    big = 2
    color, glow, cover, _ = render.render(stage.scene, stage.camera, stage.light, tile * big, tile * big)
    color, glow, cover = render.downsample(color, big), render.downsample(glow, big), render.downsample(cover, big)
    back = np.broadcast_to(card_stage.lin((0.2, 0.21, 0.24)), color.shape)
    canvas = back * (1 - cover[..., None]) + color + glow + render.blur(glow, 4) * 0.6
    return (render.tone_map(canvas, 1.25) * 255).astype(np.uint8)


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    tile = int(sys.argv[sys.argv.index("--tile") + 1]) if "--tile" in sys.argv else 360
    if "--tile" in sys.argv:
        args.remove(str(tile))
    pose = sys.argv[sys.argv.index("--pose") + 1] if "--pose" in sys.argv else None
    if pose:
        args.remove(pose)
    if len(args) < 2:
        print(__doc__)
        return 1
    out, names = args[0], args[1:]
    items = build.catalogue()
    keys = build.selected(items, names)
    if not keys:
        return 1
    card_stage.set_catalogue({k: v[1] for k, v in items.items()})
    rows = []
    for key in keys:
        start = time.time()
        module = items[key][0]
        faction = module if module in FACTIONS else next((f for f in FACTIONS if f"/{f}/" in key), "neutral")
        rows.append(np.concatenate([shot(key, faction, view, tile, pose, 0.3 if pose else 0.0) for view in VIEWS], axis=1))
        model = card_stage.model(key)
        print(f"{key.removeprefix('models/'):<34}{model.triangles():>7} треуг.  {time.time() - start:.1f} с")
    render.write_png(out, np.concatenate(rows, axis=0))
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
