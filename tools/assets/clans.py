"""Ржавые кланы: сварные экзокаркасы, кучи лома, корабли из сцепленных остовов.
Материалы: `faction` (охра), ржавчина, железо, сигнальный жёлтый, резина, `glow`."""

import numpy as np

from figure import biped, fin
import motion
from kit import (Model, arc_points, box, capsule, cbox, chain, cone, cyl, dome, hull, lathe, prism, ring, rod, rotation, sphere,
                 torus, tube, xf)

V = np.array


def exo_legs(m: Model, j, r, strut=True):
    """Ноги в прорезиненном комбинезоне: ржавые щитки, тяжёлые башмаки; `strut` добавляет
    наружные стойки экзокаркаса с шарнирами."""
    for s, sign in (("l", -1.0), ("r", 1.0)):
        hip, knee, ankle, foot = (j[k + s] for k in ("hip_", "knee_", "ankle_", "foot_"))
        m.add(capsule(hip, knee, r * 1.2, r, 8), "rubber", smooth=60)
        m.add(capsule(knee, ankle, r, r * 0.85, 8), "rubber", smooth=60)
        m.add(rod(knee + V([0, -r * 0.5, -r * 0.5]), ankle + V([0, r * 0.8, -r * 0.4]), r * 1.0, r * 0.85, 6), "rust", smooth=50)
        m.add(cbox(r * 2.3, r * 1.9, r * 1.1, r * 0.3), "rust", at=knee + V([0, 0, -r * 1.1]), rot=(10, 0, 0))
        m.add(cbox(r * 2.8, r * 1.7, r * 4.6, r * 0.45), "iron", at=foot + V([0, r * 0.85, -r * 0.8]))
        m.add(cbox(r * 2.9, r * 0.75, r * 1.4, r * 0.2), "signal" if strut else "rust", at=foot + V([0, r * 0.5, -r * 2.7]))
        if strut:
            out = V([sign * r * 1.75, 0, 0])
            m.add(rod(hip + out + V([0, 0.1, 0]), knee + out, 0.024, seg=4), "iron")
            m.add(rod(knee + out, ankle + out + V([0, -0.03, 0]), 0.024, seg=4), "iron")
            m.add(xf(cyl(0.062, 0.07, 10), rot=(0, 0, 90)), "signal", at=knee + out + V([0.035, 0, 0]), smooth=50)
            m.add(xf(cyl(0.05, 0.06, 10), rot=(0, 0, 90)), "iron", at=hip + out + V([0.03, 0.1, 0]), smooth=50)
            # Поршень от бедра к голени.
            m.add(rod(hip + out + V([0, -0.05, 0.07]), knee * 0.45 + ankle * 0.55 + out + V([0, 0, 0.05]), 0.018, seg=6), "iron")


def scrapper():
    """Старьёвщик: невысокий сборщик в ватнике, шлем-котелок с одной линзой, высокий короб
    с ломом за спиной, багор и резак."""
    m = Model("scrapper")
    h = 1.6
    j = biped(h, shoulder=0.25, hip=0.12, stance=0.19, stride=0.14, lean=0.14, crouch=0.04,
              hands=[(-0.36, 0.88, -0.42), (0.42, 1.0, -0.34)])
    exo_legs(m, j, 0.08, strut=False)
    pelvis, neck, head = j["pelvis"], j["neck"], j["head"]
    # Ватник цвета клана с поясом и подсумками, на груди наваренная плита.
    m.add(cbox(0.36, 0.2, 0.26, 0.06), "rubber", at=pelvis + V([0, -0.04, 0]))
    th = 0.56
    m.add(lathe([(0.19, 0), (0.225, th * 0.2), (0.235, th * 0.62), (0.2, th * 0.88), (0.12, th)], 10, sx=1.0, sz=0.8), "faction",
          at=pelvis + V([0, 0.02, 0.02]), rot=(-19, 0, 0), smooth=50)
    m.add(lathe([(0.2, 0), (0.235, 0.02), (0.235, 0.07), (0.2, 0.09)], 10, sx=1.0, sz=0.82), "iron", at=pelvis + V([0, 0.03, 0.01]),
          rot=(-10, 0, 0), smooth=30)
    for x in (-0.17, 0.02, 0.18):
        m.add(cbox(0.1, 0.12, 0.07, 0.02), "rust", at=pelvis + V([x, 0.05, -0.2]), rot=(-10, 0, 0))
    m.add(cbox(0.27, 0.22, 0.05, 0.02), "rust", at=pelvis + V([0.02, 0.33, -0.27]), rot=(-22, 0, 4))
    m.add(cbox(0.28, 0.05, 0.055, 0.015), "signal", at=pelvis + V([0.02, 0.37, -0.285]), rot=(-22, 0, 4))
    # Руки: рукава ватника, ржавые наручи, рукавицы.
    for s, sign in (("l", -1.0), ("r", 1.0)):
        sh, el, hand = (j[k + s] for k in ("shoulder_", "elbow_", "hand_"))
        m.add(capsule(sh, el, 0.08, 0.07, 8), "faction", smooth=60)
        m.add(capsule(el, hand, 0.068, 0.06, 8), "rubber", smooth=60)
        m.add(rod(el * 0.75 + hand * 0.25, el * 0.15 + hand * 0.85, 0.078, 0.07, 6), "rust", smooth=50)
        m.add(cbox(0.12, 0.12, 0.13, 0.03), "iron", at=hand)
    m.add(xf(dome(0.13, 0.1, 8, 3), rot=(0, 0, 18)), "rust", at=j["shoulder_l"] + V([-0.03, 0.02, 0]), smooth=50)
    # Шлем-котелок с полями, шарф, одна большая линза и смотровая щель.
    m.add(torus(0.13, 0.055, 10, 6), "faction", at=neck + V([0, -0.02, 0.01]), smooth=60)
    m.add(sphere(0.125, 10, 5), "rubber", at=head + V([0, -0.02, 0]), smooth=60)
    m.add(dome(0.16, 0.15, 10, 4), "rust", at=head + V([0, 0.0, 0.01]), smooth=50)
    m.add(ring(0.12, 0.205, 0.025, 10), "iron", at=head + V([0, -0.005, 0.01]), rot=(-6, 0, 0))
    m.add(xf(cyl(0.05, 0.06, 10), rot=(-90, 0, 0)), "iron", at=head + V([0.055, -0.03, -0.1]), smooth=50)
    m.add(xf(cyl(0.038, 0.02, 10), rot=(-90, 0, 0)), "glow", at=head + V([0.055, -0.03, -0.165]), smooth=50)
    m.add(cbox(0.07, 0.022, 0.03, 0.005), "glow", at=head + V([-0.055, -0.03, -0.12]))
    # Короб за спиной: рама из прутьев выше головы, набитая ломом, сбоку труба и баллон.
    base = pelvis + V([0, 0.04, 0.25])
    top_y = 0.86
    for x, z in ((-0.22, -0.13), (0.22, -0.13), (0.22, 0.16), (-0.22, 0.16)):
        m.add(rod(base + V([x, -0.05, z]), base + V([x * 1.12, top_y, z * 1.15]), 0.016, seg=4), "iron")
    for y, k in ((0.0, 1.0), (0.45, 1.06), (top_y - 0.03, 1.12)):
        loop = [base + V([x * k, y, z * (k + 0.03 * (k > 1))]) for x, z in ((-0.22, -0.13), (0.22, -0.13), (0.22, 0.16), (-0.22, 0.16))]
        m.add(tube(loop, 0.016, 4, closed=True), "iron")
    m.add(cbox(0.42, 0.42, 0.27, 0.04), "rust", at=base + V([0, 0.2, 0.015]))
    rng = np.random.default_rng(5)
    scrap_pile(m, rng, 9, base + V([0, 0.6, 0.02]), (0.13, 0.17, 0.08), 0.2, ("rust", "iron", "signal", "rust", "iron"))
    m.add(rod(base + V([0.12, 0.3, 0.05]), base + V([0.3, 1.2, 0.12]), 0.03, seg=8), "iron")
    m.add(rod(base + V([-0.1, 0.4, 0.0]), base + V([-0.2, 1.08, 0.1]), (0.05, 0.012), seg=4), "rust")
    m.add(capsule(base + V([-0.3, 0.08, 0.0]), base + V([-0.3, 0.36, 0.0]), 0.07, seg=8), "signal", smooth=60)
    # Ремни короба через плечи.
    for x in (-0.13, 0.13):
        m.add(tube([base + V([x, 0.5, -0.14]), neck + V([x, 0.0, 0.05]), neck + V([x, -0.12, -0.1]), pelvis + V([x, 0.2, -0.22])], 0.022, 4),
              "rubber")
    # Багор в правой руке: длинный шест с крюком и остриём.
    right, left = j["hand_r"], j["hand_l"]
    foot, tip = right + V([-0.05, -0.92, 0.3]), right + V([0.05, 0.95, -0.3])
    m.add(rod(foot, tip, 0.022, seg=6), "iron")
    m.add(cone(0.03, 0.16, 6), "iron", at=tip, rot=(-18, 0, -3))
    m.add(tube([tip + V([0, -0.1, 0.02]), tip + V([0, -0.04, -0.14]), tip + V([0, -0.16, -0.24]), tip + V([0, -0.3, -0.2])],
               (0.022, 0.008), 5), "iron")
    m.add(rod(tip + V([0, -0.26, 0.07]), tip + V([0, -0.14, 0.03]), 0.032, seg=6), "signal")
    # Резак в левой: горелка с соплом и шлангом к баллону.
    m.add(rod(left + V([0, 0, 0.12]), left + V([0, 0.04, -0.26]), 0.032, 0.026, 8), "iron", smooth=50)
    m.add(cone(0.035, 0.17, 6), "glow", at=left + V([0, 0.04, -0.26]), rot=(-82, 0, 0))
    m.add(tube([left + V([0, 0, 0.12]), left + V([-0.04, -0.2, 0.3]), base + V([-0.3, 0.2, -0.06])], 0.014, 4), "rubber")
    return m.nominal(height=h * 0.99).fit(height=0.6)


def welder():
    """Сварщик: тяжёлый экзокаркас с котлом-кирасой, плита маски с окном, огромная клешня
    справа и сварочная пика слева, баллоны и дуга с фарами."""
    m = Model("welder")
    h = 1.9
    j = biped(h, shoulder=0.44, hip=0.17, stance=0.28, stride=0.08, lean=0.18, crouch=0.05,
              hands=[(-0.6, 0.86, -0.62), (0.66, 0.74, -0.5)])
    exo_legs(m, j, 0.105)
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(cbox(0.56, 0.26, 0.38, 0.07), "iron", at=pelvis + V([0, -0.03, 0]))
    m.add(cbox(0.2, 0.2, 0.1, 0.03), "rust", at=pelvis + V([0, -0.1, -0.2]))
    # Котёл-кираса с обручами и люком.
    th = 0.72
    lean = -17
    m.add(lathe([(0.25, 0), (0.33, th * 0.14), (0.37, th * 0.5), (0.36, th * 0.8), (0.26, th * 0.96), (0.14, th)], 12, sx=1.08, sz=0.86),
          "faction", at=pelvis + V([0, 0.06, 0.03]), rot=(lean, 0, 0), smooth=50)
    for dy, rr in ((0.17, 0.352), (0.5, 0.374)):
        m.add(xf(torus(rr, 0.022, 12, 5), scale=(1.08, 1.0, 0.86)), "iron", at=pelvis + V([0, 0.06 + dy, 0.03 - dy * 0.3]), rot=(lean, 0, 0))
    m.add(xf(cyl(0.15, 0.05, 10), rot=(-90, 0, 0)), "rust", at=pelvis + V([0, 0.42, -0.4]), rot=(lean, 0, 0), smooth=40)
    m.add(xf(cyl(0.1, 0.03, 10), rot=(-90, 0, 0)), "signal", at=pelvis + V([0, 0.42, -0.45]), rot=(lean, 0, 0), smooth=40)
    # Плечевые шарниры и наплечники.
    for s in "lr":
        m.add(xf(cyl(0.13, 0.2, 10), rot=(0, 0, 90)), "iron", at=j["shoulder_" + s] + V([0.1, 0, 0]), smooth=50)
    for s, sign in (("l", -1.0), ("r", 1.0)):
        sh = j["shoulder_" + s]
        m.add(xf(dome(0.21, 0.16, 10, 3), scale=(1.0, 1.0, 1.15)), "rust", at=sh + V([sign * 0.04, -0.03, 0]), rot=(0, 0, -sign * 16), smooth=50)
    m.add(cbox(0.3, 0.035, 0.12, 0.01), "signal", at=j["shoulder_r"] + V([0.07, 0.1, 0]), rot=(0, 0, -16))
    # Голова утоплена между плеч: плита маски со светящимся окном и козырьком.
    head = neck + V([0, 0.06, 0.02])
    m.add(cbox(0.26, 0.26, 0.26, 0.05), "iron", at=head + V([0, 0.06, 0]))
    m.add(cbox(0.38, 0.46, 0.055, 0.03), "rust", at=head + V([0, 0.02, -0.17]), rot=(-12, 0, 0))
    m.add(cbox(0.24, 0.075, 0.03, 0.008), "glow", at=head + V([0, 0.1, -0.215]), rot=(-12, 0, 0))
    m.add(cbox(0.4, 0.035, 0.12, 0.01), "iron", at=head + V([0, 0.25, -0.2]), rot=(-12, 0, 0))
    for x in (-0.15, 0.15):
        m.add(sphere(0.022, 6, 3), "iron", at=head + V([x, -0.14, -0.235]))
    # Дуга каркаса над головой с фарами.
    top = neck[1] + 0.56
    cage = [(0.42, pelvis[1] + 0.15, 0.3), (0.5, neck[1], 0.28), (0.38, top, 0.14), (-0.38, top, 0.14), (-0.5, neck[1], 0.28),
            (-0.42, pelvis[1] + 0.15, 0.3)]
    m.add(tube(cage, 0.032, 6), "iron", smooth=50)
    m.add(rod((0.38, top, 0.14), (0.36, neck[1] + 0.12, -0.18), 0.022, seg=4), "iron", sym=True)
    for x in (-0.2, 0.2):
        m.add(xf(cyl(0.065, 0.09, 10), rot=(-90, 0, 0)), "iron", at=(x, top + 0.02, 0.1), smooth=50)
        m.add(xf(cyl(0.05, 0.02, 10), rot=(-90, 0, 0)), "glow", at=(x, top + 0.02, 0.005), smooth=50)
    # Баллоны и выхлопная труба за спиной.
    for x in (-0.16, 0.16):
        m.add(capsule((x, pelvis[1] + 0.2, 0.36), (x, pelvis[1] + 0.82, 0.3), 0.125, seg=10), "signal", smooth=60)
        m.add(cyl(0.05, 0.1, 8), "iron", at=(x, pelvis[1] + 0.93, 0.29))
        m.add(xf(torus(0.127, 0.016, 10, 4), rot=(-6, 0, 0)), "iron", at=(x, pelvis[1] + 0.5, 0.33))
    m.add(cbox(0.6, 0.07, 0.07, 0.02), "iron", at=(0, pelvis[1] + 0.34, 0.45))
    m.add(cyl(0.05, 0.8, 8), "rust", at=(-0.5, neck[1] - 0.12, 0.3), smooth=50)
    m.add(cyl(0.07, 0.11, 8), "iron", at=(-0.5, neck[1] + 0.62, 0.3), smooth=50)
    # Правая рука — клешня-разборщик: толстое предплечье с поршнем и три когтя.
    sh, el, hand = j["shoulder_r"], j["elbow_r"], j["hand_r"]
    m.add(capsule(sh, el, 0.1, 0.09, 8), "rubber", smooth=60)
    m.add(rod(el, hand, 0.12, 0.15, 8), "rust", smooth=45)
    m.add(sphere(0.125, 10, 5), "iron", at=el, smooth=60)
    m.add(torus(0.15, 0.025, 10, 4, plane="xy"), "signal", at=el * 0.35 + hand * 0.65, rot=(-28, 0, 0))
    m.add(rod(el + V([0.1, 0.06, 0.05]), hand + V([0.12, 0.08, 0.0]), 0.03, seg=6), "iron")
    m.add(sphere(0.16, 10, 5), "iron", at=hand, smooth=60)
    for dx, dy in ((-0.13, 0.1), (0.13, 0.1), (0.0, -0.15)):
        pts = [hand + V([dx * 0.6, dy * 0.6, -0.06]), hand + V([dx * 1.9, dy * 1.9 - 0.02, -0.3]), hand + V([dx * 1.5, dy * 1.5 - 0.06, -0.56]),
               hand + V([dx * 0.45, dy * 0.45 - 0.08, -0.7])]
        m.add(tube(pts, [0.055, 0.055, 0.042, 0.012], 5), "iron", smooth=40)
        m.add(sphere(0.06, 6, 3), "signal", at=pts[1])
    # Левая рука — сварочная пика: кожух на предплечье, длинный ствол с раскалённым жалом, шланг.
    sh, el, hand = j["shoulder_l"], j["elbow_l"], j["hand_l"]
    m.add(capsule(sh, el, 0.1, 0.09, 8), "rubber", smooth=60)
    m.add(capsule(el, hand, 0.095, 0.085, 8), "rust", smooth=60)
    m.add(sphere(0.115, 10, 5), "iron", at=el, smooth=60)
    aim = V([0.04, 0.05, -1.0])
    aim = aim / np.linalg.norm(aim)
    m.add(cbox(0.2, 0.2, 0.34, 0.05), "iron", at=hand + V([0, 0, 0.02]), rot=(3, 0, 0))
    m.add(rod(hand + aim * 0.15, hand + aim * 0.82, 0.045, 0.032, 8), "iron", smooth=50)
    m.add(torus(0.06, 0.016, 8, 4, plane="xy"), "signal", at=hand + aim * 0.42)
    m.add(cone(0.05, 0.14, 8), "iron", at=hand + aim * 0.8, rot=(-87, 0, 0))
    m.add(sphere(0.065, 8, 4), "glow", at=hand + aim * 0.97, smooth=60)
    m.add(tube([hand + V([0, 0.06, 0.2]), hand + V([-0.1, -0.28, 0.42]), (-0.36, pelvis[1] + 0.1, 0.44), (-0.16, pelvis[1] + 0.22, 0.47)], 0.028, 6),
          "rubber", smooth=60)
    return m.nominal(height=neck[1] + 0.5).fit(height=0.78)


def scrap_pile(m: Model, rng, count, center, spread, size, materials=("rust", "iron", "rust", "faction", "rust", "signal")):
    """Куча лома: случайные плиты и ящики (случайность с заданным зерном)."""
    for i in range(count):
        offset = (rng.random(3) - 0.5) * 2 * np.asarray(spread)
        dims = (0.4 + rng.random(3)) * size * np.array([1.0, 0.45, 1.0])
        rot = (rng.random(3) - 0.5) * np.array([50, 180, 50])
        m.add(box(dims[0], dims[1], dims[2], top=0.7 + rng.random() * 0.3, center=True), materials[i % len(materials)],
              at=np.asarray(center) + offset, rot=tuple(rot))


def nozzle(m: Model, at, r, length, material="iron", seg=12):
    """Сопло двигателя вдоль +Z: раструб с ободом и раскалённым нутром."""
    at = np.asarray(at, dtype=float)
    m.add(lathe([(r * 0.7, 0), (r * 0.78, length * 0.4), (r, length)], seg), material, at=at, rot=(90, 0, 0), smooth=50)
    m.add(ring(r * 0.82, r * 1.06, length * 0.16, seg, bevel=r * 0.04), "iron", at=at + V([0, 0, length * 0.92]), rot=(90, 0, 0), smooth=40)
    m.add(torus(r * 0.84, r * 0.07, seg, 4, plane="xy"), "iron", at=at + V([0, 0, length * 0.35]))
    m.add(cyl(r * 0.84, length * 0.06, seg), "glow", at=at + V([0, 0, length * 0.97]), rot=(90, 0, 0), smooth=50)


def stack(m: Model, at, r, h, tilt=(0, 0, 0), material="rust", seg=10):
    """Дымовая труба с обручем и оголовком."""
    m.add(cyl(r, h, seg, top=r * 0.9), material, at=at, rot=tilt, smooth=50)
    at = np.asarray(at, dtype=float)
    turn = rotation(*tilt)
    top, mid = at + turn @ V([0, h, 0]), at + turn @ V([0, h * 0.45, 0])
    m.add(cyl(r * 1.25, r * 1.1, seg), "iron", at=top - V([0, r * 0.9, 0]), rot=tilt, smooth=50)
    m.add(torus(r * 1.02, r * 0.14, seg, 4), "iron", at=mid, rot=tilt)


def junk_crawler():
    """Ломовоз: гусеничный тягач с отвалом, кабиной, краном и горой лома на спине."""
    m = Model("junk_crawler")
    rng = np.random.default_rng(7)
    # Гусеницы: лента, катки со ступицами, ведущие колёса, траки сверху и на скосах.
    track = [(-4.2, 0.55), (-3.6, 0.0), (3.5, 0.0), (4.2, 0.6), (3.8, 1.35), (-3.7, 1.35)]
    m.add(fin(track, 1.1), "rubber", at=(1.75, 0, 0), sym=True)
    for z in np.linspace(-3.0, 3.0, 5):
        m.add(xf(cyl(0.48, 0.2, 12), rot=(0, 0, -90)), "iron", at=(2.3, 0.6, z), sym=True, smooth=50)
        m.add(xf(cyl(0.2, 0.3, 8), rot=(0, 0, -90)), "signal", at=(2.3, 0.6, z), sym=True, smooth=50)
    for z in (-3.85, 3.8):
        m.add(xf(cyl(0.36, 0.24, 10), rot=(0, 0, -90)), "rust", at=(2.3, 0.82, z), sym=True, smooth=50)
    for z in np.linspace(-3.6, 3.7, 14):
        m.add(box(1.2, 0.1, 0.26), "iron", at=(1.75, 1.33, z), sym=True)
    for z, y, tilt in ((-4.02, 0.28, 43), (-4.0, 1.0, -58), (3.95, 0.3, -40), (4.05, 1.0, 62)):
        m.add(box(1.2, 0.1, 0.26, center=True), "iron", at=(1.75, y, z), rot=(tilt, 0, 0), sym=True)
    # Корпус со скошенным лбом, решётка двигателя, навесные плиты.
    m.add(cbox(3.2, 1.5, 6.6, 0.2), "rust", at=(0, 1.65, 0.2))
    m.add(box(3.0, 0.14, 1.5, center=True), "faction", at=(0, 2.05, -3.3), rot=(32, 0, 0))
    m.add(cbox(2.4, 0.9, 0.2, 0.05), "iron", at=(0, 1.75, 3.55))
    for x in np.linspace(-0.9, 0.9, 5):
        m.add(box(0.14, 0.7, 0.08, center=True), "rubber", at=(x, 1.75, 3.68))
    for z, h, tilt in ((-2.2, 1.2, 6), (-0.3, 1.5, -4), (1.6, 1.1, 5), (3.0, 1.3, -6)):
        m.add(cbox(0.14, h, 1.6, 0.05, at_base=True), "faction", at=(2.38, 1.3, z), rot=(tilt, 0, -8))
        m.add(cbox(0.14, h * 0.9, 1.5, 0.05, at_base=True), "rust" if z > 0 else "faction", at=(-2.38, 1.3, z + 0.3), rot=(-tilt, 0, 8))
        for dz in (-0.5, 0.5):
            m.add(sphere(0.07, 6, 3), "iron", at=(2.47, 1.3 + h * 0.75, z + dz), sym=z <= 0)
    # Кабина: окна, крыша с фарами, антенна.
    cab = V([-0.7, 3.0, -1.9])
    m.add(cbox(1.6, 1.25, 1.7, 0.16), "faction", at=cab)
    m.add(box(1.2, 0.26, 0.08, center=True), "glow", at=cab + V([0, 0.2, -0.84]))
    m.add(box(0.08, 0.26, 0.8, center=True), "glow", at=cab + V([-0.79, 0.2, -0.2]))
    m.add(box(0.08, 0.26, 0.8, center=True), "glow", at=cab + V([0.79, 0.2, -0.2]))
    m.add(cbox(1.85, 0.14, 2.0, 0.05), "iron", at=cab + V([0, 0.7, 0]), rot=(4, 0, -3))
    for x in (-0.6, 0.6):
        m.add(xf(cyl(0.16, 0.2, 10), rot=(-90, 0, 0)), "iron", at=cab + V([x, 0.9, -0.75]), smooth=50)
        m.add(xf(cyl(0.12, 0.04, 10), rot=(-90, 0, 0)), "glow", at=cab + V([x, 0.9, -0.95]), smooth=50)
    m.add(rod(cab + V([0.6, 0.7, 0.7]), cab + V([0.75, 2.6, 0.9]), 0.035, seg=4), "iron")
    m.add(box(0.05, 0.4, 0.6, center=True), "faction", at=cab + V([0.75, 2.3, 1.22]))
    # Отвал спереди: выгнутый нож с рёбрами, сигнальной кромкой и гидроцилиндрами.
    blade = [(-0.2, 0.0), (0.25, 0.1), (0.08, 0.55), (0.1, 1.0), (0.28, 1.6), (0.5, 2.05), (0.24, 2.1), (-0.05, 1.6), (-0.25, 1.0), (-0.3, 0.5)]
    m.add(xf(prism(blade, 5.4), rot=(0, 90, 0)), "iron", at=(0, 0.15, -5.0), smooth=50)
    m.add(box(5.5, 0.2, 0.14), "signal", at=(0, 2.12, -5.42))
    for x in (-2.72, 2.72):
        m.add(box(0.12, 2.1, 0.9), "rust", at=(x, 0.15, -5.2))
    for x in (-1.8, 0.0, 1.8):
        m.add(xf(prism([(0, 0), (0.7, 0.2), (0.7, 0.5), (0, 1.7)], 0.14), rot=(0, -90, 0)), "rust", at=(x, 0.3, -4.75))
    for x in (-1.2, 1.2):
        m.add(rod((x, 1.5, -3.3), (x, 1.15, -4.1), 0.17, seg=8), "iron", smooth=50)
        m.add(rod((x, 1.15, -4.1), (x, 0.95, -4.75), 0.09, seg=8), "signal", smooth=50)
    # Гора лома на спине.
    scrap_pile(m, rng, 16, (0.4, 2.9, 1.2), (1.2, 0.6, 2.0), 1.3)
    scrap_pile(m, rng, 6, (0.5, 3.9, 1.4), (0.6, 0.4, 1.0), 1.0)
    # Кран с решётчатой стрелой, цепью и захваченным листом.
    base, elbow, tip = V([1.2, 2.6, 3.0]), V([1.5, 6.0, 1.6]), V([1.0, 6.6, -2.2])
    m.add(cyl(0.55, 0.6, 12), "iron", at=base - V([0, 0.3, 0]), smooth=50)
    m.begin("Crane", base)
    side = V([0.2, 0, 0])
    for k in (-1, 1):
        m.add(rod(base + side * k, elbow + side * k * 0.8, 0.1, 0.085, 4), "signal")
        m.add(rod(elbow + side * k * 0.8, tip + side * k * 0.4, 0.085, 0.06, 4), "signal")
    for t in (0.2, 0.4, 0.6, 0.8):
        a, b = base + (elbow - base) * t, base + (elbow - base) * (t + 0.2)
        m.add(rod(a - side * (1 - 0.2 * t), b + side * (1 - 0.2 * (t + 0.2)), 0.04, seg=4), "iron")
    for t in (0.25, 0.5, 0.75):
        a, b = elbow + (tip - elbow) * t, elbow + (tip - elbow) * (t + 0.25)
        m.add(rod(a - side * (0.8 - 0.4 * t), b + side * (0.8 - 0.4 * (t + 0.25)), 0.035, seg=4), "iron")
    m.add(xf(cyl(0.26, 0.6, 10), rot=(0, 0, 90)), "iron", at=elbow + V([0.3, 0, 0]), smooth=50)
    m.add(rod(base + V([0, 1.0, -0.7]), elbow * 0.55 + base * 0.45 + V([0, 0, -0.1]), 0.09, seg=8), "iron", smooth=50)
    m.add(chain(tip, tip + V([0, -1.6, 0]), 0.0, 5, 0.09), "iron")
    m.add(torus(0.2, 0.05, 8, 4, arc=250, start=-30, plane="xy"), "iron", at=tip + V([0, -1.8, 0]))
    m.add(cbox(1.4, 0.1, 1.0, 0.04), "rust", at=tip + V([0, -2.05, 0]), rot=(10, 30, 14))
    m.end()
    motion.sway(m, "Crane", 1, 12.0)
    # Дымовые трубы и бочки с горючим на корме.
    stack(m, (-1.0, 2.3, 3.3), 0.24, 3.2, (4, 0, 3))
    stack(m, (-0.35, 2.3, 3.55), 0.2, 2.5, (4, 0, 3))
    for x in (-1.1, -0.45):
        m.add(xf(capsule((0, 0, 0), (0, 0, 1.0), 0.3, seg=10, cap=1), at=(0, 0, 0)), "signal", at=(x - 0.4 * (x < -1), 2.72, 1.9 + 0.2 * (x < -1)),
              smooth=50)
    m.fit(length=1.0, center=True)
    # Номинал выше габаритной высоты: длинная машина не раздувается до высоты уровня.
    m.hint = ("y", 0.78)
    return m


def furnace_walker():
    """Печеход: шагающая плавильня на четырёх ногах, топка спереди, трубы, ковш и клешня."""
    m = Model("furnace_walker")
    body_y = 3.9
    # Четыре приземистые ноги из балок: барабаны колен, поршни, лапы с когтями.
    for hz, kz, fz in ((-1.5, -2.7, -3.1), (1.5, 2.7, 3.1)):
        hip, knee, foot = V([2.0, body_y + 1.0, hz]), V([3.7, body_y + 2.1, kz]), V([3.9, 0.0, fz])
        m.add(rod(hip, knee, 0.5, 0.45, 4), "iron", sym=True)
        m.add(rod(knee, foot + V([0, 0.5, 0]), 0.55, 0.45, 4), "rust", sym=True)
        m.add(xf(cyl(0.75, 1.3, 12), rot=(90, 0, 0)), "signal", at=knee + V([0, 0, -0.65]), sym=True, smooth=50)
        m.add(xf(cyl(0.4, 1.5, 8), rot=(90, 0, 0)), "iron", at=knee + V([0, 0, -0.75]), sym=True, smooth=50)
        low = knee * 0.4 + foot * 0.6 + V([-0.3, 0.3, 0])
        top = hip + V([0.2, -1.2, 0])
        m.add(rod(top, top * 0.45 + low * 0.55, 0.2, seg=8), "iron", sym=True, smooth=50)
        m.add(rod(top * 0.45 + low * 0.55, low, 0.11, seg=8), "signal", sym=True, smooth=50)
        m.add(cbox(2.0, 0.6, 2.4, 0.2, at_base=True), "iron", at=foot, sym=True)
        m.add(cyl(0.62, 0.5, 10), "rust", at=foot + V([0, 0.45, 0]), sym=True, smooth=50)
        for a in (-40, 0, 40, 180):
            r = np.radians(a)
            m.add(cone(0.24, 0.8, 5), "iron", at=foot + V([1.0 * np.sin(r) * 0.9, 0.18, -1.15 * np.cos(r)]), rot=(-90 * np.cos(r) - 8, 0, -70 * np.sin(r)),
                  sym=True)
        m.add(cbox(1.0, 1.7, 0.2, 0.07, at_base=True), "faction", at=knee + V([0.55, -2.3, 0]), rot=(0, 90, 6), sym=True)
        m.add(box(0.5, 0.16, 0.22, center=True), "signal", at=knee + V([0.6, -0.85, 0]), rot=(0, 90, 6), sym=True)
    # Печь: круглый барабан с обручами, заклёпками и плитами цвета фракции; снизу тлеет зольник.
    m.add(lathe([(1.6, -0.35), (2.3, 0), (2.75, 0.5), (2.75, 4.2), (2.2, 5.0), (1.2, 5.5)], 16), "rust", at=(0, body_y, 0), smooth=40)
    m.add(cyl(1.3, 0.25, 12), "glow", at=(0, body_y - 0.55, 0), smooth=50)
    m.add(ring(1.2, 1.7, 0.3, 12), "iron", at=(0, body_y - 0.62, 0))
    for dy in (0.7, 2.4, 4.1):
        m.add(torus(2.8, 0.13, 16, 5), "iron", at=(0, body_y + dy, 0))
    for a in range(0, 360, 30):
        r = np.radians(a + 15)
        m.add(sphere(0.12, 6, 3), "iron", at=(2.82 * np.sin(r), body_y + 4.1, 2.82 * np.cos(r)))
    for a in (60, 120, 240, 300):
        r = np.radians(a)
        m.add(cbox(1.9, 1.35, 0.18, 0.06, at_base=True), "faction", at=(2.82 * np.sin(r), body_y + 0.92, 2.82 * np.cos(r)), rot=(0, a, 0))
    for a in (90, 180, 270):
        r = np.radians(a)
        m.add(cbox(1.5, 1.2, 0.16, 0.05, at_base=True), "faction" if a != 180 else "signal", at=(2.82 * np.sin(r), body_y + 2.65, 2.82 * np.cos(r)),
              rot=(0, a, 0))
    # Топка спереди: рама с козырьком, светящийся зев с решёткой, лоток.
    m.add(cbox(2.7, 2.6, 0.6, 0.15, at_base=True), "iron", at=(0, body_y + 0.45, -2.72))
    m.add(box(2.0, 1.9, 0.5), "glow", at=(0, body_y + 0.8, -2.85))
    for x in (-0.6, 0.0, 0.6):
        m.add(box(0.14, 2.0, 0.12), "iron", at=(x, body_y + 0.75, -3.15))
    m.add(box(2.2, 0.12, 0.12), "iron", at=(0, body_y + 1.7, -3.15))
    m.add(box(2.9, 0.3, 1.1), "iron", at=(0, body_y + 0.3, -3.2), rot=(12, 0, 0))
    m.add(box(3.0, 0.2, 0.9, center=True), "rust", at=(0, body_y + 3.2, -3.1), rot=(-22, 0, 0))
    # Дымовые трубы разной высоты, вентиль и манометр на куполе.
    for x, z, h, r in ((-0.9, 0.7, 4.6, 0.5), (0.7, 1.0, 3.4, 0.42), (0.2, -0.5, 2.3, 0.34)):
        stack(m, (x, body_y + 5.0, z), r, h, (3, 0, x * 3), "iron")
        m.add(torus(r * 1.02, r * 0.2, 10, 4), "signal", at=(x - x * 0.05 * h / 3, body_y + 5.0 + h * 0.8, z + h * 0.042), rot=(3, 0, x * 3))
    m.add(torus(0.3, 0.06, 10, 4, plane="xy"), "signal", at=(-0.6, body_y + 5.2, -1.5), rot=(35, 0, 0))
    m.add(rod((-0.6, body_y + 5.0, -1.35), (-0.6, body_y + 5.2, -1.5), 0.06, seg=6), "iron")
    # Кабина сбоку и ковш с расплавом на стреле.
    cab = V([-2.5, body_y + 4.6, -0.9])
    m.add(cbox(1.5, 1.25, 1.5, 0.16), "faction", at=cab)
    m.add(box(1.0, 0.3, 0.1, center=True), "glow", at=cab + V([0, 0.15, -0.74]))
    m.add(box(0.1, 0.3, 0.7, center=True), "glow", at=cab + V([-0.74, 0.15, -0.1]))
    m.add(cbox(1.7, 0.14, 1.7, 0.05), "iron", at=cab + V([0, 0.7, 0]))
    sh, el, hand = V([2.7, body_y + 3.6, -0.8]), V([3.6, body_y + 4.6, -3.2]), V([3.0, body_y + 2.2, -5.2])
    m.add(sphere(0.5, 10, 5), "iron", at=sh, smooth=60)
    m.begin("Ladle", sh)
    m.add(rod(sh, el, 0.3, 0.26, 4), "signal")
    m.add(rod(el, hand + V([0, 1.4, 0]), 0.24, 0.2, 4), "signal")
    m.add(sphere(0.42, 10, 5), "iron", at=el, smooth=60)
    m.add(rod(sh + V([0, 0.5, -0.2]), el * 0.6 + sh * 0.4 + V([0, 0.35, 0]), 0.1, seg=8), "iron", smooth=50)
    m.add(chain(hand + V([0, 1.4, 0]), hand + V([0, 0.8, 0]), 0.0, 3, 0.1), "iron")
    m.add(tube(arc_points(0.66, 0, 180, 7, center=hand + V([0, 0.4, 0]), plane="xy"), 0.06, 4), "iron")
    m.add(lathe([(0.42, 0), (0.6, 0.12), (0.78, 0.85), (0.84, 0.9), (0.84, 1.0), (0.68, 1.0), (0.6, 0.75)], 12), "iron", at=hand + V([0, -0.25, 0]),
          smooth=40)
    m.add(cyl(0.68, 0.1, 12), "glow", at=hand + V([0, 0.6, 0]), smooth=50)
    m.end()
    motion.sway(m, "Ladle", 1, 8.0)
    m.animate("attack", "Ladle", "rotation", [(0, (0, 0, 0)), (0.15, (14, 0, 0)), (0.35, (-24, 0, 0)), (0.8, (0, 0, 0))])
    # Левая рука — клешня-разборщик, цепи.
    sh2, el2, hand2 = V([-2.7, body_y + 2.6, -0.8]), V([-4.0, body_y + 2.8, -2.6]), V([-3.6, body_y + 0.6, -4.6])
    m.add(sphere(0.5, 10, 5), "iron", at=sh2, smooth=60)
    m.add(rod(sh2, el2, 0.3, 0.26, 4), "iron")
    m.add(rod(el2, hand2, 0.26, 0.2, 4), "rust")
    m.add(sphere(0.4, 10, 5), "signal", at=el2, smooth=60)
    m.add(sphere(0.4, 8, 4), "iron", at=hand2, smooth=60)
    for dx, dz in ((-0.5, 0.0), (0.5, 0.0), (0.0, 0.45)):
        m.add(tube([hand2 + V([dx * 0.6, 0.0, dz * 0.6]), hand2 + V([dx * 2.0, -0.7, -0.6 + dz * 1.6]), hand2 + V([dx * 0.5, -1.5, -1.1 + dz * 0.6])],
                   (0.2, 0.05), 5), "iron", smooth=40)
    m.add(chain((2.0, body_y + 4.6, 1.6), (3.7, body_y + 2.1, 2.7), 0.9, 7, 0.09), "iron", sym=True)
    return m.fit(height=1.3)


def girder(m: Model, p0, p1, r=0.1, material="iron"):
    m.add(rod(p0, p1, r, seg=4), material)


def hulk_raft():
    """Плот остовов: три разных корпуса бок о бок, стянутых балками и цепями."""
    m = Model("hulk_raft")
    y = 1.5
    rng = np.random.default_rng(11)
    # Средний остов: гранёный корпус с бронированным носом и рёбрами.
    m.add(cbox(1.7, 1.5, 6.6, 0.22), "rust", at=(0, y, 0.2))
    m.add(prism([(-0.85, -0.75), (0.85, -0.75), (0.75, 0.75), (-0.75, 0.75)], 1.2, taper=0.25), "iron", at=(0, y, -3.6), rot=(0, 180, 0))
    for z in (-2.2, -0.6, 1.0, 2.6):
        m.add(cbox(1.82, 1.62, 0.16, 0.06), "iron", at=(0, y, z))
    # Левый остов: цистерна с днищами, обручами и плитой клана.
    m.add(xf(cyl(0.85, 5.2, 14), rot=(90, 0, 0)), "iron", at=(-2.5, y - 0.1, -2.0), smooth=50)
    m.add(xf(dome(0.85, 0.7, 14, 3), rot=(-90, 0, 0)), "iron", at=(-2.5, y - 0.1, -2.0), smooth=50)
    m.add(xf(dome(0.85, 0.45, 14, 3), rot=(90, 0, 0)), "iron", at=(-2.5, y - 0.1, 3.2), smooth=50)
    for z in (-1.6, 0.4, 2.4):
        m.add(torus(0.88, 0.07, 14, 4, plane="xy"), "rust", at=(-2.5, y - 0.1, z))
    m.add(cbox(0.16, 1.3, 2.6, 0.05, at_base=True), "faction", at=(-3.36, y - 0.75, -0.6))
    m.add(cyl(0.3, 0.3, 10), "rust", at=(-2.5, y + 0.7, -0.8), smooth=50)
    m.add(cyl(0.38, 0.08, 10), "signal", at=(-2.5, y + 1.0, -0.8), smooth=50)
    # Правый остов: обтекаемый корпус цвета клана со шпангоутами, рубкой и иллюминаторами.
    m.add(hull([(-2.6, 0.3, 0.3, y + 0.1, 4), (-1.6, 0.85, 0.75, y, 8), (2.6, 0.9, 0.8, y, 8), (3.4, 0.7, 0.6, y, 8)], 12), "faction", at=(2.5, 0, 0.9),
          smooth=40)
    for z in (-0.4, 1.2, 2.8):
        m.add(cbox(1.9, 1.7, 0.16, 0.2), "iron", at=(2.5, y, z + 0.9))
    for z in (-0.3, 0.5, 1.3, 2.9):
        m.add(xf(cyl(0.13, 0.06, 8), rot=(0, 0, -90)), "glow", at=(3.37, y + 0.15, z + 0.4), smooth=50)
    m.add(cbox(1.0, 0.75, 1.5, 0.12, at_base=True), "rust", at=(2.5, y + 0.7, 1.6))
    m.add(box(0.75, 0.2, 0.08, center=True), "glow", at=(2.5, y + 1.2, 0.84))
    m.add(cbox(1.15, 0.1, 1.65, 0.03), "iron", at=(2.5, y + 1.5, 1.6))
    # Поперечные балки, цепи, мостки.
    for z in (-1.8, 0.4, 2.6):
        girder(m, (-3.2, y + 0.5, z - 0.4), (3.2, y + 0.7, z + 0.3), 0.12)
        girder(m, (-3.0, y - 0.8, z), (3.0, y - 0.7, z), 0.1, "rust")
    for z in (-0.7, 1.5):
        girder(m, (-1.7, y + 0.62, z - 1.1), (-0.8, y + 0.66, z + 0.2), 0.06, "rust")
        girder(m, (0.8, y + 0.7, z - 0.9), (1.7, y + 0.72, z + 0.4), 0.06, "rust")
    m.add(chain((-1.7, y + 0.6, -2.8), (-0.85, y + 0.75, -2.6), 0.5, 5, 0.08), "iron")
    m.add(chain((0.85, y + 0.75, -2.4), (1.9, y + 0.6, -1.2), 0.6, 6, 0.08), "iron")
    m.add(chain((-1.7, y + 0.6, 2.4), (-0.85, y + 0.75, 3.0), 0.5, 5, 0.08), "iron")
    # Наваренные плиты, сигнальные полосы, мачта с флажком.
    scrap_pile(m, rng, 7, (0, y + 0.85, 0.5), (0.6, 0.1, 2.6), 0.9, ("rust", "iron", "faction", "rust"))
    m.add(box(1.76, 0.3, 0.5), "signal", at=(0, y + 0.2, -3.0))
    m.add(torus(0.89, 0.12, 14, 4, plane="xy"), "signal", at=(-2.5, y - 0.1, 2.9))
    m.add(rod((0.4, y + 0.7, 1.8), (0.5, y + 3.0, 2.0), 0.06, seg=6), "iron")
    m.add(box(0.05, 0.6, 0.9), "faction", at=(0.5, y + 2.3, 2.5))
    m.add(sphere(0.1, 6, 3), "glow", at=(0.5, y + 3.05, 2.0))
    # Тараны и двигатели.
    for x in (-0.5, 0.5):
        m.add(cone(0.16, 1.0, 6), "iron", at=(x, y - 0.2, -4.1), rot=(-90, 0, 0))
    nozzle(m, (0, y, 3.4), 0.68, 1.1)
    nozzle(m, (-2.5, y - 0.1, 3.5), 0.45, 0.8, "rust")
    nozzle(m, (2.5, y, 4.2), 0.44, 0.8)
    return m.fit(length=0.92, lift=0.04, center=True)


def chain_hulk():
    """Цепной остов: таран с зубьями, грузовой корпус с краном и цистерной, блок двигателей;
    всё на балках и провисающих цепях."""
    m = Model("chain_hulk")
    y = 2.4
    rng = np.random.default_rng(23)
    # Головной остов: тупой таран с зубьями, плита клана, рубка.
    m.add(hull([(-8.2, 0.6, 0.5, y - 0.1, 3), (-7.2, 1.3, 1.0, y, 5), (-4.2, 1.45, 1.15, y, 6), (-3.6, 1.2, 1.0, y, 6)], 16), "rust", smooth=40)
    m.add(cbox(3.1, 0.5, 2.6, 0.14, at_base=True), "faction", at=(0, y + 0.95, -5.9))
    for z in (-6.9, -5.6, -4.4):
        m.add(torus(1.38, 0.08, 16, 4, plane="xy", ry=1.1), "iron", at=(0, y, z))
    for x in (-0.9, -0.3, 0.3, 0.9):
        m.add(cone(0.22, 1.3, 6), "iron", at=(x, y - 0.35, -8.0), rot=(-90, 0, 0))
    m.add(cbox(3.0, 0.35, 0.5, 0.08, at_base=True), "signal", at=(0, y + 0.35, -8.0))
    m.add(cbox(1.15, 0.85, 1.25, 0.14, at_base=True), "iron", at=(0.5, y + 1.4, -5.2))
    m.add(box(0.85, 0.2, 0.08, center=True), "glow", at=(0.5, y + 1.95, -5.84))
    m.add(box(0.08, 0.2, 0.7, center=True), "glow", at=(1.08, y + 1.95, -5.2))
    m.add(rod((0.2, y + 2.25, -4.9), (0.1, y + 3.6, -4.7), 0.04, seg=4), "iron")
    for x in (-1.0, -0.6):
        m.add(xf(cyl(0.16, 0.2, 10), rot=(-90, 0, 0)), "iron", at=(x, y + 1.6, -6.9), smooth=50)
        m.add(xf(cyl(0.12, 0.04, 10), rot=(-90, 0, 0)), "glow", at=(x, y + 1.6, -7.1), smooth=50)
    # Средний остов: длинный грузовой корпус с краном и привязанной цистерной.
    m.add(cbox(2.4, 2.0, 5.6, 0.25), "rust", at=(0.2, y - 0.1, 0.1))
    for z in (-2.0, -0.6, 0.8, 2.2):
        m.add(cbox(2.52, 2.12, 0.16, 0.26), "iron", at=(0.2, y - 0.1, z))
    m.add(cbox(0.16, 1.5, 3.4, 0.05, at_base=True), "faction", at=(1.48, y - 0.9, 0.2))
    m.add(xf(cyl(0.75, 4.4, 14), rot=(90, 0, 0)), "iron", at=(-1.9, y - 0.3, -2.0), smooth=50)
    m.add(xf(dome(0.75, 0.4, 14, 3), rot=(-90, 0, 0)), "iron", at=(-1.9, y - 0.3, -2.0), smooth=50)
    m.add(xf(dome(0.75, 0.4, 14, 3), rot=(90, 0, 0)), "iron", at=(-1.9, y - 0.3, 2.4), smooth=50)
    m.add(cbox(0.12, 1.0, 2.0, 0.04, at_base=True), "faction", at=(-2.65, y - 0.8, 0.0))
    for z in (-1.4, 1.6):
        m.add(torus(0.8, 0.07, 14, 4, plane="xy"), "signal", at=(-1.9, y - 0.3, z))
        girder(m, (-1.9, y + 0.45, z), (0.0, y + 0.9, z), 0.08)
    tower = V([0.4, y + 0.9, 0.8])
    for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
        girder(m, tower + V([dx, 0, dz]), tower + V([dx * 0.5, 2.8, dz * 0.5]), 0.08)
    for k, (a, b) in enumerate((((-0.5, -0.5), (0.5, -0.5)), ((0.5, -0.5), (0.5, 0.5)), ((0.5, 0.5), (-0.5, 0.5)), ((-0.5, 0.5), (-0.5, -0.5)))):
        girder(m, tower + V([a[0] * 0.82, 1.0, a[1] * 0.82]), tower + V([b[0] * 0.64, 2.0, b[1] * 0.64]), 0.045)
    m.add(cbox(0.85, 0.32, 0.85, 0.08, at_base=True), "signal", at=tower + V([0, 2.8, 0]))
    jib = tower + V([0, 3.0, 0])
    girder(m, jib + V([0, 0, 1.4]), jib + V([0, 0.5, -3.4]), 0.1, "signal")
    girder(m, jib + V([0, 0.75, 0.0]), jib + V([0, 0.5, -3.3]), 0.035)
    girder(m, jib + V([0, 0.75, 0.0]), jib + V([0, 0, 1.4]), 0.035)
    girder(m, jib, jib + V([0, 0.75, 0.0]), 0.06)
    m.add(cbox(0.5, 0.5, 0.6, 0.08), "rust", at=jib + V([0, 0, 1.4]))
    m.add(chain(jib + V([0, 0.5, -3.3]), jib + V([0, -1.2, -3.3]), 0.0, 4, 0.09), "iron")
    m.add(torus(0.2, 0.05, 8, 4, arc=250, start=-30, plane="xy"), "iron", at=jib + V([0, -1.4, -3.3]))
    scrap_pile(m, rng, 6, (0.2, y + 1.0, -1.2), (0.8, 0.1, 1.0), 1.0, ("rust", "iron", "faction"))
    # Кормовой остов: блок двигателей с трубами.
    m.add(cbox(3.4, 2.4, 3.2, 0.3), "iron", at=(0, y, 5.9))
    m.add(cbox(3.52, 0.5, 1.2, 0.1, at_base=True), "faction", at=(0, y + 1.0, 5.0))
    for x in (-1.72, 1.72):
        for yy in (-0.5, 0.0, 0.5):
            m.add(box(0.08, 0.16, 1.8, center=True), "rubber", at=(x, y + yy, 6.1))
    for x, yy in ((-0.9, y + 0.5), (0.9, y + 0.5), (-0.9, y - 0.6), (0.9, y - 0.6)):
        nozzle(m, (x, yy, 7.4), 0.58, 1.0, "rust")
    stack(m, (-1.1, y + 1.1, 6.2), 0.26, 2.6, (10, 0, 0))
    stack(m, (1.0, y + 1.1, 6.2), 0.26, 1.9, (10, 0, 0))
    # Сцепки: балки и провисающие цепи между остовами.
    for z0, z1 in ((-3.7, -2.7), (2.9, 4.3)):
        girder(m, (0, y, z0 - 0.3), (0, y, z1 + 0.3), 0.2)
        m.add(cbox(0.7, 0.7, 0.3, 0.08), "signal", at=(0, y, (z0 + z1) / 2))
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
