"""Багровый Хор: маски-резонаторы, раструбы, живые машины из кости и меди.
Материалы: `faction` (багрянец), сажа, кость, медь, тусклое золото, `glow`."""

import numpy as np

from figure import biped, cloak, fin
import motion
from kit import (Model, arc_points, box, capsule, cbox, cone, cyl, dome, hull, lathe, prism, rod, sphere, torus, tube, xf)

V = np.array


def bell(throat, mouth, length, flare=2.2, wall=0.1, steps=6, seg=12):
    """Раструб вдоль +Y: полая воронка от горла к устью (внутри тоже поверхность)."""
    outer = []
    for i in range(steps + 1):
        t = i / steps
        outer.append((throat + (mouth - throat) * t ** flare, length * t))
    inner = [(max(r - wall * mouth, throat * 0.4), y) for r, y in reversed(outer[1:])]
    inner[0] = (outer[-1][0] * (1 - wall), length)
    return lathe(outer + inner + [(throat * 0.3, length * 0.12)], seg)


def mask(m: Model, at, r, tilt=0.0, prongs=0.0, seg=12):
    """Маска-резонатор: золотой обод, тёмная воронка, светящаяся сердцевина; лицом в −Z."""
    at = np.asarray(at, dtype=float)
    fine = seg > 12
    m.add(xf(torus(r, r * 0.16, seg, 5, plane="xy", ry=r * 1.15)), "gold", at=at, rot=(tilt, 0, 0))
    m.add(xf(lathe([(r * 0.98, 0), (r * 0.5, r * 0.25), (0.0, r * 0.3)], seg, sz=1.15), rot=(90, 0, 0)), "soot", at=at, rot=(tilt, 0, 0))
    m.add(sphere(r * 0.34, 10 if fine else 6, 5 if fine else 3, sy=1.2), "glow", at=at + np.array([0, 0, r * 0.1]))
    if prongs > 0:
        for sign in (-1, 1):
            m.add(tube([at + np.array([sign * r * 0.55, r * 0.9, 0.02]), at + np.array([sign * r * 0.75, r * 1.6, 0.03]),
                        at + np.array([sign * r * 0.6, r * 1.6 + prongs, 0.03])], (r * 0.14, r * 0.06), 5), "gold")


def blade(length, width, curve=0.35):
    """Изогнутый клинок в координатах (z, y): рукоять в начале, остриё вперёд (−z)."""
    outer = [(-(length * t), curve * length * np.sin(t * np.pi * 0.6) + width * (1 - t) * 0.5) for t in np.linspace(0, 1, 7)]
    inner = [(-(length * t), curve * length * np.sin(t * np.pi * 0.6) - width * (1 - t) * 0.5) for t in np.linspace(1, 0, 7)[1:]]
    return fin(outer + inner, width * 0.12)


def novice():
    """Послушник: сутулая фигура в балахоне со складками, острый капюшон, большая круглая
    маска-резонатор, посох с кольцом, кадильница."""
    m = Model("novice")
    lean = (-7, 0, 0)
    # Тело под балахоном и сам балахон со складками и рваным подолом.
    m.add(lathe([(0.36, 0.05), (0.33, 0.3), (0.24, 0.85), (0.22, 1.12), (0.28, 1.26), (0.18, 1.4)], 12, sz=0.9), "soot", rot=lean, smooth=50)
    m.add(xf(cloak(1.16, 0.0, 0.25, 0.47, a0=-90, a1=270, cols=33, rows=6, folds=9, depth=0.05, thickness=0.03, sz=0.92, ragged=0.07), rot=lean),
          "soot", smooth=60)
    # Наплечная накидка и полоса цвета фракции спереди и сзади.
    m.add(xf(lathe([(0.37, 0), (0.34, 0.08), (0.2, 0.24), (0.15, 0.27)], 12, sz=0.9), rot=lean), "faction", at=(0, 1.08, 0.13), smooth=50)
    m.add(prism([(-0.1, 0.22), (0.0, 0.1), (0.1, 0.22), (0.13, 1.14), (-0.13, 1.14)], 0.03), "faction", at=(0, 0, -0.4), rot=(15, 0, 0))
    m.add(prism([(-0.1, 0.2), (0.0, 0.08), (0.1, 0.2), (0.13, 1.1), (-0.13, 1.1)], 0.03), "faction", at=(0, 0, 0.45), rot=(-4, 0, 0))
    m.add(xf(torus(0.265, 0.022, 12, 4, ry=0.24), rot=lean), "gold", at=(0, 0.95, 0.115))
    # Капюшон с острым верхом, откинутым назад, и маска.
    head = V([0, 1.47, -0.2])
    m.add(xf(lathe([(0.31, 0), (0.33, 0.12), (0.27, 0.3), (0.13, 0.46), (0.0, 0.62)], 12), rot=(-32, 0, 0)), "faction", at=head + V([0, -0.2, 0.14]), smooth=50)
    mask(m, head + V([0, -0.03, -0.2]), 0.23, tilt=-8, seg=16)
    # Широкие рукава, костяные кисти, посох с кольцом-камертоном.
    for sign in (-1, 1):
        m.add(rod((sign * 0.27, 1.2, -0.02), (sign * 0.22, 0.93, -0.4), 0.08, 0.12, 8), "soot", smooth=50)
        m.add(xf(torus(0.115, 0.018, 8, 4, plane="xy"), rot=(40, 0, 0)), "faction", at=(sign * 0.22, 0.93, -0.4))
        m.add(sphere(0.06, 8, 4), "bone", at=(sign * 0.2, 0.9, -0.46), smooth=60)
    m.add(rod((0.2, 0.02, -0.5), (0.2, 1.78, -0.44), 0.024, seg=6), "bone")
    for y in (0.5, 1.3):
        m.add(torus(0.035, 0.012, 6, 4), "copper", at=(0.2, y, -0.5 + 0.06 * y / 1.78))
    m.add(xf(torus(0.15, 0.028, 14, 5, plane="xy")), "copper", at=(0.2, 1.93, -0.44))
    m.add(sphere(0.05, 8, 4), "glow", at=(0.2, 1.93, -0.44), smooth=60)
    # Кадильница на цепочке в левой руке.
    m.add(rod((-0.2, 0.9, -0.46), (-0.2, 0.52, -0.52), 0.008, seg=4), "gold")
    m.add(sphere(0.07, 8, 4, sy=1.2), "copper", at=(-0.2, 0.46, -0.52), smooth=60)
    m.add(sphere(0.035, 6, 3), "glow", at=(-0.2, 0.46, -0.585))
    return m.fit(height=0.5)


def blade_cantor():
    """Певчий клинок: поджарая фигура в выпаде, два длинных серпа, маска с зубцами камертона,
    рёбра поверх груди, веер костяных шипов за плечами, рваный табард."""
    m = Model("blade_cantor")
    h = 1.9
    j = biped(h, shoulder=0.24, hip=0.1, stance=0.22, stride=0.24, lean=0.12, hands=[(-0.64, 1.02, -0.32), (0.6, 1.5, -0.2)])
    for s, sign in (("l", -1.0), ("r", 1.0)):
        hip, knee, ankle, foot = (j[k + s] for k in ("hip_", "knee_", "ankle_", "foot_"))
        m.add(capsule(hip, knee, 0.085, 0.065, 8), "soot", smooth=60)
        m.add(capsule(knee, ankle, 0.062, 0.045, 8), "soot", smooth=60)
        m.add(rod(knee + V([0, 0.08, -0.045]), ankle + V([0, 0.1, -0.035]), (0.07, 0.045), (0.05, 0.03), 6), "copper", smooth=50)
        m.add(cone(0.065, 0.2, 6), "bone", at=knee + V([0, 0.0, -0.06]), rot=(-30, 0, 0))
        m.add(cbox(0.12, 0.08, 0.3, 0.025), "soot", at=foot + V([0, 0.04, -0.07]))
        m.add(cone(0.04, 0.14, 5), "bone", at=foot + V([0, 0.05, -0.2]), rot=(-90, 0, 0))
        sh, el, hand = (j[k + s] for k in ("shoulder_", "elbow_", "hand_"))
        m.add(capsule(sh, el, 0.06, 0.05, 8), "soot", smooth=60)
        m.add(capsule(el, hand, 0.055, 0.045, 8), "copper", smooth=60)
        m.add(sphere(0.055, 8, 4), "bone", at=hand, smooth=60)
        # Наплечник-раковина из кости и шип над ним.
        m.add(xf(dome(0.15, 0.2, 8, 3), rot=(0, 0, -sign * 40)), "bone", at=sh + V([sign * 0.03, 0.0, 0]), smooth=60)
        m.add(cone(0.05, 0.26, 5), "bone", at=sh + V([sign * 0.08, 0.1, 0.02]), rot=(0, 0, -sign * 35))
        # Клинок: поющий серп с золотым обухом.
        m.add(blade(1.05, 0.2), "bone", at=hand + V([0, 0, -0.08]), rot=(sign * 10.0 - 15, sign * -14.0, 0))
        m.add(blade(0.8, 0.07), "gold", at=hand + V([sign * 0.012, 0.05, -0.08]), rot=(sign * 10.0 - 15, sign * -14.0, 0))
        m.add(capsule(hand + V([0, 0, 0.2]), hand + V([0, 0, -0.1]), 0.03, 0.03, 6), "copper")
        m.add(xf(torus(0.05, 0.015, 8, 4, plane="xy")), "gold", at=hand + V([0, 0, -0.1]))
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(cbox(0.3, 0.2, 0.2, 0.05), "soot", at=pelvis + V([0, 0.0, 0]))
    th = neck[1] - pelvis[1] - 0.05
    m.add(lathe([(0.13, 0), (0.115, th * 0.2), (0.2, th * 0.68), (0.21, th * 0.85), (0.12, th)], 10, sx=1.1, sz=0.75), "faction",
          at=pelvis + V([0, 0.08, -0.02]), rot=(-6, 0, 0), smooth=50)
    # Рёбра поверх груди.
    for i in range(4):
        y = pelvis[1] + 0.26 + i * 0.105
        w = 0.14 + i * 0.03
        z = -0.05 - i * 0.03
        m.add(tube([(0, y - 0.05, z - 0.13), (w * 0.8, y, z - 0.11), (w * 1.2, y + 0.03, z + 0.02), (w * 0.75, y + 0.06, z + 0.14)], (0.024, 0.014), 6),
              "bone", sym=True, smooth=60)
    m.add(capsule(pelvis + V([0, 0.2, -0.17]), pelvis + V([0, 0.62, -0.26]), 0.028, 0.035, 6), "bone")
    # Веер костяных шипов за плечами.
    back = j["chest"] + V([0, 0.05, 0.14])
    for x, lift, length in ((0.0, 0.62, 1.0), (0.17, 0.5, 0.8), (0.32, 0.32, 0.6)):
        for sign in ((-1, 1) if x else (1,)):
            tip = back + V([sign * x * 1.9, lift, 0.28])
            m.add(tube([back + V([sign * x * 0.5, 0, 0]), back + V([sign * x * 1.2, lift * 0.55, 0.22]), tip], (0.04, 0.008), 5), "bone")
    # Рваные полосы табарда и пояс.
    m.add(cloak(pelvis[1] + 0.06, 0.3, 0.16, 0.26, a0=215, a1=325, cols=7, rows=4, folds=1.5, depth=0.03, thickness=0.02, ragged=0.2), "faction", smooth=60)
    m.add(cloak(pelvis[1] + 0.06, 0.18, 0.16, 0.34, a0=40, a1=140, cols=9, rows=5, folds=2, depth=0.04, thickness=0.02, sweep=0.14, ragged=0.22), "faction", smooth=60)
    m.add(lathe([(0.15, 0), (0.17, 0.02), (0.17, 0.06), (0.15, 0.08)], 10, sx=1.1, sz=0.8), "gold", at=pelvis + V([0, 0.05, 0]))
    m.add(xf(torus(0.07, 0.02, 10, 4, plane="xy")), "gold", at=pelvis + V([0, 0.08, -0.15]))
    # Голова в саже и маска с высокими зубцами камертона.
    head = j["head"] + V([0, -0.02, 0])
    m.add(sphere(0.12, 10, 5, sy=1.15), "soot", at=head, smooth=60)
    mask(m, head + V([0, 0.0, -0.115]), 0.15, tilt=-5, prongs=0.36, seg=14)
    return m.fit(height=0.76)


def _leg(m, hip, knee, foot, r, material="bone"):
    hip, knee, foot = (np.asarray(p, dtype=float) for p in (hip, knee, foot))
    m.add(capsule(hip, knee, r, r * 0.8, 8), material, sym=True, smooth=60)
    m.add(capsule(knee, foot + np.array([0, r * 1.2, 0]), r * 0.8, r * 0.35, 8), material, sym=True, smooth=60)
    m.add(sphere(r * 1.35, 10, 5), "copper", at=knee, sym=True, smooth=60)
    m.add(torus(r * 1.0, r * 0.18, 8, 4), "gold", at=knee * 0.45 + foot * 0.55 + np.array([0, r * 0.6, 0]), sym=True)
    m.add(cone(r * 0.9, r * 2.2, 6), material, at=foot + np.array([0, r * 2.0, 0]), rot=(180, 0, 0), sym=True)
    m.add(cone(r * 0.5, r * 1.8, 5), material, at=knee + np.array([0, r * 1.0, 0]), sym=True)


def bone_reaper():
    m = Model("bone_reaper")
    # Выгнутый хребет с шипами позвонков.
    spine = [(0, 1.5, 3.9), (0, 2.5, 3.0), (0, 3.3, 1.6), (0, 3.6, 0.0), (0, 3.3, -1.5), (0, 2.7, -2.6), (0, 2.3, -3.3)]
    m.add(tube(spine, [0.12, 0.26, 0.36, 0.4, 0.36, 0.3, 0.22], 8), "bone", smooth=60)
    for p in spine[1:-1]:
        m.add(cone(0.18, 1.2, 5), "bone", at=(p[0], p[1] + 0.25, p[2]), rot=(12, 0, 0))
        m.add(sphere(0.3, 8, 4, sy=0.7), "bone", at=(p[0], p[1] + 0.12, p[2]), smooth=60)
    m.add(cone(0.12, 0.9, 4), "bone", at=spine[0], rot=(110, 0, 0))
    # Медный котёл-брюхо и светящаяся топка.
    m.add(hull([(-2.4, 0.25, 0.3, 2.3), (-1.4, 0.95, 0.85, 2.3), (0.4, 1.15, 1.0, 2.35), (2.0, 0.85, 0.8, 2.2), (2.9, 0.2, 0.25, 2.0)], 14), "copper", smooth=50)
    for z in (-0.6, 0.3, 1.2):
        m.add(cbox(0.56, 0.1, 0.34, 0.03), "glow", at=(0, 1.38, z))
        m.add(cbox(0.7, 0.06, 0.46, 0.02), "gold", at=(0, 1.42, z))
    for z, w in ((-1.0, 1.08), (1.35, 1.06)):
        m.add(xf(torus(w, 0.06, 14, 4, plane="xy", ry=w * 0.9)), "gold", at=(0, 2.32, z))
    m.add(hull([(-1.9, 0.75, 0.45, 3.05, 3), (0.0, 1.0, 0.5, 3.2, 3), (1.9, 0.7, 0.4, 2.95, 3)], 12), "faction", smooth=45)
    # Рёбра.
    for z, w in ((-1.5, 1.15), (-0.7, 1.3), (0.1, 1.4), (0.9, 1.35), (1.7, 1.15)):
        pts = arc_points(w, 95, -55, 7, center=(0, 2.45, z), plane="xy", ry=1.05)
        m.add(tube(pts, (0.11, 0.04), 6), "bone", sym=True, smooth=60)
    # Руки-косы: отведены вперёд, как у богомола; отдельные узлы для замаха.
    shoulder, elbow = np.array([0.8, 3.0, -2.2]), np.array([1.9, 4.9, -3.0])
    for name, sign in (("Scythe_L", -1), ("Scythe_R", 1)):
        flip = np.array([sign, 1, 1])
        m.begin(name, shoulder * flip)
        arm = [capsule(shoulder, elbow, 0.26, 0.2, 8), xf(sphere(0.32, 10, 5), at=elbow)]
        blades = [xf(xf(blade(2.9, 0.6, 0.3), rot=(-42, 0, 0)), at=elbow, rot=(0, 8, 0)),
                  xf(xf(blade(2.6, 0.22, 0.3), rot=(-42, 0, 0)), at=elbow + np.array([0.05, 0.05, 0.02]), rot=(0, 8, 0))]
        for tris, material in ((arm[0], "bone"), (arm[1], "copper"), (blades[0], "bone"), (blades[1], "gold")):
            m.add(tris if sign > 0 else tris * np.array([-1.0, 1.0, 1.0]), material)
        m.end()
        motion.sway(m, name, 0, 5.0, period=2.0, phase=0.0 if sign > 0 else 1.6)
        m.animate("attack", name, "rotation", [(0, (0, 0, 0)), (0.15, (22, 0, 0)), (0.32, (-38, 0, 0)), (0.55, (-20, 0, 0)), (0.8, (0, 0, 0))])
    # Голова: раструб-пасть с маской.
    m.add(xf(bell(0.3, 0.95, 1.5, 1.8, 0.12, seg=16), rot=(-98, 0, 0)), "gold", at=(0, 2.3, -3.1), smooth=50)
    m.add(sphere(0.3, 10, 5), "glow", at=(0, 2.25, -3.9), smooth=60)
    m.add(sphere(0.45, 10, 5), "soot", at=(0, 2.4, -2.9), smooth=60)
    for sign in (-1, 1):
        m.add(cone(0.13, 0.9, 4), "bone", at=(sign * 0.5, 2.9, -3.3), rot=(-40, 0, -sign * 25))
    # Трубы на спине.
    for i, (x, z) in enumerate(((0.45, 1.0), (-0.45, 1.3), (0.4, 2.0), (-0.35, 2.2))):
        m.add(cyl(0.14, 1.3 + 0.35 * (i % 2), 8, top=0.18), "copper", at=(x, 3.2 - i * 0.15, z), rot=(14, 0, 0), smooth=50)
        m.add(xf(cyl(0.2, 0.1, 8), at=(0, 1.3 + 0.35 * (i % 2), 0)), "gold", at=(x, 3.2 - i * 0.15, z), rot=(14, 0, 0))
    # Тело поднято на высоких толстых ногах: четыре сустава-ходули под брюхом.
    m.parts = [(t + np.array([0.0, 1.5, 0.0]), n, mat, node) for t, n, mat, node in m.parts]
    for spec in m.nodes.values():
        spec["pivot"] = spec["pivot"] + np.array([0.0, 1.5, 0.0])
    _leg(m, (1.0, 3.9, -1.4), (2.5, 5.2, -2.0), (2.9, 0, -2.5), 0.32)
    _leg(m, (1.0, 3.8, 1.5), (2.4, 5.0, 2.3), (2.8, 0, 3.0), 0.32)
    for z in (-1.4, 1.5):
        m.add(sphere(0.5, 10, 5), "copper", at=(1.0, 3.85, z), sym=True, smooth=60)
    # Хвост-противовес с шипом.
    m.add(tube([(0, 3.1, 3.8), (0, 2.6, 4.6), (0, 2.9, 5.3)], (0.16, 0.05), 5), "bone")
    m.fit(length=0.98, center=True)
    # Длинная низкая машина: номинальная высота больше габаритной, чтобы арена, приводя
    # отряды уровня к одной высоте, не раздувала жнеца в длину.
    m.hint = ("y", 0.8)
    return m


def rift_voice():
    m = Model("rift_voice")
    body = np.array([0.0, 7.2, 0.3])
    # Три высокие костяные ноги.
    for angle in (-125, -55, 90):
        a = np.radians(angle)
        d = np.array([np.cos(a), 0, np.sin(a)])
        hip, knee, foot = body + d * 1.1 + np.array([0, -0.3, 0]), body + d * 3.3 + np.array([0, 1.6, 0]), d * 4.0
        m.add(capsule(hip, knee, 0.42, 0.34, 8), "bone", smooth=60)
        mid = knee * 0.5 + foot * 0.5 + d * 0.5
        m.add(tube([knee, mid, foot + np.array([0, 0.5, 0])], [0.34, 0.26, 0.16], 8), "bone", smooth=60)
        m.add(sphere(0.56, 10, 5), "copper", at=knee, smooth=60)
        m.add(torus(0.33, 0.07, 8, 4), "gold", at=mid)
        m.add(cone(0.3, 0.8, 6), "bone", at=knee + np.array([0, 0.4, 0]))
        for spread in (-35, 0, 35):
            b = a + np.radians(spread)
            m.add(rod(foot + np.array([0, 0.45, 0]), foot + np.array([np.cos(b) * 1.0, 0.0, np.sin(b) * 1.0]), 0.2, 0.04, 5), "bone")
    # Тело: медный котёл, мантия из полос цвета фракции.
    m.add(sphere(1.55, 16, 8, sy=0.9), "copper", at=body, smooth=60)
    m.add(torus(1.6, 0.14, 16, 5), "gold", at=body)
    for a in range(0, 360, 45):
        r = np.radians(a + 22.5)
        m.add(sphere(0.13, 6, 3), "gold", at=body + np.array([1.52 * np.sin(r), 0.42, 1.52 * np.cos(r)]))
    m.add(cloak(body[1] - 0.15, body[1] - 3.3, 1.45, 1.9, a0=-90, a1=270, cols=37, rows=5, folds=9, depth=0.2, thickness=0.07, ragged=0.22,
                centre=(body[0], body[2])), "faction", smooth=60)
    # Великий раструб: смотрит вперёд и чуть вверх.
    m.begin("Horn", body + np.array([0, 0.9, -0.6]))
    horn = xf(bell(0.55, 3.0, 5.2, 2.0, 0.08, 8, seg=20), rot=(-72, 0, 0))
    m.add(horn, "gold", at=body + np.array([0, 0.9, -0.6]), smooth=50)
    m.add(xf(torus(2.25, 0.12, 20, 5, plane="xy"), rot=(18, 0, 0)), "glow", at=body + np.array([0, 2.25, -5.0]))
    m.add(xf(torus(3.02, 0.1, 20, 4, plane="xy"), rot=(18, 0, 0)), "copper", at=body + np.array([0, 2.5, -5.55]))
    m.add(sphere(0.6, 10, 5), "glow", at=body + np.array([0, 1.5, -2.6]), smooth=60)
    m.end()
    motion.pulse(m, "Horn", 0.035, period=2.0)
    m.animate("attack", "Horn", "scale", [(0, 1.0), (0.12, 1.12), (0.3, 0.97), (0.8, 1.0)])
    m.add(xf(cyl(0.7, 1.2, 12, top=0.55), rot=(-72, 0, 0)), "copper", at=body + np.array([0, 0.6, 0.3]), smooth=50)
    # Костяные дуги, держащие раструб.
    for sign in (-1, 1):
        m.add(tube([body + np.array([sign * 1.2, 0.6, 0]), body + np.array([sign * 2.3, 2.2, -1.8]), body + np.array([sign * 2.6, 2.6, -4.4])], (0.24, 0.1), 6), "bone", smooth=60)
    # Органные трубы за спиной.
    for i, x in enumerate((-1.2, -0.6, 0.0, 0.6, 1.2)):
        height = 4.6 - abs(x) * 1.3
        m.add(cyl(0.24, height, 8, top=0.3), "copper", at=body + np.array([x, 0.4, 1.3 + abs(x) * 0.2]), rot=(10, 0, 0), smooth=50)
        m.add(cyl(0.33, 0.18, 8), "gold", at=body + np.array([x, 0.4 + height * 0.985, 1.3 + abs(x) * 0.2 + height * 0.174]), rot=(10, 0, 0))
        m.add(cyl(0.3, 0.14, 8), "gold", at=body + np.array([x, 0.4 + height * 0.3, 1.3 + abs(x) * 0.2 + height * 0.053]), rot=(10, 0, 0))
    # Маска под раструбом.
    mask(m, body + np.array([0, -0.5, -1.5]), 0.6, tilt=10, seg=16)
    return m.fit(height=1.35)


def herald_corvette():
    m = Model("herald_corvette")
    y = 1.5
    # Корпус-рог: раструб спереди, сужение, медный хвост-двигатель.
    m.add(xf(bell(0.42, 1.35, 4.2, 2.0, 0.1, 8, seg=18), rot=(-90, 0, 0)), "faction", at=(0, y, -0.2), smooth=50)
    m.add(xf(torus(1.33, 0.1, 18, 5, plane="xy")), "gold", at=(0, y, -4.4))
    m.add(xf(torus(0.78, 0.06, 18, 4, plane="xy")), "gold", at=(0, y, -2.9))
    m.add(sphere(0.42, 10, 5), "glow", at=(0, y, -2.4), smooth=60)
    m.add(hull([(-0.6, 0.45, 0.45, y), (0.8, 0.75, 0.7, y), (2.6, 0.6, 0.55, y), (4.3, 0.12, 0.12, y)], 14), "copper", smooth=50)
    for z in (0.5, 1.9):
        m.add(xf(torus(0.72 - (z - 0.5) * 0.06, 0.05, 14, 4, plane="xy")), "gold", at=(0, y, z))
    # Малые раструбы-глашатаи вдоль бортов.
    for z, r in ((-0.2, 0.34), (1.3, 0.28)):
        for a in (0, 180):
            c = np.cos(np.radians(a))
            m.add(xf(bell(0.08, r, 1.3, 2.0, 0.12, 6, seg=12), rot=(-90, 0, 0)), "gold", at=(c * (0.95 - z * 0.08), y, z), smooth=50)
            m.add(sphere(r * 0.3, 6, 3), "glow", at=(c * (0.95 - z * 0.08), y, z - 0.75))
    # Костяные дуги вдоль корпуса.
    for a in (45, 135, 225, 315):
        r = np.radians(a)
        c, s = np.cos(r), np.sin(r)
        pts = [(1.3 * c, y + 1.3 * s, -4.3), (1.45 * c, y + 1.45 * s, -2.6), (1.25 * c, y + 1.25 * s, -0.4), (0.8 * c, y + 0.8 * s, 1.6), (0.5 * c, y + 0.5 * s, 3.0)]
        m.add(tube(pts, [0.1, 0.13, 0.13, 0.1, 0.06], 6), "bone", smooth=60)
        m.add(cone(0.11, 0.8, 5), "bone", at=pts[1], rot=(0, 0, a - 90))
        m.add(cone(0.09, 0.6, 5), "bone", at=pts[2], rot=(0, 0, a - 90))
    # Хвостовые лезвия и сопло.
    m.add(fin([(2.0, 0.3), (4.9, 1.4), (4.6, 0.5), (3.6, 0.2)], 0.07), "bone", at=(0, y, 0))
    m.add(fin([(2.0, -0.3), (4.9, -1.4), (4.6, -0.5), (3.6, -0.2)], 0.07), "bone", at=(0, y, 0))
    m.add(xf(torus(0.55, 0.09, 14, 4, plane="xy")), "glow", at=(0, y, 3.3))
    m.add(xf(bell(0.14, 0.4, 0.8, 1.8, 0.14, 5, seg=12), rot=(90, 0, 0)), "copper", at=(0, y, 4.0), smooth=50)
    return m.fit(length=0.95, lift=0.04, center=True)


def cathedral_cruiser():
    m = Model("cathedral_cruiser")
    y = 2.6
    # Корпус и тёмное брюхо.
    m.add(hull([(-6.4, 0.2, 0.25, y + 0.2), (-4.6, 0.95, 0.8, y), (-1.0, 1.35, 1.0, y), (3.5, 1.25, 1.0, y), (6.2, 0.7, 0.7, y + 0.1)], 16, 2.6), "faction", smooth=50)
    m.add(hull([(-4.0, 0.5, 0.4, y - 0.85), (0.0, 0.85, 0.55, y - 0.95), (4.5, 0.6, 0.4, y - 0.8)], 12), "soot", smooth=50)
    for z in np.linspace(-3.0, 3.6, 5):
        m.add(cbox(0.3, 0.1, 0.5, 0.03), "glow", at=(0, y - 1.42, z))
    # Хребет с позвонками.
    spine = [(0, y + 0.7, -6.0), (0, y + 1.15, -3.5), (0, y + 1.25, 0.0), (0, y + 1.15, 3.5), (0, y + 0.9, 6.3)]
    m.add(tube(spine, [0.16, 0.3, 0.34, 0.3, 0.2], 8), "bone", smooth=60)
    # Рёбра, охватывающие корпус, с висящими концами.
    for i, z in enumerate(np.linspace(-4.4, 3.2, 7)):
        w = 1.55 + 0.25 * np.sin((i + 0.5) / 7 * np.pi)
        pts = arc_points(w, 92, -70, 8, center=(0, y + 0.05, z), plane="xy", ry=1.25)
        m.add(tube(pts, (0.15, 0.05), 6), "bone", sym=True, smooth=60)
        m.add(cone(0.17, 0.7, 5), "bone", at=(0, y + 1.3, z))
        m.add(sphere(0.3, 8, 4, sy=0.7), "bone", at=(0, y + 1.22, z), smooth=60)
    # Ряды органных труб на корме, растущие к хвосту.
    for i, z in enumerate(np.linspace(0.6, 5.4, 6)):
        height = 1.4 + i * 0.55
        for x in (-0.48, 0.48):
            m.add(cyl(0.2, height, 8, top=0.26), "copper", at=(x, y + 0.9, z), smooth=50)
            m.add(cyl(0.29, 0.14, 8), "gold", at=(x, y + 0.9 + height, z))
            m.add(cyl(0.25, 0.1, 8), "gold", at=(x, y + 0.9 + height * 0.35, z))
    # Носовое кольцо-резонатор на костяных спицах.
    ring_at = np.array([0, y + 0.2, -7.0])
    m.add(xf(torus(2.1, 0.17, 24, 6, plane="xy")), "gold", at=ring_at)
    m.begin("Resonator", ring_at)
    m.add(xf(torus(1.75, 0.09, 24, 4, plane="xy")), "glow", at=ring_at)
    for a in range(0, 360, 60):
        m.add(cone(0.12, 0.5, 4), "gold", at=ring_at + np.array([1.5 * np.cos(np.radians(a)), 1.5 * np.sin(np.radians(a)), 0]), rot=(0, 0, a + 90))
    m.end()
    motion.spin(m, "Resonator", 2)
    for a in (30, 150, 270):
        r = np.radians(a)
        m.add(tube([ring_at + np.array([2.0 * np.cos(r), 2.0 * np.sin(r), 0]), (1.1 * np.cos(r), y + 0.2 + 1.1 * np.sin(r), -5.4),
                    (0.5 * np.cos(r), y + 0.1 + 0.5 * np.sin(r), -4.2)], (0.1, 0.16), 5), "bone")
    m.add(sphere(0.4, 10, 5), "glow", at=(0, y + 0.2, -6.3), smooth=60)
    # Кормовые раструбы-двигатели.
    for x, yy in ((-0.6, y - 0.15), (0.6, y - 0.15), (0, y + 0.55)):
        m.add(xf(bell(0.2, 0.62, 1.4, 1.8, 0.12, seg=14), rot=(90, 0, 0)), "copper", at=(x, yy, 6.0), smooth=50)
        m.add(sphere(0.25, 8, 4), "glow", at=(x, yy, 6.7), smooth=60)
    return m.fit(length=1.5, lift=0.04, center=True)


UNITS = {
    "novice": novice,
    "blade_cantor": blade_cantor,
    "bone_reaper": bone_reaper,
    "rift_voice": rift_voice,
    "herald_corvette": herald_corvette,
    "cathedral_cruiser": cathedral_cruiser,
}
