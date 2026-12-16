"""Эмблемы фракций для заставки боя: толстый рельеф лицом к +Z, высота около 2,3.

Знаки продолжают метки интерфейса (`FactionMark`): щит Стражей, кольцо Хора, осколок Ашар,
шестерня кланов — и развивают их: фонарь в стрельчатой арке на щите; маска-резонатор
в кольце с расходящимися дугами звука; расколотый осколок со швом света; шестерня с
заплатой, сквозь которую продето звено цепи. Все знаки свои, см. docs/ip-guidelines.md."""

import math

import numpy as np

import symbols
from kit import Model, arc_points, box, cyl, lathe, poly_circle, prism, ring, rod, shard, sphere, torus, tube, xf


def plate(poly, z0, depth, taper=1.0):
    """Пластина по контуру в плоскости XY: задняя грань на z0, толщина depth, скос к зрителю."""
    return xf(prism(np.asarray(poly, dtype=float), depth, taper), at=(0, 0, z0 + depth / 2))


def frame(poly, z, r):
    """Рамка по контуру: брус квадратного сечения."""
    pts = [(x, y, z) for x, y in poly]
    return tube(pts, r, 4, closed=True)


def lancet(width, height, point=0.5, n=6):
    w = width / 2
    straight = height * (1 - point)
    side = [(w * math.cos(t), straight + height * point * math.sin(t)) for t in np.linspace(0, math.pi / 2, n)][1:-1]
    return [(-w, 0), (w, 0), (w, straight)] + side + [(0, height)] + [(-x, y) for x, y in reversed(side)] + [(-w, straight)]


def wardens():
    m = Model("emblem_wardens")
    shield = [(-0.92, 1.0), (-0.36, 1.0), (0.0, 1.2), (0.36, 1.0), (0.92, 1.0), (0.92, 0.05), (0.62, -0.62), (0.0, -1.2),
              (-0.62, -0.62), (-0.92, 0.05)]
    m.add(plate(shield, 0.0, 0.16), "emblem_metal", smooth=0)
    m.add(plate(np.asarray(shield) * 0.9, 0.16, 0.1, taper=0.96), "faction", smooth=0)
    # Стрельчатая ниша с рамой.
    niche = np.asarray(lancet(0.94, 1.62, 0.55)) + np.array([0, -0.78])
    m.add(plate(niche, 0.26, 0.03), "emblem_dark", smooth=0)
    m.add(frame(niche, 0.3, 0.045), "emblem_metal", smooth=0)
    m.add(plate([(-0.6, -0.86), (0.6, -0.86), (0.52, -0.74), (-0.52, -0.74)], 0.26, 0.12), "emblem_metal", smooth=0)
    # Фонарь: основание, светящийся корпус за прутьями, колпак, кольцо подвеса.
    m.add(plate([(-0.26, -0.56), (0.26, -0.56), (0.2, -0.44), (-0.2, -0.44)], 0.29, 0.14), "emblem_metal", smooth=0)
    m.add(plate([(-0.18, -0.44), (0.18, -0.44), (0.22, 0.12), (-0.22, 0.12)], 0.29, 0.1), "glow", smooth=0)
    for x in (-0.2, 0.0, 0.2):
        m.add(rod((x * 0.92, -0.44, 0.41), (x * 1.08, 0.12, 0.41), 0.022, seg=4), "emblem_metal")
    m.add(plate([(-0.32, 0.12), (0.32, 0.12), (0.1, 0.36), (-0.1, 0.36)], 0.29, 0.15, taper=0.9), "emblem_metal", smooth=0)
    m.add(xf(torus(0.09, 0.03, 12, 4, plane="xy"), at=(0, 0.46, 0.36)), "emblem_metal")
    # Лучи света по сторонам фонаря, внутри ниши.
    for sign in (-1, 1):
        for k, (angle, length) in enumerate(((32, 0.24), (0, 0.2), (-32, 0.24))):
            a = math.radians(angle)
            p0 = np.array([sign * 0.29, -0.16, 0.3])
            m.add(rod(p0, p0 + np.array([sign * length * math.cos(a), length * math.sin(a), 0]), (0.04, 0.02), (0.012, 0.012), 4), "glow")
    # Шпиль над аркой и заклёпки по плечам щита.
    m.add(plate([(-0.07, 0.86), (0.07, 0.86), (0.0, 1.32)], 0.26, 0.1, taper=0.7), "emblem_metal", smooth=0)
    for x, y in ((-0.72, 0.8), (0.72, 0.8), (-0.72, 0.1), (0.72, 0.1), (0.0, -0.98)):
        m.add(sphere(0.055, 8, 4), "emblem_metal", at=(x, y, 0.27))
    for sign in (-1, 1):
        m.add(plate([(sign * 0.56, 0.7), (sign * 0.78, 0.7), (sign * 0.78, -0.1), (sign * 0.6, -0.45)], 0.26, 0.04), "faction_light", smooth=0)
    return m


def choir():
    m = Model("emblem_choir")
    face = (90, 0, 0)
    # Кольцо хора: широкий обод цвета фракции между двумя золотыми кромками.
    m.add(xf(ring(0.86, 1.1, 0.24, 40, 0.05), rot=face), "faction")
    m.add(xf(torus(1.1, 0.05, 40, 6, plane="xy"), at=(0, 0, 0.12)), "emblem_metal")
    m.add(xf(torus(0.86, 0.04, 40, 6, plane="xy"), at=(0, 0, 0.14)), "emblem_metal")
    m.add(xf(ring(0.0, 0.88, 0.06, 40), rot=face), "emblem_dark")
    # Дуги звука расходятся от маски в стороны.
    for sign in (-1, 1):
        for radius, span in ((0.5, 34), (0.66, 27)):
            centre = 0 if sign > 0 else 180
            m.add(xf(torus(radius, 0.032, 12, 4, arc=span * 2, start=centre - span, plane="xy"), at=(0, -0.05, 0.12)), "glow")
    # Маска-резонатор: вытянутый щиток без глаз, круглый раструб со светом внутри.
    mask = [(0.0, 0.62), (0.26, 0.5), (0.34, 0.1), (0.24, -0.42), (0.0, -0.72), (-0.24, -0.42), (-0.34, 0.1), (-0.26, 0.5)]
    m.add(plate(mask, 0.06, 0.16, taper=0.82), "emblem_metal", smooth=0)
    m.add(xf(lathe([(0.2, 0.0), (0.2, 0.06), (0.15, 0.06), (0.06, -0.02), (0.0, -0.02)], 16), rot=face), "emblem_dark", at=(0, 0.08, 0.2))
    m.add(xf(torus(0.2, 0.03, 16, 5, plane="xy"), at=(0, 0.08, 0.26)), "faction_light")
    m.add(sphere(0.085, 10, 5), "glow", at=(0, 0.08, 0.21))
    m.add(plate([(-0.03, -0.2), (0.03, -0.2), (0.02, -0.58), (-0.02, -0.58)], 0.2, 0.03), "emblem_dark", smooth=0)
    # Три зубца камертона над маской выходят за кольцо.
    for x, top in ((-0.2, 1.22), (0.0, 1.42), (0.2, 1.22)):
        m.add(plate([(x - 0.05, 0.5), (x + 0.05, 0.5), (x + 0.035, top - 0.08), (x, top), (x - 0.035, top - 0.08)], 0.12, 0.16, taper=0.8), "emblem_metal", smooth=0)
    # Язык колокола под кольцом.
    m.add(plate([(-0.05, -0.8), (0.05, -0.8), (0.11, -1.2), (0.0, -1.36), (-0.11, -1.2)], 0.06, 0.16, taper=0.8), "faction_light", smooth=0)
    return m


def remnant():
    m = Model("emblem_remnant")
    # Обруч света позади и тонкая нить между половинами.
    m.add(xf(torus(0.78, 0.035, 40, 5, plane="xy"), at=(0, 0.12, 0.05)), "emblem_metal")
    m.add(xf(torus(0.66, 0.02, 40, 4, plane="xy"), at=(0, 0.12, 0.05)), "glow")
    # Расколотый осколок: две половины ромба, сдвинутые вдоль ломаного шва.
    seam = [(0.0, 1.28), (0.07, 0.66), (-0.06, 0.2), (0.08, -0.34), (-0.03, -0.8), (0.0, -1.3)]
    gap = 0.045
    left = [(x - gap, y) for x, y in seam] + [(-0.34, -0.58), (-0.6, 0.05), (-0.3, 0.72)]
    right = [(x + gap, y) for x, y in reversed(seam)] + [(0.32, 0.7), (0.6, 0.02), (0.3, -0.66)]
    m.add(plate(np.asarray(left) + np.array([-0.02, 0.1]), 0.06, 0.26, taper=0.78), "faction", smooth=0)
    m.add(plate(np.asarray(right) + np.array([0.02, -0.08]), 0.06, 0.3, taper=0.78), "faction_light", smooth=0)
    m.add(plate([(x - 0.13 if i < 0 else x + 0.13, y) for i in (-1, 1) for x, y in (seam if i < 0 else reversed(seam))], 0.1, 0.06), "glow", smooth=0)
    # Малые осколки парят рядом.
    for x, y, r, h, tilt in ((-0.78, -0.62, 0.11, 0.56, 18), (0.8, 0.66, 0.1, 0.5, 14), (0.74, -0.8, 0.07, 0.34, -20), (-0.74, 0.86, 0.06, 0.3, -16)):
        m.add(shard(r, h, 4, 0.5, sz=0.7), "emblem_metal" if abs(x) > 0.75 else "faction_light", at=(x, y - h / 2, 0.16), rot=(0, 0, tilt), smooth=0)
    return m


def clans():
    m = Model("emblem_clans")
    face = (90, 0, 0)
    rng = np.random.default_rng(4)
    # Шестерня: обод и семь разных зубцов; восьмой выломан и закрыт приваренной заплатой.
    m.add(xf(ring(0.46, 0.92, 0.24, 28, 0.04), rot=face), "faction")
    m.add(xf(ring(0.4, 0.5, 0.3, 28, 0.03), rot=face), "emblem_metal")
    for i in range(8):
        a = 90 + i * 45 + rng.uniform(-3, 3)
        if i == 3:
            continue
        w, h = rng.uniform(0.4, 0.5), rng.uniform(0.3, 0.4)
        tooth = [(-w / 2, 0), (w / 2, 0), (w * 0.38, h), (-w * 0.38, h)]
        m.add(xf(xf(plate(tooth, 0.0, 0.24, taper=0.92), at=(0, 0.88, 0)), rot=(0, 0, a - 90)), "faction", smooth=0)
    a = math.radians(90 + 3 * 45)
    patch = np.array([(-0.3, -0.24), (0.32, -0.2), (0.28, 0.24), (-0.26, 0.2)])
    m.add(xf(plate(patch, 0.2, 0.07), at=(0.82 * math.cos(a), 0.82 * math.sin(a), 0), rot=(0, 0, 32)), "emblem_metal", smooth=0)
    for dx, dy in ((-0.2, -0.14), (0.22, -0.12), (0.19, 0.15), (-0.17, 0.12)):
        c, s = math.cos(math.radians(32)), math.sin(math.radians(32))
        m.add(sphere(0.04, 6, 3), "emblem_dark", at=(0.82 * math.cos(a) + dx * c - dy * s, 0.82 * math.sin(a) + dx * s + dy * c, 0.28))
    # Сигнальные косые полосы на ободе.
    for k in range(4):
        b = math.radians(-58 + k * 13)
        m.add(xf(plate([(-0.04, -0.17), (0.04, -0.17), (0.04, 0.17), (-0.04, 0.17)], 0.24, 0.025), at=(0.71 * math.cos(b), 0.71 * math.sin(b), 0), rot=(0, 0, math.degrees(b) - 90 + 28)), "emblem_dark", smooth=0)
    # Звено цепи продето сквозь шестерню; второе уходит вниз за обод.
    link = xf(torus(0.5, 0.1, 28, 8, plane="xy", ry=0.24), rot=(0, 0, 0))
    m.add(link, "emblem_metal", at=(0.0, 0.0, 0.3), rot=(18, 0, 52), smooth=60)
    m.add(xf(torus(0.42, 0.09, 24, 8, plane="xy", ry=0.2), rot=(0, 60, 0)), "emblem_metal", at=(-0.5, -0.66, 0.14), rot=(0, 0, 52), smooth=60)
    m.add(xf(torus(0.36, 0.08, 24, 8, plane="xy", ry=0.18)), "emblem_metal", at=(-0.9, -1.16, 0.12), rot=(0, 0, 52), smooth=60)
    # Сварной шов на звене.
    for t in np.linspace(-0.12, 0.12, 5):
        m.add(sphere(0.05, 6, 3), "faction_light", at=(0.33 + t * 0.6, 0.4 + t * 0.8, 0.44))
    return m


ASSETS = {"emblems/wardens": wardens, "emblems/choir": choir, "emblems/remnant": remnant, "emblems/clans": clans}
