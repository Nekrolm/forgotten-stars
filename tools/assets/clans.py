"""Ржавые кланы: сварные экзокаркасы, кучи лома, корабли из сцепленных остовов.
Материалы: `faction` (охра), ржавчина, железо, сигнальный жёлтый, резина, `glow`."""

import numpy as np

from figure import biped, fin
import motion
from kit import Model, arc_points, box, chain, cone, cyl, dome, hull, lathe, prism, rod, sphere, torus, tube, xf


def exo_legs(m: Model, j, r, strut=True):
    for s in "lr":
        sign = -1 if s == "l" else 1
        hip, knee, ankle, foot = j["hip_" + s], j["knee_" + s], j["ankle_" + s], j["foot_" + s]
        m.add(rod(hip, knee, r * 1.15, r, 6), "rubber")
        m.add(rod(knee, ankle, r, r * 0.85, 6), "rubber")
        m.add(box(r * 2.6, 0.13, 0.36, top=(0.85, 0.7), shift=(0, 0.03)), "iron", at=foot + np.array([0, 0, -0.06]))
        if strut:
            # Наружная стойка каркаса с шарниром у колена.
            out = np.array([sign * r * 1.7, 0, 0])
            m.add(rod(hip + out + np.array([0, 0.08, 0]), knee + out, 0.022, seg=4), "iron")
            m.add(rod(knee + out, ankle + out + np.array([0, -0.03, 0]), 0.022, seg=4), "iron")
            m.add(xf(cyl(0.06, 0.07, 6), rot=(0, 0, 90)), "signal", at=knee + out + np.array([0.035, 0, 0]))
        m.add(box(r * 2.3, r * 2.2, r * 0.8), "rust", at=knee + np.array([0, -r * 1.3, -r * 1.25]), rot=(8, 0, 0))


def scrapper():
    m = Model("scrapper")
    j = biped(1.6, shoulder=0.29, hip=0.13, stance=0.21, stride=0.12, lean=0.12, crouch=0.03,
              hands=[(-0.36, 0.95, -0.42), (0.5, 1.52, -0.02)])
    exo_legs(m, j, 0.085)
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(box(0.42, 0.22, 0.3), "rubber", at=pelvis + np.array([0, -0.12, 0]))
    m.add(box(0.44, neck[1] - pelvis[1] - 0.02, 0.32, top=(1.25, 1.05), shift=(0, -0.1)), "faction", at=pelvis + np.array([0, 0.06, 0]))
    m.add(box(0.36, 0.3, 0.06), "rust", at=pelvis + np.array([0, 0.12, -0.2]), rot=(-8, 0, 3))
    m.add(box(0.5, 0.07, 0.36), "iron", at=pelvis + np.array([0, 0.04, 0]))
    for s in "lr":
        m.add(rod(j["shoulder_" + s], j["elbow_" + s], 0.075, 0.065, 6), "rubber")
        m.add(rod(j["elbow_" + s], j["hand_" + s], 0.07, 0.06, 6), "rust")
        m.add(box(0.12, 0.12, 0.12, center=True), "iron", at=j["hand_" + s])
    # Один большой наплечник с сигнальной полосой.
    m.add(box(0.3, 0.1, 0.34, top=(0.8, 0.9)), "rust", at=j["shoulder_l"] + np.array([-0.06, 0.04, 0]), rot=(0, 0, 18))
    m.add(box(0.31, 0.04, 0.1), "signal", at=j["shoulder_l"] + np.array([-0.06, 0.1, 0]), rot=(0, 0, 18))
    # Шлем-ведро со смотровой щелью.
    head = neck + np.array([0, 0.02, -0.03])
    m.add(cyl(0.15, 0.27, 6, top=0.13, phase=30), "rust", at=head, smooth=20)
    m.add(box(0.2, 0.035, 0.06), "glow", at=head + np.array([0, 0.13, -0.125]))
    m.add(box(0.26, 0.03, 0.1), "iron", at=head + np.array([0, 0.19, -0.13]))
    # Баллон и выхлопная труба за спиной.
    m.add(cyl(0.12, 0.42, 8), "iron", at=(0.05, pelvis[1] + 0.22, 0.2))
    m.add(tube([(-0.16, pelvis[1] + 0.3, 0.22), (-0.2, neck[1] + 0.25, 0.26), (-0.2, neck[1] + 0.4, 0.34)], 0.04, 5), "rust")
    # Лом над плечом и резак в левой руке.
    right, left = j["hand_r"], j["hand_l"]
    tip = right + np.array([0.1, 0.55, -0.75])
    m.add(rod(right + np.array([-0.07, -0.38, 0.52]), tip, 0.028, seg=6), "iron")
    m.add(tube([tip, tip + np.array([0, -0.06, -0.12]), tip + np.array([0, -0.2, -0.14])], (0.03, 0.012), 5), "iron")
    m.add(rod(left + np.array([0, 0, 0.12]), left + np.array([0, 0.03, -0.3]), 0.035, 0.03, 6), "iron")
    m.add(cone(0.04, 0.16, 5), "glow", at=left + np.array([0, 0.03, -0.3]), rot=(-90, 0, 0))
    return m.fit(height=0.52)


def welder():
    m = Model("welder")
    j = biped(1.85, shoulder=0.34, hip=0.15, stance=0.24, stride=0.08, hands=[(-0.52, 1.0, -0.4), (0.5, 1.1, -0.5)])
    exo_legs(m, j, 0.1)
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(box(0.5, 0.24, 0.34), "rubber", at=pelvis + np.array([0, -0.12, 0]))
    m.add(box(0.5, neck[1] - pelvis[1] - 0.04, 0.36, top=(1.35, 1.1)), "faction", at=pelvis + np.array([0, 0.08, 0]))
    m.add(box(0.58, 0.08, 0.4), "iron", at=pelvis + np.array([0, 0.05, 0]))
    m.add(box(0.3, 0.22, 0.05), "signal", at=pelvis + np.array([0, 0.36, -0.22]))
    for s in "lr":
        sign = -1 if s == "l" else 1
        m.add(rod(j["shoulder_" + s], j["elbow_" + s], 0.085, 0.075, 6), "rubber")
        m.add(rod(j["elbow_" + s], j["hand_" + s], (0.09, 0.085), 0.075, 4), "rust")
        m.add(box(0.26, 0.12, 0.3), "rust", at=j["shoulder_" + s] + np.array([sign * 0.04, 0.02, 0]), rot=(0, 0, -sign * 12))
    # Дуга каркаса над головой с фарами и выхлопной трубой.
    top = neck[1] + 0.52
    cage = [(0.4, pelvis[1] + 0.1, 0.24), (0.46, neck[1], 0.22), (0.36, top, 0.1), (-0.36, top, 0.1), (-0.46, neck[1], 0.22), (-0.4, pelvis[1] + 0.1, 0.24)]
    m.add(tube(cage, 0.03, 4), "iron")
    m.add(rod((0.36, top, 0.1), (0.34, neck[1] + 0.1, -0.2), 0.022, seg=4), "iron", sym=True)
    for x in (-0.2, 0.2):
        m.add(box(0.12, 0.09, 0.08), "iron", at=(x, top - 0.02, 0.03))
        m.add(box(0.09, 0.06, 0.03), "glow", at=(x, top - 0.005, -0.02))
    m.add(cyl(0.05, 0.75, 6), "rust", at=(-0.46, neck[1] - 0.1, 0.26))
    m.add(cyl(0.07, 0.1, 6), "iron", at=(-0.46, neck[1] + 0.6, 0.26))
    # Сварочная маска: большая прямоугольная плита со светящимся окном.
    head = neck + np.array([0, 0.03, 0])
    m.add(box(0.24, 0.26, 0.24), "iron", at=head)
    m.add(box(0.34, 0.4, 0.05, top=(0.85, 1.0)), "rust", at=head + np.array([0, -0.08, -0.15]), rot=(-10, 0, 0))
    m.add(box(0.2, 0.07, 0.03), "glow", at=head + np.array([0, 0.12, -0.2]), rot=(-10, 0, 0))
    # Газовые баллоны на спине.
    for x in (-0.14, 0.14):
        m.add(cyl(0.11, 0.6, 8), "signal", at=(x, pelvis[1] + 0.15, 0.3))
        m.add(dome(0.11, 0.08, 8, 2), "iron", at=(x, pelvis[1] + 0.75, 0.3))
    # Правая рука — сварочная пика со шлангом, левая — клешня.
    right, left = j["hand_r"], j["hand_l"]
    m.add(rod(right + np.array([0, 0.02, 0.2]), right + np.array([0, 0.1, -0.75]), 0.04, 0.025, 6), "iron")
    m.add(sphere(0.07, 6, 3), "glow", at=right + np.array([0, 0.11, -0.8]))
    m.add(tube([right + np.array([0, 0, 0.2]), right + np.array([0.1, -0.35, 0.4]), (0.3, pelvis[1] + 0.1, 0.36), (0.14, pelvis[1] + 0.2, 0.4)], 0.025, 5), "rubber")
    m.add(box(0.2, 0.2, 0.22, center=True), "iron", at=left)
    for k, (dx, dy) in enumerate(((-0.08, 0.08), (0.08, 0.08), (0, -0.09))):
        m.add(tube([left + np.array([dx, dy, -0.08]), left + np.array([dx * 2.2, dy * 2.2, -0.3]), left + np.array([dx * 0.8, dy * 0.8, -0.52])], (0.04, 0.015), 4), "iron")
    return m.fit(height=0.7)


def scrap_pile(m: Model, rng, count, center, spread, size, materials=("rust", "iron", "rust", "faction", "rust", "signal")):
    """Куча лома: случайные плиты и ящики (случайность с заданным зерном)."""
    for i in range(count):
        offset = (rng.random(3) - 0.5) * 2 * np.asarray(spread)
        dims = (0.4 + rng.random(3)) * size * np.array([1.0, 0.45, 1.0])
        rot = (rng.random(3) - 0.5) * np.array([50, 180, 50])
        m.add(box(dims[0], dims[1], dims[2], top=0.7 + rng.random() * 0.3, center=True), materials[i % len(materials)],
              at=np.asarray(center) + offset, rot=tuple(rot))


def junk_crawler():
    m = Model("junk_crawler")
    rng = np.random.default_rng(7)
    # Гусеницы с катками.
    track = [(-4.2, 0.55), (-3.6, 0.0), (3.5, 0.0), (4.2, 0.6), (3.8, 1.35), (-3.7, 1.35)]
    m.add(fin(track, 1.1), "rubber", at=(1.75, 0, 0), sym=True)
    for z in np.linspace(-3.2, 3.2, 5):
        m.add(xf(cyl(0.5, 0.2, 8), rot=(0, 0, -90)), "iron", at=(2.3, 0.62, z), sym=True)
    for z in np.linspace(-3.9, 3.9, 14):
        m.add(box(1.2, 0.1, 0.22), "iron", at=(1.75, 1.33, z), sym=True)
    # Корпус, кабина со светящейся щелью, навесные плиты.
    m.add(box(3.2, 1.5, 6.6, top=(0.92, 0.95)), "rust", at=(0, 0.9, 0.2))
    m.add(box(1.5, 1.2, 1.7, top=(0.85, 0.8)), "faction", at=(-0.7, 2.4, -1.9))
    m.add(box(1.1, 0.22, 0.1), "glow", at=(-0.7, 3.1, -2.72))
    m.add(box(1.7, 0.12, 1.9), "iron", at=(-0.7, 3.6, -1.9), rot=(4, 0, -3))
    for z, h, tilt in ((-2.2, 1.2, 6), (-0.3, 1.5, -4), (1.6, 1.1, 5), (3.0, 1.3, -6)):
        m.add(box(0.12, h, 1.6), "faction", at=(2.38, 1.3, z), rot=(tilt, 0, -8))
        m.add(box(0.12, h * 0.9, 1.5), "rust" if z > 0 else "faction", at=(-2.38, 1.3, z + 0.3), rot=(-tilt, 0, 8))
    # Отвал спереди с сигнальной кромкой.
    blade = [(-0.2, 0.0), (0.25, 0.1), (0.1, 1.0), (0.45, 2.0), (0.2, 2.05), (-0.25, 1.0)]
    m.add(xf(prism(blade, 5.4), rot=(0, 90, 0)), "iron", at=(0, 0.15, -5.0))
    m.add(box(5.5, 0.2, 0.14), "signal", at=(0, 2.1, -5.38))
    m.add(rod((1.2, 1.4, -3.4), (1.2, 1.0, -4.8), 0.14, seg=4), "iron", sym=True)
    # Гора лома на спине.
    scrap_pile(m, rng, 16, (0.4, 2.9, 1.2), (1.2, 0.6, 2.0), 1.3)
    scrap_pile(m, rng, 6, (0.5, 3.9, 1.4), (0.6, 0.4, 1.0), 1.0)
    # Кран с цепью и захваченным листом.
    base, elbow, tip = np.array([1.2, 2.6, 3.0]), np.array([1.5, 6.0, 1.6]), np.array([1.0, 6.6, -2.2])
    m.add(cyl(0.5, 0.6, 8), "iron", at=base - np.array([0, 0.3, 0]))
    m.begin("Crane", base)
    m.add(rod(base, elbow, 0.2, 0.16, 4), "signal")
    m.add(rod(elbow, tip, 0.16, 0.1, 4), "signal")
    m.add(rod(base + np.array([0, 1.0, -0.6]), elbow * 0.6 + tip * 0.4, 0.07, seg=4), "iron")
    m.add(chain(tip, tip + np.array([0, -1.8, 0]), 0.0, 5, 0.09), "iron")
    m.add(box(1.4, 0.1, 1.0), "rust", at=tip + np.array([0, -2.0, 0]), rot=(10, 30, 14))
    m.end()
    motion.sway(m, "Crane", 1, 12.0)
    # Дымовые трубы.
    for x, z, h in ((-1.0, 3.3, 3.2), (-0.3, 3.5, 2.5)):
        m.add(cyl(0.24, h, 6), "rust", at=(x, 2.3, z), rot=(4, 0, 3))
        m.add(cyl(0.32, 0.3, 6), "iron", at=(x + 0.16, 2.3 + h * 0.97, z + h * 0.07))
    return m.fit(length=1.0, center=True)


def furnace_walker():
    m = Model("furnace_walker")
    body_y = 3.9
    # Четыре приземистые ноги из балок с поршнями.
    for hz, kz, fz in ((-1.5, -2.7, -3.1), (1.5, 2.7, 3.1)):
        hip, knee, foot = np.array([2.0, body_y + 1.0, hz]), np.array([3.7, body_y + 2.1, kz]), np.array([3.9, 0.0, fz])
        m.add(rod(hip, knee, 0.5, 0.45, 4), "iron", sym=True)
        m.add(rod(knee, foot + np.array([0, 0.5, 0]), 0.55, 0.45, 4), "rust", sym=True)
        m.add(xf(cyl(0.75, 1.3, 8), rot=(90, 0, 0)), "signal", at=knee + np.array([0, 0, -0.65]), sym=True)
        m.add(rod(hip + np.array([0.2, -1.2, 0]), knee * 0.4 + foot * 0.6 + np.array([-0.3, 0.3, 0]), 0.14, seg=6), "iron", sym=True)
        m.add(box(2.0, 0.55, 2.4, top=(0.75, 0.75)), "iron", at=foot, sym=True)
        m.add(box(1.0, 1.6, 0.2), "faction", at=knee + np.array([0.55, -2.3, 0]), rot=(0, 90, 6), sym=True)
    # Печь: вертикальный барабан с обручами и плитами цвета фракции.
    m.add(lathe([(2.3, 0), (2.75, 0.5), (2.75, 4.2), (2.2, 5.0), (1.2, 5.5)], 10, phase=18), "rust", at=(0, body_y, 0), smooth=25)
    for dy in (0.7, 2.4, 4.1):
        m.add(torus(2.8, 0.13, 10, 4, start=18), "iron", at=(0, body_y + dy, 0))
    for a in (60, 120, 240, 300):
        r = np.radians(a)
        m.add(box(1.9, 1.35, 0.16), "faction", at=(2.82 * np.sin(r), body_y + 0.92, 2.82 * np.cos(r)), rot=(0, a, 0))
    for a in (90, 180, 270):
        r = np.radians(a)
        m.add(box(1.5, 1.2, 0.14), "faction" if a != 180 else "signal", at=(2.82 * np.sin(r), body_y + 2.65, 2.82 * np.cos(r)), rot=(0, a, 0))
    # Топка спереди: светящийся зев с решёткой.
    m.add(box(2.5, 2.5, 0.5), "iron", at=(0, body_y + 0.5, -2.75))
    m.add(box(2.0, 1.9, 0.5), "glow", at=(0, body_y + 0.8, -2.85))
    for x in (-0.6, 0.0, 0.6):
        m.add(box(0.14, 2.0, 0.12), "iron", at=(x, body_y + 0.75, -3.15))
    m.add(box(2.9, 0.3, 1.1), "iron", at=(0, body_y + 0.3, -3.2), rot=(12, 0, 0))
    # Дымовые трубы разной высоты.
    for x, z, h, r in ((-0.9, 0.7, 4.6, 0.5), (0.7, 1.0, 3.4, 0.42), (0.2, -0.5, 2.3, 0.34)):
        m.add(cyl(r, h, 8, top=r * 0.85), "iron", at=(x, body_y + 5.0, z), rot=(3, 0, x * 3))
        m.add(cyl(r * 1.15, 0.35, 8), "signal", at=(x - x * 0.05 * h / 3, body_y + 5.0 + h * 0.9, z + h * 0.05))
    # Кабина сбоку и ковш с расплавом на стреле.
    m.add(box(1.4, 1.2, 1.5, top=(0.8, 0.85)), "faction", at=(-2.5, body_y + 4.0, -0.9))
    m.add(box(0.9, 0.3, 0.1), "glow", at=(-2.5, body_y + 4.6, -1.6))
    sh, el, hand = np.array([2.7, body_y + 3.6, -0.8]), np.array([3.6, body_y + 4.6, -3.2]), np.array([3.0, body_y + 2.2, -5.2])
    m.begin("Ladle", sh)
    m.add(rod(sh, el, 0.3, 0.26, 4), "signal")
    m.add(rod(el, hand + np.array([0, 1.4, 0]), 0.24, 0.2, 4), "signal")
    m.add(sphere(0.42, 6, 3), "iron", at=el)
    m.add(chain(hand + np.array([0, 1.4, 0]), hand + np.array([0, 0.8, 0]), 0.0, 3, 0.1), "iron")
    m.add(cyl(0.6, 0.9, 8, top=0.8), "iron", at=hand + np.array([0, -0.1, 0]))
    m.add(cyl(0.68, 0.1, 8), "glow", at=hand + np.array([0, 0.76, 0]))
    m.end()
    motion.sway(m, "Ladle", 1, 8.0)
    m.animate("attack", "Ladle", "rotation", [(0, (0, 0, 0)), (0.15, (14, 0, 0)), (0.35, (-24, 0, 0)), (0.8, (0, 0, 0))])
    # Левая рука — клешня-разборщик, цепи.
    sh2, el2, hand2 = np.array([-2.7, body_y + 2.6, -0.8]), np.array([-4.0, body_y + 2.8, -2.6]), np.array([-3.6, body_y + 0.6, -4.6])
    m.add(rod(sh2, el2, 0.3, 0.26, 4), "iron")
    m.add(rod(el2, hand2, 0.26, 0.2, 4), "rust")
    for dx in (-0.45, 0.45):
        m.add(tube([hand2 + np.array([dx, 0.1, 0]), hand2 + np.array([dx * 2.0, -0.7, -0.6]), hand2 + np.array([dx * 0.5, -1.5, -1.1])], (0.2, 0.05), 4), "iron")
    m.add(chain((2.0, body_y + 4.6, 1.6), (3.7, body_y + 2.1, 2.7), 0.9, 7, 0.09), "iron", sym=True)
    return m.fit(height=1.3)


def girder(m: Model, p0, p1, r=0.1, material="iron"):
    m.add(rod(p0, p1, r, seg=4), material)


def hulk_raft():
    m = Model("hulk_raft")
    y = 1.5
    rng = np.random.default_rng(11)
    # Три разных остова бок о бок.
    m.add(box(1.7, 1.5, 6.6, top=(0.9, 0.95), center=True), "rust", at=(0, y, 0.2))
    m.add(prism([(-0.85, -0.75), (0.85, -0.75), (0.75, 0.75), (-0.75, 0.75)], 1.2, taper=0.25), "iron", at=(0, y, -3.6), rot=(0, 180, 0))
    m.add(xf(cyl(0.85, 5.2, 10), rot=(90, 0, 0)), "iron", at=(-2.5, y - 0.1, -2.0))
    m.add(xf(dome(0.85, 0.7, 10, 3), rot=(-90, 0, 0)), "iron", at=(-2.5, y - 0.1, -2.0))
    m.add(box(0.14, 1.3, 2.6), "faction", at=(-3.36, y - 0.75, -0.6))
    m.add(hull([(-2.6, 0.3, 0.3, y + 0.1, 4), (-1.6, 0.85, 0.75, y, 8), (2.6, 0.9, 0.8, y, 8), (3.4, 0.7, 0.6, y, 8)], 8), "faction", at=(2.5, 0, 0.9), smooth=20)
    for z in (-0.4, 1.2, 2.8):
        m.add(box(1.9, 1.7, 0.14, center=True), "iron", at=(2.5, y, z + 0.9))
    m.add(box(1.0, 0.7, 1.5, top=0.8), "rust", at=(2.5, y + 0.7, 1.6))
    m.add(box(0.7, 0.2, 0.08), "glow", at=(2.5, y + 1.1, 0.86))
    # Поперечные балки и цепи.
    for z in (-1.8, 0.4, 2.6):
        girder(m, (-3.2, y + 0.5, z - 0.4), (3.2, y + 0.7, z + 0.3), 0.12)
        girder(m, (-3.0, y - 0.8, z), (3.0, y - 0.7, z), 0.1, "rust")
    m.add(chain((-1.7, y + 0.6, -2.8), (-0.85, y + 0.75, -2.6), 0.5, 5, 0.08), "iron")
    m.add(chain((0.85, y + 0.75, -2.4), (1.9, y + 0.6, -1.2), 0.6, 6, 0.08), "iron")
    m.add(chain((-1.7, y + 0.6, 2.4), (-0.85, y + 0.75, 3.0), 0.5, 5, 0.08), "iron")
    # Наваренные плиты, сигнальные полосы, мачта.
    scrap_pile(m, rng, 7, (0, y + 0.85, 0.5), (0.6, 0.1, 2.6), 0.9, ("rust", "iron", "faction", "rust"))
    m.add(box(1.72, 0.3, 0.5), "signal", at=(0, y + 0.2, -3.0))
    m.add(box(0.3, 0.3, 1.78), "signal", at=(-2.5, y + 0.55, 2.2), rot=(0, 90, 0))
    m.add(rod((0.4, y + 0.7, 1.8), (0.5, y + 3.0, 2.0), 0.06, seg=4), "iron")
    m.add(box(0.05, 0.6, 0.9), "faction", at=(0.5, y + 2.3, 2.5))
    # Тараны и двигатели.
    for x in (-0.5, 0.5):
        m.add(cone(0.16, 1.0, 4), "iron", at=(x, y - 0.2, -4.1), rot=(-90, 0, 0))
    m.add(xf(cyl(0.6, 1.0, 8, top=0.8), rot=(90, 0, 0)), "iron", at=(0, y, 3.5))
    m.add(xf(cyl(0.68, 0.12, 8), rot=(90, 0, 0)), "glow", at=(0, y, 4.5))
    m.add(xf(cyl(0.4, 0.8, 8, top=0.55), rot=(90, 0, 0)), "rust", at=(-2.5, y - 0.1, 3.2))
    m.add(xf(cyl(0.45, 0.1, 8), rot=(90, 0, 0)), "glow", at=(-2.5, y - 0.1, 4.0))
    m.add(xf(cyl(0.4, 0.7, 8, top=0.5), rot=(90, 0, 0)), "iron", at=(2.5, y, 4.3))
    m.add(xf(cyl(0.42, 0.1, 8), rot=(90, 0, 0)), "glow", at=(2.5, y, 5.0))
    return m.fit(length=0.92, lift=0.04, center=True)


def chain_hulk():
    m = Model("chain_hulk")
    y = 2.4
    rng = np.random.default_rng(23)
    # Головной остов: тупой таран с челюстями.
    m.add(hull([(-8.2, 0.6, 0.5, y - 0.1, 3), (-7.2, 1.3, 1.0, y, 5), (-4.2, 1.45, 1.15, y, 6), (-3.6, 1.2, 1.0, y, 6)], 12), "rust")
    m.add(box(3.1, 0.5, 2.6, top=(0.9, 0.9)), "faction", at=(0, y + 0.95, -5.9))
    for x in (-0.9, -0.3, 0.3, 0.9):
        m.add(cone(0.22, 1.3, 4), "iron", at=(x, y - 0.35, -8.0), rot=(-90, 0, 0))
    m.add(box(3.0, 0.35, 0.5), "signal", at=(0, y + 0.35, -8.0), rot=(0, 0, 0))
    m.add(box(1.1, 0.8, 1.2, top=0.8), "iron", at=(0.5, y + 1.4, -5.2))
    m.add(box(0.8, 0.2, 0.08), "glow", at=(0.5, y + 1.85, -5.82))
    # Средний остов: длинный грузовой корпус с краном и привязанной цистерной.
    m.add(box(2.4, 2.0, 5.6, top=(0.9, 1.0), center=True), "rust", at=(0.2, y - 0.1, 0.1))
    for z in (-2.0, -0.6, 0.8, 2.2):
        m.add(box(2.5, 2.1, 0.16, center=True), "iron", at=(0.2, y - 0.1, z))
    m.add(box(0.16, 1.5, 3.4), "faction", at=(1.48, y - 0.9, 0.2))
    m.add(xf(cyl(0.75, 4.4, 10), rot=(90, 0, 0)), "iron", at=(-1.9, y - 0.3, -2.0))
    m.add(box(0.1, 1.0, 2.0), "faction", at=(-2.65, y - 0.8, 0.0))
    for z in (-1.4, 1.6):
        m.add(torus(0.8, 0.07, 10, 4, plane="xy"), "signal", at=(-1.9, y - 0.3, z))
        girder(m, (-1.9, y + 0.45, z), (0.0, y + 0.9, z), 0.08)
    tower = np.array([0.4, y + 0.9, 0.8])
    for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
        girder(m, tower + np.array([dx, 0, dz]), tower + np.array([dx * 0.5, 2.8, dz * 0.5]), 0.08)
    m.add(box(0.8, 0.3, 0.8), "signal", at=tower + np.array([0, 2.8, 0]))
    jib = tower + np.array([0, 3.0, 0])
    girder(m, jib + np.array([0, 0, 1.4]), jib + np.array([0, 0.5, -3.4]), 0.1, "signal")
    m.add(chain(jib + np.array([0, 0.5, -3.3]), jib + np.array([0, -1.4, -3.3]), 0.0, 4, 0.09), "iron")
    scrap_pile(m, rng, 6, (0.2, y + 1.0, -1.2), (0.8, 0.1, 1.0), 1.0, ("rust", "iron", "faction"))
    # Кормовой остов: блок двигателей с трубами.
    m.add(box(3.4, 2.4, 3.2, top=(0.85, 0.9), center=True), "iron", at=(0, y, 5.9))
    m.add(box(3.5, 0.5, 1.2), "faction", at=(0, y + 1.0, 5.0))
    for x, yy in ((-0.9, y + 0.5), (0.9, y + 0.5), (-0.9, y - 0.6), (0.9, y - 0.6)):
        m.add(xf(cyl(0.5, 0.9, 8, top=0.68), rot=(90, 0, 0)), "rust", at=(x, yy, 7.4))
        m.add(xf(cyl(0.58, 0.12, 8), rot=(90, 0, 0)), "glow", at=(x, yy, 8.3))
    for x, h in ((-1.1, 2.6), (1.0, 1.9)):
        m.add(cyl(0.26, h, 6), "rust", at=(x, y + 1.1, 6.2), rot=(10, 0, 0))
        m.add(cyl(0.34, 0.25, 6), "signal", at=(x, y + 1.1 + h * 0.96, 6.2 + h * 0.17))
    # Сцепки: балки и провисающие цепи между остовами.
    for z0, z1 in ((-3.7, -2.7), (2.9, 4.3)):
        girder(m, (0, y, z0 - 0.3), (0, y, z1 + 0.3), 0.2)
        for x, yy in ((-1.0, 0.8), (1.0, 0.8), (-1.0, -0.7), (1.0, -0.7)):
            m.add(chain((x, y + yy, z0), (x * 0.95, y + yy, z1), 0.45, 5, 0.1), "iron")
    return m.fit(length=1.55, lift=0.04, center=True)


UNITS = {
    "scrapper": scrapper,
    "welder": welder,
    "junk_crawler": junk_crawler,
    "furnace_walker": furnace_walker,
    "hulk_raft": hulk_raft,
    "chain_hulk": chain_hulk,
}
