"""Детали арены боя: камни, руины, окопы, укрепления, здания фона, обломки.

Мир — разбитая войной окраина: бетон с арматурой, мешки, обгорелое железо. Имена и
размеры — как у заглушек `ArenaProps` (game/scripts/combat/arena_props.gd): начало
координат — центр основания, +Y вверх, метры арены (пехотинец 1,75 м). Протяжённые
детали (стена, окоп, мешки, руина) тянутся вдоль Z. Астероид и обломок корабля висят в
пустоте: их начало координат — в середине."""

import math

import numpy as np

from figure import fin
from kit import Model, box, cone, cyl, hull, lathe, prism, rbox, ring, rod, shard, sphere, torus, tube, xf


def boulder(rng, size, seg=7, rings=4, rough=0.28, shrink=0.6):
    """Гранёный валун: шар с вершинами, сдвинутыми по радиусу (одинаково для общих вершин)."""
    t = sphere(1.0, seg, rings)
    keys = np.round(t.reshape(-1, 3) * 1000).astype(np.int64)
    unique, inverse = np.unique(keys, axis=0, return_inverse=True)
    factor = 1.0 + rng.uniform(-rough, rough, len(unique))
    out = t.reshape(-1, 3) * factor[inverse.reshape(-1)][:, None]
    return xf(out.reshape(-1, 3, 3), scale=np.asarray(size) * shrink, rot=(rng.uniform(-20, 20), rng.uniform(0, 360), rng.uniform(-20, 20)))


def rubble(m: Model, rng, count, spread, size, material="concrete", y=0.0):
    for _ in range(count):
        s = size * rng.uniform(0.5, 1.3)
        m.add(xf(box(s, s * rng.uniform(0.5, 0.9), s * rng.uniform(0.7, 1.4), center=True), rot=tuple(rng.uniform(-35, 35, 3) * np.array([1, 5, 1]))),
              material, at=(rng.uniform(-spread[0], spread[0]), y + s * 0.2, rng.uniform(-spread[1], spread[1])), smooth=0)


def bag_row(m: Model, rng, length, layers=2, x=0.0, y=0.0, material="sandbag"):
    """Ряд мешков вдоль Z, слои вразбежку."""
    step = 0.58
    count = int(length / step)
    for layer in range(layers):
        n = count - layer
        for i in range(n):
            z = (i - (n - 1) / 2) * step
            bag = xf(rbox(0.36, 0.24, 0.6, 0.1, 1), rot=(0, rng.uniform(-9, 9), rng.uniform(-5, 5)))
            m.add(bag, material, at=(x + rng.uniform(-0.03, 0.03), y + 0.12 + layer * 0.21, z), smooth=60)


def rock_a():
    m = Model("rock_a")
    rng = np.random.default_rng(21)
    m.add(boulder(rng, (1.25, 1.0, 1.1)), "rock", at=(0.00, 0.30, 0.00), smooth=0)
    m.add(boulder(rng, (0.75, 0.6, 0.7)), "rock_dark", at=(0.60, 0.15, 0.27), smooth=0)
    m.add(boulder(rng, (0.5, 0.42, 0.55)), "rock", at=(-0.54, 0.09, -0.36), smooth=0)
    m.add(boulder(rng, (0.3, 0.22, 0.3)), "rock_dark", at=(-0.12, 0.05, 0.66), smooth=0)
    return m


def rock_b():
    m = Model("rock_b")
    rng = np.random.default_rng(8)
    m.add(boulder(rng, (1.5, 0.45, 1.2), rough=0.2), "rock", at=(0.00, 0.12, 0.00), smooth=0)
    m.add(boulder(rng, (0.9, 0.3, 0.7), rough=0.2), "rock_dark", at=(-0.66, 0.07, 0.36), smooth=0)
    m.add(boulder(rng, (0.5, 0.2, 0.45), rough=0.2), "rock", at=(0.72, 0.05, -0.36), smooth=0)
    return m


def asteroid():
    m = Model("asteroid")
    rng = np.random.default_rng(5)
    m.add(boulder(rng, (1.25, 1.0, 1.5), 9, 6, 0.3, shrink=0.8), "rock", smooth=0)
    m.add(boulder(rng, (0.6, 0.5, 0.6), 7, 4, 0.3), "rock_dark", at=(0.9, 0.5, -0.8), smooth=0)
    m.add(boulder(rng, (0.28, 0.24, 0.3)), "rock", at=(-1.6, 0.7, 0.9), smooth=0)
    m.add(boulder(rng, (0.18, 0.16, 0.2)), "rock_dark", at=(1.5, -0.8, 1.2), smooth=0)
    # Жила льда блестит на сколе.
    m.add(shard(0.22, 0.9, 4, 0.5), "plating", at=(-0.4, 0.55, 0.6), rot=(25, 0, -30), smooth=0)
    return m


def wall_ruin():
    m = Model("wall_ruin")
    rng = np.random.default_rng(13)
    # Обломок стены дома вдоль Z: рваный верх, оконный проём, пролом у земли.
    outline = [(-3.0, 0), (-3.0, 2.2), (-2.5, 2.6), (-2.2, 3.4), (-1.6, 3.2), (-1.4, 2.2), (-0.5, 2.2), (-0.5, 1.0), (0.5, 1.0),
               (0.5, 2.4), (0.9, 2.9), (1.3, 2.3), (1.7, 1.5), (2.2, 1.6), (2.5, 0.8), (3.0, 0.6), (3.0, 0)]
    m.add(fin(outline, 0.5), "concrete", smooth=0)
    m.add(fin([(-3.05, 0), (-3.05, 0.5), (3.05, 0.5), (3.05, 0)], 0.62), "concrete_dark", smooth=0)
    # Перемычка окна, перекошенная балка, арматура.
    m.add(xf(box(0.56, 0.26, 1.5, center=True), rot=(9, 0, 0)), "concrete_dark", at=(0, 2.32, 0.1), smooth=0)
    m.add(rod((0.1, 2.9, 0.9), (0.15, 0.2, 2.5), 0.09, seg=4), "rust")
    for z, h, lean in ((-2.3, 0.7, 12), (-1.5, 0.5, -18), (1.0, 0.6, 20), (0.6, 0.45, -10), (2.4, 0.5, 15)):
        top = dict(outline)
        y0 = max(y for zz, y in outline if abs(zz - z) < 0.45) if any(abs(zz - z) < 0.45 for zz, _ in outline) else 1.5
        m.add(rod((0.08, y0 - 0.1, z), (0.08 + 0.1, y0 + h, z + math.sin(math.radians(lean)) * h), 0.025, seg=4), "rust")
    # Угол дома: короткий отрезок поперечной стены и плита перекрытия.
    m.add(xf(fin([(-1.5, 0), (-1.5, 2.6), (-1.0, 3.0), (-0.6, 1.9), (0.1, 1.4), (0.3, 0)], 0.45), rot=(0, 90, 0)), "concrete", at=(-1.0, 0, -2.78), smooth=0)
    m.add(xf(box(1.5, 0.18, 1.8, center=True), rot=(0, 0, -24)), "concrete_dark", at=(-0.85, 1.75, -1.8), smooth=0)
    rubble(m, rng, 12, (1.3, 2.9), 0.42)
    rubble(m, rng, 5, (0.9, 2.5), 0.3, "concrete_dark")
    return m


def sandbags():
    m = Model("sandbags")
    rng = np.random.default_rng(2)
    bag_row(m, rng, 3.0, 2)
    for z in (-0.3, 0.5):
        m.add(xf(rbox(0.36, 0.24, 0.6, 0.1, 1), rot=(0, 12, 0)), "sandbag", at=(0.02, 0.54, z), smooth=60)
    # Ящик и колья с проволокой у края.
    m.add(box(0.5, 0.34, 0.7), "timber", at=(0.46, 0, -0.9), rot=(0, 14, 0), smooth=0)
    for z in (-1.45, 1.45):
        m.add(rod((-0.05, 0, z), (0.0, 1.0, z * 1.02), 0.04, seg=4), "timber")
    m.add(tube([(-0.02, 0.9, -1.47), (0.05, 0.74, -0.5), (-0.05, 0.8, 0.5), (0.0, 0.9, 1.47)], 0.012, 4), "steel")
    return m


def trench_straight():
    m = Model("trench_straight")
    rng = np.random.default_rng(6)
    # Дно с настилом, земляные валы по сторонам, мешки на гребне, стойки обшивки.
    m.add(box(1.25, 0.04, 6.0), "mud")
    for i in range(9):
        z = -2.7 + i * 0.68
        m.add(xf(box(1.05, 0.05, 0.26, center=True), rot=(0, rng.uniform(-6, 6), 0)), "timber", at=(0, 0.07, z), smooth=0)
    berm = [(-0.75, 0), (0.75, 0), (0.3, 0.42), (-0.2, 0.42)]
    for sign in (-1, 1):
        poly = [(sign * x, y) for x, y in berm]
        m.add(xf(prism(poly, 6.0)), "rock_dark", at=(sign * 1.1, 0, 0), smooth=0)
        bag_row(m, rng, 6.0, 2, x=sign * 0.95, y=0.4)
        for z in (-2.6, -0.9, 0.9, 2.6):
            m.add(rod((sign * 0.62, 0, z), (sign * 0.66, 0.85, z), 0.05, seg=4), "timber")
        m.add(box(0.05, 0.36, 5.6), "timber", at=(sign * 0.69, 0.08, 0), smooth=0)
    m.add(box(0.34, 0.3, 0.5), "plating", at=(0.3, 0.08, 1.6), rot=(0, 20, 0), smooth=0)
    return m


def _merlons(m: Model, material, y, z_values, width, depth=0.52, height=0.55):
    for z in z_values:
        m.add(box(width, height, depth, top=(0.86, 0.86)), material, at=(0, y, z), smooth=0)


def wall_segment():
    m = Model("wall_segment")
    # Отрезок стены 4 м вдоль Z, одинаковый с обеих сторон: цоколь с откосом, толща, зубцы.
    m.add(box(1.5, 0.7, 4.0, top=(0.76, 1.0)), "concrete_dark", smooth=0)
    m.add(box(1.0, 1.75, 4.0), "concrete", at=(0, 0.7, 0), smooth=0)
    m.add(box(1.3, 0.2, 4.0), "concrete_dark", at=(0, 2.25, 0), smooth=0)
    _merlons(m, "concrete", 2.45, (-1.5, -0.5, 0.5, 1.5), 1.3)
    # Пояс и вымпел цвета владельца, бойницы, контрфорсы по торцам.
    m.add(box(1.06, 0.26, 4.02), "faction", at=(0, 1.72, 0), smooth=0)
    for sign in (-1, 1):
        for z in (-1.0, 1.0):
            m.add(box(0.04, 0.6, 0.14), "void", at=(sign * 0.5, 0.95, z), smooth=0)
        m.add(xf(prism([(-0.36, 0), (0.36, 0), (0.3, -0.85), (0, -1.1), (-0.3, -0.85)], 0.04), rot=(0, 90, 0)), "faction", at=(sign * 0.53, 1.72, 0), smooth=0)
        for z in (-1.9, 1.9):
            m.add(box(0.34, 2.0, 0.2, top=(0.3, 1.0), shift=(-sign * 0.1, 0)), "concrete_dark", at=(sign * 0.62, 0, z), smooth=0)
    return m


def _flag(m: Model, base, height, size, name="Flag"):
    """Мачта и полотнище отдельным узлом `Flag` (ось — мачта), чтобы игра могла его качать."""
    x, y, z = base
    m.add(rod((x, y, z), (x, y + height, z), 0.05, 0.03, 6), "steel")
    m.add(sphere(0.08, 6, 3), "steel", at=(x, y + height, z))
    with m.node(name, (x, y + height - size * 0.45, z)):
        cloth = [(0, 0.4), (1.1, 0.3), (0.85, 0.0), (1.1, -0.3), (0, -0.4)]
        m.add(xf(fin([(a * size, b * size) for a, b in cloth], 0.04), at=(x, y + height - size * 0.45, z)), "faction", smooth=0)
    m.animate("idle", name, "rotation", [(0, (0, -10, 0)), (1.2, (0, 12, 0)), (2.4, (0, -10, 0))])


def tower():
    m = Model("tower")
    # Восьмигранная башня: цоколь, ствол, выносная площадка с зубцами, мачта с флагом.
    m.add(lathe([(1.55, 0), (1.3, 0.8), (1.12, 4.2)], 8, phase=22.5), "concrete", smooth=0)
    m.add(lathe([(1.12, 3.9), (1.42, 4.3), (1.42, 4.8), (1.2, 4.8), (1.2, 4.55), (0, 4.55)], 8, phase=22.5), "concrete_dark", smooth=0)
    for i in range(8):
        a = math.radians(i * 45)
        m.add(box(0.5, 0.45, 0.22, top=(0.85, 0.85)), "concrete", at=(1.31 * math.sin(a), 4.8, 1.31 * math.cos(a)), rot=(0, i * 45, 0), smooth=0)
    m.add(lathe([(1.2, 1.6), (1.19, 1.6), (1.16, 1.95), (1.22, 1.95)], 8, phase=22.5), "faction", smooth=0)
    # Светящиеся бойницы по четырём сторонам и дверь.
    for i in range(4):
        a = math.radians(i * 90)
        m.add(box(0.26, 0.7, 0.08), "glow", at=(1.19 * math.sin(a), 2.8, 1.19 * math.cos(a)), rot=(0, i * 90, 0), smooth=0)
        m.add(box(0.4, 0.86, 0.06), "concrete_dark", at=(1.18 * math.sin(a), 2.72, 1.18 * math.cos(a)), rot=(0, i * 90, 0), smooth=0)
    m.add(box(0.7, 1.3, 0.1), "void", at=(0, 0, 1.44), smooth=0)
    m.add(cone(0.5, 0.5, 8), "roof", at=(0, 4.55, 0), smooth=0)
    _flag(m, (0, 4.9, 0), 2.0, 1.0)
    return m


def keep():
    m = Model("keep")
    m.add(box(4.2, 0.8, 4.2, top=(0.88, 0.88)), "concrete_dark", smooth=0)
    m.add(box(3.6, 3.0, 3.6), "concrete", at=(0, 0.6, 0), smooth=0)
    m.add(box(3.9, 0.3, 3.9), "concrete_dark", at=(0, 3.6, 0), smooth=0)
    m.add(box(2.4, 2.0, 2.4, top=(0.92, 0.92)), "concrete", at=(0, 3.9, 0), smooth=0)
    m.add(box(2.6, 0.25, 2.6), "concrete_dark", at=(0, 5.9, 0), smooth=0)
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.add(lathe([(0.62, 0), (0.55, 4.6), (0.7, 4.8), (0.7, 5.2), (0, 5.2)], 8, phase=22.5), "concrete", at=(sx * 1.85, 0, sz * 1.85), smooth=0)
            m.add(cone(0.6, 0.7, 8, phase=22.5), "roof", at=(sx * 1.85, 5.2, sz * 1.85), smooth=0)
            m.add(box(0.5, 0.4, 0.5, top=(0.85, 0.85)), "concrete", at=(sx * 1.05, 6.15, sz * 1.05), smooth=0)
    m.add(box(3.66, 0.4, 3.66), "faction", at=(0, 2.8, 0), smooth=0)
    for i in range(4):
        a = math.radians(i * 90)
        m.add(box(0.5, 0.9, 0.08), "glow", at=(1.16 * math.sin(a), 4.5, 1.16 * math.cos(a)), rot=(0, i * 90, 0), smooth=0)
    m.add(box(1.0, 1.7, 0.12), "void", at=(0, 0, 1.82), smooth=0)
    m.add(sphere(0.42, 10, 5), "glow", at=(0, 6.5, 0))
    m.add(cyl(0.3, 0.2, 8), "steel", at=(0, 6.15, 0))
    _flag(m, (0, 6.8, 0), 1.9, 1.3)
    return m


def bunker():
    m = Model("bunker")
    rng = np.random.default_rng(3)
    # Приземистый дот: скошенные стены, тяжёлая плита крыши, амбразура в +Z.
    m.add(box(3.4, 1.2, 2.6, top=(0.86, 0.84)), "concrete", smooth=0)
    m.add(box(3.3, 0.32, 2.5, top=(0.94, 0.92)), "concrete_dark", at=(0, 1.2, 0), smooth=0)
    m.add(box(2.0, 0.26, 0.2), "void", at=(0, 0.72, 1.12), smooth=0)
    m.add(box(2.3, 0.12, 0.4), "concrete_dark", at=(0, 1.0, 1.1), smooth=0)
    m.add(box(0.12, 0.9, 0.7), "void", at=(-1.52, 0, -0.3), smooth=0)
    m.add(cyl(0.22, 0.3, 8), "plating", at=(0.9, 1.5, -0.5))
    m.add(rod((-1.1, 1.5, -0.7), (-1.15, 3.1, -0.75), 0.025, seg=4), "steel")
    m.add(xf(box(0.9, 0.06, 0.5, center=True), rot=(0, 0, 0)), "rust", at=(-0.4, 1.56, 0.3), smooth=0)
    for x in (-1.5, 1.5):
        for k in range(3):
            m.add(xf(rbox(0.36, 0.24, 0.6, 0.1, 1), rot=(0, 90 + rng.uniform(-12, 12), 0)), "sandbag", at=(x + rng.uniform(-0.1, 0.1), 0.12 + 0.2 * (k % 2), 1.5 + 0.12 * k - 0.3 * (k % 2)), smooth=60)
    # Скол на углу с арматурой.
    m.add(xf(box(0.5, 0.4, 0.5, center=True), rot=(20, 30, 15)), "concrete_dark", at=(1.45, 1.3, -1.05), smooth=0)
    m.add(rod((1.4, 1.2, -1.0), (1.75, 1.75, -1.2), 0.02, seg=4), "rust")
    return m


def city_block():
    m = Model("city_block")
    rng = np.random.default_rng(31)
    towers = [(-4.2, 0.8, 3.2, 9.0, False), (-0.6, -1.2, 3.4, 15.5, True), (3.4, 0.6, 2.8, 11.0, False), (1.0, 2.4, 2.4, 6.0, False),
              (-2.6, -2.6, 2.6, 7.5, True)]
    for x, z, w, h, broken in towers:
        body = "concrete_dark" if broken else "concrete"
        m.add(box(w, h, w), body, at=(x, 0, z), smooth=0)
        m.add(box(w + 0.3, 0.5, w + 0.3), "concrete_dark", at=(x, 0, z), smooth=0)
        levels = int(h / 1.7)
        for level in range(1, levels):
            y = level * 1.7
            # Часть этажей без света: город под обстрелом.
            lit = rng.random() < 0.6
            m.add(box(w * 0.82, 0.34, w + 0.05), "lit_windows" if lit else "void", at=(x, y, z), smooth=0)
            m.add(box(w + 0.05, 0.34, w * 0.82), "lit_windows" if lit and rng.random() < 0.7 else "void", at=(x, y, z), smooth=0)
        if broken:
            # Срезанная вершина: косой обломок, торчащие балки.
            m.add(box(w, 1.6, w, top=(0.35, 0.6), shift=(w * 0.3, -w * 0.2)), body, at=(x, h, z), smooth=0)
            for k in range(3):
                m.add(rod((x - w * 0.3 + k * 0.4, h, z + w * 0.2), (x - w * 0.4 + k * 0.5, h + 1.2 + 0.5 * k, z + w * 0.3), 0.06, seg=4), "rust")
        else:
            m.add(box(w * 0.6, 0.7, w * 0.6), "concrete_dark", at=(x, h, z), smooth=0)
            m.add(rod((x + 0.3, h + 0.7, z), (x + 0.3, h + 3.2, z), 0.05, 0.02, 4), "steel")
            m.add(cyl(0.45, 0.8, 8), "plating", at=(x - w * 0.2, h + 0.7, z - w * 0.1))
    # Переход между башнями, вывеска цвета владельца, уличная стена.
    m.add(box(3.0, 0.5, 0.7), "plating", at=(1.5, 6.4, -0.3), smooth=0)
    m.add(box(0.12, 2.6, 1.3), "faction", at=(-2.55, 9.5, 0.8), smooth=0)
    m.add(box(0.12, 1.6, 1.0), "faction", at=(4.82, 6.5, 0.6), smooth=0)
    m.add(box(10.5, 0.9, 0.3), "concrete_dark", at=(-0.4, 0, 4.2), smooth=0)
    return m


def chimney_stack(m: Model, at, h=9.0, r=0.8):
    x, y, z = at
    m.add(lathe([(r * 1.15, 0), (r * 1.15, 0.5), (r, 0.6), (r * 0.76, h - 0.4), (r * 0.86, h - 0.3), (r * 0.86, h), (r * 0.6, h), (r * 0.6, h - 0.5), (0, h - 0.5)], 10), "concrete_dark", at=(x, y, z), smooth=25)
    for t in (0.35, 0.62, 0.86):
        rr = r - (r * 0.24) * t + 0.03
        m.add(lathe([(rr, 0), (rr + 0.03, 0.02), (rr + 0.03, 0.18), (rr, 0.2)], 10), "rust", at=(x, y + h * t, z), smooth=25)
    m.add(cyl(r * 0.6, 0.06, 10), "ember", at=(x, y + h - 0.5, z))


def chimney():
    m = Model("chimney")
    chimney_stack(m, (0, 0, 0))
    # Скобы-ступени и площадка.
    for i in range(14):
        y = 0.8 + i * 0.55
        r = 0.8 - 0.21 * (y / 9.0) + 0.02
        m.add(box(0.3, 0.04, 0.12), "steel", at=(0, y, r), smooth=0)
    m.add(ring(0.72, 1.05, 0.06, 10), "plating", at=(0, 6.2, 0))
    return m


def factory_hall():
    m = Model("factory_hall")
    # Три цеха с пилообразной крышей, ворота, полоса окон, трубопровод, две трубы.
    saw = [(-2.0, 0), (2.0, 0), (2.0, 3.5), (1.6, 4.9), (-2.0, 3.5)]
    for i, x in enumerate((-4.2, 0.0, 4.2)):
        z = (-0.4, 0.3, -0.2)[i]
        m.add(prism(saw, 6.0), "plating" if i != 1 else "concrete_dark", at=(x, 0, z), smooth=0)
        m.add(xf(box(0.5, 0.06, 6.1, center=True), rot=(0, 0, 74)), "lit_windows", at=(x + 1.83, 4.2, z), smooth=0)
        m.add(xf(box(4.0, 0.08, 6.2, center=True), rot=(0, 0, 21.3)), "roof", at=(x - 0.2, 4.24, z), smooth=0)
        m.add(box(1.8, 2.4, 0.1), "void", at=(x, 0, z + 3.0), smooth=0)
        m.add(box(2.0, 0.2, 0.16), "rust", at=(x, 2.4, z + 3.0), smooth=0)
        m.add(box(3.4, 0.3, 0.06), "lit_windows", at=(x, 2.9, z + 3.01), smooth=0)
    m.add(box(13.0, 0.5, 6.6), "concrete_dark", at=(0, 0, 0), smooth=0)
    chimney_stack(m, (-2.0, 0, -2.6), 10.0, 0.7)
    chimney_stack(m, (3.0, 0, -2.6), 8.5, 0.62)
    m.add(tube([(-6.2, 1.2, 3.3), (-6.6, 1.2, 3.3), (-6.6, 3.0, 3.3), (-6.6, 3.0, -1.5), (-6.2, 3.0, -1.5)], 0.18, 6), "rust")
    m.add(cyl(0.9, 2.6, 10), "rust", at=(7.0, 0, 1.5))
    m.add(lathe([(0.9, 0), (0.5, 0.4), (0, 0.5)], 10), "plating", at=(7.0, 2.6, 1.5))
    m.add(box(0.1, 1.4, 2.4), "faction", at=(-6.25, 1.6, -0.2), smooth=0)
    return m


def wreck_ground():
    m = Model("wreck_ground")
    rng = np.random.default_rng(17)
    # Сгоревший остов машины: накренившийся корпус, сорванные плиты, рёбра каркаса.
    body = xf(box(1.7, 0.8, 2.8, top=(0.8, 0.86), center=True), rot=(6, 14, -11))
    m.add(body, "scorch", at=(0, 0.52, 0), smooth=0)
    m.add(xf(box(1.0, 0.45, 1.1, top=(0.7, 0.7), center=True), rot=(4, 30, -16)), "rust", at=(0.1, 1.05, 0.3), smooth=0)
    m.add(rod((0.2, 1.1, 0.0), (1.2, 1.5, -1.5), 0.07, 0.05, 6), "scorch")
    for z in (-1.0, -0.3, 0.4, 1.1):
        m.add(xf(cyl(0.3, 0.2, 8), rot=(0, 0, 90)), "rubber", at=(-0.72, 0.28, z), rot=(0, 14, 0))
    m.add(xf(cyl(0.3, 0.2, 8), rot=(0, 0, 72)), "rubber", at=(1.5, 0.12, 0.9))
    for i in range(4):
        z = -1.0 + i * 0.6
        m.add(tube([(0.5, 0.2, z), (1.0, 0.75, z + 0.1), (0.7, 1.15, z + 0.05)], 0.035, 4), "rust")
    for _ in range(6):
        s = rng.uniform(0.4, 0.9)
        m.add(xf(box(s, 0.05, s * rng.uniform(0.5, 1.0), center=True), rot=(rng.uniform(-25, 25), rng.uniform(0, 180), rng.uniform(-30, 30))),
              "rust" if rng.random() < 0.5 else "plating", at=(rng.uniform(-1.6, 1.6), rng.uniform(0.06, 0.25), rng.uniform(-1.6, 1.6)), smooth=0)
    m.add(sphere(0.16, 6, 3), "ember", at=(0.25, 0.75, -0.35))
    return m


def debris_ship():
    m = Model("debris_ship")
    rng = np.random.default_rng(23)
    # Кусок обшивки корабля со шпангоутами, вырванный по неровному краю.
    for i in range(5):
        a0 = -50 + i * 22
        pts = [(1.4 * math.cos(math.radians(a)), 1.4 * math.sin(math.radians(a)) - 0.9, 0) for a in (a0, a0 + 20)]
        length = rng.uniform(1.4, 2.6)
        z0 = rng.uniform(-1.3, -0.9)
        quad = [(pts[0][0], pts[0][1]), (pts[1][0], pts[1][1])]
        m.add(tube([(quad[0][0], quad[0][1], z0), (quad[0][0], quad[0][1], z0 + length)], 0.03, 4), "rust")
        m.add(xf(box(0.52, 0.06, length, center=True), rot=(0, 0, a0 + 10 + 90)), "plating" if i % 2 else "scorch",
              at=((pts[0][0] + pts[1][0]) / 2, (pts[0][1] + pts[1][1]) / 2, z0 + length / 2), smooth=0)
    for z in (-0.8, 0.0, 0.8):
        ribs = [(1.32 * math.cos(math.radians(a)), 1.32 * math.sin(math.radians(a)) - 0.9, z) for a in range(-50, 61, 22)]
        m.add(tube(ribs, 0.06, 4), "rust")
    m.add(rod((0.2, 0.3, -0.6), (-0.9, 1.0, 0.9), 0.05, seg=4), "plating")
    m.add(rod((1.0, -0.2, 0.2), (1.7, 0.9, 1.3), 0.04, seg=4), "rust")
    for _ in range(7):
        s = rng.uniform(0.15, 0.45)
        m.add(xf(box(s, 0.04, s * 1.4, center=True), rot=tuple(rng.uniform(0, 180, 3))), "plating" if rng.random() < 0.5 else "rust",
              at=tuple(rng.uniform(-1.5, 1.5, 3) * np.array([1, 0.7, 1]) + np.array([-0.4, 0.3, 0])), smooth=0)
    m.add(sphere(0.1, 6, 3), "ember", at=(0.9, -0.2, -0.3))
    return m


ASSETS = {"models/arena/" + f.__name__: f for f in (
    rock_a, rock_b, wall_ruin, trench_straight, sandbags, wall_segment, tower, keep, bunker, city_block, factory_hall,
    chimney, wreck_ground, debris_ship, asteroid)}
