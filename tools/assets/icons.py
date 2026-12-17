"""Значки интерфейса в SVG: `game/assets/icons/<раздел>/<имя>.svg`.

Значок — квадрат 64×64, одна белая заливка на прозрачном фоне: интерфейс красит его сам.
Значки приказов, ресурсов, граней и построек собраны из многоугольников `symbols.py`.
Значок отряда — свой знак из `unit_glyphs.py`: главная примета отряда простой крупной
формой, чтобы отряды одной фракции различались и в 16 точек. У отряда без своего знака
значок — силуэт модели: сетка проецируется на плоскость, закрашивается в растр, слегка
утолщается и обводится контуром."""

import os

import numpy as np

import symbols
import unit_glyphs
from kit import xf

SIZE = 64
GRID = 256
# Вид на модель: (наклон, поворот). Нос модели смотрит в −Z; камера смотрит вдоль −Z.
FRONT = (12, 150)       # пехота и шагоходы: спереди в три четверти
SIDE = (10, -65)        # машины: сбоку в три четверти, нос вправо
SHIP = (34, -58)        # корабли: сбоку и сверху, нос вправо
VIEWS = {
    "siege_ark": SIDE, "bone_reaper": SIDE, "junk_crawler": SIDE, "mirror_strider": (10, 140),
    "lantern_frigate": SHIP, "beacon_ship": SHIP, "herald_corvette": SHIP, "cathedral_cruiser": SHIP,
    "shard_skiff": SHIP, "nacre_spire": SHIP, "hulk_raft": (38, -55), "chain_hulk": SHIP,
}


def write_svg(path: str, loops, even_odd=False):
    """Записать контуры (в единицах 0…64, ось Y вниз) одним белым путём."""
    parts = []
    for loop in loops:
        parts.append("M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in loop) + "Z")
    rule = ' fill-rule="evenodd"' if even_odd else ""
    text = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">'
            f'<path fill="#fff"{rule} d="{"".join(parts)}"/></svg>\n')
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)


def symbol_svg(path: str, polygons, scale=0.94):
    """Знак из `symbols.py` (квадрат −0,5…0,5, ось Y вверх). Многоугольники не пересекаются,
    поэтому каждый идёт своим контуром с одним направлением обхода."""
    loops = []
    for poly in polygons:
        p = np.asarray(poly, dtype=float) * scale
        if np.sum(p[:, 0] * np.roll(p[:, 1], -1) - np.roll(p[:, 0], -1) * p[:, 1]) < 0:
            p = p[::-1]
        loops.append([((x + 0.5) * SIZE, (0.5 - y) * SIZE) for x, y in p])
    write_svg(path, loops)


def rasterize(tris2d: np.ndarray, n=GRID) -> np.ndarray:
    """Закрасить треугольники (координаты в ячейках сетки) в булеву маску n×n."""
    mask = np.zeros((n, n), dtype=bool)
    for a, b, c in tris2d:
        x0, x1 = int(max(np.floor(min(a[0], b[0], c[0])), 0)), int(min(np.ceil(max(a[0], b[0], c[0])), n - 1))
        y0, y1 = int(max(np.floor(min(a[1], b[1], c[1])), 0)), int(min(np.ceil(max(a[1], b[1], c[1])), n - 1))
        if x1 < x0 or y1 < y0:
            continue
        xs, ys = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5)
        d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(d) < 1e-9:
            continue
        u = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / d
        v = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / d
        mask[y0:y1 + 1, x0:x1 + 1] |= (u >= -0.02) & (v >= -0.02) & (u + v <= 1.02)
    return mask


def dilate(mask: np.ndarray, radius: int) -> np.ndarray:
    out = mask.copy()
    n = mask.shape[0]
    for dy in range(-radius, radius + 1):
        for dx in range(-radius, radius + 1):
            if dx * dx + dy * dy > radius * radius or (dx == 0 and dy == 0):
                continue
            shifted = np.zeros_like(mask)
            shifted[max(dy, 0):n + min(dy, 0), max(dx, 0):n + min(dx, 0)] = mask[max(-dy, 0):n + min(-dy, 0), max(-dx, 0):n + min(-dx, 0)]
            out |= shifted
    return out


def contours(mask: np.ndarray) -> list:
    """Контуры маски: замкнутые ломаные по границам ячеек (заливка слева по ходу)."""
    n = mask.shape[0]
    padded = np.pad(mask, 1)
    edges: dict = {}
    for y, x in zip(*np.nonzero(mask)):
        py, px = y + 1, x + 1
        if not padded[py - 1, px]:
            edges.setdefault((x + 1, y), []).append((x, y))
        if not padded[py + 1, px]:
            edges.setdefault((x, y + 1), []).append((x + 1, y + 1))
        if not padded[py, px - 1]:
            edges.setdefault((x, y), []).append((x, y + 1))
        if not padded[py, px + 1]:
            edges.setdefault((x + 1, y + 1), []).append((x + 1, y))
    loops = []
    while edges:
        start = next(iter(edges))
        loop = [start]
        current = start
        while True:
            targets = edges[current]
            nxt = targets.pop()
            if not targets:
                del edges[current]
            if nxt == start:
                break
            loop.append(nxt)
            current = nxt
        loops.append(np.asarray(loop, dtype=float))
    return loops


def simplify(loop: np.ndarray, tolerance: float) -> np.ndarray:
    """Упростить замкнутую ломаную (Дуглас — Пекер от двух дальних точек)."""
    def run(points):
        if len(points) < 3:
            return points
        a, b = points[0], points[-1]
        d = b - a
        length = np.hypot(*d)
        if length < 1e-9:
            dist = np.hypot(*(points - a).T)
        else:
            dist = np.abs(d[0] * (points[:, 1] - a[1]) - d[1] * (points[:, 0] - a[0])) / length
        i = int(np.argmax(dist))
        if dist[i] <= tolerance:
            return np.array([a, b])
        return np.concatenate([run(points[:i + 1])[:-1], run(points[i:])])
    far = int(np.argmax(np.hypot(*(loop - loop[0]).T)))
    first = run(loop[:far + 1])
    second = run(np.concatenate([loop[far:], loop[:1]]))
    return np.concatenate([first[:-1], second[:-1]])


def silhouette_svg(path: str, model, view, bold=5):
    pitch, yaw = view
    tris = np.concatenate([p[0] for p in model.parts if p[2] != "glass"])
    t = xf(xf(tris, rot=(0, yaw, 0)), rot=(pitch, 0, 0))[:, :, :2]
    low, high = t.reshape(-1, 2).min(axis=0), t.reshape(-1, 2).max(axis=0)
    margin = bold + 5
    scale = (GRID - 2 * margin) / max(high - low)
    centre = (low + high) / 2
    cells = (t - centre) * scale * np.array([1, -1]) + GRID / 2
    # Правый нижний угол остаётся под значок уровня: высокая фигура прижата к левому краю,
    # длинная машина или корабль — к верхнему.
    width, height = (high - low) * scale
    cells = cells - np.array([(GRID - 2 * margin - width) / 2, (GRID - 2 * margin - height) * 0.3])
    mask = dilate(rasterize(cells), bold)
    loops = []
    for loop in contours(mask):
        x, y = loop[:, 0], loop[:, 1]
        area = abs(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y)) / 2
        if area < 40:
            continue
        simple = simplify(loop, 0.9)
        if len(simple) >= 3:
            loops.append(simple * (SIZE / GRID))
    write_svg(path, loops, even_odd=True)


# Знак отряда: доля квадрата и сдвиг влево-вверх — правый нижний угол остаётся значку уровня.
GLYPH_SCALE = 0.9
GLYPH_SHIFT = (-0.03, 0.03)


def glyph_svg(path: str, steps):
    """Знак отряда из шагов `unit_glyphs.py`: заливки и вырезы складываются в растре
    (перекрывающиеся части сливаются в одну форму), растр обводится контуром."""
    centres = (np.arange(GRID) + 0.5) / GRID
    xs, ys = np.meshgrid(centres - 0.5, 0.5 - centres)
    mask = np.zeros((GRID, GRID), dtype=bool)
    for sign, poly in steps:
        p = np.asarray(poly, dtype=float) * GLYPH_SCALE + np.asarray(GLYPH_SHIFT)
        inside = np.zeros_like(mask)
        for (ax, ay), (bx, by) in zip(p, np.roll(p, -1, axis=0)):
            if ay == by:
                continue
            inside ^= ((ay > ys) != (by > ys)) & (xs < (bx - ax) * (ys - ay) / (by - ay) + ax)
        mask = (mask | inside) if sign == "+" else (mask & ~inside)
    loops = []
    for loop in contours(mask):
        x, y = loop[:, 0], loop[:, 1]
        if abs(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y)) / 2 < 12:
            continue
        simple = simplify(loop, 0.7)
        if len(simple) >= 3:
            loops.append(simple * (SIZE / GRID))
    write_svg(path, loops, even_odd=True)


def build_all(asset_root: str, builders: dict):
    root = os.path.join(asset_root, "icons")
    count = 0
    for key, builder in builders.items():
        if not key.startswith("models/units/"):
            continue
        name = key.rsplit("/", 1)[1]
        target = os.path.join(root, "units", name + ".svg")
        if name in unit_glyphs.GLYPHS:
            glyph_svg(target, unit_glyphs.GLYPHS[name]())
        else:
            # Отряд без своего знака (новый): силуэт модели. Корабль — тонкая полоска:
            # обводка жирнее, чтобы он не пропадал в 16 точек.
            view = VIEWS.get(name, FRONT)
            silhouette_svg(target, builder(), view, bold=8 if view[0] >= 24 else 5)
        count += 1
    for folder, table in (("orders", symbols.ORDERS), ("resources", symbols.RESOURCES), ("faces", symbols.FACES),
                          ("structures", symbols.STRUCTURES)):
        for name, shape in table.items():
            symbol_svg(os.path.join(root, folder, name + ".svg"), shape())
            count += 1
    print(f"значков {count}: {os.path.relpath(root, asset_root)}")
