"""Настольные части: кубик, жетоны приказов и ресурсов, маркер цели, знак шторма.

Кубик: ребро 1, центр в начале координат, грани по `DiceTray.LAYOUT` (оси Godot):
+Y, +X, −Z — атака (меч); −Y, −X — защита (щит); +Z — боевой дух (птица). Жетоны: начало координат — центр
основания, +Y — лицо, верх рисунка смотрит в −Z, поперечник 1."""

import math
import os

import numpy as np

import symbols
from kit import Model, cyl, flat, inflate, lathe, poly_circle, prism, rbox, ring, shard, torus, tube, xf

# Грань: направление наружу, верх знака, значок. Верх выбран так, чтобы знак стоял прямо
# (верхом от зрителя, в −Z), когда лоток кладёт кубик этой гранью вверх кратчайшим
# поворотом, как `DiceTray.face_rotation`.
DIE_FACES = [
    ((0, 1, 0), (0, 0, -1), "offence"),
    ((1, 0, 0), (0, 0, -1), "offence"),
    ((0, 0, -1), (0, -1, 0), "offence"),
    ((0, -1, 0), (0, 0, 1), "defence"),
    ((-1, 0, 0), (0, 0, -1), "defence"),
    ((0, 0, 1), (0, 1, 0), "morale"),
]


def _on_face(tris: np.ndarray, normal, up) -> np.ndarray:
    """Пластину из плоскости XY (лицо в +Z, верх в +Y) положить на грань куба."""
    normal, up = np.asarray(normal, dtype=np.float64), np.asarray(up, dtype=np.float64)
    basis = np.array([np.cross(up, normal), up, normal])
    return (tris + np.array([0.0, 0.0, 0.5])) @ basis


def die():
    m = Model("die")
    m.add(rbox(1.0, 1.0, 1.0, 0.13, 3), "die_body", smooth=50)
    for normal, up, face in DIE_FACES:
        for poly in symbols.FACES[face]():
            p = np.asarray(poly) * 0.8
            # Тёмная канавка вокруг вставки и сама вставка, чуть выступающая над гранью.
            # Канавка и фаска — равной ширины по контуру: у меча и перьев нет общего центра.
            m.add(_on_face(prism(inflate(p, 0.028), 0.012), normal, up), "die_groove", smooth=0)
            m.add(_on_face(prism(p, 0.04, inset=0.01), normal, up), "die_" + face, smooth=0)
    # Ребро по умолчанию 1; `DIE_EDGE` — для проверки в сборке игры, которая кубик не масштабирует.
    edge = float(os.environ.get("DIE_EDGE", "1.0"))
    m.parts = [(t * edge, n, mat, node) for t, n, mat, node in m.parts]
    m.anchors["Anchor_Scale"] = (0.0, edge, 0.0)
    return m


def _disc(m: Model, body: str, sides=40, r=0.5, h=0.12):
    m.add(lathe([(0, 0.012), (r - 0.035, 0.012), (r, 0.045), (r, h - 0.03), (r - 0.03, h), (0, h)], sides), body, smooth=30)


def _back(m: Model):
    """Общая рубашка жетона приказа: кольцо и ромб на цвете владельца."""
    m.add(ring(0.3, 0.38, 0.014, 32), "faction_dark")
    m.add(flat([(0, 0.2), (0.13, 0), (0, -0.2), (-0.13, 0)], 0.014), "faction_dark")


def _order(kind: str | None):
    m = Model("order_" + (kind or "back"))
    _disc(m, "faction")
    _back(m)
    m.add(ring(0.0, 0.42, 0.01, 36), "token_face", at=(0, 0.118, 0))
    m.add(ring(0.4, 0.44, 0.022, 36, 0.008), "token_rim", at=(0, 0.118, 0))
    if kind is not None:
        for poly in symbols.ORDERS[kind]():
            m.add(flat(np.asarray(poly) * 0.72, 0.03, taper=0.94), "token_inlay", at=(0, 0.125, 0), smooth=0)
    else:
        # Рубашкой вверх: перевернуть вокруг оси Z.
        m.parts = [(xf(t, rot=(0, 0, 180)), n @ np.diag([-1.0, -1.0, 1.0]), mat, node) for t, n, mat, node in m.parts]
    return m.fit(ground=True)


def _asset(kind: str):
    m = Model("asset_" + kind)
    # Шестигранная плитка: ресурс не принадлежит фракции, тело нейтральное.
    m.add(lathe([(0, 0), (0.47, 0), (0.5, 0.03), (0.5, 0.08), (0.46, 0.11), (0, 0.11)], 6, phase=30), "token_rim", smooth=0)
    m.add(lathe([(0, 0), (0.41, 0), (0.41, 0.012), (0, 0.012)], 6, phase=30), "token_face", at=(0, 0.108, 0), smooth=0)
    for poly in symbols.ASSETS[kind]():
        m.add(flat(np.asarray(poly) * 0.66, 0.03, taper=0.94), "asset_" + kind, at=(0, 0.118, 0), smooth=0)
    return m


def objective():
    m = Model("objective")
    # Клин вершиной к зрителю (в +Z) на тёмной подложке, в середине свет.
    wedge = [(-0.5, 0.42), (0.5, 0.42), (0.0, -0.52)]
    m.add(flat(wedge, 0.05), "token_face")
    m.add(flat(np.asarray(wedge) * 0.9, 0.1, taper=0.9), "faction", at=(0, 0.05, 0), smooth=0)
    for poly in symbols.objective():
        m.add(flat(np.asarray(poly) * 0.6 + np.array([0, 0.02]), 0.03, taper=0.92), "faction_light", at=(0, 0.15, 0), smooth=0)
    m.add(xf(shard(0.07, 0.16, 4, 0.5), at=(0, 0.14, -0.2)), "glow")
    return m


def storm():
    """Шторм Разлома на границе систем: гряда рваных осколков вдоль оси X, длина 1."""
    m = Model("storm")
    rng = np.random.default_rng(11)
    m.add(flat([(-0.5, 0.05), (-0.2, 0.09), (0.1, 0.04), (0.5, 0.07), (0.5, -0.06), (0.15, -0.09), (-0.2, -0.04), (-0.5, -0.07)], 0.02), "void")
    for i in range(9):
        x = -0.44 + i * 0.11
        h = 0.22 + 0.3 * rng.random()
        m.add(shard(0.05 + 0.03 * rng.random(), h, 3, 0.3, phase=rng.random() * 120), "storm",
              at=(x + 0.02 * rng.standard_normal(), 0.01, 0.03 * rng.standard_normal()), rot=(rng.uniform(-14, 14), 0, rng.uniform(-22, 22)), smooth=0)
    pts = [(-0.48 + 0.12 * i, 0.16 + 0.1 * ((i * 7) % 3) + 0.05 * (i % 2), 0.03 * ((i * 5) % 3 - 1)) for i in range(9)]
    m.add(tube(pts, 0.012, 4), "glow")
    return m


ASSETS = {"models/dice/die": die, "models/tokens/order_back": lambda: _order(None), "models/tokens/objective": objective,
          "models/tokens/storm": storm}
for _kind in symbols.ORDERS:
    ASSETS["models/tokens/order_" + _kind] = (lambda k: lambda: _order(k))(_kind)
for _kind in symbols.ASSETS:
    ASSETS["models/tokens/asset_" + _kind] = (lambda k: lambda: _asset(k))(_kind)
