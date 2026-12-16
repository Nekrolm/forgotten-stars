"""Наследие Ашар: тонкие силуэты из стекла и света, пустые оболочки, парящие осколки.
Материалы: `faction` (бирюза), перламутр, чёрное стекло, прозрачное стекло, `glow`."""

import numpy as np

from figure import biped, fin
from kit import Model, arc_points, box, cone, cyl, dome, hull, lathe, prism, rod, shard, sphere, torus, tube, xf


def husk_body(m: Model, j, scale=1.0, shell="glass"):
    """Оболочка-носитель: ноги-иглы без ступней, пустая грудная клетка со светом внутри."""
    for s in "lr":
        sign = -1 if s == "l" else 1
        m.add(rod(j["hip_" + s], j["knee_" + s], 0.07 * scale, 0.04 * scale, 4), "nacre")
        m.add(rod(j["knee_" + s], j["foot_" + s], 0.05 * scale, 0.006, 4), "nacre")
        m.add(shard(0.05 * scale, 0.22 * scale, 4), "black_glass", at=j["knee_" + s] + np.array([0, -0.06, -0.04]))
        m.add(rod(j["shoulder_" + s], j["elbow_" + s], 0.04 * scale, 0.03 * scale, 4), "nacre")
        m.add(rod(j["elbow_" + s], j["hand_" + s], 0.035 * scale, 0.012, 4), "nacre")
        # Парящий наплечный осколок.
        m.add(shard(0.08 * scale, 0.4 * scale, 3, 0.3), "faction", at=j["shoulder_" + s] + np.array([sign * 0.05, 0.06, 0.02]), rot=(0, 0, -sign * 115))
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(shard(0.15 * scale, 0.36, 4, 0.75, phase=45), "nacre", at=pelvis + np.array([0, -0.28, 0]))
    height = neck[1] - pelvis[1]
    core = pelvis + np.array([0, height * 0.52, -0.02])
    m.add(shard(0.09 * scale, height * 0.55, 4, 0.5), "glow", at=core + np.array([0, -height * 0.27, 0]))
    # Обручи рёбер и позвоночник из чёрного стекла.
    for i, t in enumerate((0.3, 0.52, 0.74)):
        r = (0.15 + 0.045 * i) * scale
        m.add(torus(r, 0.016 * scale, 10, 4, ry=r * 0.72), "nacre", at=pelvis + np.array([0, height * t, 0]), rot=(8, 0, 0))
    m.add(rod(pelvis + np.array([0, 0, 0.1]), neck + np.array([0, 0, 0.06]), 0.03 * scale, 0.022 * scale, 4), "black_glass")
    m.add(lathe([(0.0, 0.0), (0.17 * scale, height * 0.2), (0.27 * scale, height * 0.8), (0.12 * scale, height * 0.98), (0, height)], 6, sz=0.8), shell,
          at=pelvis + np.array([0, 0.02, 0]))
    # Голова — вытянутый осколок с лицевой гранью.
    m.add(shard(0.1 * scale, 0.42 * scale, 5, 0.42), "black_glass", at=neck + np.array([0, -0.02, 0]), rot=(-10, 0, 0))


def glass_husk():
    m = Model("glass_husk")
    j = biped(1.8, shoulder=0.2, hip=0.08, stance=0.11, stride=0.14, hands=[(-0.3, 0.8, -0.22), (0.32, 0.95, -0.3)])
    husk_body(m, j)
    # Кисти-лезвия.
    for s, sign in (("l", -1), ("r", 1)):
        m.add(shard(0.045, 0.6, 3, 0.2), "nacre", at=j["hand_" + s], rot=(-150, sign * 10, 0))
    m.add(shard(0.07, 0.34, 3, 0.3), "faction", at=j["pelvis"] + np.array([0, -0.02, -0.12]), rot=(180, 0, 0))
    m.add(sphere(0.05, 6, 3), "glow", at=j["neck"] + np.array([0, 0.2, -0.09]))
    for sign in (-1, 1):
        m.add(shard(0.035, 0.3, 3, 0.4), "faction", at=j["neck"] + np.array([sign * 0.09, 0.2, 0.08]), rot=(0, 0, -sign * 25))
    return m.fit(height=0.56)


def lightbearer():
    m = Model("lightbearer")
    j = biped(2.0, shoulder=0.23, hip=0.08, stance=0.1, stride=0.05, hands=[(-0.4, 1.35, -0.38), (0.42, 1.2, -0.3)])
    husk_body(m, j, 1.1, shell="nacre")
    # Юбка из парящих стеклянных граней.
    for a in range(0, 360, 60):
        r = np.radians(a + 30)
        m.add(prism([(-0.16, 0), (0.16, 0), (0.24, -0.72), (0.0, -0.95), (-0.24, -0.72)], 0.03), "faction",
              at=(0.3 * np.sin(r), 1.06, 0.3 * np.cos(r)), rot=(0, a + 30, 0), smooth=0)
        m.add(xf(prism([(-0.16, 0), (0.16, 0), (0.24, -0.72), (0.0, -0.95), (-0.24, -0.72)], 0.03), rot=(-16, 0, 0)), "faction",
              at=(0.3 * np.sin(r), 1.06, 0.3 * np.cos(r)), rot=(0, a + 30, 0), smooth=0)
    # Нимб за головой с лучами-осколками.
    halo = j["head"] + np.array([0, 0.08, 0.16])
    m.add(torus(0.34, 0.028, 16, 4, plane="xy"), "glow", at=halo)
    for a in range(0, 360, 45):
        r = np.radians(a)
        m.add(shard(0.04, 0.28, 3, 0.3), "nacre", at=halo + np.array([0.4 * np.cos(r), 0.4 * np.sin(r), 0]), rot=(0, 0, a - 90))
    # Посох со светящимся кристаллом и парящий свет в ладони.
    right, left = j["hand_r"], j["hand_l"]
    m.add(rod((right[0], 0.05, right[2] + 0.05), (right[0], 2.3, right[2] - 0.05), 0.02, seg=4), "black_glass")
    top = np.array([right[0], 2.3, right[2] - 0.05])
    m.add(shard(0.11, 0.5, 4, 0.4), "glow", at=top + np.array([0, 0.02, 0]))
    for a in (0, 120, 240):
        r = np.radians(a)
        m.add(tube([top + np.array([0, -0.1, 0]), top + np.array([0.17 * np.cos(r), 0.1, 0.17 * np.sin(r)]), top + np.array([0.1 * np.cos(r), 0.36, 0.1 * np.sin(r)])], (0.02, 0.008), 4), "nacre")
    m.add(sphere(0.09, 8, 4), "glow", at=left + np.array([0, 0.16, -0.02]))
    m.add(torus(0.14, 0.012, 10, 3), "nacre", at=left + np.array([0, 0.16, -0.02]), rot=(25, 0, 20))
    return m.fit(height=0.78)


def pane(sides, rx, ry, thickness):
    """Зеркало: многоугольная пластина в плоскости XY."""
    a = np.arange(sides) * (2 * np.pi / sides) + np.pi / 2
    return prism(np.stack([rx * np.cos(a), ry * np.sin(a)], axis=1), thickness)


def mirror_strider():
    m = Model("mirror_strider")
    body = np.array([0.0, 6.6, 0.0])
    # Гранёное тело и свет под ним.
    m.add(lathe([(0, -1.3), (1.0, -0.3), (1.25, 0.5), (0.7, 1.5), (0, 2.1)], 6, sz=1.25), "nacre", at=body, smooth=0)
    m.add(shard(0.42, 1.6, 4, 0.3), "glow", at=body + np.array([0, -1.5, 0]), rot=(180, 0, 0))
    m.add(shard(0.4, 2.3, 5, 0.3), "black_glass", at=body + np.array([0, 1.6, -0.5]), rot=(-14, 0, 0))
    # Четыре ноги-ходули из чёрного стекла.
    for hz, kz, fz in ((-0.8, -2.0, -2.5), (0.8, 2.1, 2.7)):
        hip, knee, foot = body + np.array([0.8, 0.0, hz]), body + np.array([2.5, 1.9, kz]), np.array([2.3, 0.0, fz])
        m.add(rod(hip, knee, 0.2, 0.15, 4), "black_glass", sym=True)
        m.add(rod(knee, foot, 0.17, 0.012, 4), "black_glass", sym=True)
        m.add(shard(0.3, 0.9, 4, 0.5), "nacre", at=knee + np.array([0, -0.45, 0]), sym=True)
        m.add(shard(0.14, 0.6, 3, 0.5), "faction", at=knee * 0.5 + foot * 0.5 + np.array([0.25, 0, 0]), sym=True)
    # Зеркала: большое переднее и два боковых, парят вокруг тела.
    m.add(pane(6, 1.7, 2.2, 0.1), "faction", at=body + np.array([0, -0.3, -2.3]), rot=(-12, 0, 0), smooth=0)
    m.add(pane(6, 1.9, 2.4, 0.08), "nacre", at=body + np.array([0, -0.3, -2.2]), rot=(-12, 0, 0), smooth=0)
    for sign in (-1, 1):
        at = body + np.array([sign * 2.5, 1.2, 0.6])
        m.add(pane(5, 1.3, 1.9, 0.1), "faction", at=at, rot=(0, sign * 65, sign * 12), smooth=0)
        m.add(pane(5, 1.45, 2.1, 0.07), "nacre", at=at + np.array([-sign * 0.09, 0, -0.04]), rot=(0, sign * 65, sign * 12), smooth=0)
    m.add(torus(1.75, 0.05, 18, 4), "glow", at=body + np.array([0, -0.1, 0]), rot=(10, 0, 0))
    for a in range(0, 360, 72):
        r = np.radians(a + 20)
        m.add(shard(0.16, 0.9, 3, 0.4), "glass", at=body + np.array([1.75 * np.cos(r), 0.3, 1.75 * np.sin(r)]), rot=(180, 0, 0))
    return m.fit(height=0.9)


def hollow_sovereign():
    m = Model("hollow_sovereign")
    waist = np.array([0.0, 6.0, 0.0])
    # Низ — гранёный клин, не касающийся земли; под ним круг малых осколков.
    m.add(lathe([(0, -5.2), (0.8, -3.0), (1.6, -0.6), (1.2, 0.0)], 6, sz=0.95), "faction", at=waist, smooth=0)
    for a in range(0, 360, 60):
        r = np.radians(a)
        m.add(shard(0.22, 1.1 + 0.4 * ((a // 60) % 2), 3, 0.25), "nacre", at=(2.1 * np.cos(r), 0, 2.1 * np.sin(r)), rot=(0, a, 0))
    for a in range(0, 360, 72):
        r = np.radians(a + 36)
        m.add(prism([(-0.5, 0), (0.5, 0), (0.3, -2.4), (0, -3.1), (-0.3, -2.4)], 0.05), "glass", at=waist + np.array([1.2 * np.sin(r), -0.3, 1.1 * np.cos(r)]), rot=(0, a + 36, 0), smooth=0)
    # Пустая грудь: рёбра вокруг света.
    chest = waist + np.array([0, 2.0, 0])
    m.add(shard(0.5, 2.6, 4, 0.5), "glow", at=waist + np.array([0, 0.6, 0]))
    for i, t in enumerate((0.6, 1.3, 2.0, 2.7)):
        w = 1.0 + 0.22 * i
        ring = np.array([[w * np.sin(np.radians(a)) , waist[1] + t + 0.1 * np.cos(np.radians(a)), -0.85 * w * np.cos(np.radians(a)) * 0.9] for a in np.linspace(20, 180, 8)])
        m.add(tube(ring, (0.035, 0.1), 4), "nacre", sym=True)
    m.add(rod(waist + np.array([0, 0, 0.95]), waist + np.array([0, 3.6, 0.9]), 0.2, 0.15, 4), "black_glass")
    # Плечевой полумесяц и длинные руки.
    crescent = [(-3.0, 0.9), (-2.0, 0.1), (0, -0.25), (2.0, 0.1), (3.0, 0.9), (1.8, 0.75), (0, 0.45), (-1.8, 0.75)]
    m.add(prism(crescent, 0.9, taper=0.8), "nacre", at=waist + np.array([0, 3.3, 0.2]), smooth=0)
    for sign in (-1, 1):
        sh = waist + np.array([sign * 2.2, 3.5, 0.1])
        hand = waist + np.array([sign * 2.6, -0.6, -1.8])
        el = sh + np.array([sign * 0.9, -2.1, 0.5])
        m.add(rod(sh, el, 0.16, 0.12, 4), "black_glass")
        m.add(rod(el, hand, 0.13, 0.07, 4), "black_glass")
        for k in (-1, 0, 1):
            m.add(shard(0.06, 1.0, 3, 0.2), "nacre", at=hand, rot=(-140 + 12 * k, sign * 20 * k, 0))
        m.add(shard(0.32, 1.9, 3, 0.3), "faction", at=sh + np.array([sign * 0.5, 0.1, 0]), rot=(0, 0, -sign * 35))
    m.add(sphere(0.38, 8, 4), "glow", at=waist + np.array([0, 0.0, -2.2]))
    # Голова-маска и корона из осколков.
    head = waist + np.array([0, 4.0, -0.1])
    m.add(shard(0.48, 2.0, 5, 0.45), "black_glass", at=head, rot=(-8, 0, 0))
    m.add(torus(1.05, 0.06, 18, 4, plane="xy"), "glow", at=head + np.array([0, 1.25, 0.5]))
    for i, a in enumerate(range(-75, 76, 25)):
        length = 2.6 - abs(a) / 75 * 1.1
        m.add(shard(0.2, length, 3, 0.25), "faction" if i % 2 == 0 else "nacre", at=head + np.array([np.sin(np.radians(a)) * 1.0, 1.25 + np.cos(np.radians(a)) * 1.0, 0.5]), rot=(0, 0, -a))
    # Крылья: парящие длинные осколки за спиной.
    for sign in (-1, 1):
        for k, (angle, length) in enumerate(((35, 6.0), (62, 5.0), (90, 3.8))):
            m.add(shard(0.42, length, 3, 0.2, sz=0.35), "glass" if k == 1 else "faction",
                  at=waist + np.array([sign * (1.3 + 0.5 * k), 2.6 - 0.5 * k, 1.5 + 0.15 * k]), rot=(0, 0, -sign * angle), smooth=0)
    return m.fit(height=1.4)


def shard_skiff():
    m = Model("shard_skiff")
    y = 1.3
    # Главный осколок ромбического сечения, чуть несимметричный.
    m.add(hull([(-4.8, 0.02, 0.02, y + 0.1, 1), (-1.6, 0.42, 0.3, y, 1.2), (1.0, 0.8, 0.5, y - 0.05, 1.2), (3.2, 0.45, 0.3, y + 0.1, 1.2), (4.4, 0.03, 0.03, y + 0.35, 1)], 8), "faction", smooth=0)
    m.add(hull([(-2.6, 0.03, 0.03, y + 0.2, 1), (-0.6, 0.3, 0.25, y + 0.38, 1.3), (1.6, 0.25, 0.2, y + 0.42, 1.3), (2.6, 0.03, 0.03, y + 0.4, 1)], 6), "black_glass", smooth=0)
    # Парящие боковые лезвия.
    m.add(xf(shard(0.36, 5.4, 3, 0.62, sz=0.4), rot=(-90, 0, 0)), "nacre", at=(1.5, y - 0.2, 3.4), rot=(0, -5, 12), sym=True, smooth=0)
    m.add(xf(shard(0.2, 2.4, 3, 0.6, sz=0.4), rot=(-90, 0, 0)), "glass", at=(2.3, y - 0.35, 3.6), rot=(0, -9, 20), sym=True, smooth=0)
    m.add(fin([(0.0, 0.0), (3.2, 1.5), (2.6, 0.2), (1.4, -0.1)], 0.06), "nacre", at=(0, y + 0.3, 0.6), smooth=0)
    for x, yy, z, length in ((0.9, -0.5, 4.3, 1.6), (0.5, 0.45, 4.6, 1.2), (1.9, 0.1, 4.9, 1.0)):
        m.add(xf(shard(0.13, length, 3, 0.5), rot=(-90, 0, 0)), "nacre", at=(x, y + yy, z), sym=True, smooth=0)
    m.add(fin([(-1.0, 0.0), (1.8, -0.9), (2.4, -0.2), (1.2, 0.1)], 0.05), "black_glass", at=(0, y - 0.3, 0.2), smooth=0)
    m.add(torus(1.25, 0.04, 16, 4, plane="xy"), "glow", at=(0, y, 2.2))
    # Шов света и свет за кормой.
    m.add(rod((0, y + 0.02, -3.0), (0, y - 0.02, 2.6), (0.82, 0.04), (0.5, 0.04), 4, phase=45), "glow")
    m.add(shard(0.3, 1.2, 4, 0.5), "glow", at=(0, y + 0.1, 4.4), rot=(90, 0, 0))
    return m.fit(length=0.95, lift=0.05, center=True)


def nacre_spire():
    m = Model("nacre_spire")
    y = 2.4
    # Шпиль из витков раковины, растущих к корме.
    z = -7.4
    radius = 0.14
    for i in range(8):
        length = 1.25 + i * 0.14
        grown = radius * 1.32 + 0.05
        m.add(xf(lathe([(radius * 0.7, 0), (grown, length * 0.8), (grown * 0.86, length)], 8, phase=i * 9.0), rot=(90, 0, 0)), "nacre", at=(0, y, z), smooth=25)
        m.add(xf(torus(grown * 0.97, 0.05, 8, 4, plane="xy")), "black_glass", at=(0, y, z + length * 0.82), rot=(0, 0, i * 9.0))
        z += length * 0.9
        radius = grown * 0.86
    m.add(xf(cone(0.16, 2.2, 6), rot=(-90, 0, 0)), "black_glass", at=(0, y, -7.2))
    # Устье раковины: свет внутри.
    m.add(sphere(radius * 0.8, 10, 5), "glow", at=(0, y, z - 0.1))
    m.add(xf(torus(radius * 1.25, 0.1, 12, 4, plane="xy")), "nacre", at=(0, y, z + 0.1))
    # Три длинных парящих лепестка вдоль шпиля.
    for a in (90, 210, 330):
        r = np.radians(a)
        petal = xf(shard(0.62, 10.5, 3, 0.7, sz=0.3), rot=(-90, 0, 0))
        m.add(petal, "faction", at=(2.05 * np.cos(r), y + 2.05 * np.sin(r), 5.4), rot=(0, 0, a - 90), smooth=0)
        m.add(xf(shard(0.22, 3.0, 3, 0.5, sz=0.4), rot=(-90, 0, 0)), "glass", at=(2.5 * np.cos(r + 0.5), y + 2.5 * np.sin(r + 0.5), 4.6), rot=(0, 0, a - 60), smooth=0)
    # Кольцо света и малые осколки вокруг середины.
    m.add(torus(2.3, 0.06, 24, 4, plane="xy"), "glow", at=(0, y, 1.2))
    for a in range(30, 390, 60):
        r = np.radians(a)
        m.add(shard(0.14, 0.9, 3, 0.4), "nacre", at=(2.3 * np.cos(r), y + 2.3 * np.sin(r), 1.2), rot=(90, 0, 0))
    return m.fit(length=1.5, lift=0.04, center=True)


UNITS = {
    "glass_husk": glass_husk,
    "lightbearer": lightbearer,
    "mirror_strider": mirror_strider,
    "hollow_sovereign": hollow_sovereign,
    "shard_skiff": shard_skiff,
    "nacre_spire": nacre_spire,
}
