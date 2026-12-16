"""Багровый Хор: маски-резонаторы, раструбы, живые машины из кости и меди.
Материалы: `faction` (багрянец), сажа, кость, медь, тусклое золото, `glow`."""

import numpy as np

from figure import biped, fin
import motion
from kit import Model, arc_points, box, cone, cyl, dome, hull, lathe, prism, rod, sphere, torus, tube, xf


def bell(throat, mouth, length, flare=2.2, wall=0.1, steps=6):
    """Раструб вдоль +Y: полая воронка от горла к устью (внутри тоже поверхность)."""
    outer = []
    for i in range(steps + 1):
        t = i / steps
        outer.append((throat + (mouth - throat) * t ** flare, length * t))
    inner = [(max(r - wall * mouth, throat * 0.4), y) for r, y in reversed(outer[1:])]
    inner[0] = (outer[-1][0] * (1 - wall), length)
    return lathe(outer + inner + [(throat * 0.3, length * 0.12)], 12)


def mask(m: Model, at, r, tilt=0.0, prongs=0.0):
    """Маска-резонатор: золотой обод, тёмная воронка, светящаяся сердцевина; лицом в −Z."""
    at = np.asarray(at, dtype=float)
    m.add(xf(torus(r, r * 0.16, 12, 5, plane="xy", ry=r * 1.15)), "gold", at=at, rot=(tilt, 0, 0))
    m.add(xf(lathe([(r * 0.98, 0), (r * 0.5, r * 0.25), (0.0, r * 0.3)], 12, sz=1.15), rot=(90, 0, 0)), "soot", at=at, rot=(tilt, 0, 0))
    m.add(sphere(r * 0.34, 6, 3, sy=1.2), "glow", at=at + np.array([0, 0, r * 0.1]))
    if prongs > 0:
        for sign in (-1, 1):
            m.add(tube([at + np.array([sign * r * 0.55, r * 0.9, 0.02]), at + np.array([sign * r * 0.75, r * 1.6, 0.03]),
                        at + np.array([sign * r * 0.6, r * 1.6 + prongs, 0.03])], (r * 0.14, r * 0.06), 5), "gold")


def novice():
    m = Model("novice")
    # Сутулая фигура в балахоне: конус из сажи, капюшон и полоса цвета фракции.
    m.add(lathe([(0.44, 0), (0.4, 0.25), (0.27, 0.85), (0.24, 1.12), (0.3, 1.26), (0.2, 1.4)], 8, sz=0.9), "soot", rot=(-7, 0, 0))
    for a in range(0, 360, 45):
        r = np.radians(a + 20)
        m.add(prism([(-0.13, 0), (0.0, -0.1), (0.13, 0), (0.06, 0.5), (-0.06, 0.5)], 0.03), "soot",
              at=(0.4 * np.sin(r), 0.12, 0.36 * np.cos(r)), rot=(0, a + 20, 0))
    m.add(prism([(-0.1, 0.25), (0.0, 0.12), (0.1, 0.25), (0.13, 1.2), (-0.13, 1.2)], 0.03), "faction", at=(0, 0, -0.34), rot=(14, 0, 0))
    head = np.array([0, 1.47, -0.2])
    m.add(xf(dome(0.3, 0.34, 8, 3), rot=(-25, 0, 0)), "faction", at=head + np.array([0, -0.12, 0.2]))
    mask(m, head + np.array([0, 0.0, -0.14]), 0.22, tilt=-8)
    # Руки в рукавах держат посох с камертонным кольцом.
    for sign in (-1, 1):
        m.add(rod((sign * 0.25, 1.18, -0.05), (sign * 0.22, 0.95, -0.38), 0.09, 0.07, 6), "soot")
        m.add(sphere(0.055, 6, 3), "bone", at=(sign * 0.2, 0.93, -0.42))
    m.add(rod((0.2, 0.02, -0.46), (0.2, 1.75, -0.4), 0.022, seg=5), "bone")
    m.add(xf(torus(0.13, 0.025, 10, 4, plane="xy")), "copper", at=(0.2, 1.88, -0.4))
    m.add(rod((-0.2, 0.93, -0.42), (-0.2, 0.55, -0.62), 0.02, 0.005, 4), "bone")
    return m.fit(height=0.5)


def blade(length, width, curve=0.35):
    """Изогнутый клинок в координатах (z, y): рукоять в начале, остриё вперёд (−z)."""
    outer = [(-(length * t), curve * length * np.sin(t * np.pi * 0.6) + width * (1 - t) * 0.5) for t in np.linspace(0, 1, 7)]
    inner = [(-(length * t), curve * length * np.sin(t * np.pi * 0.6) - width * (1 - t) * 0.5) for t in np.linspace(1, 0, 7)[1:]]
    return fin(outer + inner, width * 0.12)


def blade_cantor():
    m = Model("blade_cantor")
    h = 1.9
    j = biped(h, shoulder=0.23, hip=0.1, stance=0.2, stride=0.2, lean=0.1, hands=[(-0.62, 1.05, -0.3), (0.6, 1.45, -0.25)])
    for s in "lr":
        sign = -1 if s == "l" else 1
        m.add(rod(j["hip_" + s], j["knee_" + s], 0.075, 0.055, 6), "soot")
        m.add(rod(j["knee_" + s], j["ankle_" + s], 0.055, 0.04, 6), "soot")
        m.add(rod(j["knee_" + s] + np.array([0, 0.08, -0.04]), j["ankle_" + s] + np.array([0, 0.1, -0.03]), 0.06, 0.035, 5), "copper")
        m.add(cone(0.06, 0.16, 5), "bone", at=j["knee_" + s] + np.array([0, 0.02, -0.05]), rot=(-30, 0, 0))
        m.add(box(0.11, 0.07, 0.28, top=(0.7, 0.6)), "soot", at=j["foot_" + s] + np.array([0, 0, -0.06]))
        m.add(rod(j["shoulder_" + s], j["elbow_" + s], 0.055, 0.045, 6), "soot")
        m.add(rod(j["elbow_" + s], j["hand_" + s], 0.05, 0.04, 6), "copper")
        m.add(sphere(0.05, 6, 3), "bone", at=j["hand_" + s])
        # Наплечник-раковина из кости.
        m.add(xf(dome(0.13, 0.2, 6, 2), rot=(0, 0, -sign * 40)), "bone", at=j["shoulder_" + s] + np.array([sign * 0.03, 0.0, 0]))
        # Клинок: поющий серп.
        m.add(blade(0.95, 0.18), "bone", at=j["hand_" + s] + np.array([0, 0, -0.08]), rot=(sign * 10.0 - 15, sign * -14.0, 0))
        m.add(rod(j["hand_" + s] + np.array([0, 0, 0.16]), j["hand_" + s] + np.array([0, 0, -0.1]), 0.028, seg=5), "copper")
    pelvis = j["pelvis"]
    m.add(box(0.3, 0.2, 0.2, top=1.05), "soot", at=pelvis + np.array([0, -0.1, 0]))
    chest_h = j["neck"][1] - pelvis[1] - 0.05
    m.add(box(0.22, chest_h, 0.17, top=(1.9, 1.3), shift=(0, -0.12)), "faction", at=pelvis + np.array([0, 0.08, 0]))
    # Рёбра поверх груди.
    for i in range(3):
        y = pelvis[1] + 0.3 + i * 0.13
        w = 0.15 + i * 0.035
        z = -0.04 - i * 0.03
        m.add(tube([(0, y - 0.04, z - 0.12), (w * 0.8, y, z - 0.1), (w * 1.15, y + 0.03, z + 0.02), (w * 0.7, y + 0.06, z + 0.13)], (0.022, 0.014), 5), "bone", sym=True)
    # Рваные полосы табарда.
    for x, hem, z, ry in ((0, 0.35, -0.13, 0), (0, 0.25, 0.13, 180), (-0.17, 0.5, 0, 90), (0.17, 0.5, 0, -90)):
        m.add(prism([(-0.09, hem + 0.1), (0.0, hem), (0.09, hem + 0.14), (0.1, 1.0), (-0.1, 1.0)], 0.025), "faction", at=(x, 0, z), rot=(0, ry, 0))
    m.add(box(0.34, 0.06, 0.24), "gold", at=pelvis + np.array([0, 0.07, 0]))
    # Маска с высокими зубцами камертона.
    head = j["head"] + np.array([0, -0.02, 0])
    m.add(sphere(0.115, 8, 4, sy=1.15), "soot", at=head)
    mask(m, head + np.array([0, 0.0, -0.11]), 0.14, tilt=-5, prongs=0.32)
    return m.fit(height=0.76)


def _leg(m, hip, knee, foot, r, material="bone"):
    hip, knee, foot = (np.asarray(p, dtype=float) for p in (hip, knee, foot))
    m.add(rod(hip, knee, r, r * 0.8, 6), material, sym=True)
    m.add(rod(knee, foot + np.array([0, r * 1.2, 0]), r * 0.8, r * 0.35, 6), material, sym=True)
    m.add(sphere(r * 1.35, 8, 4), "copper", at=knee, sym=True)
    m.add(cone(r * 0.9, r * 2.2, 5), material, at=foot + np.array([0, r * 2.0, 0]), rot=(180, 0, 0), sym=True)


def bone_reaper():
    m = Model("bone_reaper")
    # Выгнутый хребет с шипами позвонков.
    spine = [(0, 1.5, 3.9), (0, 2.5, 3.0), (0, 3.3, 1.6), (0, 3.6, 0.0), (0, 3.3, -1.5), (0, 2.7, -2.6), (0, 2.3, -3.3)]
    m.add(tube(spine, [0.12, 0.26, 0.36, 0.4, 0.36, 0.3, 0.22], 6), "bone")
    for p in spine[1:-1]:
        m.add(cone(0.18, 1.2, 4), "bone", at=(p[0], p[1] + 0.25, p[2]), rot=(12, 0, 0))
    m.add(cone(0.12, 0.9, 4), "bone", at=spine[0], rot=(110, 0, 0))
    # Медный котёл-брюхо и светящаяся топка.
    m.add(hull([(-2.4, 0.25, 0.3, 2.3), (-1.4, 0.95, 0.85, 2.3), (0.4, 1.15, 1.0, 2.35), (2.0, 0.85, 0.8, 2.2), (2.9, 0.2, 0.25, 2.0)], 10), "copper")
    for z in (-0.6, 0.3, 1.2):
        m.add(box(0.5, 0.07, 0.3), "glow", at=(0, 1.36, z))
    m.add(hull([(-1.9, 0.75, 0.45, 3.05, 3), (0.0, 1.0, 0.5, 3.2, 3), (1.9, 0.7, 0.4, 2.95, 3)], 8), "faction")
    # Рёбра.
    for z, w in ((-1.5, 1.15), (-0.7, 1.3), (0.1, 1.4), (0.9, 1.35), (1.7, 1.15)):
        pts = arc_points(w, 95, -55, 7, center=(0, 2.45, z), plane="xy", ry=1.05)
        m.add(tube(pts, (0.11, 0.04), 5), "bone", sym=True)
    # Руки-косы: отведены вперёд, как у богомола; отдельные узлы для замаха.
    shoulder, elbow = np.array([0.8, 3.0, -2.2]), np.array([1.9, 4.9, -3.0])
    for name, sign in (("Scythe_L", -1), ("Scythe_R", 1)):
        flip = np.array([sign, 1, 1])
        m.begin(name, shoulder * flip)
        arm = [rod(shoulder, elbow, 0.26, 0.2, 6), xf(sphere(0.3, 8, 4), at=elbow)]
        blades = [xf(xf(blade(2.9, 0.6, 0.3), rot=(-42, 0, 0)), at=elbow, rot=(0, 8, 0)),
                  xf(xf(blade(2.6, 0.22, 0.3), rot=(-42, 0, 0)), at=elbow + np.array([0.05, 0.05, 0.02]), rot=(0, 8, 0))]
        for tris, material in ((arm[0], "bone"), (arm[1], "copper"), (blades[0], "bone"), (blades[1], "gold")):
            m.add(tris if sign > 0 else tris * np.array([-1.0, 1.0, 1.0]), material)
        m.end()
        motion.sway(m, name, 0, 5.0, period=2.0, phase=0.0 if sign > 0 else 1.6)
        m.animate("attack", name, "rotation", [(0, (0, 0, 0)), (0.15, (22, 0, 0)), (0.32, (-38, 0, 0)), (0.55, (-20, 0, 0)), (0.8, (0, 0, 0))])
    # Голова: раструб-пасть с маской.
    m.add(xf(bell(0.3, 0.95, 1.5, 1.8, 0.12), rot=(-98, 0, 0)), "gold", at=(0, 2.3, -3.1))
    m.add(sphere(0.3, 8, 4), "glow", at=(0, 2.25, -3.9))
    for sign in (-1, 1):
        m.add(cone(0.13, 0.9, 4), "bone", at=(sign * 0.5, 2.9, -3.3), rot=(-40, 0, -sign * 25))
    # Трубы на спине.
    for i, (x, z) in enumerate(((0.45, 1.0), (-0.45, 1.3), (0.4, 2.0), (-0.35, 2.2))):
        m.add(cyl(0.14, 1.3 + 0.35 * (i % 2), 6, top=0.18), "copper", at=(x, 3.2 - i * 0.15, z), rot=(14, 0, 0))
    # Тело поднято на высоких толстых ногах: четыре сустава-ходули под брюхом.
    m.parts = [(t + np.array([0.0, 1.5, 0.0]), n, mat, node) for t, n, mat, node in m.parts]
    for spec in m.nodes.values():
        spec["pivot"] = spec["pivot"] + np.array([0.0, 1.5, 0.0])
    _leg(m, (1.0, 3.9, -1.4), (2.5, 5.2, -2.0), (2.9, 0, -2.5), 0.32)
    _leg(m, (1.0, 3.8, 1.5), (2.4, 5.0, 2.3), (2.8, 0, 3.0), 0.32)
    for z in (-1.4, 1.5):
        m.add(sphere(0.5, 8, 4), "copper", at=(1.0, 3.85, z), sym=True)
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
        m.add(rod(hip, knee, 0.42, 0.34, 6), "bone")
        mid = knee * 0.5 + foot * 0.5 + d * 0.5
        m.add(tube([knee, mid, foot + np.array([0, 0.5, 0])], [0.34, 0.26, 0.16], 6), "bone")
        m.add(sphere(0.55, 8, 4), "copper", at=knee)
        m.add(cone(0.3, 0.7, 5), "bone", at=knee + np.array([0, 0.4, 0]))
        for spread in (-35, 0, 35):
            b = a + np.radians(spread)
            m.add(rod(foot + np.array([0, 0.45, 0]), foot + np.array([np.cos(b) * 1.0, 0.0, np.sin(b) * 1.0]), 0.2, 0.04, 5), "bone")
    # Тело: медный котёл, мантия из полос цвета фракции.
    m.add(sphere(1.55, 12, 6, sy=0.9), "copper", at=body)
    m.add(torus(1.6, 0.14, 12, 5), "gold", at=body)
    for a in range(0, 360, 40):
        r = np.radians(a)
        length = 2.6 + 0.7 * ((a // 40) % 2)
        m.add(prism([(-0.42, 0), (0.42, 0), (0.3, -length), (0, -length - 0.5), (-0.3, -length)], 0.06), "faction",
              at=body + np.array([1.5 * np.sin(r), -0.1, 1.5 * np.cos(r)]), rot=(0, a, 0))
    # Великий раструб: смотрит вперёд и чуть вверх.
    m.begin("Horn", body + np.array([0, 0.9, -0.6]))
    horn = xf(bell(0.55, 3.0, 5.2, 2.0, 0.08, 7), rot=(-72, 0, 0))
    m.add(horn, "gold", at=body + np.array([0, 0.9, -0.6]))
    m.add(xf(torus(2.25, 0.12, 16, 5, plane="xy"), rot=(18, 0, 0)), "glow", at=body + np.array([0, 2.25, -5.0]))
    m.add(sphere(0.6, 8, 4), "glow", at=body + np.array([0, 1.5, -2.6]))
    m.end()
    motion.pulse(m, "Horn", 0.035, period=2.0)
    m.animate("attack", "Horn", "scale", [(0, 1.0), (0.12, 1.12), (0.3, 0.97), (0.8, 1.0)])
    m.add(xf(cyl(0.7, 1.2, 8, top=0.55), rot=(-72, 0, 0)), "copper", at=body + np.array([0, 0.6, 0.3]))
    # Костяные дуги, держащие раструб.
    for sign in (-1, 1):
        m.add(tube([body + np.array([sign * 1.2, 0.6, 0]), body + np.array([sign * 2.3, 2.2, -1.8]), body + np.array([sign * 2.6, 2.6, -4.4])], (0.24, 0.1), 5), "bone")
    # Органные трубы за спиной.
    for i, x in enumerate((-1.2, -0.6, 0.0, 0.6, 1.2)):
        height = 4.6 - abs(x) * 1.3
        m.add(cyl(0.24, height, 6, top=0.3), "copper", at=body + np.array([x, 0.4, 1.3 + abs(x) * 0.2]), rot=(10, 0, 0))
        m.add(cyl(0.33, 0.18, 6), "gold", at=body + np.array([x, 0.4 + height * 0.985, 1.3 + abs(x) * 0.2 + height * 0.174]), rot=(10, 0, 0))
    # Маска под раструбом.
    mask(m, body + np.array([0, -0.5, -1.5]), 0.6, tilt=10)
    return m.fit(height=1.35)


def herald_corvette():
    m = Model("herald_corvette")
    y = 1.5
    # Корпус-рог: раструб спереди, сужение, медный хвост-двигатель.
    m.add(xf(bell(0.42, 1.35, 4.2, 2.0, 0.1, 7), rot=(-90, 0, 0)), "faction", at=(0, y, -0.2))
    m.add(xf(torus(1.33, 0.1, 16, 5, plane="xy")), "gold", at=(0, y, -4.4))
    m.add(sphere(0.42, 8, 4), "glow", at=(0, y, -2.4))
    m.add(hull([(-0.6, 0.45, 0.45, y), (0.8, 0.75, 0.7, y), (2.6, 0.6, 0.55, y), (4.3, 0.12, 0.12, y)], 10), "copper")
    # Костяные дуги вдоль корпуса.
    for a in (45, 135, 225, 315):
        r = np.radians(a)
        c, s = np.cos(r), np.sin(r)
        pts = [(1.3 * c, y + 1.3 * s, -4.3), (1.45 * c, y + 1.45 * s, -2.6), (1.25 * c, y + 1.25 * s, -0.4), (0.8 * c, y + 0.8 * s, 1.6), (0.5 * c, y + 0.5 * s, 3.0)]
        m.add(tube(pts, [0.1, 0.13, 0.13, 0.1, 0.06], 5), "bone")
        m.add(cone(0.11, 0.8, 4), "bone", at=pts[1], rot=(0, 0, a - 90))
    # Хвостовые лезвия и сопло.
    m.add(fin([(2.0, 0.3), (4.9, 1.4), (4.6, 0.5), (3.6, 0.2)], 0.07), "bone", at=(0, y, 0))
    m.add(fin([(2.0, -0.3), (4.9, -1.4), (4.6, -0.5), (3.6, -0.2)], 0.07), "bone", at=(0, y, 0))
    m.add(xf(torus(0.55, 0.09, 10, 4, plane="xy")), "glow", at=(0, y, 3.3))
    return m.fit(length=0.95, lift=0.04, center=True)


def cathedral_cruiser():
    m = Model("cathedral_cruiser")
    y = 2.6
    # Корпус и тёмное брюхо.
    m.add(hull([(-6.4, 0.2, 0.25, y + 0.2), (-4.6, 0.95, 0.8, y), (-1.0, 1.35, 1.0, y), (3.5, 1.25, 1.0, y), (6.2, 0.7, 0.7, y + 0.1)], 12, 2.6), "faction")
    m.add(hull([(-4.0, 0.5, 0.4, y - 0.85), (0.0, 0.85, 0.55, y - 0.95), (4.5, 0.6, 0.4, y - 0.8)], 8), "soot")
    # Хребет с позвонками.
    spine = [(0, y + 0.7, -6.0), (0, y + 1.15, -3.5), (0, y + 1.25, 0.0), (0, y + 1.15, 3.5), (0, y + 0.9, 6.3)]
    m.add(tube(spine, [0.16, 0.3, 0.34, 0.3, 0.2], 6), "bone")
    # Рёбра, охватывающие корпус, с висящими концами.
    for i, z in enumerate(np.linspace(-4.4, 3.2, 7)):
        w = 1.55 + 0.25 * np.sin((i + 0.5) / 7 * np.pi)
        pts = arc_points(w, 92, -70, 8, center=(0, y + 0.05, z), plane="xy", ry=1.25)
        m.add(tube(pts, (0.15, 0.05), 5), "bone", sym=True)
        m.add(cone(0.17, 0.7, 4), "bone", at=(0, y + 1.3, z))
    # Ряды органных труб на корме, растущие к хвосту.
    for i, z in enumerate(np.linspace(0.6, 5.4, 6)):
        height = 1.4 + i * 0.55
        for x in (-0.48, 0.48):
            m.add(cyl(0.2, height, 6, top=0.26), "copper", at=(x, y + 0.9, z))
            m.add(cyl(0.29, 0.14, 6), "gold", at=(x, y + 0.9 + height, z))
    # Носовое кольцо-резонатор на костяных спицах.
    ring_at = np.array([0, y + 0.2, -7.0])
    m.add(xf(torus(2.1, 0.17, 20, 5, plane="xy")), "gold", at=ring_at)
    m.begin("Resonator", ring_at)
    m.add(xf(torus(1.75, 0.09, 20, 4, plane="xy")), "glow", at=ring_at)
    for a in range(0, 360, 60):
        m.add(cone(0.12, 0.5, 4), "gold", at=ring_at + np.array([1.5 * np.cos(np.radians(a)), 1.5 * np.sin(np.radians(a)), 0]), rot=(0, 0, a + 90))
    m.end()
    motion.spin(m, "Resonator", 2)
    for a in (30, 150, 270):
        r = np.radians(a)
        m.add(tube([ring_at + np.array([2.0 * np.cos(r), 2.0 * np.sin(r), 0]), (1.1 * np.cos(r), y + 0.2 + 1.1 * np.sin(r), -5.4),
                    (0.5 * np.cos(r), y + 0.1 + 0.5 * np.sin(r), -4.2)], (0.1, 0.16), 5), "bone")
    m.add(sphere(0.4, 8, 4), "glow", at=(0, y + 0.2, -6.3))
    # Кормовые раструбы-двигатели.
    for x, yy in ((-0.6, y - 0.15), (0.6, y - 0.15), (0, y + 0.55)):
        m.add(xf(bell(0.2, 0.62, 1.4, 1.8, 0.12), rot=(90, 0, 0)), "copper", at=(x, yy, 6.0))
        m.add(sphere(0.25, 6, 3), "glow", at=(x, yy, 6.7))
    return m.fit(length=1.5, lift=0.04, center=True)


UNITS = {
    "novice": novice,
    "blade_cantor": blade_cantor,
    "bone_reaper": bone_reaper,
    "rift_voice": rift_voice,
    "herald_corvette": herald_corvette,
    "cathedral_cruiser": cathedral_cruiser,
}
