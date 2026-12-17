"""Наследие Ашар: тонкие силуэты из стекла и света, пустые оболочки, парящие осколки.
Материалы: `faction` (бирюза), перламутр, чёрное стекло, прозрачное стекло, `glow`."""

import numpy as np

from figure import biped, fin
import motion
from kit import Model, arc_points, box, cone, cyl, dome, hull, lathe, prism, rod, shard, sphere, torus, tube, xf

V = np.array


def crystal(p0, p1, r, seg=4, waist=0.35, phase=None):
    """Вытянутый кристалл между двумя точками: остриё, самое широкое место на доле `waist`,
    остриё. Конечности и иглы Ашар."""
    p0, p1 = np.asarray(p0, dtype=float), np.asarray(p1, dtype=float)
    return tube([p0, p0 + (p1 - p0) * waist, p1], [r * 0.14, r, r * 0.04], seg, phase=phase)


def husk_body(m: Model, j, scale=1.0, shell="glass"):
    """Оболочка-носитель: кристаллы вместо костей, ноги-иглы без ступней, пустая грудная
    клетка с обручами рёбер и светом внутри, голова-осколок."""
    for s, sign in (("l", -1.0), ("r", 1.0)):
        hip, knee, foot = j["hip_" + s], j["knee_" + s], j["foot_" + s]
        m.add(crystal(hip + V([0, 0.06, 0]), knee + V([0, -0.06, 0]), 0.095 * scale, 4, 0.3), "nacre", smooth=0)
        m.add(crystal(knee + V([0, 0.1, 0]), foot, 0.07 * scale, 4, 0.22), "nacre", smooth=0)
        m.add(shard(0.055 * scale, 0.26 * scale, 4), "black_glass", at=knee + V([0, -0.1, -0.06]), smooth=0)
        sh, el, hand = j["shoulder_" + s], j["elbow_" + s], j["hand_" + s]
        m.add(crystal(sh, el + (el - sh) * 0.12, 0.06 * scale, 4, 0.3), "nacre", smooth=0)
        m.add(crystal(el - (hand - el) * 0.1, hand, 0.05 * scale, 4, 0.25), "nacre", smooth=0)
        # Парящий наплечный осколок, пластина на бедре, шип на локте.
        m.add(shard(0.1 * scale, 0.5 * scale, 3, 0.3), "faction", at=sh + V([sign * 0.06, 0.07, 0.02]), rot=(0, 0, -sign * 115), smooth=0)
        m.add(shard(0.085 * scale, 0.42 * scale, 3, 0.25, sz=0.5), "faction", at=hip + V([sign * 0.08, 0.08, 0]), rot=(180, 0, sign * 12), smooth=0)
        m.add(shard(0.035 * scale, 0.24 * scale, 3, 0.3), "faction", at=el, rot=(120, 0, sign * 30), smooth=0)
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(shard(0.17 * scale, 0.4, 4, 0.75, phase=45), "nacre", at=pelvis + V([0, -0.3, 0]), smooth=0)
    height = neck[1] - pelvis[1]
    core = pelvis + V([0, height * 0.52, -0.02])
    m.add(shard(0.1 * scale, height * 0.6, 4, 0.5), "glow", at=core + V([0, -height * 0.3, 0]), smooth=0)
    # Обручи рёбер и позвоночник из чёрного стекла.
    for i, t in enumerate((0.28, 0.5, 0.72)):
        r = (0.155 + 0.05 * i) * scale
        m.add(torus(r, 0.02 * scale, 14, 4, ry=r * 0.72), "nacre", at=pelvis + V([0, height * t, 0]), rot=(8, 0, 0))
    m.add(rod(pelvis + V([0, 0, 0.1]), neck + V([0, 0, 0.06]), 0.032 * scale, 0.024 * scale, 4), "black_glass")
    m.add(lathe([(0.0, 0.0), (0.18 * scale, height * 0.2), (0.29 * scale, height * 0.8), (0.13 * scale, height * 0.98), (0, height)], 6, sz=0.8), shell,
          at=pelvis + V([0, 0.02, 0]), smooth=0)
    for t in (0.15, 0.4, 0.65, 0.9):
        m.add(shard(0.05 * scale, 0.22 * scale, 3, 0.35), "nacre", at=pelvis + V([0, height * t, 0.13]), rot=(55, 0, 0), smooth=0)
    m.add(torus(0.14 * scale, 0.026 * scale, 10, 4, ry=0.11 * scale), "faction", at=neck + V([0, -0.05, 0]), rot=(12, 0, 0))
    # Голова — вытянутый осколок с лицевой гранью.
    m.add(shard(0.11 * scale, 0.46 * scale, 5, 0.42), "black_glass", at=neck + V([0, -0.02, 0]), rot=(-10, 0, 0), smooth=0)


def glass_husk():
    """Стеклянная оболочка: тонкий пустой носитель, наклонённый вперёд; руки — длинные
    лезвия, за спиной веер осколков, в прозрачной груди свет."""
    m = Model("glass_husk")
    j = biped(1.8, shoulder=0.2, hip=0.08, stance=0.12, stride=0.16, lean=0.1, hands=[(-0.34, 0.78, -0.3), (0.36, 0.98, -0.36)])
    husk_body(m, j)
    # Кисти-лезвия.
    for s, sign in (("l", -1), ("r", 1)):
        m.add(shard(0.055, 0.78, 3, 0.2, sz=0.45), "nacre", at=j["hand_" + s], rot=(-150, sign * 10, 0), smooth=0)
        m.add(shard(0.03, 0.4, 3, 0.25), "faction", at=j["hand_" + s] + V([sign * 0.03, 0.02, 0.0]), rot=(-150, sign * 22, 0), smooth=0)
    m.add(shard(0.08, 0.38, 3, 0.3), "faction", at=j["pelvis"] + V([0, -0.02, -0.12]), rot=(180, 0, 0), smooth=0)
    m.add(shard(0.045, 0.14, 4), "glow", at=j["neck"] + V([0, 0.15, -0.115]), rot=(-10, 0, 0), smooth=0)
    for sign in (-1, 1):
        m.add(shard(0.04, 0.34, 3, 0.4), "faction", at=j["neck"] + V([sign * 0.1, 0.2, 0.08]), rot=(0, 0, -sign * 25), smooth=0)
    # Веер осколков за спиной: остатки того, чем оболочка была раньше.
    back = j["chest"] + V([0, 0.0, 0.2])
    for sign in (-1, 1):
        for k, (angle, length) in enumerate(((28, 0.72), (58, 0.56), (88, 0.4))):
            m.add(xf(shard(0.07, length, 3, 0.25, sz=0.4), rot=(0, 0, -sign * angle)), "faction" if k != 1 else "glass",
                  at=back + V([sign * (0.08 + 0.03 * k), 0.06 - 0.06 * k, 0.03 * k]), rot=(-24, sign * 20, 0), smooth=0)
    return m.fit(height=0.56)


def lightbearer():
    """Светоносец: высокая оболочка в юбке из стеклянных граней, нимб с лучами, посох с
    кристаллом в оправе, свет в ладони."""
    m = Model("lightbearer")
    j = biped(2.0, shoulder=0.23, hip=0.08, stance=0.1, stride=0.05, hands=[(-0.4, 1.35, -0.38), (0.42, 1.2, -0.3)])
    husk_body(m, j, 1.1, shell="nacre")
    # Юбка из стеклянных граней в два слоя: длинные внутренние и короткие наружные.
    panel = [(-0.17, 0), (0.17, 0), (0.25, -0.72), (0.0, -0.97), (-0.25, -0.72)]
    short = [(-0.15, 0), (0.15, 0), (0.2, -0.36), (0.0, -0.56), (-0.2, -0.36)]
    for a in range(0, 360, 45):
        r = np.radians(a + 22.5)
        m.add(xf(prism(panel, 0.035, inset=0.015), rot=(-15, 0, 0)), "faction", at=(0.3 * np.sin(r), 1.07, 0.3 * np.cos(r)), rot=(0, a + 22.5, 0), smooth=0)
    for a in range(0, 360, 60):
        r = np.radians(a)
        m.add(xf(prism(short, 0.035, inset=0.015), rot=(-30, 0, 0)), "faction_light", at=(0.31 * np.sin(r), 1.1, 0.31 * np.cos(r)), rot=(0, a, 0), smooth=0)
    m.add(lathe([(0.2, 0.3), (0.26, 0.95), (0.2, 1.08)], 8, sz=0.9), "black_glass", smooth=0)
    m.add(torus(0.3, 0.03, 14, 4, ry=0.27), "nacre", at=(0, 1.1, 0))
    # Оплечье из перламутра.
    m.add(lathe([(0.34, 0), (0.3, 0.07), (0.16, 0.17), (0.12, 0.19)], 6, sz=0.8), "nacre", at=(0, j["neck"][1] - 0.2, 0.0), smooth=0)
    # Нимб за головой с лучами-осколками.
    halo = j["head"] + V([0, 0.1, 0.17])
    m.begin("Halo", halo)
    m.add(torus(0.36, 0.03, 20, 4, plane="xy"), "glow", at=halo)
    for i, a in enumerate(range(0, 360, 30)):
        r = np.radians(a)
        m.add(shard(0.04, 0.32 if i % 2 == 0 else 0.2, 3, 0.3), "nacre" if i % 2 == 0 else "faction",
              at=halo + V([0.42 * np.cos(r), 0.42 * np.sin(r), 0]), rot=(0, 0, a - 90), smooth=0)
    m.end()
    motion.spin(m, "Halo", 2)
    m.nominal(height=j["head"][1] + 0.55)
    # Посох со светящимся кристаллом в оправе и парящий свет в ладони.
    right, left = j["hand_r"], j["hand_l"]
    m.add(rod((right[0], 0.05, right[2] + 0.05), (right[0], 2.3, right[2] - 0.05), 0.024, seg=4), "black_glass")
    m.add(shard(0.04, 0.2, 4), "nacre", at=(right[0], 0.2, right[2] + 0.045), rot=(180, 0, 0), smooth=0)
    top = V([right[0], 2.3, right[2] - 0.05])
    m.add(shard(0.12, 0.56, 4, 0.4), "glow", at=top + V([0, 0.02, 0]), smooth=0)
    for a in (0, 120, 240):
        r = np.radians(a)
        m.add(tube([top + V([0, -0.1, 0]), top + V([0.19 * np.cos(r), 0.1, 0.19 * np.sin(r)]), top + V([0.11 * np.cos(r), 0.4, 0.11 * np.sin(r)])], (0.024, 0.008), 4), "nacre")
    m.add(torus(0.2, 0.014, 14, 4), "faction", at=top + V([0, 0.24, 0]), rot=(18, 0, 10))
    m.add(sphere(0.09, 10, 5), "glow", at=left + V([0, 0.16, -0.02]), smooth=60)
    m.add(torus(0.14, 0.012, 12, 3), "nacre", at=left + V([0, 0.16, -0.02]), rot=(25, 0, 20))
    m.add(torus(0.17, 0.01, 12, 3), "faction", at=left + V([0, 0.16, -0.02]), rot=(-30, 0, -35))
    return m.fit(height=0.78)


def pane(sides, rx, ry, thickness, bevel=0.0):
    """Зеркало: многоугольная пластина в плоскости XY."""
    a = np.arange(sides) * (2 * np.pi / sides) + np.pi / 2
    plate = prism(np.stack([rx * np.cos(a), ry * np.sin(a)], axis=1), thickness, inset=bevel)
    # Фаска `prism` — на задней грани; зеркало смотрит вперёд, пластина переворачивается.
    return xf(plate, rot=(0, 180, 0)) if bevel else plate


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
        m.add(crystal(hip, knee + (knee - hip) * 0.08, 0.27, 4, 0.3), "black_glass", sym=True, smooth=0)
        m.add(crystal(knee + (knee - foot) * 0.04, foot, 0.22, 4, 0.14), "black_glass", sym=True, smooth=0)
        m.add(shard(0.3, 0.9, 4, 0.5), "nacre", at=knee + np.array([0, -0.45, 0]), sym=True)
        m.add(shard(0.14, 0.6, 3, 0.5), "faction", at=knee * 0.5 + foot * 0.5 + np.array([0.25, 0, 0]), sym=True)
    # Суставы бёдер, гранёный пояс и излучатель под брюхом.
    for hz in (-0.8, 0.8):
        m.add(sphere(0.36, 8, 4), "black_glass", at=body + np.array([0.85, 0.0, hz]), sym=True)
        m.add(torus(0.3, 0.05, 12, 4, plane="zy"), "faction", at=body + np.array([1.05, 0.0, hz]), sym=True)
    m.add(lathe([(1.28, 0.3), (1.38, 0.5), (1.28, 0.7)], 6, sz=1.25), "faction", at=body, smooth=0)
    for a in range(0, 360, 60):
        r = np.radians(a + 30)
        m.add(shard(0.12, 0.7, 3, 0.4), "black_glass", at=body + np.array([1.15 * np.cos(r), 1.0, 1.4 * np.sin(r)]), rot=(0, 0, 0), smooth=0)
    m.add(lathe([(0.5, 0), (0.62, -0.25), (0.3, -0.5)], 6), "black_glass", at=body + np.array([0, -1.0, 0]), smooth=0)
    m.add(shard(0.2, 1.2, 4, 0.3), "glow", at=body + np.array([0, 2.0, 0.2]), smooth=0)
    # Зеркала: большое переднее и два боковых, парят вокруг тела; у каждого оправа,
    # светящаяся кромка и осколки-спутники. Каждое — отдельный узел.
    def mirror(name, at, rot, sides, rx, ry, phase):
        at = np.asarray(at, dtype=float)
        m.begin(name, at)
        m.add(xf(pane(sides, rx, ry, 0.1, bevel=0.06), rot=rot), "faction", at=at, smooth=0)
        m.add(xf(xf(pane(sides, rx * 1.12, ry * 1.1, 0.07), at=(0, 0, 0.06)), rot=rot), "nacre", at=at, smooth=0)
        m.add(xf(xf(pane(sides, rx * 0.6, ry * 0.62, 0.03), at=(0, 0, -0.07)), rot=rot), "faction_light", at=at, smooth=0)
        m.add(xf(xf(shard(0.14, 0.8, 3, 0.4), at=(0, ry * 1.12, 0.05)), rot=rot), "glow", at=at, smooth=0)
        m.add(xf(xf(shard(0.12, 0.7, 3, 0.4), at=(0, -ry * 1.12, 0.05), rot=(180, 0, 0)), rot=rot), "black_glass", at=at, smooth=0)
        m.add(xf(xf(shard(0.3, 0.9, 4, 0.5), at=(0, -0.45, 0.2)), rot=rot), "black_glass", at=at, smooth=0)
        m.end()
        motion.bob(m, name, 0.22, period=4.0, phase=phase)
    mirror("Mirror_Front", body + np.array([0, -0.3, -2.3]), (-12, 0, 0), 6, 1.7, 2.2, 0.0)
    mirror("Mirror_L", body + np.array([-2.5, 1.2, 0.6]), (0, -65, -12), 5, 1.3, 1.9, 2.1)
    mirror("Mirror_R", body + np.array([2.5, 1.2, 0.6]), (0, 65, 12), 5, 1.3, 1.9, 4.2)
    m.begin("Orbit", body + np.array([0, -0.1, 0]))
    m.add(torus(1.75, 0.06, 28, 4), "glow", at=body + np.array([0, -0.1, 0]), rot=(10, 0, 0))
    for a in range(0, 360, 72):
        r = np.radians(a + 20)
        m.add(shard(0.16, 0.9, 3, 0.4), "glass", at=body + np.array([1.75 * np.cos(r), 0.3, 1.75 * np.sin(r)]), rot=(180, 0, 0))
    m.end()
    motion.spin(m, "Orbit", 1)
    return m.fit(height=0.9)


def hollow_sovereign():
    m = Model("hollow_sovereign")
    m.floating = True
    waist = np.array([0.0, 6.0, 0.0])
    # Низ — тяжёлый гранёный клин, не касающийся земли, в поясе из тёмного стекла.
    m.add(lathe([(0, -5.2), (1.0, -3.0), (1.9, -0.7), (1.5, 0.0)], 6, sz=1.0), "faction", at=waist, smooth=0)
    m.add(lathe([(1.95, -0.75), (2.1, -0.4), (1.6, 0.1), (1.45, 0.0)], 6, sz=1.0), "black_glass", at=waist, smooth=0)
    for a in range(0, 360, 120):
        r = np.radians(a + 30)
        m.add(shard(0.3, 1.5, 3, 0.25), "nacre", at=(2.2 * np.cos(r), 0, 2.2 * np.sin(r)), rot=(0, a, 0), smooth=0)
    # Спинной панцирь: половина гранёной чаши за пустой грудью — даёт фигуре толщину сбоку.
    shell = lathe([(1.3, 0.0), (1.9, 1.4), (2.3, 3.0), (1.6, 4.0), (0.6, 4.2)], 8, phase=22.5, sz=1.05)
    back = shell[np.all(shell[:, :, 2] >= 0.35, axis=1)]
    m.add(back, "nacre", at=waist, smooth=0)
    # Изнанка чаши из чёрного стекла: видна спереди сквозь рёбра.
    m.add((back * np.array([0.94, 1.0, 0.94]))[:, ::-1], "black_glass", at=waist, smooth=0)
    m.add(rod(waist + np.array([0, 0, 1.75]), waist + np.array([0, 4.0, 1.45]), 0.24, 0.16, 4), "black_glass")
    for t in (0.6, 1.5, 2.4, 3.3):
        m.add(shard(0.2, 0.9, 3, 0.3), "faction", at=waist + np.array([0, t, 1.85 - t * 0.07]), rot=(70, 0, 0), smooth=0)
    # Пустая грудь: свет и четыре пары рёбер вокруг него.
    m.add(shard(0.6, 3.0, 4, 0.5), "glow", at=waist + np.array([0, 0.5, 0]))
    for i, t in enumerate((0.7, 1.5, 2.3, 3.1)):
        w = 1.15 + 0.25 * i
        rib = np.array([[w * np.sin(np.radians(a)), waist[1] + t + 0.15 * np.cos(np.radians(a)), -0.8 * w * np.cos(np.radians(a))] for a in np.linspace(15, 150, 8)])
        m.add(tube(rib, (0.06, 0.14), 4), "nacre", sym=True)
    # Плечевой полумесяц и длинные руки.
    crescent = [(-3.2, 1.0), (-2.1, 0.1), (0, -0.3), (2.1, 0.1), (3.2, 1.0), (1.9, 0.85), (0, 0.5), (-1.9, 0.85)]
    m.add(prism(crescent, 1.7, taper=0.75), "nacre", at=waist + np.array([0, 3.9, 0.3]), smooth=0)
    m.add(prism([(-1.5, 0.0), (0, -0.25), (1.5, 0.0), (0, 0.3)], 1.9, taper=0.7), "faction", at=waist + np.array([0, 4.05, 0.3]), smooth=0)
    for sign in (-1, 1):
        sh = waist + np.array([sign * 2.4, 4.1, 0.2])
        hand = waist + np.array([sign * 2.7, -0.4, -1.9])
        el = sh + np.array([sign * 0.9, -2.2, 0.6])
        m.add(crystal(sh, el + (el - sh) * 0.1, 0.34, 4, 0.3), "black_glass", smooth=0)
        m.add(crystal(el - (hand - el) * 0.08, hand, 0.27, 4, 0.22), "black_glass", smooth=0)
        m.add(shard(0.3, 0.9, 4, 0.5), "nacre", at=el + np.array([0, -0.45, 0]), smooth=0)
        for k in (-1, 0, 1):
            m.add(shard(0.08, 1.1, 3, 0.2), "nacre", at=hand, rot=(-140 + 12 * k, sign * 20 * k, 0))
        m.add(shard(0.4, 2.0, 4, 0.3), "faction", at=sh + np.array([sign * 0.4, 0.1, 0]), rot=(0, 0, -sign * 40), smooth=0)
    m.begin("Orb", waist + np.array([0, 0.2, -2.3]))
    m.add(sphere(0.42, 12, 6), "glow", at=waist + np.array([0, 0.2, -2.3]), smooth=60)
    m.add(torus(0.62, 0.04, 18, 4), "nacre", at=waist + np.array([0, 0.2, -2.3]), rot=(20, 0, 15))
    m.end()
    motion.bob(m, "Orb", 0.25, period=2.0)
    # Голова-маска с воротом и венец: обруч света и пять лучей.
    head = waist + np.array([0, 4.6, -0.1])
    m.add(lathe([(0.75, 0), (0.95, 0.5), (0.8, 0.55), (0.6, 0.05)], 6), "black_glass", at=head + np.array([0, -0.25, 0.1]), smooth=0)
    m.add(shard(0.55, 2.1, 5, 0.45), "black_glass", at=head, rot=(-8, 0, 0))
    m.add(shard(0.16, 0.7, 3, 0.5), "glow", at=head + np.array([0, 0.75, -0.42]), smooth=0)
    crown = head + np.array([0, 1.3, 0.55])
    m.begin("Crown", crown)
    m.add(torus(1.1, 0.07, 26, 4, plane="xy"), "glow", at=crown)
    for i, a in enumerate(range(-60, 61, 30)):
        length = 2.7 - abs(a) / 60 * 1.0
        m.add(shard(0.24, length, 4, 0.25, sz=0.6), "faction" if i % 2 == 0 else "nacre", at=crown + np.array([np.sin(np.radians(a)) * 1.05, np.cos(np.radians(a)) * 1.05, 0]), rot=(0, 0, -a), smooth=0)
    m.end()
    motion.sway(m, "Crown", 2, 4.0)
    m.nominal(height=head[1] + 2.1)
    # Крылья: по три длинных осколка, развёрнутых веером назад; каждое крыло — узел.
    for name, sign in (("Wing_L", -1), ("Wing_R", 1)):
        root = waist + np.array([sign * 1.4, 2.8, 1.7])
        m.begin(name, root)
        for k, (angle, length, sweep) in enumerate(((30, 6.2, 20), (58, 5.2, 38), (88, 4.0, 55))):
            blade = xf(shard(0.5, length, 4, 0.2, sz=0.5), rot=(0, 0, -sign * angle))
            m.add(xf(blade, rot=(0, -sign * sweep, 0)), "glass" if k == 1 else "faction", at=root + np.array([sign * 0.4 * k, -0.5 * k, 0.3 * k]), smooth=0)
        m.end()
        motion.sway(m, name, 2, 6.0 * sign)
        m.animate("attack", name, "rotation", [(0, (0, 0, 0)), (0.2, (0, sign * 18, -sign * 14)), (0.45, (0, -sign * 8, sign * 6)), (0.8, (0, 0, 0))])
    return m.fit(height=1.4)


def shard_skiff():
    m = Model("shard_skiff")
    y = 1.3
    # Главный осколок ромбического сечения, чуть несимметричный.
    m.add(hull([(-4.8, 0.02, 0.02, y + 0.1, 1), (-1.6, 0.42, 0.3, y, 1.2), (1.0, 0.8, 0.5, y - 0.05, 1.2), (3.2, 0.45, 0.3, y + 0.1, 1.2), (4.4, 0.03, 0.03, y + 0.35, 1)], 8), "faction", smooth=0)
    m.add(hull([(-2.6, 0.03, 0.03, y + 0.2, 1), (-0.6, 0.3, 0.25, y + 0.38, 1.3), (1.6, 0.25, 0.2, y + 0.42, 1.3), (2.6, 0.03, 0.03, y + 0.4, 1)], 6), "black_glass", smooth=0)
    # Носовые накладки из перламутра, киль и гребень из чёрного стекла, грани вдоль бортов.
    m.add(hull([(-4.2, 0.03, 0.03, y + 0.12, 1), (-2.6, 0.3, 0.1, y + 0.22, 1.2), (-1.4, 0.44, 0.08, y + 0.3, 1.2), (-0.8, 0.03, 0.03, y + 0.36, 1)], 6), "nacre", smooth=0)
    m.add(fin([(-3.4, 0.0), (-1.0, -0.55), (2.6, -0.75), (3.6, -0.2), (1.0, -0.05)], 0.07), "black_glass", at=(0, y - 0.22, 0), smooth=0)
    for z, h in ((-0.4, 0.5), (0.5, 0.75), (1.4, 0.95)):
        m.add(fin([(0.0, 0.0), (0.7, h), (0.55, 0.0)], 0.05), "nacre", at=(0, y + 0.42, z), smooth=0)
    for z in (-1.6, -0.4, 0.8, 2.0):
        m.add(xf(shard(0.1, 0.9, 3, 0.5), rot=(-90, 0, 0)), "black_glass", at=(0.5 + 0.1 * (z > 0), y + 0.12, z + 0.45), rot=(0, -8, 0), sym=True, smooth=0)
    m.add(fin([(0.0, 0.0), (3.2, 1.5), (2.6, 0.2), (1.4, -0.1)], 0.06), "nacre", at=(0, y + 0.3, 0.6), smooth=0)
    m.add(fin([(-1.0, 0.0), (1.8, -0.9), (2.4, -0.2), (1.2, 0.1)], 0.05), "black_glass", at=(0, y - 0.3, 0.2), smooth=0)
    # Шов света вдоль корпуса, обруч и венец малых осколков вокруг света за кормой.
    m.add(rod((0, y + 0.02, -3.0), (0, y - 0.02, 2.6), (0.82, 0.04), (0.5, 0.04), 4, phase=45), "glow")
    m.begin("Drive", (0, y + 0.1, 3.9))
    m.add(shard(0.34, 1.4, 4, 0.5), "glow", at=(0, y + 0.1, 4.3), rot=(90, 0, 0))
    m.add(torus(1.25, 0.05, 24, 4, plane="xy"), "glow", at=(0, y, 2.2))
    for a in range(0, 360, 60):
        r = np.radians(a)
        m.add(xf(shard(0.09, 0.8, 3, 0.4), rot=(-90, 0, 0)), "nacre", at=(0.55 * np.cos(r), y + 0.1 + 0.55 * np.sin(r), 4.6), smooth=0)
    m.end()
    motion.spin(m, "Drive", 2)
    # Парящие боковые лезвия со спутниками: по узлу на борт.
    for name, sign in (("Blade_L", -1), ("Blade_R", 1)):
        flip = np.array([sign, 1.0, 1.0])
        m.begin(name, np.array([1.5, y - 0.2, 0.8]) * flip)
        parts = [(xf(xf(shard(0.36, 5.4, 3, 0.62, sz=0.4), rot=(-90, 0, 0)), at=(1.5, y - 0.2, 3.4), rot=(0, -5, 12)), "nacre"),
                 (xf(xf(shard(0.2, 3.4, 3, 0.6, sz=0.4), rot=(-90, 0, 0)), at=(1.56, y - 0.12, 2.6), rot=(0, -5, 12)), "faction_light"),
                 (xf(xf(shard(0.2, 2.4, 3, 0.6, sz=0.4), rot=(-90, 0, 0)), at=(2.3, y - 0.35, 3.6), rot=(0, -9, 20)), "glass")]
        for x, yy, z, length in ((0.9, -0.5, 4.3, 1.6), (0.5, 0.45, 4.6, 1.2), (1.9, 0.1, 4.9, 1.0)):
            parts.append((xf(xf(shard(0.13, length, 3, 0.5), rot=(-90, 0, 0)), at=(x, y + yy, z)), "nacre"))
        for tris, material in parts:
            m.add(tris if sign > 0 else tris[:, ::-1] * flip, material, smooth=0)
        m.end()
        motion.bob(m, name, 0.12, period=2.0, phase=0.0 if sign > 0 else 3.1)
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
        m.add(xf(lathe([(radius * 0.7, 0), (grown * 0.96, length * 0.55), (grown, length * 0.8), (grown * 0.86, length)], 12, phase=i * 9.0), rot=(90, 0, 0)), "nacre", at=(0, y, z), smooth=40)
        m.add(xf(torus(grown * 0.97, 0.05, 12, 4, plane="xy")), "black_glass", at=(0, y, z + length * 0.82), rot=(0, 0, i * 9.0))
        z += length * 0.9
        radius = grown * 0.86
    m.add(xf(cone(0.16, 2.2, 6), rot=(-90, 0, 0)), "black_glass", at=(0, y, -7.2))
    # Устье раковины: свет внутри.
    m.add(sphere(radius * 0.8, 12, 6), "glow", at=(0, y, z - 0.1), smooth=60)
    m.add(xf(torus(radius * 1.25, 0.1, 16, 5, plane="xy")), "nacre", at=(0, y, z + 0.1))
    # Три длинных парящих лепестка вдоль шпиля.
    for a in (90, 210, 330):
        r = np.radians(a)
        petal = xf(shard(0.62, 10.5, 3, 0.7, sz=0.3), rot=(-90, 0, 0))
        m.add(petal, "faction", at=(2.05 * np.cos(r), y + 2.05 * np.sin(r), 5.4), rot=(0, 0, a - 90), smooth=0)
        m.add(xf(shard(0.22, 3.0, 3, 0.5, sz=0.4), rot=(-90, 0, 0)), "glass", at=(2.5 * np.cos(r + 0.5), y + 2.5 * np.sin(r + 0.5), 4.6), rot=(0, 0, a - 60), smooth=0)
    # Кольцо света и малые осколки вокруг середины.
    m.begin("Ring", (0, y, 1.2))
    m.add(torus(2.3, 0.07, 32, 4, plane="xy"), "glow", at=(0, y, 1.2))
    for a in range(30, 390, 60):
        r = np.radians(a)
        m.add(shard(0.14, 0.9, 3, 0.4), "nacre", at=(2.3 * np.cos(r), y + 2.3 * np.sin(r), 1.2), rot=(90, 0, 0))
    m.end()
    motion.spin(m, "Ring", 2)
    return m.fit(length=1.5, lift=0.04, center=True)


UNITS = {
    "glass_husk": glass_husk,
    "lightbearer": lightbearer,
    "mirror_strider": mirror_strider,
    "hollow_sovereign": hollow_sovereign,
    "shard_skiff": shard_skiff,
    "nacre_spire": nacre_spire,
}
