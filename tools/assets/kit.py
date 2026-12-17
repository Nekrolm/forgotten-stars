"""Набор для процедурной сборки моделей: примитивы, преобразования, нормали, запись glTF.

Все примитивы возвращают массив треугольников формы (n, 3, 3) и описывают замкнутые тела,
поэтому направление обхода исправляется автоматически по знаку объёма (`solid`).
Оси как в Godot и glTF: +Y вверх, нос модели смотрит в −Z, единица — метр карты.
"""

from __future__ import annotations

import json
import math
import struct

import numpy as np

# ---------------------------------------------------------------------------------------
# Основа: очистка, преобразования, нормали


def solid(tris) -> np.ndarray:
    """Убрать вырожденные треугольники и развернуть обход наружу (по знаку объёма)."""
    t = np.asarray(tris, dtype=np.float64).reshape(-1, 3, 3)
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    t = t[np.linalg.norm(n, axis=1) > 1e-12]
    volume = np.einsum("ij,ij->i", t[:, 0], np.cross(t[:, 1], t[:, 2])).sum()
    if volume < 0:
        t = t[:, ::-1]
    return t


def rotation(rx: float, ry: float, rz: float) -> np.ndarray:
    """Матрица поворота из углов в градусах; порядок как у Godot: Y, затем X, затем Z."""
    ax, ay, az = (math.radians(v) for v in (rx, ry, rz))
    cx, sx, cy, sy, cz, sz = math.cos(ax), math.sin(ax), math.cos(ay), math.sin(ay), math.cos(az), math.sin(az)
    mx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    my = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    mz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    return my @ mx @ mz


def xf(tris, at=(0, 0, 0), rot=(0, 0, 0), scale=1.0) -> np.ndarray:
    """Масштаб, поворот (градусы), перенос. Отрицательный масштаб разворачивает обход."""
    t = np.asarray(tris, dtype=np.float64)
    s = np.broadcast_to(np.asarray(scale, dtype=np.float64), (3,))
    t = t * s
    t = t @ rotation(*rot).T + np.asarray(at, dtype=np.float64)
    if np.prod(s) < 0:
        t = t[:, ::-1]
    return t


def mirror(tris) -> np.ndarray:
    """Зеркальная копия относительно плоскости X = 0."""
    t = np.asarray(tris, dtype=np.float64) * np.array([-1.0, 1.0, 1.0])
    return t[:, ::-1]


def join(*parts) -> np.ndarray:
    return np.concatenate([np.asarray(p, dtype=np.float64).reshape(-1, 3, 3) for p in parts])


def vertex_normals(tris: np.ndarray, crease_deg: float) -> np.ndarray:
    """Нормали вершин: грани одной вершины сглаживаются, если угол между ними меньше порога."""
    face = np.cross(tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0])
    length = np.linalg.norm(face, axis=1, keepdims=True)
    unit = face / np.maximum(length, 1e-20)
    if crease_deg <= 0:
        return np.repeat(unit[:, None, :], 3, axis=1)
    limit = math.cos(math.radians(crease_deg))
    keys = np.round(tris.reshape(-1, 3) * 20000.0).astype(np.int64)
    _, inverse = np.unique(keys, axis=0, return_inverse=True)
    inverse = inverse.reshape(-1)
    order = np.argsort(inverse, kind="stable")
    bounds = np.flatnonzero(np.diff(inverse[order])) + 1
    result = np.zeros((len(tris) * 3, 3))
    for group in np.split(order, bounds):
        faces = group // 3
        if len(group) == 1:
            result[group[0]] = unit[faces[0]]
            continue
        units = unit[faces]
        mask = (units @ units.T) >= limit
        summed = mask.astype(np.float64) @ face[faces]
        result[group] = summed
    norm = np.linalg.norm(result, axis=1, keepdims=True)
    result = np.where(norm > 1e-20, result / np.maximum(norm, 1e-20), np.repeat(unit, 3, axis=0))
    return result.reshape(-1, 3, 3)


# ---------------------------------------------------------------------------------------
# Примитивы


def loft(rings, caps=True) -> np.ndarray:
    """Тело по сечениям: список колец (k, 3) с одинаковым числом точек."""
    rings = [np.asarray(r, dtype=np.float64) for r in rings]
    k = len(rings[0])
    tris = []
    for r0, r1 in zip(rings[:-1], rings[1:]):
        for j in range(k):
            a, b, c, d = r0[j], r0[(j + 1) % k], r1[(j + 1) % k], r1[j]
            tris.append((a, b, c))
            tris.append((a, c, d))
    if caps:
        first, last = rings[0], rings[-1]
        c0, c1 = first.mean(axis=0), last.mean(axis=0)
        for j in range(k):
            tris.append((c0, first[(j + 1) % k], first[j]))
            tris.append((c1, last[j], last[(j + 1) % k]))
    return solid(tris)


def ring_xz(n: int, rx: float, rz: float | None = None, y: float = 0.0, phase: float = 0.0) -> np.ndarray:
    rz = rx if rz is None else rz
    a = math.radians(phase) + np.arange(n) * (2 * math.pi / n)
    return np.stack([rx * np.cos(a), np.full(n, y), rz * np.sin(a)], axis=1)


def lathe(profile, seg=12, phase=0.0, sx=1.0, sz=1.0) -> np.ndarray:
    """Тело вращения вокруг Y: профиль — список (радиус, высота)."""
    rings = [ring_xz(seg, r * sx, r * sz, y, phase) for r, y in profile]
    return loft(rings)


def box(sx, sy, sz, top=1.0, shift=(0.0, 0.0), center=False) -> np.ndarray:
    """Брус: основание sx × sz на y = 0, высота sy. `top` — множитель (или пара множителей)
    верхней грани, `shift` — её сдвиг по X и Z. `center` — центр в начале координат."""
    tx, tz = (top, top) if np.isscalar(top) else top
    base = np.array([[-sx / 2, 0, -sz / 2], [sx / 2, 0, -sz / 2], [sx / 2, 0, sz / 2], [-sx / 2, 0, sz / 2]])
    upper = base * np.array([tx, 1, tz]) + np.array([shift[0], sy, shift[1]])
    result = loft([base, upper])
    if center:
        result = result - np.array([0, sy / 2, 0])
    return result


def cyl(r, h, seg=12, top=None, phase=0.0) -> np.ndarray:
    """Цилиндр или усечённый конус на y = 0."""
    top = r if top is None else top
    return lathe([(r, 0), (top, h)], seg, phase)


def cone(r, h, seg=12, phase=0.0) -> np.ndarray:
    return lathe([(r, 0), (0, h)], seg, phase)


def sphere(r, seg=12, rings=6, sy=1.0) -> np.ndarray:
    """Шар с центром в начале координат (`sy` — сжатие по высоте)."""
    profile = []
    for i in range(rings + 1):
        a = -math.pi / 2 + math.pi * i / rings
        profile.append((r * math.cos(a) if 0 < i < rings else 0.0, r * sy * math.sin(a)))
    return lathe(profile, seg)


def dome(r, h=None, seg=12, rings=4) -> np.ndarray:
    """Купол на y = 0."""
    h = r if h is None else h
    profile = [(r * math.cos(math.pi / 2 * i / rings), h * math.sin(math.pi / 2 * i / rings)) for i in range(rings)]
    return lathe(profile + [(0.0, h)], seg)


def shard(r, h, seg=3, waist=0.3, phase=0.0, sx=1.0, sz=1.0) -> np.ndarray:
    """Осколок: двойная пирамида высотой h, самое широкое место на доле `waist` высоты."""
    return lathe([(0, 0), (r, h * waist), (0, h)], seg, phase, sx, sz)


def _frame(direction: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    d = direction / np.linalg.norm(direction)
    ref = np.array([0.0, 1.0, 0.0]) if abs(d[1]) < 0.95 else np.array([0.0, 0.0, 1.0])
    u = np.cross(ref, d)
    u /= np.linalg.norm(u)
    v = np.cross(d, u)
    return u, v


def _ring(center, u, v, ru, rv, seg, phase):
    a = math.radians(phase) + np.arange(seg) * (2 * math.pi / seg)
    return center + np.outer(np.cos(a) * ru, u) + np.outer(np.sin(a) * rv, v)


def _pair(r):
    return (r, r) if np.isscalar(r) else tuple(r)


def rod(p0, p1, r0, r1=None, seg=6, phase=None) -> np.ndarray:
    """Стержень от p0 к p1. Радиус — число или пара (вбок, вверх); при seg = 4 это брус."""
    p0, p1 = np.asarray(p0, dtype=np.float64), np.asarray(p1, dtype=np.float64)
    r1 = r0 if r1 is None else r1
    phase = (45.0 if seg == 4 else 0.0) if phase is None else phase
    k = math.sqrt(2.0) if seg == 4 else 1.0
    u, v = _frame(p1 - p0)
    (a0, b0), (a1, b1) = _pair(r0), _pair(r1)
    return loft([_ring(p0, u, v, a0 * k, b0 * k, seg, phase), _ring(p1, u, v, a1 * k, b1 * k, seg, phase)])


def capsule(p0, p1, r0, r1=None, seg=8, cap=2, phase=None) -> np.ndarray:
    """Стержень со скруглёнными торцами: конечности, стволы, баллоны. `cap` — число поясов
    скругления на торец."""
    p0, p1 = np.asarray(p0, dtype=np.float64), np.asarray(p1, dtype=np.float64)
    r1 = r0 if r1 is None else r1
    phase = 0.0 if phase is None else phase
    axis = p1 - p0
    axis = axis / np.linalg.norm(axis)
    u, v = _frame(axis)
    rings = []
    for i in range(cap, 0, -1):
        a = math.pi / 2 * i / cap
        rings.append(_ring(p0 - axis * r0 * math.sin(a), u, v, r0 * math.cos(a), r0 * math.cos(a), seg, phase))
    rings.append(_ring(p0, u, v, r0, r0, seg, phase))
    rings.append(_ring(p1, u, v, r1, r1, seg, phase))
    for i in range(1, cap + 1):
        a = math.pi / 2 * i / cap
        rings.append(_ring(p1 + axis * r1 * math.sin(a), u, v, r1 * math.cos(a), r1 * math.cos(a), seg, phase))
    return loft(rings)


def sheet(grid, thickness) -> np.ndarray:
    """Изогнутый лист с толщиной: плащ, знамя, выгнутая плита. `grid` — точки наружной
    стороны (ряды, столбцы, 3); вторая сторона отстоит на `thickness` против нормали сетки
    (ряд × столбец); отрицательная толщина — в другую сторону."""
    outer = np.asarray(grid, dtype=np.float64)
    rows, cols = outer.shape[:2]
    di = np.gradient(outer, axis=0)
    dj = np.gradient(outer, axis=1)
    normal = np.cross(di, dj)
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-12)
    inner = outer - normal * thickness
    loops = [np.concatenate([outer[i], inner[i, ::-1]]) for i in range(rows)]
    tris = [loft(loops, caps=False)] if rows > 1 else []
    ends = []
    for j in range(cols - 1):
        a, b, c, d = outer[0, j], outer[0, j + 1], inner[0, j + 1], inner[0, j]
        ends += [(a, d, c), (a, c, b)]
        a, b, c, d = outer[-1, j], outer[-1, j + 1], inner[-1, j + 1], inner[-1, j]
        ends += [(a, b, c), (a, c, d)]
    return solid(np.concatenate(tris + [np.asarray(ends, dtype=np.float64)]))


def cbox(sx, sy, sz, c, at_base=False) -> np.ndarray:
    """Брус со снятыми фасками шириной `c`, центр в начале координат (`at_base` — основание
    на y = 0)."""
    result = rbox(sx, sy, sz, min(c, min(sx, sy, sz) * 0.49), 1)
    return result + np.array([0.0, sy / 2, 0.0]) if at_base else result


def tube(points, r, seg=6, closed=False, phase=None) -> np.ndarray:
    """Труба вдоль ломаной. `r` — число, пара (в начале, в конце) или список по точкам."""
    pts = np.asarray(points, dtype=np.float64)
    n = len(pts)
    if np.isscalar(r):
        radii = [r] * n
    elif len(r) == 2 and n != 2:
        radii = list(np.linspace(r[0], r[1], n))
    else:
        radii = list(r)
    phase = (45.0 if seg == 4 else 0.0) if phase is None else phase
    k = math.sqrt(2.0) if seg == 4 else 1.0
    tangents = []
    for i in range(n):
        before = pts[i - 1] if (i > 0 or closed) else pts[i]
        after = pts[(i + 1) % n] if (i < n - 1 or closed) else pts[i]
        t = after - before
        tangents.append(t / np.linalg.norm(t))
    u, v = _frame(tangents[0])
    rings = []
    for i in range(n):
        t = tangents[i]
        u = u - t * np.dot(u, t)
        u /= np.linalg.norm(u)
        v = np.cross(t, u)
        rings.append(_ring(pts[i], u, v, radii[i] * k, radii[i] * k, seg, phase))
    if closed:
        return loft(rings + [rings[0]], caps=False)
    return loft(rings)


def arc_points(radius, a0, a1, n, center=(0, 0, 0), plane="xy", ry=None) -> np.ndarray:
    """Точки дуги (углы в градусах) в плоскости `xy`, `xz` или `zy`."""
    ry = radius if ry is None else ry
    a = np.radians(np.linspace(a0, a1, n))
    c, s, z = radius * np.cos(a), ry * np.sin(a), np.zeros(n)
    pts = {"xy": (c, s, z), "xz": (c, z, s), "zy": (z, s, c)}[plane]
    return np.stack(pts, axis=1) + np.asarray(center, dtype=np.float64)


def torus(radius, r, seg=20, tseg=6, arc=360.0, start=0.0, plane="xz", ry=None) -> np.ndarray:
    """Кольцо (или дуга кольца) в выбранной плоскости."""
    if arc >= 360.0:
        pts = arc_points(radius, start, start + 360.0, seg + 1, plane=plane, ry=ry)[:-1]
        return tube(pts, r, tseg, closed=True)
    return tube(arc_points(radius, start, start + arc, seg + 1, plane=plane, ry=ry), r, tseg)


def _triangulate(poly: np.ndarray) -> list[tuple[int, int, int]]:
    """Триангуляция простого многоугольника отсечением ушей."""
    n = len(poly)
    area = 0.5 * sum(poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1] for i in range(n))
    index = list(range(n)) if area > 0 else list(range(n - 1, -1, -1))

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    result = []
    guard = 0
    while len(index) > 3 and guard < 10000:
        guard += 1
        for i in range(len(index)):
            ia, ib, ic = index[i - 1], index[i], index[(i + 1) % len(index)]
            a, b, c = poly[ia], poly[ib], poly[ic]
            if cross(a, b, c) <= 1e-14:
                continue
            inside = False
            for j in index:
                if j in (ia, ib, ic):
                    continue
                p = poly[j]
                if cross(a, b, p) >= 0 and cross(b, c, p) >= 0 and cross(c, a, p) >= 0:
                    inside = True
                    break
            if not inside:
                result.append((ia, ib, ic))
                index.pop(i)
                break
        else:
            index.pop(0)
    if len(index) == 3:
        result.append(tuple(index))
    return result


def inflate(poly, distance, limit=2.5) -> np.ndarray:
    """Раздвинуть (или сжать, если `distance` < 0) простой многоугольник на `distance` по
    нормалям сторон. Острые углы не вытягиваются дальше `limit` × `distance`."""
    p = np.asarray(poly, dtype=np.float64)
    n = len(p)
    if sum(p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1] for i in range(n)) < 0:
        p = p[::-1]
    edge = np.roll(p, -1, axis=0) - p
    edge /= np.maximum(np.linalg.norm(edge, axis=1, keepdims=True), 1e-12)
    normal = np.column_stack([edge[:, 1], -edge[:, 0]])
    before = np.roll(normal, 1, axis=0)
    shift = (before + normal) / np.maximum(1.0 + np.sum(before * normal, axis=1, keepdims=True), 1.0 / limit)
    length = np.linalg.norm(shift, axis=1, keepdims=True)
    shift *= np.minimum(1.0, limit / np.maximum(length, 1e-12))
    return p + shift * distance


def prism(poly, depth, taper=1.0, inset=0.0) -> np.ndarray:
    """Пластина: многоугольник в плоскости XY (можно невыпуклый), выдавленный по Z на `depth`
    с центром на z = 0. `taper` сужает заднюю грань (+Z) к центру многоугольника, `inset`
    сжимает её на одинаковую ширину по всему контуру (фаска для тонких и составных знаков)."""
    p = np.asarray(poly, dtype=np.float64)
    n = len(p)
    # Обход контура приводится к одному направлению, иначе торцы и бока смотрят в разные стороны.
    if sum(p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1] for i in range(n)) < 0:
        p = p[::-1]
    center = p.mean(axis=0)
    back2 = center + (p - center) * taper
    if inset:
        back2 = inflate(back2, -inset)
    front = np.column_stack([p, np.full(n, -depth / 2)])
    back = np.column_stack([back2, np.full(n, depth / 2)])
    tris = []
    for a, b, c in _triangulate(p):
        tris.append((front[a], front[b], front[c]))
        tris.append((back[a], back[c], back[b]))
    for j in range(n):
        a, b, c, d = front[j], front[(j + 1) % n], back[(j + 1) % n], back[j]
        tris.append((a, c, b))
        tris.append((a, d, c))
    return solid(tris)


def hull(stations, seg=12, power=2.0) -> np.ndarray:
    """Корпус по шпангоутам вдоль Z. Шпангоут: (z, полуширина, полувысота, y центра[, степень]).
    Степень суперэллипса: 2 — эллипс, больше — ближе к прямоугольнику, 1 — ромб."""
    rings = []
    a = np.arange(seg) * (2 * math.pi / seg) + math.pi / seg
    for station in stations:
        z, w, h, y = station[:4]
        p = station[4] if len(station) > 4 else power
        c, s = np.cos(a), np.sin(a)
        x = w * np.sign(c) * np.abs(c) ** (2.0 / p)
        yy = y + h * np.sign(s) * np.abs(s) ** (2.0 / p)
        rings.append(np.stack([x, yy, np.full(seg, z)], axis=1))
    return loft(rings)


def chain(p0, p1, sag=0.1, links=8, r=0.012, seg=4) -> np.ndarray:
    """Провисающая цепь или трос между двумя точками."""
    p0, p1 = np.asarray(p0, dtype=np.float64), np.asarray(p1, dtype=np.float64)
    pts = []
    for i in range(links + 1):
        t = i / links
        p = p0 + (p1 - p0) * t
        p[1] -= sag * 4 * t * (1 - t)
        pts.append(p)
    parts = [tube(pts, r * 0.6, seg)]
    for i in range(links):
        mid = (pts[i] + pts[i + 1]) / 2
        parts.append(xf(sphere(r, 4, 2), at=mid, scale=(1.0, 1.0, 1.0)))
    return join(*parts)


def ik(a, c, l1, l2, pole) -> np.ndarray:
    """Сустав двухзвенной конечности (колено, локоть) между точками a и c."""
    a, c = np.asarray(a, dtype=np.float64), np.asarray(c, dtype=np.float64)
    d = c - a
    dist = min(np.linalg.norm(d), (l1 + l2) * 0.999)
    d = d / np.linalg.norm(d)
    x = (l1 * l1 - l2 * l2 + dist * dist) / (2 * dist)
    h = math.sqrt(max(l1 * l1 - x * x, 0.0))
    pole = np.asarray(pole, dtype=np.float64)
    side = pole - d * np.dot(pole, d)
    side /= max(np.linalg.norm(side), 1e-9)
    return a + d * x + side * h


def ring(r_in, r_out, h, seg=24, bevel=0.0, phase=0.0) -> np.ndarray:
    """Плоское кольцо (шайба) вокруг оси Y на y = 0..h; `bevel` скашивает наружную кромку."""
    b = min(bevel, h / 2, (r_out - r_in) / 2)
    profile = [(r_in, 0), (r_out - b, 0), (r_out, b), (r_out, h - b), (r_out - b, h), (r_in, h)]
    rings = [ring_xz(seg, r, r, y, phase) for r, y in profile]
    return loft(rings + [rings[0]], caps=False)


def rbox(sx, sy, sz, r, n=3) -> np.ndarray:
    """Брус со скруглёнными рёбрами и углами, центр в начале координат; `n` — число
    шагов скругления."""
    half = np.array([sx, sy, sz]) / 2.0
    inner = half - r
    offsets = [r * math.tan(math.radians(45.0 * i / n)) for i in range(1, n + 1)]
    tris = []
    for axis in range(3):
        u_axis, v_axis = (axis + 1) % 3, (axis + 2) % 3
        us = [-inner[u_axis] - o for o in reversed(offsets)] + [-inner[u_axis], inner[u_axis]] + [inner[u_axis] + o for o in offsets]
        vs = [-inner[v_axis] - o for o in reversed(offsets)] + [-inner[v_axis], inner[v_axis]] + [inner[v_axis] + o for o in offsets]
        for sign in (-1.0, 1.0):
            grid = np.zeros((len(us), len(vs), 3))
            for i, u in enumerate(us):
                for k, v in enumerate(vs):
                    p = np.zeros(3)
                    p[axis], p[u_axis], p[v_axis] = sign * half[axis], u, v
                    core = np.clip(p, -inner, inner)
                    d = p - core
                    grid[i, k] = core + d / np.linalg.norm(d) * r
            for i in range(len(us) - 1):
                for k in range(len(vs) - 1):
                    a, b, c, d = grid[i, k], grid[i + 1, k], grid[i + 1, k + 1], grid[i, k + 1]
                    # Тело выпуклое: обход каждой грани — наружу от центра.
                    for tri in ((a, b, c), (a, c, d)):
                        outward = np.dot(np.cross(tri[1] - tri[0], tri[2] - tri[0]), tri[0] + tri[1] + tri[2]) >= 0
                        tris.append(tri if outward else tri[::-1])
    return solid(tris)


def poly_circle(r, seg=24, phase=0.0, ry=None):
    """Многоугольник-круг в плоскости XY (для `prism`)."""
    ry = r if ry is None else ry
    a = math.radians(phase) + np.arange(seg) * (2 * math.pi / seg)
    return np.stack([r * np.cos(a), ry * np.sin(a)], axis=1)


def flat(poly, depth, taper=1.0) -> np.ndarray:
    """Пластина, лежащая на плоскости XZ: многоугольник (x, z) выдавлен вверх от y = 0 до
    `depth`; `taper` сужает верхнюю грань. Ось +y многоугольника смотрит в −Z модели
    («верх» рисунка — от зрителя, как на столе)."""
    p = np.asarray(poly, dtype=np.float64)
    t = prism(p, depth, taper)
    # prism: XY, z от −d/2 (полный контур) до +d/2 (суженный). Кладём: z → y, y → −z.
    out = np.stack([t[..., 0], t[..., 2] + depth / 2, -t[..., 1]], axis=-1)
    return solid(out)


# ---------------------------------------------------------------------------------------
# Затенение в вершинах

# Каким моделям сборка запекает затенение (начало ключа файла).
BAKED = ("models/units/", "models/structures/")


def tessellate(tris: np.ndarray, normals: np.ndarray, limit: float, passes=3) -> tuple[np.ndarray, np.ndarray]:
    """Разбить рёбра длиннее `limit` пополам (до `passes` раз). Ребро делится по своей длине,
    а не по треугольнику, поэтому соседние треугольники делят общее ребро одинаково и швов
    не остаётся. Нормали вершин интерполируются."""
    for _ in range(passes):
        edges = np.linalg.norm(tris[:, [1, 2, 0]] - tris, axis=2)  # рёбра 0-1, 1-2, 2-0
        split = edges > limit
        if not split.any():
            break
        out_t, out_n = [tris[~split.any(axis=1)]], [normals[~split.any(axis=1)]]
        mid_t = (tris + tris[:, [1, 2, 0]]) / 2
        mid_n = normals + normals[:, [1, 2, 0]]
        mid_n = mid_n / np.maximum(np.linalg.norm(mid_n, axis=2, keepdims=True), 1e-12)
        count = split.sum(axis=1)

        def emit(mask, corners):
            """`corners` — тройки (источник, номер): v — вершина, m — середина ребра."""
            if not mask.any():
                return
            pick_t = np.stack([(tris if kind == "v" else mid_t)[mask, index] for kind, index in corners], axis=1)
            pick_n = np.stack([(normals if kind == "v" else mid_n)[mask, index] for kind, index in corners], axis=1)
            out_t.append(pick_t)
            out_n.append(pick_n)

        full = count == 3
        for corners in ((("v", 0), ("m", 0), ("m", 2)), (("m", 0), ("v", 1), ("m", 1)), (("m", 2), ("m", 1), ("v", 2)),
                        (("m", 0), ("m", 1), ("m", 2))):
            emit(full, corners)
        for k in range(3):
            a, b, c = k, (k + 1) % 3, (k + 2) % 3
            # Одно ребро k (a-b): два треугольника.
            one = (count == 1) & split[:, k]
            emit(one, (("v", a), ("m", a), ("v", c)))
            emit(one, (("m", a), ("v", b), ("v", c)))
            # Два ребра: не делится только ребро k (a-b).
            two = (count == 2) & ~split[:, k]
            emit(two, (("v", c), ("m", c), ("m", b)))
            emit(two, (("m", c), ("v", a), ("v", b)))
            emit(two, (("m", c), ("v", b), ("m", b)))
        tris, normals = np.concatenate(out_t), np.concatenate(out_n)
    return tris, normals


def _sphere_directions(count: int) -> np.ndarray:
    """Равномерные направления на сфере (спираль Фибоначчи)."""
    i = np.arange(count) + 0.5
    y = 1.0 - 2.0 * i / count
    radius = np.sqrt(np.maximum(1.0 - y * y, 0.0))
    angle = i * math.pi * (3.0 - math.sqrt(5.0))
    return np.stack([radius * np.cos(angle), y, radius * np.sin(angle)], axis=1)


def _surface_samples(tris: np.ndarray, spacing: float, cap=14) -> np.ndarray:
    """Точки на треугольниках решёткой с шагом около `spacing` (вершины входят)."""
    edge = np.linalg.norm(tris[:, [1, 2, 0]] - tris, axis=2).max(axis=1)
    level = np.clip(np.ceil(edge / spacing).astype(np.int64), 1, cap)
    points = []
    for n in np.unique(level):
        chosen = tris[level == n]
        i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1), indexing="ij")
        keep = i + j <= n
        u, v = i[keep] / n, j[keep] / n
        w = 1.0 - u - v
        points.append((chosen[:, None, 0] * u[None, :, None] + chosen[:, None, 1] * v[None, :, None]
                       + chosen[:, None, 2] * w[None, :, None]).reshape(-1, 3))
    return np.concatenate(points)


def occlusion(points: np.ndarray, normals: np.ndarray, occluders: np.ndarray, ground: float | None = None,
              directions=96, size=112) -> np.ndarray:
    """Доля открытого неба в точках (0 — закрыто со всех сторон, 1 — открыто): по карте
    глубины с каждого из `directions` направлений, вес направления — косинус к нормали.
    `ground` — высота земли: свет снизу до неё не доходит целиком, только отражённый."""
    low, high = occluders.reshape(-1, 3).min(axis=0), occluders.reshape(-1, 3).max(axis=0)
    centre = (low + high) / 2
    radius = float(np.linalg.norm(high - low)) / 2 * 1.03 + 1e-9
    pixel = 2 * radius / size
    samples = _surface_samples(occluders, pixel * 0.7)
    lifted = points + normals * pixel * 1.2
    total = np.zeros(len(points))
    weight = np.zeros(len(points))
    for d in _sphere_directions(directions):
        u, v = _frame(d)
        cos = normals @ d
        facing = cos > 0.02
        if not facing.any():
            continue
        sx = np.clip(((samples - centre) @ u / pixel + size / 2).astype(np.int64), 0, size - 1)
        sy = np.clip(((samples - centre) @ v / pixel + size / 2).astype(np.int64), 0, size - 1)
        depth = np.full(size * size, -np.inf)
        np.maximum.at(depth, sy * size + sx, (samples - centre) @ d)
        depth = depth.reshape(size, size)
        px = np.clip(((lifted[facing] - centre) @ u / pixel + size / 2).astype(np.int64), 0, size - 1)
        py = np.clip(((lifted[facing] - centre) @ v / pixel + size / 2).astype(np.int64), 0, size - 1)
        # Сравнение с самым высоким соседом: дырки между точками карты не дают ложного света,
        # а запас в два шага карты не даёт поверхности затенять саму себя.
        height = (lifted[facing] - centre) @ d
        blocked = np.zeros(len(height), dtype=bool)
        for dx, dy in ((0, 0),):
            blocked |= depth[np.clip(py + dy, 0, size - 1), np.clip(px + dx, 0, size - 1)] > height + pixel * 2.0
        seen = (~blocked).astype(np.float64)
        if ground is not None and d[1] < 0:
            seen *= 0.35
        total[facing] += seen * cos[facing]
        weight[facing] += cos[facing]
    return total / np.maximum(weight, 1e-9)


# ---------------------------------------------------------------------------------------
# Модель и запись glTF


def _quat(rot) -> list:
    """Кватернион (x, y, z, w) из углов в градусах (порядок как у `rotation`)."""
    m = rotation(*rot)
    trace = m[0, 0] + m[1, 1] + m[2, 2]
    if trace > 0:
        s = math.sqrt(trace + 1.0) * 2
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, 0.25 * s]
    elif m[0, 0] > m[1, 1] and m[0, 0] > m[2, 2]:
        s = math.sqrt(1.0 + m[0, 0] - m[1, 1] - m[2, 2]) * 2
        q = [0.25 * s, (m[0, 1] + m[1, 0]) / s, (m[0, 2] + m[2, 0]) / s, (m[2, 1] - m[1, 2]) / s]
    elif m[1, 1] > m[2, 2]:
        s = math.sqrt(1.0 + m[1, 1] - m[0, 0] - m[2, 2]) * 2
        q = [(m[0, 1] + m[1, 0]) / s, 0.25 * s, (m[1, 2] + m[2, 1]) / s, (m[0, 2] - m[2, 0]) / s]
    else:
        s = math.sqrt(1.0 + m[2, 2] - m[0, 0] - m[1, 1]) * 2
        q = [(m[0, 2] + m[2, 0]) / s, (m[1, 2] + m[2, 1]) / s, 0.25 * s, (m[1, 0] - m[0, 1]) / s]
    return [float(v) for v in q]


class _NodeScope:
    def __init__(self, model, name):
        self.model, self.name, self.previous = model, name, None

    def __enter__(self):
        self.previous = self.model.current
        self.model.current = self.name
        return self.model

    def __exit__(self, *_):
        self.model.current = self.previous


class Model:
    """Модель: части с материалами, узлы подвижных частей, анимации, точки привязки.

    Части без узла попадают в сетку `Body`. Узел (`node`) — отдельная сетка со своей точкой
    вращения; координаты частей везде задаются в общих координатах модели, в координаты
    узла их переводит запись файла. Анимация — ключи смещения, поворота (углы в градусах)
    и масштаба узла относительно его положения покоя."""

    def __init__(self, name: str):
        self.name = name
        self.parts: list[tuple[np.ndarray, np.ndarray, str, str | None]] = []
        self.anchors: dict[str, tuple[float, float, float]] = {}
        self.nodes: dict[str, dict] = {}
        self.current: str | None = None
        self.animations: dict[str, list] = {}
        self.loops = {"idle"}
        self.hover = False
        self.hint: tuple[str, float] | None = None
        # Затенение вершин по частям (тот же порядок, что `parts`) или None, пока не запечено.
        self.shade: list[np.ndarray] | None = None

    def node(self, name: str, pivot=(0, 0, 0), parent: str | None = None):
        """Объявить узел и вернуть область `with`, внутри которой части идут в него."""
        if name not in self.nodes:
            self.nodes[name] = {"pivot": np.asarray(pivot, dtype=np.float64), "parent": parent}
        return _NodeScope(self, name)

    def begin(self, name: str, pivot=(0, 0, 0), parent: str | None = None):
        """То же, что `node`, но без `with`: части идут в узел до вызова `end`."""
        if name not in self.nodes:
            self.nodes[name] = {"pivot": np.asarray(pivot, dtype=np.float64), "parent": parent}
        self.current = name
        return self

    def end(self):
        self.current = None
        return self

    def wrap(self, name: str, pivot=(0, 0, 0)):
        """Собрать всю модель под один узел: части без узла переходят в него, узлы верхнего
        уровня становятся его детьми. Нужен, чтобы качать модель целиком."""
        self.nodes[name] = {"pivot": np.asarray(pivot, dtype=np.float64), "parent": None}
        self.parts = [(t, n, m, name if node is None else node) for t, n, m, node in self.parts]
        for key, spec in self.nodes.items():
            if key != name and spec["parent"] is None:
                spec["parent"] = name
        return self

    def add(self, tris, material: str, at=(0, 0, 0), rot=(0, 0, 0), scale=1.0, smooth=38.0, sym=False):
        """Добавить часть. `sym` добавляет ещё и зеркальную копию (X → −X)."""
        t = xf(tris, at, rot, scale)
        variants = [t, mirror(t)] if sym else [t]
        for variant in variants:
            self.parts.append((variant, vertex_normals(variant, smooth), material, self.current))
        return self

    def merge(self, other: "Model", at=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
        """Вставить другую модель целиком (нормали пересчитываются поворотом)."""
        matrix = rotation(*rot)
        for tris, normals, material, _ in other.parts:
            self.parts.append((xf(tris, at, rot, scale), normals @ matrix.T, material, self.current))
        return self

    def animate(self, animation: str, node: str, path: str, keys):
        """Дорожка анимации: `path` — `translation` (смещение от покоя в единицах чертежа),
        `rotation` (углы в градусах) или `scale`; `keys` — список (время, значение)."""
        if any(c[0] == node and c[1] == path for c in self.animations.get(animation, [])):
            raise ValueError(f"{self.name}: вторая дорожка {path} узла {node} в анимации {animation}")
        self.animations.setdefault(animation, []).append(
            [node, path, [float(t) for t, _ in keys], [np.broadcast_to(np.asarray(v, dtype=np.float64), (3,)).copy() for _, v in keys]])
        return self

    def nominal(self, height: float | None = None, length: float | None = None):
        """Номинальный размер для `Anchor_Scale` в единицах чертежа: высота (y верхней точки
        «тела» без шестов и знамён) или длина корабля. Без вызова берутся габариты."""
        self.hint = ("y", height) if height is not None else ("z", length)
        return self

    def bounds(self) -> tuple[np.ndarray, np.ndarray]:
        points = np.concatenate([p[0].reshape(-1, 3) for p in self.parts])
        return points.min(axis=0), points.max(axis=0)

    def _apply(self, scale: float, offset: np.ndarray):
        self.parts = [(t * scale + offset, n, m, node) for t, n, m, node in self.parts]
        for spec in self.nodes.values():
            spec["pivot"] = spec["pivot"] * scale + offset
        for channels in self.animations.values():
            for channel in channels:
                if channel[1] == "translation":
                    channel[3] = [v * scale for v in channel[3]]
        if self.hint is not None:
            axis, value = self.hint
            self.hint = (axis, value * scale + (offset[1] if axis == "y" else 0.0))
        self.anchors = {k: tuple(np.asarray(v) * scale + offset) for k, v in self.anchors.items()}

    def fit(self, height: float | None = None, length: float | None = None, ground=True, lift=0.0,
            center=False):
        """Привести к высоте (или длине по Z) и поставить основанием на y = lift.
        `center` выравнивает габариты по центру в плане (для кораблей), иначе центром
        остаётся начало координат чертежа."""
        low, high = self.bounds()
        scale = 1.0
        if height is not None:
            scale = height / (high[1] - low[1])
        elif length is not None:
            scale = length / (high[2] - low[2])
        offset = np.zeros(3)
        if center:
            offset[2] = -(low[2] + high[2]) / 2 * scale
        if ground:
            offset[1] = -low[1] * scale + lift
        self.hover = lift > 0
        self._apply(scale, offset)
        return self

    def scale_anchor(self):
        """Поставить `Anchor_Scale`: y — номинальная высота (наземные) или длина (корабли)."""
        low, high = self.bounds()
        if self.hint is not None:
            value = self.hint[1]
        else:
            value = float(high[2] - low[2]) if self.hover else float(high[1])
        self.anchors["Anchor_Scale"] = (0.0, float(value), 0.0)
        return self

    def triangles(self) -> int:
        return sum(len(p[0]) for p in self.parts)

    def bake(self, materials: dict, edge=0.1, floor=0.3):
        """Запечь затенение в вершины: большие грани дробятся (ребро не длиннее `edge` от
        большего габарита), для каждой вершины считается доля открытого неба (`occlusion`).
        Светящиеся части не затеняются, прозрачные не заслоняют. Земля под наземной моделью
        приглушает свет снизу. Вызывается после `fit`, один раз."""
        if self.shade is not None:
            return self
        low, high = self.bounds()
        limit = float((high - low).max()) * edge
        self.source_triangles = self.triangles()
        self.parts = [tessellate(t, n, limit) + (m, node) for t, n, m, node in self.parts]
        solid_parts = [t for t, _, m, _ in self.parts if materials[m].get("alpha", 1.0) >= 1.0]
        occluders = np.concatenate(solid_parts) if solid_parts else np.concatenate([p[0] for p in self.parts])
        points = np.concatenate([p[0].reshape(-1, 3) for p in self.parts])
        normals = np.concatenate([p[1].reshape(-1, 3) for p in self.parts])
        open_sky = occlusion(points, normals, occluders, None if self.hover else float(low[1]))
        # Открытая грань вверх на земле получает 1, полностью закрытая щель — `floor`.
        value = floor + (1.0 - floor) * np.clip(open_sky * 1.12, 0.0, 1.0) ** 0.8
        value = np.round(value * 31.0) / 31.0
        self.shade, at = [], 0
        for tris, _, material, _ in self.parts:
            count = len(tris) * 3
            part = value[at:at + count].reshape(-1, 3)
            if "emissive" in materials[material]:
                part = np.ones_like(part)
            self.shade.append(part)
            at += count
        return self

    def finish(self):
        low, high = self.bounds()
        self.anchors.setdefault("Anchor_Top", (0.0, float(high[1]) + 0.12, 0.0))
        self.anchors.setdefault("Anchor_Center", (0.0, float(low[1] + high[1]) / 2, 0.0))
        return self


def write_glb(model: Model, path: str, materials: dict) -> dict:
    """Записать модель в двоичный glTF 2.0: сетка `Body` и по сетке на узел, в каждой по
    примитиву на материал; анимации — линейные ключи смещения, поворота и масштаба узлов."""
    model.finish()
    order: list[str] = []
    for part in model.parts:
        if part[2] not in order:
            order.append(part[2])
    blob = bytearray()
    views, accessors, gltf_materials, meshes = [], [], [], []

    def push(data: bytes, target: int | None) -> int:
        while len(blob) % 4:
            blob.append(0)
        view = {"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)}
        if target is not None:
            view["target"] = target
        views.append(view)
        blob.extend(data)
        return len(views) - 1

    for material in order:
        spec = materials[material]
        # В таблице материалов цвета заданы в sRGB, glTF хранит линейные значения.
        color = [round(c ** 2.2, 5) for c in spec["color"]] + [spec.get("alpha", 1.0)]
        entry = {"name": material, "pbrMetallicRoughness": {
            "baseColorFactor": color, "metallicFactor": spec.get("metallic", 0.0),
            "roughnessFactor": spec.get("roughness", 0.6)}}
        if "emissive" in spec:
            entry["emissiveFactor"] = [round(c ** 2.2, 5) for c in spec["emissive"]]
        if spec.get("alpha", 1.0) < 1.0:
            entry["alphaMode"] = "BLEND"
        if spec.get("double_sided"):
            entry["doubleSided"] = True
        gltf_materials.append(entry)

    def mesh_for(node_name: str | None, pivot: np.ndarray):
        primitives = []
        for material in order:
            picked = [i for i, p in enumerate(model.parts) if p[2] == material and p[3] == node_name]
            chosen = [model.parts[i] for i in picked]
            if not chosen:
                continue
            positions = np.concatenate([p[0].reshape(-1, 3) for p in chosen]) - pivot
            normals = np.concatenate([p[1].reshape(-1, 3) for p in chosen])
            columns = [positions, normals]
            if model.shade is not None:
                columns.append(np.concatenate([model.shade[i].reshape(-1, 1) for i in picked]))
            packed = np.round(np.concatenate(columns, axis=1), 5).astype(np.float32)
            unique, inverse = np.unique(packed, axis=0, return_inverse=True)
            inverse = inverse.reshape(-1)
            pos = np.ascontiguousarray(unique[:, :3])
            nrm = unique[:, 3:6].astype(np.float64)
            nrm = (nrm / np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9)).astype(np.float32)
            wide = len(unique) > 65535
            indices = inverse.astype(np.uint32 if wide else np.uint16)
            base = len(accessors)
            accessors.append({"bufferView": push(pos.tobytes(), 34962), "componentType": 5126, "count": len(pos),
                              "type": "VEC3", "min": pos.min(axis=0).tolist(), "max": pos.max(axis=0).tolist()})
            accessors.append({"bufferView": push(nrm.tobytes(), 34962), "componentType": 5126, "count": len(nrm),
                              "type": "VEC3"})
            accessors.append({"bufferView": push(indices.tobytes(), 34963), "componentType": 5125 if wide else 5123,
                              "count": len(indices), "type": "SCALAR"})
            attributes = {"POSITION": base, "NORMAL": base + 1}
            if model.shade is not None:
                # Затенение — множитель цвета материала: COLOR_0, байты 0…255 как доли.
                level = np.clip(np.round(unique[:, 6].astype(np.float64) * 255.0), 0, 255).astype(np.uint8)
                rgba = np.stack([level, level, level, np.full(len(level), 255, dtype=np.uint8)], axis=1)
                accessors.append({"bufferView": push(rgba.tobytes(), 34962), "componentType": 5121, "normalized": True,
                                  "count": len(rgba), "type": "VEC4"})
                attributes["COLOR_0"] = len(accessors) - 1
            primitives.append({"attributes": attributes, "indices": base + 2, "material": order.index(material)})
        if not primitives:
            return None
        meshes.append({"name": node_name or model.name, "primitives": primitives})
        return len(meshes) - 1

    nodes, roots, index_of = [], [], {}
    body = mesh_for(None, np.zeros(3))
    if body is not None:
        nodes.append({"name": "Body", "mesh": body})
        roots.append(0)
    for name, spec in model.nodes.items():
        parent = spec["parent"]
        origin = model.nodes[parent]["pivot"] if parent else np.zeros(3)
        entry = {"name": name, "translation": [round(float(v), 5) for v in spec["pivot"] - origin]}
        mesh = mesh_for(name, spec["pivot"])
        if mesh is not None:
            entry["mesh"] = mesh
        index_of[name] = len(nodes)
        nodes.append(entry)
    for name, spec in model.nodes.items():
        if spec["parent"]:
            nodes[index_of[spec["parent"]]].setdefault("children", []).append(index_of[name])
        else:
            roots.append(index_of[name])
    for anchor, position in model.anchors.items():
        roots.append(len(nodes))
        nodes.append({"name": anchor, "translation": [round(float(v), 4) for v in position]})

    animations = []
    for name, channels in model.animations.items():
        samplers, targets = [], []
        for node, path_name, times, values in channels:
            rest = np.asarray(nodes[index_of[node]]["translation"])
            if path_name == "translation":
                out = np.array([rest + v for v in values], dtype=np.float32)
            elif path_name == "rotation":
                out = np.array([_quat(v) for v in values], dtype=np.float32)
                # Соседние ключи — по короткой дуге.
                for i in range(1, len(out)):
                    if np.dot(out[i], out[i - 1]) < 0:
                        out[i] = -out[i]
            else:
                out = np.array(values, dtype=np.float32)
            stamp = np.array(times, dtype=np.float32)
            accessors.append({"bufferView": push(stamp.tobytes(), None), "componentType": 5126, "count": len(stamp),
                              "type": "SCALAR", "min": [float(stamp.min())], "max": [float(stamp.max())]})
            accessors.append({"bufferView": push(np.round(out, 5).tobytes(), None), "componentType": 5126,
                              "count": len(out), "type": "VEC4" if path_name == "rotation" else "VEC3"})
            samplers.append({"input": len(accessors) - 2, "output": len(accessors) - 1, "interpolation": "LINEAR"})
            targets.append({"sampler": len(samplers) - 1, "target": {"node": index_of[node], "path": path_name}})
        # Суффикс `-loop` Godot при импорте превращает в зацикленность и убирает из имени.
        animations.append({"name": name + ("-loop" if name in model.loops else ""), "samplers": samplers, "channels": targets})

    while len(blob) % 4:
        blob.append(0)
    document = {
        "asset": {"version": "2.0", "generator": "forgotten-stars tools/assets"},
        "scene": 0,
        "scenes": [{"name": model.name, "nodes": roots}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": gltf_materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
    if animations:
        document["animations"] = animations
    text = json.dumps(document, separators=(",", ":"), sort_keys=True).encode("utf-8")
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(blob)
    with open(path, "wb") as handle:
        handle.write(struct.pack("<4sII", b"glTF", 2, total))
        handle.write(struct.pack("<I4s", len(text), b"JSON"))
        handle.write(text)
        handle.write(struct.pack("<I4s", len(blob), b"BIN\x00"))
        handle.write(bytes(blob))
    low, high = model.bounds()
    return {"triangles": model.triangles(), "bytes": total, "size": (high - low).round(3).tolist(),
            "materials": order, "nodes": len(model.nodes), "animations": sorted(model.animations)}
