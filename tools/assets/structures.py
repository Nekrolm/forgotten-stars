"""Постройки: бастион, город, фабрика. Модель у каждого вида одна на все фракции
(загрузчик ищет `structures/<kind>.glb`), поэтому формы нейтральные — камень, сталь,
тёмная кровля, — а принадлежность показывают части `faction` и свет `glow`."""

import numpy as np

from figure import fin
from kit import Model, box, cone, cyl, dome, lathe, prism, rod, sphere, torus, tube, xf


def bastion():
    m = Model("bastion")
    # Восьмигранное основание с откосом и зубцами.
    m.add(lathe([(3.3, 0), (2.8, 1.9), (2.95, 2.0), (2.95, 2.4), (2.6, 2.4), (2.6, 2.0)], 8, phase=22.5), "stone", smooth=20)
    for a in range(0, 360, 45):
        r = np.radians(a)
        for off in (-0.55, 0.55):
            c, s = np.cos(r), np.sin(r)
            m.add(box(0.5, 0.45, 0.4), "stone", at=(2.75 * c - off * s, 2.4, 2.75 * s + off * c), rot=(0, -a + 90, 0))
        if a % 90 == 45:
            # Орудия в амбразурах.
            m.add(rod((2.6 * np.cos(r), 1.3, 2.6 * np.sin(r)), (3.9 * np.cos(r), 1.5, 3.9 * np.sin(r)), 0.13, 0.1, 6), "steel")
            m.add(box(0.7, 0.5, 0.3, center=True), "stone_dark", at=(2.95 * np.cos(r), 1.3, 2.95 * np.sin(r)), rot=(0, -a + 90, 0))
    # Ворота спереди.
    m.add(box(1.3, 1.5, 0.3), "stone_dark", at=(0, 0, -3.05), rot=(14, 0, 0))
    m.add(box(0.9, 1.15, 0.3), "faction", at=(0, 0, -3.12), rot=(14, 0, 0))
    # Главная башня: гранёный ствол, навесной ярус, кровля цвета фракции, огонь на шпиле.
    m.add(lathe([(1.5, 0), (1.25, 2.3), (1.6, 2.7), (1.6, 3.3), (1.3, 3.3)], 4, phase=45), "stone_dark", at=(0, 2.0, 0), smooth=20)
    for a in range(0, 360, 90):
        r = np.radians(a)
        c, s = np.cos(r), np.sin(r)
        m.add(box(0.12, 1.5, 0.7), "faction", at=(1.02 * c, 2.6, 1.02 * s), rot=(0, -a, -4))
        m.add(box(0.1, 0.5, 0.22), "glow", at=(1.16 * c, 4.75, 1.16 * s), rot=(0, -a, 0))
        for off in (-0.75, 0.75):
            m.add(box(0.4, 0.35, 0.4), "stone_dark", at=(1.15 * c - off * s, 5.3, 1.15 * s + off * c), rot=(0, -a, 0))
    m.add(cone(1.25, 1.5, 4, phase=45), "faction", at=(0, 5.3, 0))
    m.add(rod((0, 6.7, 0), (0, 7.6, 0), 0.05, seg=4), "steel")
    m.add(sphere(0.2, 8, 4), "glow", at=(0, 7.1, 0))
    m.add(fin([(0.05, 7.2), (0.9, 7.35), (0.05, 7.6)], 0.04), "faction")
    return m.fit(height=0.68)


def city():
    m = Model("city")
    m.add(cyl(3.3, 0.3, 12, top=3.1), "stone_dark")
    towers = [  # x, z, радиус, высота, граней, материал
        (0.0, 0.2, 0.75, 5.2, 6, "stone"), (1.5, -0.9, 0.55, 3.4, 4, "stone"), (-1.4, -1.1, 0.6, 2.6, 6, "stone_dark"),
        (-1.7, 1.0, 0.5, 3.9, 4, "stone"), (1.7, 1.2, 0.65, 2.2, 8, "stone_dark"), (0.2, -2.0, 0.5, 1.8, 4, "stone"),
        (0.3, 2.1, 0.45, 2.9, 6, "stone_dark"), (-2.4, -0.1, 0.4, 1.5, 4, "stone"), (2.5, 0.1, 0.4, 1.7, 6, "stone"),
    ]
    for i, (x, z, r, h, seg, material) in enumerate(towers):
        m.add(lathe([(r, 0), (r * 0.9, h * 0.75), (r * 0.72, h * 0.78), (r * 0.66, h)], seg, phase=i * 17.0), material, at=(x, 0.3, z), smooth=20)
        # Светящиеся окна-полосы.
        for k in range(2 + i % 2):
            a = np.radians(i * 50 + k * 140)
            m.add(box(0.1, h * 0.28, 0.08, center=True), "glow", at=(x + r * 0.88 * np.cos(a), 0.3 + h * (0.35 + 0.15 * k), z + r * 0.88 * np.sin(a)), rot=(0, -np.degrees(a), 0))
        if i in (0, 3, 6):
            m.add(cone(r * 0.75, h * 0.3, seg, phase=i * 17.0), "faction", at=(x, 0.3 + h, z))
        else:
            m.add(cyl(r * 0.75, 0.12, seg, phase=i * 17.0), "roof", at=(x, 0.3 + h, z))
    # Шпиль главной башни с огнём, купол зала, мост между башнями.
    m.add(rod((0, 7.0, 0.2), (0, 8.0, 0.2), 0.05, 0.02, 4), "steel")
    m.add(sphere(0.16, 8, 4), "glow", at=(0, 7.2, 0.2))
    m.add(cyl(0.95, 0.7, 10), "stone", at=(-0.3, 0.3, -1.3 + 2.9))
    m.add(dome(1.0, 0.75, 10, 3), "faction", at=(1.1, 0.9, 0.3))
    m.add(cyl(1.02, 0.6, 10), "stone", at=(1.1, 0.3, 0.3))
    m.add(rod((0, 3.3, 0.2), (-1.7, 3.0, 1.0), (0.1, 0.14), seg=4), "roof")
    m.add(rod((0, 2.6, 0.0), (1.5, 2.5, -0.9), (0.1, 0.14), seg=4), "roof")
    return m.fit(height=0.66)


def factory():
    m = Model("factory")
    m.add(box(6.4, 0.25, 4.6), "stone_dark")
    # Цех с пилообразной крышей и полосой цвета фракции.
    m.add(box(3.8, 1.6, 3.2), "stone", at=(-0.9, 0.25, 0.2))
    for i in range(4):
        z = -1.0 + i * 0.8
        m.add(xf(prism([(-0.4, 0), (0.4, 0), (0.4, 0.65)], 3.8), rot=(0, 90, 0)), "roof", at=(-0.9, 1.85, z))
        m.add(box(3.6, 0.5, 0.05), "glow", at=(-0.9, 1.9, z + 0.4), rot=(0, 0, 0))
    m.add(box(3.86, 0.45, 3.26), "faction", at=(-0.9, 1.0, 0.2))
    # Ворота с отсветом печи.
    m.add(box(1.3, 1.1, 0.12), "stone_dark", at=(-1.6, 0.25, -1.44))
    m.add(box(1.0, 0.85, 0.12), "glow", at=(-1.6, 0.25, -1.5))
    # Дымовые трубы.
    for x, z, h, r in ((1.9, 1.1, 4.6, 0.42), (2.6, 0.0, 3.6, 0.36)):
        m.add(lathe([(r * 1.3, 0), (r, h * 0.2), (r * 0.72, h), (r * 0.5, h)], 8), "stone", at=(x, 0.25, z))
        m.add(torus(r * 0.84, 0.07, 8, 4), "faction", at=(x, 0.25 + h * 0.72, z))
        m.add(cyl(r * 0.8, 0.22, 8), "roof", at=(x, 0.25 + h, z))
    # Шаровой резервуар на опорах и трубопровод.
    tank = np.array([2.0, 1.5, -1.3])
    m.add(sphere(0.85, 10, 5), "steel", at=tank)
    m.add(torus(0.87, 0.05, 10, 4), "faction", at=tank)
    for a in (45, 135, 225, 315):
        r = np.radians(a)
        m.add(rod(tank + np.array([0.6 * np.cos(r), -0.5, 0.6 * np.sin(r)]), (tank[0] + 0.8 * np.cos(r), 0.25, tank[2] + 0.8 * np.sin(r)), 0.06, seg=4), "steel")
    m.add(tube([tank + np.array([-0.8, 0, 0]), (0.9, 1.5, -1.3), (0.9, 1.5, -0.6), (1.0, 1.2, -0.6)], 0.11, 6), "steel")
    m.add(tube([(1.9, 2.2, 1.1), (1.0, 2.2, 1.1), (1.0, 1.9, 1.1)], 0.13, 6), "steel")
    # Козловой кран над двором.
    for x in (-2.9, 0.6):
        m.add(rod((x, 0.25, 2.1), (x, 2.6, 2.1), 0.07, seg=4), "steel")
    m.add(rod((-3.1, 2.6, 2.1), (0.8, 2.6, 2.1), 0.1, seg=4), "faction")
    m.add(rod((-1.4, 2.5, 2.1), (-1.4, 1.5, 2.1), 0.03, seg=4), "steel")
    m.add(box(0.6, 0.4, 0.5), "stone_dark", at=(-1.4, 1.1, 2.1), rot=(0, 20, 0))
    return m.fit(height=0.5)


STRUCTURES = {
    "bastion": bastion,
    "city": city,
    "factory": factory,
}
