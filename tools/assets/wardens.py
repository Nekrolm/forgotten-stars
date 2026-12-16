"""Конклав Стражей: герметичные латы, фонари вместо лиц, корабли-маяки.
Материалы: `faction` (кобальт), эмаль, латунь, тёмная сталь, `glow` (свет фонарей)."""

import numpy as np

from figure import biped, fin
import motion
from kit import Model, arc_points, box, cone, cyl, dome, hull, lathe, prism, rod, sphere, torus, tube, xf


def lantern(m: Model, at, r, h, seg=6, spire=1.0, cage=True):
    """Фонарь: латунное основание, светящийся цилиндр, прутья клетки, колпак со шпилем."""
    x, y, z = at
    m.add(cyl(r * 1.15, h * 0.12, seg), "brass", at=(x, y, z))
    m.add(cyl(r * 0.85, h * 0.6, seg), "glow", at=(x, y + h * 0.12, z))
    if cage:
        for i in range(seg):
            a = np.radians(i * 360.0 / seg)
            px, pz = x + r * np.cos(a), z + r * np.sin(a)
            m.add(rod((px, y + h * 0.1, pz), (px, y + h * 0.74, pz), r * 0.09, seg=4), "brass")
    m.add(lathe([(r * 1.25, 0), (r * 0.5, h * 0.16), (r * 0.18, h * 0.24), (r * 0.1, h * 0.24 + r * 1.6 * spire),
                 (0, h * 0.28 + r * 2.4 * spire)], seg), "brass", at=(x, y + h * 0.72, z))


def arch(width, height, point=0.45, n=5):
    """Стрельчатая арка: многоугольник в плоскости XY с основанием на y = 0."""
    w = width / 2
    straight = height * (1 - point)
    left = [(-w + w * (1 - np.cos(t)) * 1.0, straight + height * point * np.sin(t)) for t in np.linspace(0, np.pi / 2, n)]
    pts = [(-w, 0), (w, 0), (w, straight)]
    pts += [(-x, y) for x, y in reversed(left[1:-1])]
    pts += [(0, height)]
    pts += [(x, y) for x, y in reversed(left[1:-1])]
    pts += [(-w, straight)]
    return pts


def trooper(m: Model, heavy: bool):
    h = 1.95 if heavy else 1.85
    width = 1.35 if heavy else 1.0
    if heavy:
        hands = [(-0.42, 1.12, -0.38), (0.5, 1.2, -0.25)]
    else:
        hands = [(-0.3, 1.05, -0.35), (0.42, 1.25, -0.2)]
    j = biped(h, shoulder=0.25 * width, hip=0.11 * width, stance=0.16 * width, stride=0.1, hands=hands)
    limb = 0.06 * width
    for s in "lr":
        sign = -1 if s == "l" else 1
        m.add(rod(j["hip_" + s], j["knee_" + s], limb * 1.25, limb, 6), "steel")
        m.add(rod(j["knee_" + s], j["ankle_" + s], limb * 0.95, limb * 0.75, 6), "steel")
        # Наголенник и наколенник из эмали, сапог.
        shin_top = j["knee_" + s] + np.array([0, 0.06, -0.02])
        m.add(rod(shin_top, j["ankle_" + s] + np.array([0, 0.05, -0.03]), (limb * 1.25, limb * 1.1), (limb, limb * 0.9), 4), "enamel")
        m.add(sphere(limb * 1.2, 8, 4), "brass", at=j["knee_" + s] + np.array([0, 0, -0.04]))
        m.add(box(limb * 2.4, 0.1, 0.3, top=(0.8, 0.7), shift=(0, 0.03)), "steel", at=j["foot_" + s] + np.array([0, 0, -0.05]))
        # Руки.
        m.add(rod(j["shoulder_" + s], j["elbow_" + s], limb, limb * 0.85, 6), "steel")
        m.add(rod(j["elbow_" + s], j["hand_" + s], (limb * 1.1, limb * 1.0), limb * 0.8, 4), "enamel")
        m.add(sphere(limb * 1.0, 6, 3), "steel", at=j["hand_" + s])
        # Наплечник: у латника крупный, с латунной каймой.
        at = j["shoulder_" + s] + np.array([sign * 0.05, 0.0, 0.0])
        if heavy:
            # У латника — стоячие стрельчатые щитки на плечах с латунной каймой.
            plate = xf(prism(arch(0.36, 0.5, 0.5, 4), 0.05), rot=(0, 90, 0))
            m.add(plate, "enamel", at=at + np.array([sign * 0.1, -0.12, 0]), rot=(0, 0, -sign * 16))
            rim = xf(prism(arch(0.42, 0.56, 0.5, 4), 0.03), rot=(0, 90, 0))
            m.add(rim, "brass", at=at + np.array([sign * 0.075, -0.14, 0]), rot=(0, 0, -sign * 16))
            m.add(box(0.26, 0.2, 0.3, top=(0.8, 0.85)), "faction", at=at + np.array([sign * 0.0, -0.22, 0]))
        else:
            m.add(xf(dome(0.12, 0.07, 8, 2), rot=(0, 0, -sign * 18)), "enamel", at=at)
    # Таз, корпус, кираса.
    pelvis = j["pelvis"]
    m.add(box(0.36 * width, 0.2, 0.26, top=(1.1, 1.0)), "steel", at=pelvis + np.array([0, -0.1, 0]))
    chest_h = j["neck"][1] - pelvis[1] - 0.08
    # Кираса — гранёная бочка с талией и выпуклой грудью, а не брус: киль и латунное ребро спереди.
    deep = 0.82 * (1.15 if heavy else 1.0)
    m.add(lathe([(0.16, 0), (0.15, chest_h * 0.18), (0.24, chest_h * 0.62), (0.26, chest_h * 0.82), (0.17, chest_h)], 8, phase=22.5, sx=width, sz=deep),
          "enamel", at=pelvis + np.array([0, 0.08, 0]), smooth=20)
    m.add(prism([(-0.035, 0.05), (0.035, 0.05), (0.06, chest_h * 0.8), (0, chest_h * 0.95), (-0.06, chest_h * 0.8)], 0.05), "brass",
          at=pelvis + np.array([0, 0.08, -0.25 * deep]), rot=(6, 0, 0), smooth=0)
    m.add(lathe([(0.262, 0), (0.275, 0.03), (0.262, 0.06)], 8, phase=22.5, sx=width, sz=deep), "brass", at=pelvis + np.array([0, 0.08 + chest_h * 0.78, 0]))
    for sign in (-1, 1):
        m.add(box(0.07, chest_h * 0.34, 0.03), "faction", at=pelvis + np.array([sign * 0.13 * width, 0.08 + chest_h * 0.42, -0.215 * deep]), rot=(8, 0, 0), smooth=0)
    # Табард: длинное полотнище цвета фракции спереди и сзади.
    hem = 0.42 if heavy else 0.3
    m.add(prism([(-0.13 * width, hem), (0.13 * width, hem), (0.17 * width, 1.38 * h / 1.85), (-0.17 * width, 1.38 * h / 1.85)], 0.03),
          "faction", at=(0, 0, -0.165 * (1.15 if heavy else 1.0)), rot=(4, 0, 0))
    m.add(prism([(-0.2 * width, hem + 0.05), (0, hem - 0.1), (0.2 * width, hem + 0.05), (0.22 * width, 1.45 * h / 1.85), (-0.22 * width, 1.45 * h / 1.85)], 0.03),
          "faction", at=(0, 0, 0.17 * (1.15 if heavy else 1.0)), rot=(-6, 0, 0))
    m.add(box(0.4 * width, 0.07, 0.3), "brass", at=pelvis + np.array([0, 0.06, 0]))
    # Высокий ворот и голова-фонарь.
    neck = j["neck"]
    collar = 0.17 * (1.2 if heavy else 1.0)
    # Ворот и капюшон-отражатель из тёмной стали: свет фонаря читается на тёмном, а не на эмали.
    m.add(lathe([(collar * 0.8, 0), (collar, 0.1), (collar * 1.05, 0.2), (collar * 0.9, 0.2), (collar * 0.8, 0.02)], 8), "steel", at=neck + np.array([0, -0.06, 0]))
    hood = lathe([(collar * 0.95, 0), (collar * 1.0, 0.2), (collar * 0.7, 0.36), (collar * 0.6, 0.36), (collar * 0.85, 0.2), (collar * 0.8, 0)], 8, phase=22.5)
    m.add(hood[np.all(hood[:, :, 2] >= -0.02, axis=1)], "steel", at=neck + np.array([0, 0.1, 0.02]), smooth=20)
    m.nominal(height=neck[1] + 0.5)
    lantern(m, neck + np.array([0, 0.05, 0]), 0.1 if heavy else 0.09, 0.3, 6, spire=1.2 if heavy else 0.6)
    # Ранец.
    m.add(box(0.26 * width, 0.36, 0.14, top=0.8), "steel", at=(0, j["chest"][1] - 0.15, 0.2))
    m.add(cyl(0.035, 0.3, 6), "brass", at=(0.08 * width, j["chest"][1] + 0.1, 0.24))
    left, right = j["hand_l"], j["hand_r"]
    if heavy:
        # Башенный щит стрельчатой формы и алебарда-светоч.
        shield_at = left + np.array([-0.06, -0.72, -0.1])
        m.add(prism(arch(0.62, 1.35, 0.4), 0.05), "enamel", at=shield_at, rot=(0, 20, 0))
        m.add(prism(arch(0.5, 1.2, 0.4), 0.05), "faction", at=shield_at + np.array([-0.012, 0.06, -0.03]), rot=(0, 20, 0))
        m.add(xf(dome(0.09, 0.06, 8, 2), rot=(-90, 20, 0)), "brass", at=shield_at + np.array([-0.03, 0.7, -0.07]))
        m.add(rod((right[0], 0.02, right[2] + 0.02), (right[0], 2.5, right[2] - 0.06), 0.022, seg=6), "brass")
        tip = np.array([right[0], 2.5, right[2] - 0.06])
        m.add(fin([(-0.34, -0.42), (-0.05, -0.5), (0.0, 0.0), (-0.03, 0.3), (-0.12, -0.1)], 0.025), "steel", at=tip + np.array([0, 0, 0.0]))
        m.add(sphere(0.06, 6, 3), "glow", at=tip + np.array([0, -0.55, 0]))
        m.add(torus(0.07, 0.018, 8, 4), "brass", at=tip + np.array([0, -0.55, 0]))
        # Гребень из эмали за фонарём.
        m.add(fin([(0.0, 0.0), (0.2, 0.05), (0.22, 0.55), (0.1, 0.62), (0.06, 0.2)], 0.03), "enamel", at=neck + np.array([0, 0.05, 0.1]))
    else:
        # Шест с подвесным фонарём и короткий карабин.
        base = np.array([right[0] + 0.02, 0.02, right[2]])
        top = np.array([right[0], 2.35, right[2] - 0.05])
        m.add(rod(base, top, 0.018, seg=6), "brass")
        m.add(tube([top, top + np.array([0, 0.1, -0.12]), top + np.array([0, 0.02, -0.26])], 0.014, 5), "brass")
        hook = top + np.array([0, 0.02, -0.26])
        m.begin("Lantern", hook)
        m.add(rod(hook, hook + np.array([0, -0.1, 0]), 0.008, seg=4), "brass")
        lantern(m, top + np.array([0, -0.36, -0.26]), 0.075, 0.26, 6, spire=0.3, cage=False)
        m.end()
        motion.sway(m, "Lantern", 2, 9.0, period=2.0)
        m.add(rod(left + np.array([0.3, 0.1, 0.12]), left + np.array([-0.16, -0.02, -0.5]), 0.03, 0.022, 6), "steel")
        m.add(box(0.06, 0.14, 0.3), "brass", at=left + np.array([0.2, -0.05, 0.02]), rot=(0, 30, 0))
        # Короткий плащ дозорного через плечо.
        m.add(prism([(-0.25, 0.95), (0.05, 0.8), (0.3, 1.0), (0.26, 1.55), (-0.26, 1.55)], 0.03), "faction", at=(0, 0, 0.27), rot=(-10, 0, 0))


def watcher():
    m = Model("watcher")
    trooper(m, heavy=False)
    return m.fit(height=0.62)


def plated_guard():
    m = Model("plated_guard")
    trooper(m, heavy=True)
    return m.fit(height=0.74)


def tower(m: Model, at, r, h, seg=8, lamp=True, spire=1.0, body="enamel"):
    """Башня-маяк: сужающийся ствол, латунная галерея, фонарная комната, шатёр со шпилем."""
    x, y, z = at
    m.add(lathe([(r * 1.25, 0), (r * 1.05, h * 0.08), (r * 0.8, h * 0.62), (r * 1.05, h * 0.66), (r * 1.05, h * 0.7)], seg), body, at=at, smooth=20)
    m.add(torus(r * 1.08, r * 0.09, seg, 4), "brass", at=(x, y + h * 0.7, z))
    if lamp:
        lantern(m, (x, y + h * 0.7, z), r * 0.72, h * 0.3, seg, spire=spire)
    else:
        m.add(cone(r * 1.1, h * 0.3 * spire, seg), "brass", at=(x, y + h * 0.7, z))


def buttress(m: Model, base, top, thickness, material="enamel", sym=True):
    """Аркбутан: дуга от основания к стене и вертикальная стойка с пинаклем."""
    base, top = np.asarray(base, dtype=float), np.asarray(top, dtype=float)
    mid = np.array([base[0], top[1] + (top[1] - base[1]) * 0.05, base[2]])
    pts = [base + (mid - base) * 0.0, base + np.array([0, (top[1] - base[1]) * 0.55, 0])]
    for t in np.linspace(0.25, 1.0, 4):
        p = pts[1] * (1 - t) + top * t
        p[1] += np.sin(t * np.pi) * (top[1] - base[1]) * 0.12
        pts.append(p)
    m.add(tube(pts, thickness, 4), material, sym=sym)
    pin = base + np.array([0, (top[1] - base[1]) * 0.55, 0])
    m.add(cone(thickness * 1.5, thickness * 7, 4), "brass", at=pin, sym=sym)


def siege_ark():
    m = Model("siege_ark")
    # Корпус-неф: нос плугом, прямые борта.
    m.add(hull([(-4.6, 0.05, 0.5, 1.0, 3), (-3.6, 1.0, 0.75, 1.05, 4), (-1.0, 1.45, 0.8, 1.1, 6), (3.6, 1.45, 0.8, 1.1, 6), (4.2, 1.2, 0.7, 1.1, 5)], 12), "faction")
    m.add(fin([(-5.0, 0.35), (-4.3, 0.3), (-3.9, 1.9), (-4.4, 1.6)], 0.14), "brass", at=(0, 0, 0))
    # Юбка из эмалевых плит со стрельчатым низом и колёса под ней.
    for i, z in enumerate(np.linspace(-2.9, 3.3, 6)):
        plate = xf(prism([(-0.5, 0.0), (0, -0.28), (0.5, 0.0), (0.5, 0.95), (-0.5, 0.95)], 0.12), rot=(0, 90, 0))
        m.add(plate, "enamel", at=(1.52, 0.5, z), rot=(0, 0, -6), sym=True)
        m.add(rod((1.6, 1.4, z - 0.52), (1.6, 0.5, z - 0.52), 0.035, seg=4), "brass", sym=True)
    for z in (-2.6, -0.9, 0.9, 2.7):
        m.add(xf(cyl(0.48, 0.5, 10), rot=(0, 0, 90)), "steel", at=(1.45, 0.48, z), sym=True)
    m.add(box(2.4, 0.25, 7.6), "steel", at=(0, 0.35, 0.1))
    # Надстройка-неф с двускатной крышей и светящимися стрельчатыми окнами.
    m.add(box(1.7, 1.0, 4.4), "enamel", at=(0, 1.85, 1.1))
    m.add(prism([(-1.0, 0), (1.0, 0), (0, 0.85)], 4.6), "faction", at=(0, 2.85, 1.1))
    m.add(rod((0, 3.72, -1.2), (0, 3.72, 3.4), 0.05, seg=4), "brass")
    for z in (-0.4, 0.6, 1.6, 2.6):
        m.add(xf(prism(arch(0.42, 0.7, 0.5, 4), 0.08), rot=(0, 90, 0)), "glow", at=(0.84, 1.98, z), sym=True)
        buttress(m, (1.5, 1.6, z + 0.5), (0.9, 2.85, z + 0.5), 0.07)
    # Орудийная башня спереди и осадное орудие.
    m.begin("Turret", (0, 1.85, -2.2))
    m.add(cyl(0.85, 0.75, 8, top=0.7, phase=22.5), "enamel", at=(0, 1.85, -2.2), smooth=20)
    m.add(torus(0.8, 0.06, 8, 4), "brass", at=(0, 1.9, -2.2))
    m.add(dome(0.68, 0.3, 8, 2), "faction", at=(0, 2.6, -2.2))
    m.add(rod((0, 2.25, -2.6), (0, 2.45, -5.6), 0.2, 0.16, 8), "steel")
    m.add(rod((0, 2.42, -5.2), (0, 2.46, -5.75), 0.24, 0.24, 8), "brass")
    m.add(box(0.6, 0.5, 0.9), "steel", at=(0, 2.0, -3.0), rot=(-4, 0, 0))
    m.end()
    motion.sway(m, "Turret", 1, 14.0)
    m.animate("attack", "Turret", "translation", [(0, (0, 0, 0)), (0.1, (0, 0, 0.35)), (0.5, (0, 0, 0))])
    # Башня-маяк на корме.
    tower(m, (0, 2.85, 3.0), 0.5, 2.6, 8, spire=0.8)
    m.add(box(1.9, 0.5, 0.5), "steel", at=(0, 1.3, 4.2))
    m.add(cyl(0.16, 0.9, 6), "steel", at=(0.6, 1.8, 4.1), sym=True)
    return m.fit(length=0.95, center=True)


def lantern_colossus():
    m = Model("lantern_colossus")
    j = biped(10.5, shoulder=2.3, hip=1.0, stance=1.5, stride=0.7, hands=[(-3.3, 5.6, -1.6), (3.1, 6.4, -2.6)])
    for s in "lr":
        sign = -1 if s == "l" else 1
        hip, knee, ankle, foot = j["hip_" + s], j["knee_" + s], j["ankle_" + s], j["foot_" + s]
        m.add(rod(hip, knee, 0.5, 0.42, 8), "steel")
        m.add(rod(hip + np.array([sign * 0.15, -0.2, -0.1]), knee + np.array([sign * 0.1, 0.5, -0.15]), (0.62, 0.6), (0.5, 0.5), 4), "faction")
        # Голень — сужающаяся башня с латунными поясами.
        m.add(rod(ankle + np.array([0, -0.2, 0]), knee, 0.75, 0.46, 8), "enamel", smooth=20)
        for t in (0.25, 0.6):
            p = ankle * (1 - t) + knee * t
            m.add(torus(0.75 - 0.29 * t + 0.02, 0.07, 8, 4), "brass", at=p)
        m.add(sphere(0.6, 8, 4), "brass", at=knee + np.array([0, 0, -0.15]))
        m.add(box(1.7, 0.5, 2.4, top=(0.75, 0.7), shift=(0, 0.2)), "steel", at=foot + np.array([0, 0, -0.3]))
        m.add(box(1.3, 0.25, 0.9, top=0.8), "brass", at=foot + np.array([0, 0.3, -1.0]))
        # Плечо-турель с шатром, рука.
        sh, el, hand = j["shoulder_" + s], j["elbow_" + s], j["hand_" + s]
        m.add(cyl(1.0, 0.9, 8, top=0.9, phase=22.5), "enamel", at=sh + np.array([sign * 0.3, -0.3, 0]), smooth=20)
        m.add(torus(0.98, 0.08, 8, 4, ), "brass", at=sh + np.array([sign * 0.3, 0.55, 0]))
        m.add(cone(0.95, 1.5, 8, phase=22.5), "faction", at=sh + np.array([sign * 0.3, 0.6, 0]))
        m.add(rod(sh + np.array([sign * 0.3, 2.0, 0]), sh + np.array([sign * 0.3, 2.9, 0]), 0.06, 0.02, 4), "brass")
        m.add(rod(sh + np.array([sign * 0.3, -0.2, 0]), el, 0.42, 0.36, 8), "steel")
        m.add(rod(el, hand, (0.5, 0.48), (0.42, 0.4), 4), "enamel")
        m.add(sphere(0.45, 8, 4), "brass", at=el)
    pelvis = j["pelvis"]
    m.add(box(2.6, 1.0, 1.7, top=(1.15, 1.0)), "steel", at=pelvis + np.array([0, -0.5, 0]))
    m.add(prism([(-0.7, -2.6), (0, -3.2), (0.7, -2.6), (0.9, 0.3), (-0.9, 0.3)], 0.12), "faction", at=pelvis + np.array([0, 0, -0.95]))
    # Торс — восьмигранная башня, расширяющаяся к плечам, со светящимся окном.
    m.add(lathe([(1.25, 0), (1.15, 0.5), (1.7, 2.6), (1.9, 3.1), (1.5, 3.5)], 8, phase=22.5, sx=1.25), "enamel", at=pelvis + np.array([0, 0.4, 0]), smooth=20)
    m.add(torus(1.0, 0.1, 8, 4, ry=1.0), "brass", at=pelvis + np.array([0, 0.55, 0]), scale=(1.5, 1, 1.2))
    chest = pelvis + np.array([0, 1.6, -1.52])
    m.add(prism(arch(1.3, 1.9, 0.5, 5), 0.2), "brass", at=chest + np.array([0, -0.08, 0.05]), rot=(-12, 0, 0))
    m.add(prism(arch(1.0, 1.6, 0.5, 5), 0.24), "glow", at=chest + np.array([0, 0.02, 0.0]), rot=(-12, 0, 0))
    m.add(box(5.4, 0.5, 1.5, top=(0.92, 0.8)), "faction", at=(0, j["shoulder_l"][1] - 0.45, 0))
    # Голова — большой фонарь с высоким шпилем.
    neck = j["neck"]
    m.begin("Head", neck)
    m.add(cyl(0.95, 0.5, 8, top=0.8), "steel", at=neck + np.array([0, -0.4, 0]))
    lantern(m, neck + np.array([0, 0.1, 0]), 0.7, 2.1, 8, spire=1.6)
    m.end()
    motion.sway(m, "Head", 1, 16.0)
    m.nominal(height=neck[1] + 2.6)
    # Контрфорсы-дымоходы за плечами.
    for sign in (-1, 1):
        m.add(fin([(0.0, 0.0), (0.9, 0.2), (1.1, 3.4), (0.8, 4.4), (0.5, 3.0), (0.0, 1.6)], 0.22), "enamel", at=(sign * 1.1, neck[1] - 1.6, 0.6))
    # Правая рука — длинное орудие, левая — светоч на цепи-рукояти.
    right, left = j["hand_r"], j["hand_l"]
    m.add(rod(right + np.array([0, 0, 0.9]), right + np.array([0, -0.2, -4.2]), 0.34, 0.26, 8), "steel")
    for dz in (-1.0, -2.4, -3.9):
        m.add(xf(torus(0.36, 0.08, 8, 4), rot=(90, 0, 0)), "brass", at=right + np.array([0, -0.2 * (-dz + 0.9) / 5.1, dz]))
    m.add(box(0.9, 1.0, 1.6), "enamel", at=right + np.array([0, -0.5, 0.2]))
    m.begin("Orb", left)
    m.add(rod(left, left + np.array([-0.2, -1.4, -0.9]), 0.2, 0.16, 6), "steel")
    orb = left + np.array([-0.2, -1.9, -1.1])
    m.add(sphere(0.62, 10, 5), "glow", at=orb)
    for rot in ((0, 0, 0), (90, 0, 0), (0, 0, 90)):
        m.add(xf(torus(0.68, 0.07, 12, 4), rot=rot), "brass", at=orb)
    m.add(cone(0.25, 0.9, 6), "brass", at=orb + np.array([0, -0.6, 0]), rot=(180, 0, 0))
    m.end()
    motion.sway(m, "Orb", 0, 10.0, period=2.0)
    return m.fit(height=1.3)


def _ship_hull(m: Model, length, width, height, y):
    half = length / 2
    m.add(hull([(-half, 0.04, 0.1, y + height * 0.2, 2), (-half * 0.72, width * 0.45, height * 0.6, y, 3),
                (-half * 0.2, width, height, y, 3.5), (half * 0.7, width * 0.92, height, y, 4),
                (half, width * 0.6, height * 0.7, y, 4)], 12), "faction")


def lantern_frigate():
    m = Model("lantern_frigate")
    y = 1.6
    _ship_hull(m, 9.0, 0.85, 0.62, y)
    # Латунный таран и киль-плавник.
    m.add(fin([(-5.3, y + 0.15), (-4.0, y - 0.35), (-3.2, y + 0.3), (-4.2, y + 0.45)], 0.1), "brass")
    m.add(fin([(-2.6, y - 0.4), (2.8, y - 0.4), (3.4, y - 1.5), (1.6, y - 1.1), (-1.0, y - 0.9)], 0.12), "enamel")
    # Стрельчатые крылья, отведённые назад.
    wing = xf(prism([(0, -0.8), (1.7, 1.0), (2.1, 2.6), (1.2, 1.9), (0, 1.6)], 0.1), rot=(90, 0, 0))
    m.add(wing, "enamel", at=(0.6, y + 0.05, 0.4), rot=(0, 0, -14), sym=True)
    m.add(rod((2.55, y - 0.46, 0.9), (2.75, y - 0.5, 3.6), 0.05, seg=4), "brass", sym=True)
    # Башня-маяк на корме.
    tower(m, (0, y + 0.45, 2.2), 0.5, 3.3, 8, spire=1.0)
    for z in (0.6, 3.6):
        buttress(m, (0.75, y + 0.3, z), (0.42, y + 2.1, 2.2 + (z - 2.2) * 0.2), 0.06)
    # Рубка-неф перед башней и окна вдоль борта.
    m.add(box(0.9, 0.5, 2.6, top=(0.6, 0.9)), "enamel", at=(0, y + 0.5, -0.9))
    for z in np.linspace(-2.2, 1.4, 5):
        m.add(box(0.06, 0.22, 0.2), "glow", at=(0.82 - max(0, -z - 0.9) * 0.3, y, z), sym=True)
    # Двигатели.
    for x in (-0.42, 0.42):
        m.add(xf(cyl(0.34, 0.9, 8, top=0.42), rot=(90, 0, 0)), "steel", at=(x, y, 4.2))
        m.add(xf(cyl(0.3, 0.1, 8), rot=(90, 0, 0)), "glow", at=(x, y, 5.08))
    return m.fit(length=0.95, lift=0.04, center=True)


def beacon_ship():
    m = Model("beacon_ship")
    y = 2.6
    _ship_hull(m, 15.0, 1.3, 0.9, y)
    # Эмалевый панцирь носа и латунный таран.
    m.add(hull([(-7.3, 0.06, 0.12, y + 0.25, 2), (-5.4, 0.72, 0.68, y + 0.06, 3), (-3.2, 1.2, 0.98, y + 0.05, 3.5), (-2.6, 1.34, 1.0, y + 0.05, 3.5)], 12), "enamel")
    m.add(fin([(-8.9, y + 0.3), (-6.6, y - 0.75), (-5.2, y - 0.2), (-5.4, y + 0.7), (-7.0, y + 0.7)], 0.16), "brass")
    # Киль с подвесным фонарём.
    m.add(fin([(-4.0, y - 0.7), (5.5, y - 0.7), (6.0, y - 2.1), (2.5, y - 1.5), (-1.0, y - 1.5), (-2.0, y - 2.3)], 0.2), "enamel")
    m.add(sphere(0.32, 8, 4), "glow", at=(0, y - 2.0, -2.0))
    # Галереи стрельчатых рёбер вдоль бортов.
    for z in np.linspace(-1.6, 5.2, 6):
        rib = xf(prism(arch(0.8, 1.7, 0.55, 4), 0.1), rot=(0, 90, 0))
        m.add(rib, "enamel", at=(1.32, y - 0.75, z), rot=(0, 0, -14), sym=True)
        m.add(box(0.08, 0.5, 0.36), "glow", at=(1.25, y - 0.3, z), sym=True)
    # Главная башня-маяк и две малые на корме.
    m.add(box(1.7, 0.7, 5.0, top=(0.8, 0.9)), "enamel", at=(0, y + 0.8, 1.6))
    tower(m, (0, y + 1.3, 0.8), 0.85, 5.4, 8, spire=1.2)
    for z in (-1.0, 2.6):
        buttress(m, (1.15, y + 0.7, z), (0.7, y + 4.0, 0.8 + (z - 0.8) * 0.25), 0.09)
    for x in (-0.85, 0.85):
        tower(m, (x, y + 0.8, 5.0), 0.42, 2.9, 6, spire=0.8)
    # Носовая батарея.
    m.add(cyl(0.55, 0.5, 8, top=0.48), "enamel", at=(0, y + 0.85, -3.6))
    m.add(rod((0.2, y + 1.15, -3.8), (0.2, y + 1.2, -6.2), 0.1, seg=6), "steel", sym=True)
    # Двигатели.
    for x, yy in ((-0.75, y - 0.1), (0.75, y - 0.1), (0, y + 0.45)):
        m.add(xf(cyl(0.45, 1.3, 8, top=0.58), rot=(90, 0, 0)), "steel", at=(x, yy, 6.9))
        m.add(xf(cyl(0.5, 0.12, 8), rot=(90, 0, 0)), "glow", at=(x, yy, 8.18))
    return m.fit(length=1.5, lift=0.04, center=True)


UNITS = {
    "watcher": watcher,
    "plated_guard": plated_guard,
    "siege_ark": siege_ark,
    "lantern_colossus": lantern_colossus,
    "lantern_frigate": lantern_frigate,
    "beacon_ship": beacon_ship,
}
