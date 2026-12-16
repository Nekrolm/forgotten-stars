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


def prism(poly, depth, taper=1.0) -> np.ndarray:
    """Пластина: многоугольник в плоскости XY (можно невыпуклый), выдавленный по Z на `depth`
    с центром на z = 0. `taper` сужает заднюю грань (+Z) к центру многоугольника."""
    p = np.asarray(poly, dtype=np.float64)
    n = len(p)
    center = p.mean(axis=0)
    back2 = center + (p - center) * taper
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


# ---------------------------------------------------------------------------------------
# Модель и запись glTF


class Model:
    """Модель: части с материалами, точки привязки, приведение к размеру."""

    def __init__(self, name: str):
        self.name = name
        self.parts: list[tuple[np.ndarray, np.ndarray, str]] = []
        self.anchors: dict[str, tuple[float, float, float]] = {}

    def add(self, tris, material: str, at=(0, 0, 0), rot=(0, 0, 0), scale=1.0, smooth=38.0, sym=False):
        """Добавить часть. `sym` добавляет ещё и зеркальную копию (X → −X)."""
        t = xf(tris, at, rot, scale)
        variants = [t, mirror(t)] if sym else [t]
        for variant in variants:
            self.parts.append((variant, vertex_normals(variant, smooth), material))
        return self

    def merge(self, other: "Model", at=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
        """Вставить другую модель целиком (нормали пересчитываются поворотом)."""
        matrix = rotation(*rot)
        for tris, normals, material in other.parts:
            self.parts.append((xf(tris, at, rot, scale), normals @ matrix.T, material))
        return self

    def bounds(self) -> tuple[np.ndarray, np.ndarray]:
        points = np.concatenate([p[0].reshape(-1, 3) for p in self.parts])
        return points.min(axis=0), points.max(axis=0)

    def _apply(self, scale: float, offset: np.ndarray):
        self.parts = [(t * scale + offset, n, m) for t, n, m in self.parts]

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
        self._apply(scale, offset)
        return self

    def triangles(self) -> int:
        return sum(len(t) for t, _, _ in self.parts)

    def finish(self):
        low, high = self.bounds()
        self.anchors.setdefault("Anchor_Top", (0.0, float(high[1]) + 0.12, 0.0))
        self.anchors.setdefault("Anchor_Center", (0.0, float(low[1] + high[1]) / 2, 0.0))
        return self


def write_glb(model: Model, path: str, materials: dict) -> dict:
    """Записать модель в двоичный glTF 2.0: одна сетка, по примитиву на материал."""
    model.finish()
    order: list[str] = []
    for _, _, material in model.parts:
        if material not in order:
            order.append(material)
    blob = bytearray()
    views, accessors, primitives, gltf_materials = [], [], [], []

    def push(data: bytes, target: int) -> int:
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), "target": target})
        blob.extend(data)
        return len(views) - 1

    for material in order:
        positions = np.concatenate([t.reshape(-1, 3) for t, _, m in model.parts if m == material])
        normals = np.concatenate([n.reshape(-1, 3) for _, n, m in model.parts if m == material])
        packed = np.round(np.concatenate([positions, normals], axis=1), 5).astype(np.float32)
        unique, inverse = np.unique(packed, axis=0, return_inverse=True)
        inverse = inverse.reshape(-1)
        pos = np.ascontiguousarray(unique[:, :3])
        nrm = unique[:, 3:].astype(np.float64)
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
        primitives.append({"attributes": {"POSITION": base, "NORMAL": base + 1}, "indices": base + 2,
                           "material": len(gltf_materials)})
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

    nodes = [{"name": "Body", "mesh": 0}]
    for anchor, position in model.anchors.items():
        nodes.append({"name": anchor, "translation": [round(float(v), 4) for v in position]})
    while len(blob) % 4:
        blob.append(0)
    document = {
        "asset": {"version": "2.0", "generator": "forgotten-stars tools/assets"},
        "scene": 0,
        "scenes": [{"name": model.name, "nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": [{"name": model.name, "primitives": primitives}],
        "materials": gltf_materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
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
            "materials": order}
