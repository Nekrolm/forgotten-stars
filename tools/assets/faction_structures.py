"""Постройки в формах фракций: `structures/<фракция>/<вид>.glb`. Загрузчик ищет их раньше
общих `structures/<вид>.glb` (те остаются запасными и для фракций без своих моделей).

Каждая фракция строит из своего набора форм (docs/art.md): Стражи — стрельчатые арки,
восьмигранные башни-маяки, аркбутаны; Хор — рёбра, раструбы, органные трубы, маски;
Ашар — осколки, иглы, парящие части, обручи света; кланы — коробки, балки, кучи плит,
трубы и цепи. Размер как у общих построек: высота 0,5–0,7, в плане до 0,7."""

import math

import numpy as np

import choir as choir_kit
import clans as clans_kit
import wardens as wardens_kit
from figure import fin
from kit import Model, arc_points, box, chain, cone, cyl, dome, lathe, prism, rbox, ring, rod, shard, sphere, torus, tube, xf


def _around(n, radius, phase=0.0):
    for i in range(n):
        a = math.radians(phase + i * 360.0 / n)
        yield i, math.degrees(a), radius * math.cos(a), radius * math.sin(a)


# --- Конклав Стражей ---------------------------------------------------------------------

def _lancet_window(m: Model, at, yaw, w=0.34, h=0.9, material="glow"):
    m.add(xf(prism(wardens_kit.arch(w, h), 0.08), rot=(0, yaw, 0)), material, at=at, smooth=0)


def wardens_bastion():
    m = Model("wardens_bastion")
    # Восьмигранная куртина из эмали с откосом, по углам башенки с шатрами цвета ордена.
    m.add(lathe([(3.3, 0), (2.9, 0.5), (2.7, 2.1), (2.9, 2.25), (2.9, 2.6), (2.5, 2.6), (2.5, 2.2), (0, 2.2)], 8, phase=22.5), "enamel", smooth=20)
    m.add(lathe([(2.92, 1.5), (2.82, 1.5), (2.8, 1.85), (2.9, 1.85)], 8, phase=22.5), "faction", smooth=0)
    for i, deg, x, z in _around(4, 2.95, 45):
        m.add(lathe([(0.62, 0), (0.5, 2.9), (0.62, 3.0), (0.62, 3.3)], 8), "enamel", at=(x, 0, z), smooth=20)
        m.add(cone(0.66, 1.1, 8), "faction", at=(x, 3.3, z))
        m.add(sphere(0.1, 6, 3), "brass", at=(x, 4.42, z))
    for i, deg, x, z in _around(4, 2.72, 0):
        _lancet_window(m, (x, 0.75, z), 90 - deg, 0.4, 1.0)
    # Ворота-арка спереди.
    m.add(xf(prism(wardens_kit.arch(1.3, 1.7), 0.3)), "brass", at=(0, 0, -2.95), smooth=0)
    m.add(xf(prism(wardens_kit.arch(0.95, 1.4), 0.34)), "faction", at=(0, 0, -2.98), smooth=0)
    # Главная башня-маяк и четыре аркбутана к ней.
    wardens_kit.tower(m, (0, 2.2, 0), 1.25, 3.9, 8, spire=0.8)
    m.add(lathe([(1.36, 0), (1.1, 0.5), (1.02, 1.4), (1.3, 1.4)], 8), "faction", at=(0, 2.2, 0), smooth=0)
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.add(tube([(sx * 2.0, 2.2, sz * 2.0), (sx * 1.9, 3.6, sz * 1.9), (sx * 1.3, 4.0, sz * 1.3), (sx * 0.7, 4.3, sz * 0.7)], 0.13, 4), "enamel")
    return m.fit(height=0.7)


def wardens_city():
    m = Model("wardens_city")
    m.add(cyl(3.3, 0.3, 8, top=3.1, phase=22.5), "steel")
    # Неф ратуши с двускатной кровлей и окнами-арками, вокруг — тонкие башни с шатрами.
    m.add(box(1.9, 1.9, 3.6), "enamel", at=(0.3, 0.3, 0.2), smooth=0)
    m.add(xf(prism([(-1.05, 0), (1.05, 0), (0, 1.3)], 3.8), at=(0.3, 2.2, 0.2)), "faction", smooth=0)
    for z in (-1.0, 0.2, 1.4):
        for sign in (-1, 1):
            _lancet_window(m, (0.3 + sign * 0.96, 0.8, z), 90, 0.4, 1.0)
            m.add(tube([(0.3 + sign * 1.9, 0.3, z + 0.6), (0.3 + sign * 1.8, 1.6, z + 0.6), (0.3 + sign * 1.0, 2.2, z + 0.6)], 0.09, 4), "enamel")
    towers = [(-1.9, -1.4, 0.5, 4.4), (-2.1, 1.0, 0.42, 3.0), (2.3, -0.6, 0.4, 2.6), (2.0, 1.9, 0.46, 3.6), (-0.6, -2.4, 0.4, 2.4), (-0.9, 2.5, 0.36, 2.0)]
    for i, (x, z, r, h) in enumerate(towers):
        m.add(lathe([(r * 1.15, 0), (r * 0.85, h * 0.9), (r * 1.05, h * 0.94), (r * 1.05, h)], 8), "enamel", at=(x, 0.3, z), smooth=20)
        m.add(cone(r * 1.12, r * 2.4, 8), "faction" if i % 2 == 0 else "brass", at=(x, 0.3 + h, z))
        m.add(box(0.1, h * 0.3, 0.1, center=True), "glow", at=(x, 0.3 + h * 0.55, z - r * 0.9), smooth=0)
        m.add(box(0.1, h * 0.3, 0.1, center=True), "glow", at=(x + r * 0.9, 0.3 + h * 0.5, z), smooth=0)
    # Городской маяк над нефом.
    wardens_kit.tower(m, (0.3, 2.3, -1.3), 0.6, 4.6, 8, spire=1.3)
    m.add(xf(prism(wardens_kit.arch(0.8, 1.2), 0.2)), "brass", at=(0.3, 0.3, -1.65), smooth=0)
    return m.fit(height=0.68)


def wardens_factory():
    m = Model("wardens_factory")
    m.add(box(6.4, 0.25, 4.8), "steel")
    # Кузнечный зал-неф: кровля цвета ордена, аркбутаны, окна с отсветом горна.
    m.add(box(3.9, 1.7, 2.8), "enamel", at=(-0.9, 0.25, 0.1), smooth=0)
    m.add(xf(prism([(-1.5, 0), (1.5, 0), (0, 1.25)], 4.1), rot=(0, 90, 0)), "faction", at=(-0.9, 1.95, 0.1), smooth=0)
    for x in (-2.3, -0.9, 0.5):
        _lancet_window(m, (x, 0.55, -1.32), 0, 0.5, 1.1)
        for sz in (-1, 1):
            m.add(tube([(x + 0.7, 0.25, 0.1 + sz * 2.2), (x + 0.7, 1.5, 0.1 + sz * 2.1), (x + 0.7, 2.0, 0.1 + sz * 1.4)], 0.09, 4), "enamel")
            m.add(cone(0.13, 0.5, 4), "brass", at=(x + 0.7, 1.5, 0.1 + sz * 2.1))
    m.add(xf(prism(wardens_kit.arch(1.0, 1.3), 0.12), rot=(0, 90, 0)), "glow", at=(-2.88, 0.25, 0.1), smooth=0)
    # Две трубы-башни с латунными оголовками и светом в жерле.
    for x, z, h, r in ((1.9, 1.2, 4.8, 0.48), (2.5, -0.3, 3.7, 0.4)):
        m.add(lathe([(r * 1.3, 0), (r, h * 0.15), (r * 0.74, h), (r * 0.95, h + 0.1), (r * 0.95, h + 0.4), (r * 0.6, h + 0.4)], 8), "enamel", at=(x, 0.25, z), smooth=20)
        m.add(torus(r * 0.9, 0.08, 8, 4), "brass", at=(x, 0.25 + h * 0.6, z))
        m.add(cyl(r * 0.6, 0.08, 8), "glow", at=(x, 0.6 + h, z))
    # Латунный молот-кран и наковальня во дворе.
    m.add(rod((1.3, 0.25, -1.6), (1.3, 2.4, -1.6), 0.1, seg=4), "brass")
    m.add(rod((0.4, 2.4, -1.6), (2.6, 2.4, -1.6), 0.09, seg=4), "brass")
    m.add(box(0.5, 0.6, 0.5), "steel", at=(2.3, 1.5, -1.6), smooth=0)
    m.add(box(0.9, 0.4, 0.6, top=(1.3, 1.0)), "steel", at=(2.3, 0.25, -1.6), smooth=0)
    return m.fit(height=0.56)


# --- Багровый Хор ------------------------------------------------------------------------

def _rib(m: Model, radius, height, deg, r=0.1, material="bone", lean=0.25):
    a = math.radians(deg)
    pts = []
    for t in np.linspace(0, 1, 6):
        rr = radius * (1 + 0.18 * math.sin(t * math.pi)) * (1 - lean * t * t)
        pts.append((rr * math.cos(a), height * t, rr * math.sin(a)))
    m.add(tube(pts, (r, r * 0.35), 5), material)


def choir_bastion():
    m = Model("choir_bastion")
    # Курган из сажи в клетке рёбер, частокол из клыков, наверху великий раструб.
    m.add(lathe([(3.3, 0), (3.0, 0.9), (2.3, 2.2), (1.5, 3.0), (0, 3.2)], 10), "soot", smooth=30)
    m.add(lathe([(3.05, 0.85), (2.95, 0.85), (2.6, 1.6), (2.7, 1.6)], 10), "faction", smooth=0)
    for i, deg, x, z in _around(10, 3.1, 18):
        _rib(m, 2.75, 4.3, deg, 0.14)
    for i, deg, x, z in _around(20, 3.2, 0):
        m.add(cone(0.16, 0.9 + 0.3 * (i % 2), 5), "bone", at=(x, 0, z), rot=(0, 0, 0))
    m.add(xf(choir_kit.bell(0.5, 1.9, 3.4, 2.0, 0.08), at=(0, 2.7, 0)), "gold", smooth=40)
    m.add(lathe([(0.9, 0), (0.6, 0.4), (0.55, 1.0)], 10), "faction", at=(0, 2.6, 0), smooth=30)
    m.add(sphere(0.55, 10, 5), "glow", at=(0, 3.9, 0))
    # Маска над воротами и полотнища.
    choir_kit.mask(m, (0, 1.75, -2.75), 0.55, tilt=-28)
    m.add(box(1.0, 1.1, 0.3), "void", at=(0, 0, -3.1), rot=(18, 0, 0), smooth=0)
    for sign in (-1, 1):
        m.add(xf(prism([(-0.28, 0), (0.28, 0), (0.28, -1.3), (0, -1.6), (-0.28, -1.3)], 0.05), rot=(-22, sign * 38, 0)), "faction", at=(sign * 1.75, 2.1, -2.15), smooth=0)
    return m.fit(height=0.68)


def choir_city():
    m = Model("choir_city")
    m.add(cyl(3.3, 0.3, 12, top=3.0), "soot")
    # Улей с куполом и рёбрами, вокруг — жилища-трубы органа разной высоты со скошенным верхом.
    m.add(lathe([(1.7, 0), (1.75, 1.2), (1.3, 2.4), (0.5, 3.1), (0, 3.2)], 10), "faction", at=(0, 0.3, 0.2), smooth=30)
    for i, deg, x, z in _around(8, 1.8, 10):
        _rib(m, 1.85, 3.9, deg, 0.09)
    pipes = [(-2.2, -0.9, 0.42, 3.9), (-2.5, 0.4, 0.34, 2.8), (-1.9, 1.7, 0.4, 4.8), (2.1, -1.3, 0.38, 3.2), (2.5, 0.2, 0.44, 5.4),
             (1.9, 1.6, 0.34, 2.5), (0.4, -2.4, 0.36, 2.2), (-0.7, -2.3, 0.3, 3.0), (0.3, 2.6, 0.34, 3.4)]
    for i, (x, z, r, h) in enumerate(pipes):
        m.add(cyl(r, h, 8, top=r * 0.85), "copper" if i % 3 else "soot", at=(x, 0.3, z), smooth=40)
        m.add(xf(cyl(r * 0.95, 0.12, 8), rot=(24, i * 40, 0)), "gold", at=(x, 0.3 + h, z))
        m.add(box(r * 0.5, 0.5, 0.08, center=True), "glow", at=(x, 0.3 + h * 0.35, z - r * 0.92), smooth=0)
        m.add(torus(r * 0.97, 0.05, 8, 4), "bone", at=(x, 0.3 + h * 0.7, z))
    # Кольцо-резонатор над ульем.
    m.add(xf(torus(1.0, 0.1, 20, 5, plane="xy"), at=(0, 4.6, 0.2)), "gold")
    m.add(sphere(0.3, 8, 4), "glow", at=(0, 4.6, 0.2))
    for sign in (-1, 1):
        m.add(rod((sign * 0.5, 3.3, 0.2), (sign * 0.9, 4.2, 0.2), 0.07, seg=5), "bone")
    return m.fit(height=0.64)


def choir_factory():
    m = Model("choir_factory")
    m.add(box(6.4, 0.25, 4.6), "soot")
    # Медный котёл в клетке рёбер со светом внутри, мехи, ряд органных труб-дымоходов.
    pot = np.array([-1.2, 0.25, 0.0])
    m.add(lathe([(0.9, 0), (1.7, 0.6), (1.85, 1.6), (1.4, 2.3), (1.1, 2.4), (1.1, 2.2), (0, 2.1)], 12), "copper", at=pot, smooth=40)
    m.add(cyl(1.08, 0.1, 12), "glow", at=pot + np.array([0, 2.25, 0]))
    m.add(lathe([(1.9, 1.2), (1.8, 1.2), (1.78, 1.6), (1.88, 1.6)], 12), "faction", at=pot, smooth=0)
    for i, deg, x, z in _around(8, 1.0, 0):
        a = math.radians(deg)
        m.add(tube([pot + np.array([2.0 * math.cos(a), 0, 2.0 * math.sin(a)]), pot + np.array([2.25 * math.cos(a), 1.6, 2.25 * math.sin(a)]),
                    pot + np.array([1.5 * math.cos(a), 3.0, 1.5 * math.sin(a)]), pot + np.array([0.9 * math.cos(a), 3.4, 0.9 * math.sin(a)])], (0.12, 0.04), 5), "bone")
    for i, (z, h) in enumerate(((-1.5, 3.2), (-0.9, 4.3), (-0.3, 5.2), (0.3, 4.6), (0.9, 3.6), (1.5, 2.8))):
        m.add(cyl(0.26, h, 8, top=0.3), "faction" if i % 2 else "soot", at=(2.3, 0.25, z), smooth=40)
        m.add(cyl(0.33, 0.12, 8), "gold", at=(2.3, 0.25 + h, z))
        m.add(box(0.12, 0.45, 0.2, center=True), "void", at=(2.03, 1.0, z), smooth=0)
    m.add(box(1.0, 0.9, 3.6), "soot", at=(2.3, 0.25, 0), smooth=0)
    # Мехи: гармошка из трёх клиньев и раструб в сторону котла.
    for k in range(3):
        m.add(box(1.0, 0.24, 1.2, top=(0.9, 0.9)), "faction" if k % 2 == 0 else "bone", at=(0.9, 0.25 + k * 0.24, -1.55), smooth=0)
    m.add(xf(choir_kit.bell(0.14, 0.5, 1.0, 2.0, 0.1), rot=(0, 0, 80)), "gold", at=(0.55, 0.7, -1.55), smooth=40)
    choir_kit.mask(m, (-1.2, 1.3, -1.95), 0.42, tilt=-10)
    return m.fit(height=0.56)


# --- Наследие Ашар -----------------------------------------------------------------------

def remnant_bastion():
    m = Model("remnant_bastion")
    # Гранёный цоколь, венец наклонённых игл, над ним парит светящееся ядро в обруче.
    m.add(lathe([(3.2, 0), (2.9, 0.5), (2.0, 1.0), (0, 1.1)], 6, phase=30), "nacre", smooth=0)
    m.add(lathe([(2.95, 0.45), (2.3, 0.82), (2.2, 0.75), (2.85, 0.38)], 6, phase=30), "faction", smooth=0)
    for i, deg, x, z in _around(6, 2.5, 0):
        needle = xf(xf(shard(0.55, 5.2, 4, 0.22, sz=0.6), rot=(0, 0, 13)), at=(2.5, 0.3, 0))
        m.add(needle, "faction" if i % 2 == 0 else "nacre", rot=(0, -deg, 0), smooth=0)
    for i, deg, x, z in _around(6, 3.0, 30):
        m.add(shard(0.3, 2.2, 3, 0.3), "black_glass", at=(x, 0.2, z), rot=(0, -deg, 0), smooth=0)
    m.add(shard(0.85, 3.0, 6, 0.5), "glow", at=(0, 2.4, 0), smooth=0)
    m.add(shard(1.05, 1.5, 6, 0.75), "black_glass", at=(0, 1.0, 0), smooth=0)
    m.add(torus(1.55, 0.07, 24, 4), "glow", at=(0, 3.9, 0), rot=(8, 0, 6))
    m.add(torus(2.1, 0.05, 24, 4), "nacre", at=(0, 3.0, 0), rot=(-6, 0, -4))
    for i, deg, x, z in _around(5, 1.55, 20):
        m.add(shard(0.14, 0.7, 3, 0.4), "glass", at=(x, 4.2, z), smooth=0)
    m.add(shard(0.3, 1.6, 4, 0.3), "nacre", at=(0, 5.7, 0), smooth=0)
    return m.fit(height=0.7)


def remnant_city():
    m = Model("remnant_city")
    m.add(lathe([(3.2, 0), (3.0, 0.25), (0, 0.4)], 7), "black_glass", smooth=0)
    # Шпили-осколки стоят на остриях, между ними парят грани и обручи.
    spires = [(0.0, 0.0, 0.8, 6.6, "nacre"), (-1.6, -0.9, 0.5, 4.2, "faction"), (1.5, -1.2, 0.55, 4.9, "nacre"), (1.8, 1.0, 0.45, 3.4, "faction"),
              (-1.7, 1.3, 0.5, 3.8, "nacre"), (0.2, 2.2, 0.4, 2.8, "faction"), (-0.3, -2.3, 0.4, 2.5, "nacre"), (-2.6, 0.2, 0.3, 2.0, "black_glass"),
              (2.7, -0.1, 0.3, 2.3, "black_glass")]
    for i, (x, z, r, h, material) in enumerate(spires):
        m.add(shard(r, h, 5 if i % 2 else 4, 0.3, phase=i * 23), material, at=(x, 0.25, z), smooth=0)
        m.add(shard(r * 0.4, h * 0.4, 4, 0.5), "glow", at=(x, 0.25 + h * 0.2, z - r * 0.55), smooth=0)
    m.add(torus(1.3, 0.06, 24, 4), "glow", at=(0, 4.6, 0), rot=(10, 0, 5))
    m.add(torus(2.3, 0.05, 28, 4), "nacre", at=(0, 2.2, 0), rot=(-5, 0, 3))
    for i, deg, x, z in _around(7, 2.3, 12):
        m.add(shard(0.16, 0.8, 3, 0.4), "glass" if i % 2 else "faction", at=(x, 2.0, z), smooth=0)
    m.add(shard(0.25, 1.2, 4, 0.4), "faction", at=(0.5, 6.3, 0.3), smooth=0)
    return m.fit(height=0.68)


def remnant_factory():
    m = Model("remnant_factory")
    m.add(lathe([(3.2, 0), (3.0, 0.25), (0, 0.35)], 6, sz=0.72), "black_glass", smooth=0)
    # Расколотая жеода со светом внутри, над ней парят грани-зеркала, сбоку растёт виток раковины.
    geode = np.array([-0.8, 0.3, 0.0])
    for sign in (-1, 1):
        half = lathe([(0.3, 0), (1.5, 0.5), (1.75, 1.5), (1.2, 2.5), (0, 2.9)], 7, sz=0.9)
        keep = half[np.all(half[:, :, 0] * sign >= -1e-6, axis=1)]
        m.add(keep, "nacre", at=geode + np.array([sign * 0.3, 0, 0]), rot=(0, 0, -sign * 8), smooth=0)
        m.add(xf(prism([(-1.1, 0.4), (0, 0.1), (1.1, 0.4), (1.3, 1.5), (0.8, 2.5), (0, 2.85), (-0.8, 2.5), (-1.3, 1.5)], 0.06), rot=(0, 90, 0)), "faction",
              at=geode + np.array([sign * 0.3, 0, 0]), rot=(0, 0, -sign * 8), smooth=0)
    m.add(shard(0.42, 2.6, 5, 0.5), "glow", at=geode + np.array([0, 0.3, 0]), smooth=0)
    for i, a in enumerate((-50, -15, 20, 55)):
        r = math.radians(a)
        m.add(xf(prism([(0, 0.55), (0.34, 0), (0, -0.55), (-0.34, 0)], 0.05), rot=(-25, 0, 0)), "faction" if i % 2 else "glass",
              at=(geode[0] + 2.1 * math.sin(r), 3.6 + 0.2 * (i % 2), 2.0 * math.cos(r) * 0.4), rot=(0, a, 0), smooth=0)
    m.add(torus(1.6, 0.06, 24, 4), "glow", at=geode + np.array([0, 3.2, 0]), rot=(0, 0, 6))
    # Виток-труба: ряд растущих колец и игла.
    z, radius = 0.0, 0.22
    for i in range(5):
        grown = radius * 1.3 + 0.04
        m.add(lathe([(radius, 0), (grown, 0.7), (grown * 0.88, 0.85)], 7, phase=i * 12), "nacre", at=(2.0, 0.3 + z, -0.3), smooth=25)
        m.add(torus(grown, 0.04, 7, 4), "black_glass", at=(2.0, 0.3 + z + 0.72, -0.3))
        z += 0.8
        radius = grown * 0.88
    m.add(sphere(radius * 0.8, 8, 4), "glow", at=(2.0, 0.3 + z, -0.3))
    m.add(shard(0.3, 2.4, 4, 0.25), "faction", at=(2.3, 0.3, 1.3), rot=(0, 0, -10), smooth=0)
    m.add(shard(0.22, 1.6, 3, 0.25), "black_glass", at=(1.4, 0.3, 1.6), rot=(8, 0, 6), smooth=0)
    return m.fit(height=0.56)


# --- Ржавые кланы ------------------------------------------------------------------------

def clans_bastion():
    m = Model("clans_bastion")
    rng = np.random.default_rng(41)
    # Стена из наваренных плит разной высоты, вышка из балок с прожекторами, цепи и лом.
    for i, deg, x, z in _around(10, 2.9, 0):
        h = 1.8 + rng.random() * 1.0
        material = ("rust", "faction", "iron", "faction", "rust")[i % 5]
        m.add(box(2.0, h, 0.36, top=(0.9 + 0.1 * rng.random(), 1.0), shift=(rng.uniform(-0.1, 0.1), 0)), material, at=(x, 0, z), rot=(0, 90 - deg + rng.uniform(-6, 6), rng.uniform(-4, 4)), smooth=0)
        if i % 2 == 0:
            m.add(box(1.4, 0.2, 0.42), "signal", at=(x, h * 0.55, z), rot=(0, 90 - deg, 0), smooth=0)
        m.add(rod((x * 1.08, 0, z * 1.08), (x * 0.98, h + 0.4, z * 0.98), 0.1, seg=4), "iron")
    m.add(box(1.3, 1.5, 0.3), "void", at=(0, 0, -3.0), smooth=0)
    m.add(box(1.7, 0.3, 0.5), "signal", at=(0, 1.5, -3.0), smooth=0)
    # Блокгауз-коробка и вышка.
    m.add(box(2.6, 1.9, 2.4), "rust", at=(0.2, 0, 0.3), smooth=0)
    m.add(box(2.8, 0.25, 2.6), "faction", at=(0.2, 1.9, 0.3), smooth=0)
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.add(rod((0.2 + sx * 0.9, 2.1, 0.3 + sz * 0.9), (0.2 + sx * 0.55, 5.0, 0.3 + sz * 0.55), 0.09, seg=4), "iron")
        m.add(rod((0.2 + sx * 0.9, 2.1, 0.3 - 0.9), (0.2 - sx * 0.6, 4.4, 0.3 - 0.6), 0.05, seg=4), "iron")
        m.add(rod((0.2 + sx * 0.9, 2.1, 0.3 + 0.9), (0.2 - sx * 0.6, 4.4, 0.3 + 0.6), 0.05, seg=4), "iron")
    m.add(box(1.7, 0.7, 1.7), "faction", at=(0.2, 5.0, 0.3), smooth=0)
    m.add(box(2.0, 0.12, 2.0), "rust", at=(0.2, 5.7, 0.3), rot=(0, 0, 5), smooth=0)
    for sx in (-1, 1):
        m.add(xf(cyl(0.22, 0.3, 8), rot=(90, 0, 0)), "iron", at=(0.2 + sx * 0.5, 5.3, -0.75))
        m.add(xf(cyl(0.18, 0.05, 8), rot=(90, 0, 0)), "glow", at=(0.2 + sx * 0.5, 5.3, -0.82))
    m.add(rod((0.9, 5.8, 0.9), (1.0, 7.0, 1.0), 0.04, seg=4), "iron")
    m.add(fin([(0.0, 6.6), (0.8, 6.75), (0.0, 7.0)], 0.04), "signal", at=(0.95, 0, 0.95))
    m.add(chain((2.6, 2.3, -1.2), (0.9, 4.9, -0.2), 0.5, 8, 0.05), "iron")
    clans_kit.scrap_pile(m, rng, 8, (-1.6, 0.3, -1.3), (0.6, 0.25, 0.6), 0.7)
    return m.fit(height=0.7)


def clans_city():
    m = Model("clans_city")
    rng = np.random.default_rng(57)
    m.add(box(6.2, 0.2, 5.4), "iron", smooth=0)
    # Штабеля жилых коробок на балках, лестницы-мостки, трубы, антенна, тенты.
    stacks = [(-1.9, -1.2, 4), (0.1, -0.2, 6), (2.0, -1.1, 3), (-1.7, 1.4, 3), (0.6, 1.8, 2), (2.2, 1.1, 4)]
    palette = ("rust", "faction", "iron", "faction", "rust", "signal")
    for s, (x, z, levels) in enumerate(stacks):
        y = 0.2
        for level in range(levels):
            w, d, h = 1.5 + rng.uniform(-0.2, 0.3), 1.2 + rng.uniform(-0.2, 0.3), 0.75 + rng.uniform(-0.1, 0.15)
            material = palette[(s * 2 + level) % len(palette)] if not (level == levels - 1 and s % 2 == 0) else "faction"
            m.add(box(w, h, d), material, at=(x + rng.uniform(-0.25, 0.25), y, z + rng.uniform(-0.2, 0.2)), rot=(0, rng.uniform(-14, 14), 0), smooth=0)
            if rng.random() < 0.7:
                m.add(box(0.36, 0.26, 0.06), "glow", at=(x + rng.uniform(-0.3, 0.3), y + h * 0.45, z - d / 2 - 0.12), smooth=0)
            y += h + 0.04
        for sx in (-1, 1):
            m.add(rod((x + sx * 0.85, 0.2, z + 0.7), (x + sx * 0.8, y, z + 0.65), 0.06, seg=4), "iron")
        if s % 2 == 1:
            m.add(cyl(0.16, 1.2, 6), "iron", at=(x + 0.3, y, z))
            m.add(cyl(0.22, 0.14, 6), "rust", at=(x + 0.3, y + 1.2, z))
    m.add(rod((-1.9, 3.2, -1.2), (0.1, 3.9, -0.2), (0.3, 0.05), seg=4), "rust")
    m.add(rod((0.1, 3.0, -0.2), (2.2, 3.3, 1.1), (0.3, 0.05), seg=4), "rust")
    m.add(chain((0.1, 5.0, -0.2), (2.0, 2.6, -1.1), 0.5, 8, 0.045), "iron")
    m.add(rod((0.4, 5.0, 0.0), (0.5, 7.0, 0.1), 0.05, 0.02, 4), "iron")
    m.add(xf(ring(0.0, 0.5, 0.05, 10), rot=(60, 30, 0)), "signal", at=(0.5, 6.4, 0.0))
    m.add(xf(box(1.9, 0.05, 1.3, center=True), rot=(14, 0, 8)), "faction", at=(0.5, 1.9, 2.5), smooth=0)
    clans_kit.scrap_pile(m, rng, 6, (-2.6, 0.4, 0.2), (0.3, 0.2, 0.6), 0.6)
    return m.fit(height=0.66)


def clans_factory():
    m = Model("clans_factory")
    rng = np.random.default_rng(73)
    m.add(box(6.4, 0.2, 4.8), "iron", smooth=0)
    # Плавильный барабан с огненной пастью, три трубы с оголовками, конвейер и куча лома.
    drum = np.array([-1.3, 0.2, 0.2])
    m.add(lathe([(1.5, 0), (1.75, 0.3), (1.75, 2.0), (1.4, 2.6), (0.6, 2.9), (0, 2.9)], 10), "rust", at=drum, smooth=25)
    for y in (0.5, 1.2, 1.9):
        m.add(torus(1.78, 0.08, 10, 4), "iron" if y != 1.2 else "signal", at=drum + np.array([0, y, 0]))
    m.add(box(1.2, 1.0, 0.3), "iron", at=drum + np.array([0, 0.1, -1.7]), smooth=0)
    m.add(box(0.9, 0.7, 0.3), "glow", at=drum + np.array([0, 0.2, -1.76]), smooth=0)
    for k in (-1, 0, 1):
        m.add(box(0.07, 0.75, 0.08), "iron", at=drum + np.array([k * 0.28, 0.2, -1.93]), smooth=0)
    m.add(box(2.6, 1.3, 2.2), "faction", at=(1.6, 0.2, 0.6), smooth=0)
    m.add(xf(box(2.8, 0.1, 2.4, center=True), rot=(0, 0, 7)), "rust", at=(1.6, 1.6, 0.6), smooth=0)
    m.add(box(1.0, 0.8, 0.1), "void", at=(1.6, 0.2, -0.52), smooth=0)
    for i, (x, z, h, r) in enumerate(((-1.9, 1.0, 5.6, 0.36), (-0.8, 1.3, 4.6, 0.32), (0.3, 1.2, 3.8, 0.3))):
        m.add(cyl(r, h, 8, top=r * 0.85), "iron" if i != 1 else "faction", at=(x, 0.2, z), rot=(rng.uniform(-3, 3), 0, rng.uniform(-3, 3)), smooth=40)
        m.add(lathe([(r * 0.9, 0), (r * 1.4, 0.15), (r * 1.4, 0.3), (r * 0.5, 0.5)], 8), "rust", at=(x, 0.2 + h, z))
        m.add(torus(r * 0.98, 0.05, 8, 4), "signal", at=(x, 0.2 + h * 0.7, z))
    # Конвейер от кучи лома к барабану и кран-балка.
    m.add(rod((2.6, 0.5, -1.7), (-0.4, 2.3, -0.9), (0.34, 0.07), seg=4), "rubber")
    for t in (0.2, 0.6):
        p = np.array([2.6, 0.5, -1.7]) * (1 - t) + np.array([-0.4, 2.3, -0.9]) * t
        m.add(rod((p[0], 0.2, p[2]), p, 0.05, seg=4), "iron")
    clans_kit.scrap_pile(m, rng, 10, (2.5, 0.5, -1.7), (0.5, 0.3, 0.45), 0.6)
    m.add(rod((2.9, 0.2, 2.0), (2.9, 3.2, 2.0), 0.09, seg=4), "iron")
    m.add(rod((2.9, 3.2, 2.0), (0.8, 3.5, 1.9), 0.07, seg=4), "signal")
    m.add(chain((1.0, 3.45, 1.9), (1.0, 2.0, 1.9), 0.0, 5, 0.04), "iron")
    return m.fit(height=0.56)


ASSETS = {}
for _faction, _builders in (("wardens", (wardens_bastion, wardens_city, wardens_factory)), ("choir", (choir_bastion, choir_city, choir_factory)),
                            ("remnant", (remnant_bastion, remnant_city, remnant_factory)), ("clans", (clans_bastion, clans_city, clans_factory))):
    for _kind, _builder in zip(("bastion", "city", "factory"), _builders):
        ASSETS[f"models/structures/{_faction}/{_kind}"] = _builder
