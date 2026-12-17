"""Конклав Стражей: герметичные латы, фонари вместо лиц, корабли-маяки.
Материалы: `faction` (кобальт), эмаль, латунь, тёмная сталь, `glow` (свет фонарей)."""

import numpy as np

from figure import biped, cloak, fin
import motion
from kit import (Model, arc_points, box, capsule, cbox, cone, cyl, dome, hull, lathe, prism, rbox, rod, rotation, sphere,
                 torus, tube, xf)

V = np.array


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




# ---------------------------------------------------------------------------------------
# Отряды


def lamp(m: Model, at, r, h, seg=8, spire=1.0, bars=4):
    """Фонарь отряда: латунное основание с буртиком, светящаяся колба, прутья клетки,
    колпак-луковица со шпилем. Полная высота — h плюс шпиль (около 2,2 r × `spire`)."""
    x, y, z = at
    m.add(lathe([(r * 0.9, 0), (r * 1.28, h * 0.03), (r * 1.28, h * 0.09), (r * 0.95, h * 0.13)], seg), "brass", at=at, smooth=30)
    m.add(lathe([(r * 0.78, h * 0.1), (r * 0.88, h * 0.37), (r * 0.78, h * 0.65)], seg), "glow", at=at, smooth=60)
    for i in range(bars):
        a = np.radians(i * 360.0 / bars + 180.0 / bars)
        px, pz = x + r * 1.0 * np.cos(a), z + r * 1.0 * np.sin(a)
        m.add(rod((px, y + h * 0.1, pz), (px, y + h * 0.66, pz), r * 0.1, seg=4), "brass")
    top = h * 0.94
    m.add(lathe([(r * 1.0, h * 0.62), (r * 1.34, h * 0.66), (r * 1.22, h * 0.72), (r * 0.72, h * 0.82), (r * 0.32, h * 0.9),
                 (r * 0.17, top), (r * 0.1, top + r * 1.4 * spire), (0, top + r * 2.2 * spire)], seg), "brass", at=at, smooth=30)


def beacon(m: Model, at, r, h, seg=10, spire=1.0, body="enamel"):
    """Башня-маяк отряда: ствол с цоколем и поясом, галерея, фонарная комната (`lamp`)."""
    x, y, z = at
    m.add(lathe([(r * 1.32, 0), (r * 1.32, h * 0.04), (r * 1.08, h * 0.09), (r * 0.82, h * 0.6), (r * 0.82, h * 0.62),
                 (r * 1.14, h * 0.67), (r * 1.14, h * 0.7)], seg), body, at=at, smooth=35)
    m.add(torus(r * 1.16, r * 0.08, seg, 4), "brass", at=(x, y + h * 0.7, z))
    m.add(torus(r * 0.97, r * 0.06, seg, 4), "brass", at=(x, y + h * 0.3, z))
    for a in (45, 135, 225, 315):
        c, s = np.cos(np.radians(a)), np.sin(np.radians(a))
        m.add(box(r * 0.22, h * 0.14, r * 0.22), "glow", at=(x + c * r * 0.82, y + h * 0.4, z + s * r * 0.82), rot=(0, -a, 0), smooth=0)
    lamp(m, (x, y + h * 0.7, z), r * 0.74, h * 0.3, seg, spire=spire, bars=6)


def _limbs(m: Model, j, r, plate="enamel", heavy=False):
    """Ноги и руки латника: тёмный поддоспешник, эмалевые поножи и наручи, латунные суставы."""
    for s, sign in (("l", -1.0), ("r", 1.0)):
        hip, knee, ankle, foot = (j[k + s] for k in ("hip_", "knee_", "ankle_", "foot_"))
        m.add(capsule(hip, knee, r * 1.3, r * 1.05, 8), "steel", smooth=60)
        m.add(capsule(knee, ankle, r * 0.95, r * 0.78, 8), "steel", smooth=60)
        if heavy:
            m.add(rod(hip + V([sign * 0.03, -0.08, -0.03]), knee + V([sign * 0.02, 0.1, -0.04]), (r * 1.45, r * 1.3), (r * 1.2, r * 1.1), 6),
                  plate, smooth=50)
            m.add(rod(knee + V([0, 0.03, -0.03]), ankle + V([0, 0.03, -0.02]), (r * 1.35, r * 1.25), (r * 1.1, r * 1.05), 6), plate, smooth=50)
            m.add(torus(r * 1.16, r * 0.17, 8, 4), "brass", at=ankle + V([0, 0.07, -0.02]))
            m.add(xf(dome(r * 1.2, r * 1.0, 8, 3), rot=(-90, 0, 0)), "brass", at=knee + V([0, 0, -r * 0.85]), smooth=60)
            m.add(cbox(r * 2.2, r * 1.4, r * 3.9, r * 0.4), plate, at=foot + V([0, r * 0.7, -r * 0.75]))
            m.add(cbox(r * 2.3, r * 0.55, r * 1.5, r * 0.2), "brass", at=foot + V([0, r * 0.3, -r * 2.2]))
        else:
            m.add(rod(knee + V([0, 0.05, -0.04]), ankle + V([0, 0.07, -0.035]), (r * 1.1, r * 0.78), (r * 0.86, r * 0.6), 6), plate, smooth=50)
            m.add(sphere(r * 0.95, 8, 4), "brass", at=knee + V([0, 0, -r * 0.75]), smooth=60)
            m.add(cbox(r * 2.0, r * 1.55, r * 4.6, r * 0.45), "steel", at=foot + V([0, r * 0.78, -r * 0.9]))
        sh, el, hand = (j[k + s] for k in ("shoulder_", "elbow_", "hand_"))
        m.add(capsule(sh, el, r * 0.95, r * 0.82, 8), "steel", smooth=60)
        m.add(capsule(el, hand, r * 0.98, r * 0.8, 8), plate, smooth=60)
        if heavy:
            m.add(sphere(r * 0.98, 8, 4), "brass", at=el, smooth=60)
        m.add(cbox(r * 1.5, r * 1.5, r * 1.7, r * 0.4), "steel", at=hand)


def watcher():
    """Дозорный: тонкая фигура в длинном плаще, шест с подвесным фонарём, карабин."""
    m = Model("watcher")
    h = 1.8
    j = biped(h, shoulder=0.2, hip=0.1, stance=0.13, stride=0.16, lean=0.03, hands=[(-0.26, 1.02, -0.36), (0.42, 1.2, -0.22)])
    _limbs(m, j, 0.078)
    pelvis, neck = j["pelvis"], j["neck"]
    m.add(cbox(0.3, 0.22, 0.22, 0.05), "steel", at=pelvis + V([0, -0.03, 0]))
    th = neck[1] - pelvis[1] - 0.05
    m.add(lathe([(0.15, 0), (0.135, th * 0.18), (0.19, th * 0.6), (0.2, th * 0.8), (0.13, th)], 10, sx=1.05, sz=0.8), "enamel",
          at=pelvis + V([0, 0.08, -0.02]), smooth=50)
    m.add(lathe([(0.155, 0), (0.172, 0.03), (0.172, 0.08), (0.155, 0.11)], 10, sx=1.05, sz=0.82), "brass", at=pelvis + V([0, 0.03, -0.01]), smooth=30)
    for x in (-0.14, 0.14):
        m.add(cbox(0.09, 0.11, 0.07, 0.02), "steel", at=pelvis + V([x, 0.0, -0.13]))
    # Узкий табард спереди и длинный плащ со складками: главный цвет фигуры.
    m.add(prism([(-0.09, 0.5), (0, 0.42), (0.09, 0.5), (0.11, 0.98), (-0.11, 0.98)], 0.025), "faction", at=(0, 0, -0.155), rot=(5, 0, 0))
    m.add(cloak(neck[1] - 0.04, 0.3, 0.2, 0.46, a0=8, a1=188, cols=17, rows=6, folds=3.5, depth=0.04, sz=0.9, sweep=0.12, ragged=0.07),
          "faction", smooth=60)
    # Оплечье из эмали с латунной застёжкой.
    m.add(lathe([(0.33, 0), (0.31, 0.06), (0.18, 0.19), (0.13, 0.23)], 12, sx=1.0, sz=0.84), "enamel", at=(0, neck[1] - 0.26, 0.01), smooth=50)
    m.add(lathe([(0.335, 0), (0.345, 0.015), (0.335, 0.03)], 12, sx=1.0, sz=0.84), "brass", at=(0, neck[1] - 0.265, 0.01))
    m.add(sphere(0.045, 8, 4), "brass", at=(0, neck[1] - 0.14, -0.2), smooth=60)
    # Капюшон за фонарём: свет читается на тёмном.
    outer, inner = sphere(0.2, 10, 6, sy=1.2), sphere(0.17, 10, 6, sy=1.2)[:, ::-1]
    hood = np.concatenate([part[np.all(part[:, :, 2] >= -0.03, axis=1)] for part in (outer, inner)])
    m.add(hood, "steel", at=neck + V([0, 0.2, 0.03]), smooth=50)
    m.add(lathe([(0.12, 0), (0.15, 0.08), (0.13, 0.1)], 10), "steel", at=neck + V([0, -0.05, 0]), smooth=40)
    m.nominal(height=neck[1] + 0.42)
    lamp(m, neck + V([0, 0.03, -0.01]), 0.085, 0.27, 8, spire=0.45)
    left, right = j["hand_l"], j["hand_r"]
    # Шест с крюком и подвесным фонарём.
    base = V([right[0] + 0.02, 0.02, right[2]])
    top = V([right[0], 2.3, right[2] - 0.04])
    m.add(rod(base, top, 0.02, seg=6), "brass")
    m.add(cone(0.035, 0.1, 6), "brass", at=base + V([0, 0.1, 0]), rot=(180, 0, 0))
    crook = [top + V([0, 0.16 * np.sin(a), -0.15 * (1 - np.cos(a))]) for a in np.linspace(0, np.pi * 0.85, 7)]
    m.add(tube(crook, (0.02, 0.012), 6), "brass")
    hook = crook[-1]
    m.begin("Lantern", hook)
    m.add(rod(hook, hook + V([0, -0.12, 0]), 0.008, seg=4), "brass")
    lamp(m, hook + V([0, -0.44, 0]), 0.08, 0.26, 8, spire=0.25)
    m.end()
    motion.sway(m, "Lantern", 2, 9.0, period=2.0)
    # Карабин поперёк груди.
    aim = (left - V([0.1, 1.1, -0.1]))
    aim = aim / np.linalg.norm(aim)
    stock = left - aim * 0.42
    m.add(capsule(left - aim * 0.2, left + aim * 0.5, 0.024, 0.02, 6), "steel")
    m.add(cbox(0.06, 0.1, 0.3, 0.015), "brass", at=left - aim * 0.12, rot=(6, 38, 0))
    m.add(rod(stock, left - aim * 0.2, (0.03, 0.05), (0.03, 0.04), 4), "steel")
    m.add(torus(0.03, 0.01, 6, 4, plane="xy"), "brass", at=left + aim * 0.45, rot=(6, 38, 0))
    return m.fit(height=0.62)


def plated_guard():
    """Латник: широкая фигура в тяжёлых латах, башенный щит с прорезью света, булава-светоч,
    высокий гребень за фонарём."""
    m = Model("plated_guard")
    h = 1.9
    j = biped(h, shoulder=0.34, hip=0.15, stance=0.22, stride=0.05, hands=[(-0.5, 1.0, -0.4), (0.56, 1.12, -0.18)])
    _limbs(m, j, 0.09, heavy=True)
    pelvis, neck = j["pelvis"], j["neck"]
    for s, sign in (("l", -1.0), ("r", 1.0)):
        # Наплечник в два слоя с латунной каймой.
        at = j["shoulder_" + s] + V([sign * 0.07, 0.0, 0])
        m.add(xf(dome(0.25, 0.2, 10, 3), rot=(0, 0, -sign * 24)), "enamel", at=at + V([0, -0.04, 0]), smooth=60)
        m.add(xf(torus(0.248, 0.024, 10, 4), rot=(0, 0, -sign * 24)), "brass", at=at + V([0, -0.035, 0]))
        m.add(xf(dome(0.2, 0.13, 10, 2), rot=(0, 0, -sign * 42)), "faction", at=at + V([sign * 0.1, -0.2, 0]), smooth=60)
        m.add(xf(torus(0.2, 0.018, 10, 4), rot=(0, 0, -sign * 42)), "brass", at=at + V([sign * 0.1, -0.2, 0]))
        # Набедренная пластина.
        m.add(prism([(-0.11, 0), (-0.09, -0.3), (0, -0.37), (0.09, -0.3), (0.11, 0)], 0.04), "enamel",
              at=pelvis + V([sign * 0.21, 0.02, -0.17]), rot=(8, -sign * 25, 0))
    m.add(cbox(0.48, 0.24, 0.34, 0.06), "steel", at=pelvis + V([0, -0.04, 0]))
    th = neck[1] - pelvis[1] - 0.04
    m.add(lathe([(0.22, 0), (0.21, th * 0.15), (0.33, th * 0.55), (0.36, th * 0.8), (0.26, th * 0.96), (0.2, th)], 12, sx=1.15, sz=0.86),
          "enamel", at=pelvis + V([0, 0.08, 0]), smooth=50)
    m.add(lathe([(0.225, 0), (0.247, 0.03), (0.247, 0.09), (0.225, 0.12)], 12, sx=1.15, sz=0.88), "brass", at=pelvis + V([0, 0.03, 0]), smooth=30)
    m.add(lathe([(0.355, 0), (0.377, 0.025), (0.355, 0.05)], 12, sx=1.15, sz=0.86), "brass", at=pelvis + V([0, 0.08 + th * 0.76, 0]))
    # Знак ордена на груди: латунная арка с прорезью света.
    m.add(prism(arch(0.2, 0.34, 0.45, 4), 0.05), "brass", at=pelvis + V([0, 0.08 + th * 0.4, -0.305]), rot=(7, 0, 0))
    m.add(box(0.04, 0.2, 0.03), "glow", at=pelvis + V([0, 0.08 + th * 0.45, -0.335]), rot=(7, 0, 0), smooth=0)
    # Табард и задняя юбка цвета фракции.
    m.add(prism([(-0.09, 0), (-0.09, -0.52), (0, -0.62), (0.09, -0.52), (0.09, 0)], 0.03), "faction", at=pelvis + V([0, 0.03, -0.2]), rot=(6, 0, 0))
    m.add(cloak(pelvis[1] + 0.05, pelvis[1] - 0.52, 0.25, 0.36, a0=25, a1=155, cols=9, rows=3, folds=2, depth=0.02, sz=0.8), "faction", smooth=60)
    # Ворот-горжет, фонарь, гребень.
    m.add(lathe([(0.2, 0), (0.25, 0.08), (0.265, 0.2), (0.225, 0.2), (0.2, 0.06)], 10), "steel", at=neck + V([0, -0.1, 0]), smooth=40)
    m.add(torus(0.245, 0.02, 10, 4), "brass", at=neck + V([0, 0.1, 0]))
    m.nominal(height=neck[1] + 0.5)
    lamp(m, neck + V([0, 0.0, 0]), 0.105, 0.32, 8, spire=0.4)
    m.add(fin([(0.13, 0.06), (0.3, 0.1), (0.36, 0.52), (0.24, 0.78), (0.05, 0.7), (0.16, 0.52), (0.17, 0.2)], 0.035), "faction", at=neck)
    m.add(fin([(0.3, 0.1), (0.36, 0.52), (0.24, 0.78), (0.3, 0.52), (0.26, 0.14)], 0.05), "brass", at=neck + V([0, 0, 0.012]))
    # Ранец-реактор.
    chest_y = j["chest"][1]
    m.add(cbox(0.42, 0.42, 0.2, 0.05), "steel", at=(0, chest_y - 0.02, 0.33))
    for x in (-0.12, 0.12):
        m.add(capsule((x, chest_y - 0.16, 0.43), (x, chest_y + 0.2, 0.43), 0.055, 0.055, 8), "brass", smooth=60)
        m.add(cyl(0.03, 0.03, 6), "glow", at=(x, chest_y + 0.255, 0.43))
    left, right = j["hand_l"], j["hand_r"]
    # Башенный щит: эмалевая плита со стрельчатым верхом, поле цвета фракции, прорезь света.
    yaw = 14.0
    face = rotation(0, yaw, 0) @ V([0.0, 0.0, -1.0])
    at = V([left[0] - 0.08, 0.04, left[2] - 0.13])
    m.add(prism(arch(0.76, 1.52, 0.35, 5), 0.07, inset=0.025), "enamel", at=at, rot=(0, yaw + 180, 0))
    m.add(prism(arch(0.58, 1.3, 0.35, 5), 0.03), "faction", at=at + face * 0.045 + V([0, 0.09, 0]), rot=(0, yaw, 0))
    m.add(prism(arch(0.17, 0.98, 0.3, 4), 0.03), "brass", at=at + face * 0.06 + V([0, 0.22, 0]), rot=(0, yaw, 0))
    m.add(prism(arch(0.07, 0.8, 0.3, 4), 0.03), "glow", at=at + face * 0.075 + V([0, 0.3, 0]), rot=(0, yaw, 0), smooth=0)
    side = rotation(0, yaw, 0) @ V([1.0, 0.0, 0.0])
    for dx, dy in ((-0.24, 0.3), (0.24, 0.3), (-0.24, 0.95), (0.24, 0.95)):
        m.add(sphere(0.03, 6, 3), "brass", at=at + face * 0.065 + side * dx + V([0, dy, 0]))
    m.add(rod(left, at + V([0.02, left[1], 0.05]), 0.03, seg=4), "steel")
    # Булава-светоч.
    base = V([right[0], 0.5, right[2] + 0.03])
    top = V([right[0], 2.06, right[2] - 0.05])
    m.add(rod(base, top, 0.03, seg=6), "brass")
    m.add(sphere(0.05, 6, 3), "brass", at=base)
    lamp(m, top + V([0, -0.02, 0]), 0.085, 0.26, 6, spire=0.7, bars=0)
    for k in range(6):
        m.add(xf(prism([(0.07, 0.0), (0.17, 0.07), (0.17, 0.15), (0.07, 0.22)], 0.025), rot=(0, k * 60.0, 0)), "brass", at=top + V([0, 0.0, 0]))
    return m.fit(height=0.74)


def _stadium(z0, z1, y0, y1, n=6):
    """Контур гусеничной ленты в координатах (z, y)."""
    r, cy = (y1 - y0) / 2, (y0 + y1) / 2
    pts = [(z1 - r + r * np.cos(np.radians(a)), cy + r * np.sin(np.radians(a))) for a in np.linspace(-90, 90, n)]
    pts += [(z0 + r + r * np.cos(np.radians(a)), cy + r * np.sin(np.radians(a))) for a in np.linspace(90, 270, n)]
    return pts


def siege_ark():
    """Осадный ковчег: неф со светящимися окнами на гусеничном ходу, юбка из эмалевых плит,
    орудийная башня впереди, башня-маяк на корме."""
    m = Model("siege_ark")
    # Ход: ленты, катки с латунными ступицами.
    m.add(fin(_stadium(-3.9, 3.9, 0.0, 1.0), 0.62), "steel", at=(1.42, 0, 0), sym=True)
    for z in np.linspace(-3.3, 3.3, 6):
        m.add(xf(cyl(0.36, 0.1, 10), rot=(0, 0, 90)), "brass", at=(1.8, 0.5, z), sym=True, smooth=30)
    # Корпус с носом-плугом и латунным тараном.
    m.add(hull([(-4.8, 0.1, 0.3, 1.05, 3), (-3.8, 1.0, 0.62, 1.1, 5), (-1.0, 1.22, 0.68, 1.15, 7), (3.8, 1.22, 0.68, 1.15, 7),
                (4.4, 1.05, 0.6, 1.2, 6)], 16), "faction", smooth=40)
    m.add(fin([(-5.3, 0.55), (-4.6, 0.3), (-4.0, 1.0), (-4.1, 1.95), (-4.6, 1.7)], 0.16), "brass")
    m.add(cbox(3.5, 0.2, 8.2, 0.06), "faction", at=(0, 1.76, 0.0))
    m.add(cbox(3.56, 0.08, 8.26, 0.03), "brass", at=(0, 1.7, 0.0))
    for x in (-0.85, 0.85):
        m.add(sphere(0.17, 8, 4), "glow", at=(x, 1.5, -4.05))
        m.add(xf(torus(0.19, 0.04, 8, 4), rot=(90, 0, 0)), "brass", at=(x, 1.5, -4.0))
    # Юбка: эмалевые плиты со стрельчатым низом и латунными заклёпками.
    for z in np.linspace(-3.1, 3.3, 6):
        plate = xf(prism([(-0.52, 0.0), (0, -0.3), (0.52, 0.0), (0.52, 0.9), (-0.52, 0.9)], 0.1, inset=0.03), rot=(0, 90, 0))
        m.add(plate, "enamel", at=(1.78, 0.8, z), rot=(0, 0, -5), sym=True)
        m.add(sphere(0.055, 6, 3), "brass", at=(1.88, 1.5, z), sym=True)
        m.add(rod((1.85, 1.72, z - 0.54), (1.8, 0.82, z - 0.54), 0.03, seg=4), "brass", sym=True)
    # Неф: стены, двускатная крыша с коньком, окна в латунных рамах, аркбутаны.
    m.add(cbox(1.8, 1.05, 4.4, 0.06), "enamel", at=(0, 2.38, 1.1))
    m.add(prism([(-1.08, 0), (1.08, 0), (0, 0.92)], 4.7), "faction", at=(0, 2.9, 1.1))
    m.add(rod((0, 3.83, -1.3), (0, 3.83, 3.5), 0.05, seg=4), "brass")
    m.add(rod((1.08, 2.92, -1.28), (1.08, 2.92, 3.48), 0.045, seg=4), "brass", sym=True)
    for z in (-1.3, 3.5):
        m.add(cone(0.07, 0.4, 6), "brass", at=(0, 3.83, z))
    for z in (-0.4, 0.6, 1.6, 2.6):
        m.add(xf(prism(arch(0.56, 0.86, 0.5, 4), 0.06), rot=(0, 90, 0)), "brass", at=(0.9, 1.92, z), sym=True)
        m.add(xf(prism(arch(0.4, 0.7, 0.5, 4), 0.1), rot=(0, 90, 0)), "glow", at=(0.9, 1.98, z), sym=True, smooth=0)
        buttress(m, (1.55, 1.86, z + 0.5), (0.92, 2.9, z + 0.5), 0.07)
    m.add(prism([(0.3 * np.cos(a), 0.3 * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 10, endpoint=False)], 0.08), "brass", at=(0, 3.22, -1.25))
    m.add(prism([(0.21 * np.cos(a), 0.21 * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 10, endpoint=False)], 0.12), "glow", at=(0, 3.22, -1.27), smooth=0)
    # Орудийная башня.
    m.begin("Turret", (0, 1.86, -2.6))
    m.add(lathe([(0.98, 0), (0.98, 0.1), (0.9, 0.16), (0.78, 0.8)], 12), "enamel", at=(0, 1.86, -2.6), smooth=35)
    m.add(torus(0.93, 0.06, 12, 4), "brass", at=(0, 2.0, -2.6))
    m.add(dome(0.78, 0.36, 12, 3), "faction", at=(0, 2.66, -2.6), smooth=50)
    m.add(cone(0.06, 0.3, 6), "brass", at=(0, 3.0, -2.6))
    m.add(cbox(0.72, 0.56, 0.9, 0.08), "steel", at=(0, 2.32, -3.35), rot=(-4, 0, 0))
    m.add(capsule((0, 2.32, -3.3), (0, 2.5, -6.0), 0.2, 0.16, 10), "steel", smooth=60)
    for dz, r in ((-5.55, 0.24), (-5.95, 0.24), (-4.2, 0.22)):
        m.add(xf(cyl(r, 0.22, 10), rot=(90 - 3.8, 0, 0)), "brass", at=(0, 2.32 + (-dz - 3.3) * 0.0667, dz), smooth=30)
    m.end()
    motion.sway(m, "Turret", 1, 14.0)
    m.animate("attack", "Turret", "translation", [(0, (0, 0, 0)), (0.1, (0, 0, 0.35)), (0.5, (0, 0, 0))])
    # Башня-маяк на корме, выхлопные трубы, кормовая дверь.
    beacon(m, (0, 2.9, 3.0), 0.5, 2.5, 10, spire=0.8)
    for x in (-0.78, 0.78):
        m.add(capsule((x, 1.86, 4.0), (x, 3.2, 4.05), 0.14, 0.14, 8), "steel", smooth=60)
        m.add(cyl(0.17, 0.12, 8), "brass", at=(x, 3.2, 4.05))
    m.add(cbox(2.0, 0.62, 0.4, 0.08), "steel", at=(0, 1.38, 4.42))
    m.add(prism(arch(0.7, 0.8, 0.45, 4), 0.06), "enamel", at=(0, 1.9, 3.32))
    m.fit(length=0.95, center=True)
    # Номинал выше габаритной высоты: длинная машина не раздувается до высоты уровня.
    m.hint = ("y", 0.75)
    return m


def lantern_colossus():
    """Фонарный колосс: шагающая крепость. Ноги-башни, торс-донжон с окном, плечи-турели
    под шатрами, голова — большой фонарь со шпилем, орудие и светоч."""
    m = Model("lantern_colossus")
    j = biped(10.5, shoulder=2.3, hip=1.0, stance=1.5, stride=0.7, hands=[(-3.3, 5.6, -1.6), (3.1, 6.4, -2.6)])
    for s, sign in (("l", -1.0), ("r", 1.0)):
        hip, knee, ankle, foot = (j[k + s] for k in ("hip_", "knee_", "ankle_", "foot_"))
        m.add(capsule(hip, knee, 0.52, 0.44, 10), "steel", smooth=60)
        m.add(rod(hip + V([sign * 0.15, -0.2, -0.12]), knee + V([sign * 0.1, 0.5, -0.18]), (0.68, 0.64), (0.54, 0.52), 6), "faction", smooth=50)
        # Голень — сужающаяся башня с цоколем, поясами и бойницей.
        m.add(rod(ankle + V([0, -0.2, 0]), knee, 0.8, 0.48, 12), "enamel", smooth=40)
        m.add(rod(ankle + V([0, -0.25, 0]), ankle + V([0, 0.25, 0]), 1.0, 0.84, 12), "enamel", smooth=40)
        for t in (0.22, 0.58, 0.9):
            p = ankle * (1 - t) + knee * t
            m.add(torus(0.8 - 0.32 * t + 0.03, 0.07, 12, 4), "brass", at=p)
        mid = ankle * 0.6 + knee * 0.4
        m.add(prism(arch(0.26, 0.6, 0.5, 4), 0.2), "glow", at=mid + V([0, -0.2, -0.62]), smooth=0)
        m.add(xf(dome(0.66, 0.5, 10, 3), rot=(-90, 0, 0)), "brass", at=knee + V([0, 0, -0.3]), smooth=60)
        m.add(cbox(1.8, 0.56, 2.5, 0.16), "steel", at=foot + V([0, 0.28, -0.3]))
        m.add(cbox(1.5, 0.3, 1.0, 0.1), "brass", at=foot + V([0, 0.5, -1.05]))
        for dx in (-0.55, 0.0, 0.55):
            m.add(cbox(0.42, 0.34, 0.5, 0.08), "enamel", at=foot + V([dx, 0.17, -1.6]))
        # Плечо-турель с зубцами под шатром, рука.
        sh, el, hand = (j[k + s] for k in ("shoulder_", "elbow_", "hand_"))
        base = sh + V([sign * 0.3, -0.3, 0])
        m.add(lathe([(1.06, 0), (1.0, 0.15), (0.94, 0.8), (1.1, 0.9), (1.1, 1.05)], 12), "enamel", at=base, smooth=35)
        m.add(torus(1.1, 0.07, 12, 4), "brass", at=base + V([0, 0.9, 0]))
        for a in range(0, 360, 45):
            c, si = np.cos(np.radians(a)), np.sin(np.radians(a))
            m.add(cbox(0.3, 0.26, 0.2, 0.04), "enamel", at=base + V([c * 1.0, 1.16, si * 1.0]), rot=(0, 90 - a, 0))
        m.add(cone(0.92, 1.55, 12), "faction", at=base + V([0, 1.05, 0]), smooth=30)
        m.add(rod(base + V([0, 2.5, 0]), base + V([0, 3.4, 0]), 0.06, 0.02, 4), "brass")
        m.add(sphere(0.1, 6, 3), "brass", at=base + V([0, 2.62, 0]))
        m.add(capsule(sh + V([sign * 0.3, -0.2, 0]), el, 0.44, 0.38, 10), "steel", smooth=60)
        m.add(rod(el, hand, (0.54, 0.52), (0.44, 0.42), 6), "enamel", smooth=50)
        m.add(sphere(0.48, 10, 5), "brass", at=el, smooth=60)
    pelvis = j["pelvis"]
    m.add(cbox(2.7, 1.0, 1.8, 0.2), "steel", at=pelvis)
    m.add(prism([(-0.7, -2.6), (0, -3.2), (0.7, -2.6), (0.9, 0.3), (-0.9, 0.3)], 0.12), "faction", at=pelvis + V([0, 0, -1.0]))
    m.add(prism([(-0.82, -2.55), (0, -3.25), (0.82, -2.55), (0.9, -2.3), (0, -2.95), (-0.9, -2.3)], 0.16), "brass", at=pelvis + V([0, 0, -1.0]))
    m.add(cloak(pelvis[1] + 0.3, pelvis[1] - 2.6, 1.3, 1.7, a0=30, a1=150, cols=9, rows=3, folds=2, depth=0.1, thickness=0.1, sz=0.75), "faction", smooth=60)
    # Торс — донжон, расширяющийся к плечам, со светящимся окном и поясом зубцов.
    m.add(lathe([(1.25, 0), (1.15, 0.5), (1.7, 2.6), (1.9, 3.1), (1.9, 3.3), (1.5, 3.55)], 12, sx=1.25), "enamel", at=pelvis + V([0, 0.4, 0]), smooth=35)
    m.add(lathe([(1.2, 0), (1.32, 0.1), (1.32, 0.35), (1.2, 0.45)], 12, sx=1.25), "brass", at=pelvis + V([0, 0.35, 0]), smooth=30)
    m.add(lathe([(1.9, 0), (1.98, 0.08), (1.9, 0.16)], 12, sx=1.25), "brass", at=pelvis + V([0, 3.5, 0]))
    chest = pelvis + V([0, 1.6, -1.52])
    m.add(prism(arch(1.3, 1.9, 0.5, 5), 0.2), "brass", at=chest + V([0, -0.08, 0.05]), rot=(-12, 0, 0))
    m.add(prism(arch(1.0, 1.6, 0.5, 5), 0.24), "glow", at=chest + V([0, 0.02, 0.0]), rot=(-12, 0, 0), smooth=0)
    m.add(rod(chest + V([0, 0.05, -0.1]), chest + V([0, 1.5, -0.42]), 0.05, seg=4), "brass")
    m.add(cbox(5.4, 0.56, 1.5, 0.15), "faction", at=(0, j["shoulder_l"][1] - 0.17, 0))
    # Голова — большой фонарь с высоким шпилем.
    neck = j["neck"]
    m.begin("Head", neck)
    m.add(lathe([(1.0, 0), (1.0, 0.3), (0.82, 0.55)], 10), "steel", at=neck + V([0, -0.45, 0]), smooth=40)
    lamp(m, neck + V([0, 0.1, 0]), 0.72, 2.1, 10, spire=1.4, bars=6)
    m.end()
    motion.sway(m, "Head", 1, 16.0)
    m.nominal(height=neck[1] + 2.6)
    # Контрфорсы и дымоходы за плечами.
    for sign in (-1, 1):
        m.add(fin([(0.0, 0.0), (0.9, 0.2), (1.1, 3.4), (0.8, 4.4), (0.5, 3.0), (0.0, 1.6)], 0.24), "enamel", at=(sign * 1.1, neck[1] - 1.6, 0.6))
        m.add(capsule((sign * 0.45, neck[1] - 1.0, 1.25), (sign * 0.45, neck[1] + 1.3, 1.45), 0.2, 0.18, 8), "steel", smooth=60)
        m.add(cyl(0.24, 0.16, 8), "brass", at=(sign * 0.45, neck[1] + 1.3, 1.45))
    # Правая рука — длинное орудие, левая — светоч на рукояти.
    right, left = j["hand_r"], j["hand_l"]
    m.add(capsule(right + V([0, 0, 0.9]), right + V([0, -0.2, -4.2]), 0.34, 0.27, 10), "steel", smooth=60)
    for dz in (-1.0, -2.4, -3.7, -4.15):
        m.add(xf(torus(0.37, 0.08, 10, 4), rot=(90, 0, 0)), "brass", at=right + V([0, -0.2 * (-dz + 0.9) / 5.1, dz]))
    m.add(cbox(0.95, 1.0, 1.7, 0.15), "enamel", at=right + V([0, 0.0, 0.2]))
    m.add(cbox(1.0, 0.3, 0.6, 0.06), "brass", at=right + V([0, 0.0, 0.2]))
    m.begin("Orb", left)
    m.add(capsule(left, left + V([-0.2, -1.4, -0.9]), 0.2, 0.16, 8), "steel", smooth=60)
    orb = left + V([-0.2, -1.9, -1.1])
    m.add(sphere(0.62, 12, 6), "glow", at=orb, smooth=60)
    for rot in ((0, 0, 0), (90, 0, 0), (0, 0, 90)):
        m.add(xf(torus(0.68, 0.07, 14, 4), rot=rot), "brass", at=orb)
    m.add(cone(0.25, 0.9, 6), "brass", at=orb + V([0, -0.6, 0]), rot=(180, 0, 0))
    m.end()
    motion.sway(m, "Orb", 0, 10.0, period=2.0)
    return m.fit(height=1.3)


def _dorsal(stations, seg, floor):
    """Верхняя обшивка корпуса: тот же корпус чуть крупнее, только грани выше `floor`."""
    shell = hull(stations, seg)
    return shell[np.all(shell[:, :, 1] >= floor, axis=1)]


def lantern_frigate():
    """Фонарный фрегат: узкий корпус-клинок, большой прожектор в латунной вилке на носу,
    низкая рубка, хвостовые кили буквой V, один двигатель."""
    m = Model("lantern_frigate")
    y = 1.6
    m.add(hull([(-3.9, 0.12, 0.14, y + 0.05, 2.2), (-3.0, 0.42, 0.4, y, 2.6), (-0.8, 0.8, 0.6, y, 3), (2.6, 0.74, 0.6, y, 3.5),
                (4.3, 0.5, 0.46, y + 0.06, 3.5)], 16), "faction", smooth=45)
    m.add(_dorsal([(-3.3, 0.36, 0.38, y + 0.06, 2.6), (-0.8, 0.86, 0.66, y + 0.04, 3), (2.6, 0.8, 0.66, y + 0.04, 3.5), (3.6, 0.62, 0.56, y + 0.08, 3.5)],
                  16, y + 0.3), "enamel", smooth=45)
    # Киль-клинок с латунной кромкой.
    m.add(fin([(-2.4, y - 0.42), (2.9, y - 0.42), (3.5, y - 1.35), (1.4, y - 1.0), (-0.8, y - 0.85)], 0.12), "enamel")
    m.add(fin([(-0.8, y - 0.85), (1.4, y - 1.0), (3.5, y - 1.35), (3.55, y - 1.47), (1.4, y - 1.12), (-0.9, y - 0.95)], 0.16), "brass")
    # Прожектор на носу: вилка, обод, линза.
    for sign in (-1, 1):
        m.add(tube([(sign * 0.3, y, -3.3), (sign * 0.62, y + 0.02, -3.9), (sign * 0.64, y + 0.02, -4.6)], (0.09, 0.06), 6), "brass")
    eye = V([0.0, y + 0.02, -4.6])
    m.begin("Lantern", eye)
    m.add(xf(lathe([(0.3, 0), (0.56, 0.12), (0.6, 0.5), (0.52, 0.62)], 12), rot=(-90, 0, 0)), "brass", at=eye + V([0, 0, 0.36]), smooth=40)
    m.add(xf(sphere(0.5, 12, 6, sy=0.7), rot=(90, 0, 0)), "glow", at=eye + V([0, 0, -0.1]), smooth=60)
    for a in (0, 90):
        m.add(xf(torus(0.54, 0.035, 12, 4, arc=180.0, start=180.0), rot=(0, 0, a)), "brass", at=eye + V([0, 0, -0.14]), rot=(0, 0, 0))
    m.add(rod(eye + V([-0.66, 0, 0]), eye + V([0.66, 0, 0]), 0.05, seg=6), "brass")
    m.end()
    motion.sway(m, "Lantern", 0, 9.0, period=4.0)
    # Низкая рубка с полосой окон и мачта.
    m.add(cbox(0.86, 0.46, 2.0, 0.12), "enamel", at=(0, y + 0.72, 0.5))
    m.add(cbox(0.9, 0.12, 1.5, 0.03), "glow", at=(0, y + 0.76, 0.35))
    m.add(cbox(0.7, 0.14, 1.7, 0.05), "faction", at=(0, y + 1.0, 0.55))
    m.add(rod((0, y + 1.0, 1.1), (0, y + 2.2, 1.3), 0.04, 0.015, 5), "brass")
    m.add(sphere(0.07, 6, 3), "glow", at=(0, y + 2.2, 1.3))
    # Бортовые окна.
    for z in np.linspace(-1.9, 2.2, 6):
        m.add(box(0.06, 0.16, 0.24), "glow", at=(0.79 - max(0.0, -z - 0.8) * 0.33, y - 0.02, z), sym=True, smooth=0)
    # Хвостовые кили буквой V и латунные рейки.
    tail = xf(prism([(0, 0), (1.5, 0.3), (2.4, 2.1), (1.9, 2.3), (0.7, 1.0), (-0.9, 0.5)], 0.1, inset=0.03), rot=(0, -90, 0))
    m.add(tail, "enamel", at=(0.5, y + 0.3, 2.2), rot=(0, 0, -38), sym=True)
    m.add(rod((0.62, y + 0.42, 2.2), (2.02, y + 2.2, 4.4), 0.045, seg=4), "brass", sym=True)
    # Пушки по бортам.
    for sign in (-1, 1):
        m.add(cbox(0.3, 0.26, 0.9, 0.06), "steel", at=(sign * 0.86, y - 0.3, -0.6))
        m.add(capsule((sign * 0.86, y - 0.3, -0.9), (sign * 0.86, y - 0.3, -2.3), 0.07, 0.055, 6), "steel")
    # Двигатель.
    m.add(xf(lathe([(0.42, 0), (0.56, 0.5), (0.62, 1.1), (0.5, 1.25)], 12), rot=(90, 0, 0)), "steel", at=(0, y + 0.04, 3.9), smooth=40)
    m.add(xf(torus(0.6, 0.05, 12, 4), rot=(90, 0, 0)), "brass", at=(0, y + 0.04, 5.0))
    m.add(xf(cyl(0.48, 0.12, 12), rot=(90, 0, 0)), "glow", at=(0, y + 0.04, 5.06))
    return m.fit(length=0.95, lift=0.04, center=True)


def beacon_ship():
    """Корабль-маяк: длинный корпус с эмалевым носом, неф с галереями рёбер, высокая главная
    башня-маяк на аркбутанах, носовая батарея, три двигателя."""
    m = Model("beacon_ship")
    y = 2.6
    half = 7.5
    stations = [(-half, 0.06, 0.12, y + 0.2, 2), (-half * 0.72, 0.6, 0.56, y, 3), (-half * 0.2, 1.3, 0.9, y, 3.5),
                (half * 0.7, 1.2, 0.9, y, 4), (half, 0.8, 0.64, y, 4)]
    m.add(hull(stations, 16), "faction", smooth=45)
    # Эмалевый панцирь носа, латунный таран, палубная обшивка.
    m.add(hull([(-7.3, 0.08, 0.14, y + 0.25, 2), (-5.4, 0.74, 0.7, y + 0.06, 3), (-3.2, 1.22, 1.0, y + 0.05, 3.5), (-2.6, 1.36, 1.02, y + 0.05, 3.5)], 16),
          "enamel", smooth=45)
    m.add(fin([(-8.9, y + 0.3), (-6.6, y - 0.75), (-5.2, y - 0.2), (-5.4, y + 0.7), (-7.0, y + 0.7)], 0.16), "brass")
    m.add(_dorsal([(-2.6, 1.3, 0.96, y + 0.02, 3.5), (5.0, 1.26, 0.96, y + 0.02, 4), (6.9, 0.96, 0.76, y + 0.02, 4)], 16, y + 0.62), "enamel", smooth=45)
    # Киль с подвесным фонарём.
    m.add(fin([(-4.0, y - 0.7), (5.5, y - 0.7), (6.0, y - 2.1), (2.5, y - 1.5), (-1.0, y - 1.5), (-2.0, y - 2.3)], 0.2), "enamel")
    m.add(fin([(-2.0, y - 2.3), (-1.0, y - 1.5), (2.5, y - 1.5), (6.0, y - 2.1), (6.05, y - 2.25), (2.5, y - 1.64), (-0.95, y - 1.64), (-2.0, y - 2.45)], 0.26), "brass")
    m.add(sphere(0.34, 10, 5), "glow", at=(0, y - 2.1, -2.3), smooth=60)
    m.add(torus(0.36, 0.05, 10, 4, plane="xy"), "brass", at=(0, y - 2.1, -2.3))
    # Галереи стрельчатых рёбер вдоль бортов.
    for z in np.linspace(-1.6, 5.2, 6):
        rib = xf(prism(arch(0.8, 1.7, 0.55, 4), 0.1, inset=0.03), rot=(0, 90, 0))
        m.add(rib, "enamel", at=(1.36, y - 0.75, z), rot=(0, 0, -14), sym=True)
        m.add(box(0.08, 0.5, 0.36), "glow", at=(1.27, y - 0.3, z), sym=True, smooth=0)
    # Неф под крышей и главная башня-маяк на аркбутанах.
    m.add(cbox(1.7, 0.74, 5.2, 0.1), "enamel", at=(0, y + 1.17, 1.7))
    m.add(prism([(-0.95, 0), (0.95, 0), (0, 0.6)], 5.4), "faction", at=(0, y + 1.54, 1.7))
    m.add(rod((0, y + 2.15, -1.0), (0, y + 2.15, 4.4), 0.05, seg=4), "brass")
    for z in np.linspace(-0.4, 3.8, 5):
        m.add(xf(prism(arch(0.34, 0.5, 0.5, 4), 0.08), rot=(0, 90, 0)), "glow", at=(0.85, y + 0.92, z), sym=True, smooth=0)
    beacon(m, (0, y + 1.5, 1.2), 0.85, 5.2, 12, spire=1.2)
    for z in (-0.9, 3.3):
        buttress(m, (1.15, y + 0.7, z), (0.7, y + 4.2, 1.2 + (z - 1.2) * 0.25), 0.09)
    # Две малые башни на корме.
    for x in (-0.85, 0.85):
        beacon(m, (x, y + 0.8, 5.4), 0.4, 2.7, 8, spire=0.8)
    # Носовая батарея: две башни с парными стволами.
    for z in (-3.6, -1.9):
        base = y + (0.85 if z < -3 else 1.0)
        m.add(lathe([(0.6, 0), (0.6, 0.1), (0.5, 0.5)], 10), "enamel", at=(0, base, z), smooth=35)
        m.add(dome(0.5, 0.22, 10, 2), "faction", at=(0, base + 0.5, z), smooth=50)
        for x in (-0.2, 0.2):
            m.add(capsule((x, base + 0.34, z - 0.3), (x, base + 0.42, z - 2.3), 0.09, 0.07, 6), "steel")
            m.add(xf(cyl(0.1, 0.2, 6), rot=(88, 0, 0)), "brass", at=(x, base + 0.415, z - 2.1))
    # Двигатели.
    for x, yy in ((-0.78, y - 0.12), (0.78, y - 0.12), (0, y + 0.5)):
        m.add(xf(lathe([(0.4, 0), (0.52, 0.5), (0.6, 1.2), (0.5, 1.35)], 12), rot=(90, 0, 0)), "steel", at=(x, yy, 6.8), smooth=40)
        m.add(xf(torus(0.58, 0.05, 12, 4), rot=(90, 0, 0)), "brass", at=(x, yy, 8.0))
        m.add(xf(cyl(0.46, 0.12, 12), rot=(90, 0, 0)), "glow", at=(x, yy, 8.12))
    return m.fit(length=1.5, lift=0.04, center=True)


UNITS = {
    "watcher": watcher,
    "plated_guard": plated_guard,
    "siege_ark": siege_ark,
    "lantern_colossus": lantern_colossus,
    "lantern_frigate": lantern_frigate,
    "beacon_ship": beacon_ship,
}
