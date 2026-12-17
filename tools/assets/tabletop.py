"""Настольные части: кубик, жетоны приказов и ресурсов, маркер цели, знак шторма.

Кубик: ребро 1, центр в начале координат, грани по `DiceTray.LAYOUT` (оси Godot):
+Y, +X, −Z — атака (меч); −Y, −X — защита (щит); +Z — боевой дух (птица). Жетоны: начало координат — центр
основания, +Y — лицо, верх рисунка смотрит в −Z, поперечник 1."""

import math
import os

import numpy as np

import motion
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


# Жетон приказа — толстая шестигранная плитка: поперечник (по углам) 1, толщина около 0,2.
ORDER_HEIGHT = 0.17


def _hexagon(m: Model, body: str, r=0.5, h=ORDER_HEIGHT):
    m.add(lathe([(0, 0.012), (r - 0.03, 0.012), (r, 0.045), (r, h - 0.035), (r - 0.035, h), (0, h)], 6, phase=30), body, smooth=0)


def _back(m: Model):
    """Общая рубашка жетона приказа: шестигранная рамка на цвете владельца. Середина
    пустая: туда клиент кладёт знак фракции."""
    m.add(ring(0.31, 0.38, 0.014, 6, phase=30), "faction_dark", smooth=0)


def _order(kind: str | None):
    m = Model("order_" + (kind or "back"))
    _hexagon(m, "faction")
    _back(m)
    top = ORDER_HEIGHT - 0.002
    m.add(ring(0.0, 0.41, 0.01, 6, phase=30), "token_face", at=(0, top, 0), smooth=0)
    m.add(ring(0.385, 0.43, 0.024, 6, 0.008, phase=30), "token_rim", at=(0, top, 0), smooth=0)
    if kind is not None:
        for poly in symbols.ORDERS[kind]():
            m.add(flat(np.asarray(poly) * 0.64, 0.035, taper=0.94), "token_inlay", at=(0, top + 0.007, 0), smooth=0)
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
    """Маркер цели: плашка с рамкой прицела, лицо в +Y, верх рисунка в −Z. Середина пустая:
    туда клиент кладёт знак фракции, чья это цель."""
    m = Model("objective")
    plate = [(-0.5, -0.36), (-0.36, -0.5), (0.36, -0.5), (0.5, -0.36), (0.5, 0.36), (0.36, 0.5), (-0.36, 0.5), (-0.5, 0.36)]
    m.add(flat(plate, 0.06), "token_face", smooth=0)
    for poly in symbols.objective_frame():
        m.add(flat(np.asarray(poly) * 0.94, 0.05, taper=0.94), "faction", at=(0, 0.06, 0), smooth=0)
    return m


# Шторм собран в размере стороны системы на карте (`SectorMap.TILE`): клиент не растягивает.
STORM_LENGTH = 12.0
STORM_HEIGHT = 3.1


def storm():
    """Шторм Разлома на границе систем: гряда вихрей вдоль оси X. Длина 12 (сторона системы),
    высота 3,4, глубина около 1,7; начало координат — середина основания. У каждого вихря
    два слоя, которые крутятся навстречу (`Vortex_<n>`, `Veil_<n>`), между вихрями бьётся
    жила света `Core`, над грядой ходят осколки `Drift_A`, `Drift_B`. Анимация одна —
    зацикленная `idle` на 4 с. Материалы свои (`storm*`), игра их не перекрашивает."""
    m = Model("storm")
    rng = np.random.default_rng(11)
    half = STORM_LENGTH / 2
    # Разрыв на земле: рваная тёмная полоса во всю длину и светлая кромка.
    top, bottom = [], []
    for i in range(13):
        x = -half + STORM_LENGTH * i / 12
        pinch = 0.25 if i in (0, 12) else 1.0
        top.append((x, (0.3 + 0.2 * rng.random()) * pinch))
        bottom.append((x, -(0.3 + 0.2 * rng.random()) * pinch))
    m.add(flat(top + bottom[::-1], 0.04), "void", smooth=0)
    count = 5
    step = STORM_LENGTH / count
    for n in range(count):
        cx = -half + step * (n + 0.5)
        height = STORM_HEIGHT * (0.78 + 0.22 * ((n * 7) % 3) / 2)
        wide = 0.52 + 0.16 * rng.random()
        turn = 1 if n % 2 == 0 else -1

        def radius(f, wide=wide):
            # Воронка: узкая у земли, шире кверху, с перехватом на трети высоты.
            return wide * (0.3 + 0.7 * f ** 1.4) * (1.0 - 0.18 * math.sin(f * math.pi * 3))

        # Внешний слой: три рукава-спирали из осколков, чем выше, тем крупнее.
        m.begin(f"Vortex_{n}", (cx, 0.0, 0.0))
        for arm in range(3):
            points = []
            for k in range(15):
                f = k / 14
                a = turn * (f * 1.5 * math.pi) + 2 * math.pi * arm / 3
                points.append((cx + radius(f) * math.cos(a), 0.06 + f * (height - 0.1), radius(f) * math.sin(a)))
            m.add(tube(points, 0.022, 4), "storm_core")
            for k in range(1, 15, 2):
                f = k / 14
                x, y, z = points[k]
                size = 0.2 + 0.36 * f
                m.add(shard(size * 0.42, size * 2.0, 3, 0.35, phase=rng.random() * 120), "storm",
                      at=(x, y - size * 0.7, z), rot=(rng.uniform(-25, 25), math.degrees(-math.atan2(z, x - cx)), turn * 28), smooth=0)
        m.end()
        motion.spin(m, f"Vortex_{n}", 1, turns=turn)
        # Внутренний слой крутится навстречу вдвое быстрее: тёмный стержень и обрывки колец.
        m.begin(f"Veil_{n}", (cx, 0.0, 0.0))
        m.add(lathe([(0.0, 0.0), (0.16, 0.3), (0.1, height * 0.45), (0.24, height * 0.8), (0.0, height * 0.97)], 5), "storm_dark",
              at=(cx, 0.02, 0), smooth=0)
        for k, f in enumerate((0.3, 0.58, 0.86)):
            m.add(torus(radius(f) * 0.72, 0.02, 14, 4, arc=150, start=rng.uniform(0, 360)), "storm_core", at=(cx, f * height, 0),
                  rot=(rng.uniform(-10, 10), 0, rng.uniform(-10, 10)))
            m.add(torus(radius(f) * 0.72, 0.022, 10, 4, arc=80, start=rng.uniform(0, 360)), "storm", at=(cx, f * height + 0.1, 0))
        m.end()
        motion.spin(m, f"Veil_{n}", 1, period=2.0, turns=-turn)
    # Жила света: ломаная молния сквозь всю гряду, пульсирует.
    m.begin("Core", (0.0, STORM_HEIGHT * 0.45, 0.0))
    vein = [(-half + 0.15 + (STORM_LENGTH - 0.3) * i / 24, STORM_HEIGHT * (0.45 + 0.2 * math.sin(i * 2.4) + 0.1 * rng.standard_normal()),
             0.12 * rng.standard_normal()) for i in range(25)]
    m.add(tube(vein, 0.03, 4), "storm_core", smooth=0)
    for i in range(3, 24, 5):
        x, y, z = vein[i]
        fork = [(x, y, z), (x + 0.3, y + 0.35 * (-1) ** i, z + 0.2), (x + 0.4, y + 0.8 * (-1) ** i, z - 0.15)]
        m.add(tube(fork, 0.02, 4), "storm_core", smooth=0)
    m.end()
    m.animate("idle", "Core", "scale", [(t, (1.0, 1.0 + v, 1.0 + v * 2)) for t, v in motion.wave(1.0, 0.22)])
    # Осколки над грядой: два роя ходят вверх-вниз в противофазе.
    for name, phase in (("Drift_A", 0.0), ("Drift_B", math.pi)):
        m.begin(name, (0.0, STORM_HEIGHT * 0.6, 0.0))
        for _ in range(9):
            size = 0.16 + 0.22 * rng.random()
            m.add(shard(size * 0.4, size * 2, 3, 0.4, phase=rng.random() * 120), "storm",
                  at=(rng.uniform(-half + 0.4, half - 0.4), rng.uniform(0.5, STORM_HEIGHT - 0.75), rng.uniform(-0.6, 0.6)),
                  rot=tuple(rng.uniform(-40, 40, 3)), smooth=0)
        m.end()
        motion.bob(m, name, 0.14, phase=phase)
        motion.sway(m, name, 0, 5.0, phase=phase)
    return m


ASSETS = {"models/dice/die": die, "models/tokens/order_back": lambda: _order(None), "models/tokens/objective": objective,
          "models/tokens/storm": storm}
for _kind in symbols.ORDERS:
    ASSETS["models/tokens/order_" + _kind] = (lambda k: lambda: _order(k))(_kind)
for _kind in symbols.ASSETS:
    ASSETS["models/tokens/asset_" + _kind] = (lambda k: lambda: _asset(k))(_kind)
