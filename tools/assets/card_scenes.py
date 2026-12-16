"""Сцены картинок карт: по функции на карту, имя функции — идентификатор карты.

Каждая сцена ставит отряды, для которых карта предназначена (поле `unit.requires` боевой
карты, отряды из эффекта события), или жетон приказа с эмблемой фракции (улучшения
приказов) и добавляет знак эффекта: залп и вспышки — атака, купол или стена — защита,
птица и свет — боевой дух, кубики — переброс, плитки карт — игра с рукой, шторм — Разлом.
Карта без своей функции получает сцену по умолчанию из `fallback` (по данным карты), так
что новая карта не останется без картинки; свою сцену ей стоит дописать здесь.

Все образы свои: чужих названий, знаков и силуэтов здесь нет (docs/ip-guidelines.md)."""

import math

import numpy as np

import kit
import symbols
from card_stage import FACE_COLORS, lin, mix

OFFENCE = lin(FACE_COLORS["offence"])
DEFENCE = lin(FACE_COLORS["defence"])
MORALE = lin(FACE_COLORS["morale"])
WHITE = np.ones(3)
FIRE = lin((1.0, 0.55, 0.2))
RIFT = lin((0.6, 0.35, 0.95))
ENEMY = {"wardens": "choir", "choir": "wardens", "remnant": "clans", "clans": "remnant"}
GRUNT = {"wardens": "watcher", "choir": "novice", "remnant": "glass_husk", "clans": "scrapper"}
ELITE = {"wardens": "plated_guard", "choir": "blade_cantor", "remnant": "lightbearer", "clans": "welder"}
ORDER_SIGNS = symbols.ORDERS


def forward(yaw, pitch=0.0):
    """Куда смотрит модель с таким поворотом."""
    return kit.rotation(pitch, yaw, 0) @ np.array([0.0, 0.0, -1.0])


def storm_wall(s, at=(0, 0, 0), yaw=0.0, scale=1.0):
    """Шторм Разлома: та же модель, что стоит на карте (длина 12 вдоль X)."""
    return s.place("models/tokens/storm", at, yaw, 0, 0, scale / 1.8)


# =======================================================================================
# Боевые карты: Конклав Стражей


def undying_lantern(s):
    s.ground("basalt")
    s.mood("night", sun=(215, 30))
    w = s.unit("watcher", (0, 0), yaw=20)
    s.squad("plated_guard", 3, (1.5, 1.6), yaw=15, rows=3)
    s.cam((0.1, 0.72, 0), 2.5, az=-28, el=-3, shift=(0.25, 0.08))
    s.stars().ridges()
    lamp = w.point(-0.6, 0.93, -0.3)
    s.rays(lamp, 11, 240, MORALE, 0.3, behind=False)
    s.flash(lamp, 20, MORALE, 4)
    s.sigil(symbols.face_morale(), (0.8, 0.26), 80, MORALE, 0.22)


def enamel_bulwark(s):
    s.ground("salt")
    s.mood("day", tint=0.45)
    s.structure("bastion", (0.5, 4.2), yaw=20, scale=3.4)
    for i in range(4):
        s.unit("plated_guard", (-1.8 + i * 1.2, 0.1 * (i % 2)), yaw=-38)
    s.wall((0, 0, -1.0), 6.4, 1.7, yaw=0, cells=6)
    s.cam((0.2, 0.9, 0.6), 6.2, az=38, el=7, fov=36)
    s.ridges(2, 0.1).disc((0.16, 0.2), 34, (0.8, 0.85, 0.95))


def blinding_beam(s):
    s.space().mood("void", sun=(120, 30))
    f = s.unit("lantern_frigate", (0, 0, 0), yaw=-58, pitch=6, roll=-10, scale=1.5)
    s.planet((9, -7, 14), 8.5, (0.5, 0.42, 0.36))
    s.cam((1.2, 0.3, 0.6), 5.4, az=18, el=12, shift=(0.6, 0))
    aim = forward(-58, 6)
    s.beam(f.nose + aim * 0.1, f.nose + aim * 30, 0.11, mix(s.color, WHITE, 0.6), 4.0)
    s.stars().nebula(power=0.3, at=(0.25, 0.35))
    s.flash(f.nose, 46, mix(s.color, WHITE, 0.7), 8)


def silent_snare(s):
    s.ground("moss", relief=1.3)
    s.mood("night", sun=(140, 30), fog=0.03, exposure=1.3)
    foe = s.unit("novice", (0, 0), yaw=150, pose="rout", faction="choir")
    for i in range(5):
        a = math.radians(40 + i * 72)
        s.unit("watcher", (math.sin(a) * 2.9, -math.cos(a) * 2.9), yaw=-math.degrees(a) + 180 + 0, look="dark" if i % 2 else None)
    s.ring((0, 0.04, 0), 1.25, color=mix(s.color, WHITE, 0.3), power=1.6, thickness=0.02)
    s.ring((0, 0.04, 0), 2.1, color=s.color, power=0.9, thickness=0.015, arc=300, start=40)
    s.cam((0, 0.5, 0), 6.0, az=25, el=24, fov=36)
    s.stars(140).ridges(2, 0.1)
    s.glow(foe.centre, 34, OFFENCE, 0.35)


def far_watch(s):
    s.ground("ice", relief=1.6, flat=2.0)
    s.mood("dawn", tint=0.3)
    s.prop("rock_a", (0, 0), scale=1.2, yaw=30)
    w = s.unit("watcher", (0, 1.25, 0.1), yaw=0)
    s.unit("lantern_frigate", (5, 4.6, -15), yaw=70, scale=2.4, roll=-8)
    for i in range(6):
        s.unit(GRUNT["choir"], (-6 + i * 2.4 + (i % 2), -17 - (i % 3) * 2), yaw=180, faction="choir", look="dark")
    s.cam((0.3, 1.8, -1.5), 3.6, az=152, el=10, fov=46, shift=(0.9, 0))
    s.ridges(3, 0.2).disc((0.3, 0.3), 46, (0.9, 0.8, 0.7), halo=0.5)
    lamp = w.point(0, 0.9, -1)
    s.beam(lamp, lamp + np.array([1.5, -2.2, -15]), 0.05, mix(s.color, WHITE, 0.5), 1.4, core=False)
    s.flash(lamp, 12, mix(s.color, WHITE, 0.6), 4)


def watch_shadows(s):
    s.ground("basalt", relief=0.8)
    s.mood("night", backlit=True, fog=0.09, tint=0.6)
    s.unit("watcher", (0, 0), yaw=-20, look="dark")
    s.unit("watcher", (-1.3, 0.9), yaw=10, look="dark")
    s.unit("watcher", (1.5, 1.4), yaw=-45, look="dark")
    s.unit("watcher", (0.75, 0.5), yaw=-10, look="ghost")
    s.unit("watcher", (-0.7, 0.4), yaw=-30, look="ghost")
    s.cam((0, 0.6, 0.3), 3.3, az=12, el=-2)
    s.disc((0.5, 0.36), 78, (0.75, 0.82, 1.0), lit=(0, 0), halo=0.7)
    s.stars(120).ridges(2, 0.1)
    s.motes(40, mix(s.color, WHITE, 0.5), 0.5)


def colossus_dawn(s):
    s.ground("dunes")
    s.mood("dawn", sun=(178, 9), tint=0.25)
    c = s.unit("lantern_colossus", (0, 0), yaw=-12)
    s.squad("plated_guard", 4, (1.9, -0.4), yaw=-12, rows=2, spread=0.8)
    s.unit("beacon_ship", (-7, 7.5, -16), yaw=-80, scale=2.8, roll=-6)
    s.cam((0.3, 1.25, 0), 5.0, az=-14, el=-6, shift=(0.3, 0.15))
    s.ridges(2, 0.12)
    sun = c.point(0.2, 0.25, 0) + np.array([1.2, 0, 60.0])
    s.rays(sun, 14, 330, lin((1.0, 0.85, 0.6)), 0.3)
    s.glow(sun, 70, lin((1.0, 0.8, 0.55)), 1.6, behind=True)
    s.flash(c.point(0, 0.93, -0.5), 16, MORALE, 4)


def beacon_barrage(s):
    s.space().mood("void", sun=(60, 40))
    s.planet((0, -15.5, 3), 14.0, (0.45, 0.33, 0.28))
    ship = s.unit("beacon_ship", (0, 1.6, 0), yaw=-72, pitch=-8, scale=1.3)
    s.cam((0.2, 0.2, 0.5), 7.4, az=10, el=14)
    for i in range(5):
        x = -2.2 + i * 1.05
        hit = np.array([x * 1.5 - 0.3, -1.75 + 0.1 * abs(i - 2), 1.5 - 0.6 * i])
        s.beam(ship.point(0, 0.2, -0.8 + 0.4 * i), hit, 0.045, mix(OFFENCE, WHITE, 0.35), 3.2)
        s.flash(hit, 16, mix(OFFENCE, (1, 0.8, 0.5), 0.6), 4)
    s.stars().nebula(power=0.22, at=(0.8, 0.2))


def closed_ranks(s):
    s.ground("ash")
    s.mood("dusk", tint=0.4)
    for row in range(2):
        for i in range(4):
            s.unit("plated_guard", (-1.35 + i * 0.9 + 0.2 * row, row * 0.85), yaw=-20)
    s.structure("bastion", (-5.5, 7.5), yaw=-30, scale=3.0)
    s.ring((0, 0.04, 0.4), 2.4, color=mix(DEFENCE, WHITE, 0.3), power=1.6)
    s.cam((0, 0.5, 0.4), 5.6, az=22, el=34, fov=34)
    s.sigil(symbols.face_defence(), anchor=(0, 0.02, -3.4), size=46, color=DEFENCE, power=0.3)


def oath_charge(s):
    s.ground("dunes")
    s.mood("day", tint=0.3, sun=(70, 35))
    for i, (x, z) in enumerate([(0, 0), (0.9, 1.0), (-0.7, 1.5), (1.9, 2.1), (0.3, 2.8)]):
        s.unit("plated_guard", (x, z), yaw=0, pose="attack", t=0.26 + 0.03 * (i % 3))
    s.cam((0.6, 0.75, 1.4), 5.2, az=78, el=3, fov=36)
    s.ridges(3, 0.15)
    s.streaks(0, 34, WHITE, 0.3, 150, region=(0, 0.25, 1, 0.95))
    s.smoke((0.5, 0.05, 2.2), 6, 30, 26, 60, lin((0.55, 0.45, 0.32)), 0.3)
    s.sigil(symbols.face_morale(), (0.2, 0.2), 60, MORALE, 0.3)


def unbroken_vow(s):
    s.ground("ice")
    s.mood("night", sun=(60, 45), tint=0.5)
    b = s.structure("bastion", (0, 0), yaw=25, scale=3.2)
    s.squad("plated_guard", 3, (0.4, -2.6), yaw=10, rows=3, spread=1.0)
    s.dome((0, 0, 0), 3.9, alpha=0.04)
    s.cam((0, 1.5, 0), 9.4, az=12, el=9, fov=36)
    s.stars().ridges(2).aurora(mix(s.color, MORALE, 0.3), 0.35)
    s.flash(b.top, 20, MORALE, 6)


def siege_hammer(s):
    s.ground("rust")
    s.mood("ember", sun=(95, 30), tint=0.2)
    ark = s.unit("siege_ark", (0, 0), yaw=-62, pose="attack", t=0.12)
    s.prop("wall_ruin", (4.4, -2.6), yaw=-64, scale=0.8)
    aim = forward(-62)
    muzzle = ark.point(0, 0.86, -0.75)
    s.cam((1.6, 0.75, -0.9), 5.4, az=-4, el=4)
    s.volley(muzzle, aim, 5, 3.4, 0.14, 0.03)
    hit = np.array([4.2, 1.0, -2.5])
    s.ridges(2, 0.14, 2.0)
    s.flash(muzzle, 26, lin((1.0, 0.8, 0.5)), 6)
    s.flash(hit, 34, FIRE, 8)
    s.sparks(hit, 50, 30, FIRE, (-0.4, -0.9), 9)
    s.smoke(hit, 7, 22, 80, 30, density=0.5)


def beam_descent(s):
    s.ground("moss")
    s.mood("night", sun=(0, 75), tint=0.5)
    s.unit("plated_guard", (0, 1.25, 0), yaw=-25)
    s.unit("plated_guard", (-1.7, 0.6), yaw=20)
    s.unit("watcher", (1.6, -0.4), yaw=-60)
    s.unit("lantern_frigate", (0.4, 10.5, 2.5), yaw=40, scale=2.2, pitch=10)
    column = s.scene.material(mix(s.color, WHITE, 0.6), 0, 0.3, mix(s.color, WHITE, 0.5) * 1.3, 0.07, shadow=False, rim=0.0)
    s.mesh(kit.xf(kit.cyl(0.85, 14, 18), at=(0, 0, 0)), column)
    s.ring((0, 0.04, 0), 0.9, color=mix(s.color, WHITE, 0.5), power=2.4)
    s.ring((0, 2.6, 0), 0.86, color=s.color, power=1.0, thickness=0.015)
    s.cam((0, 1.5, 0), 5.0, az=-20, el=-9, fov=44)
    s.stars(200)
    s.motes(50, mix(s.color, WHITE, 0.6), 0.9, (0.38, 0.0, 0.62, 0.9), fall=5)


def ram_column(s):
    s.ground("dunes", relief=0.7)
    s.mood("day", sun=(-60, 28), tint=0.25)
    for i in range(4):
        s.unit("siege_ark", (0.25 * i, i * 2.7), yaw=6, pose="idle")
    s.unit("beacon_ship", (5.5, 6, -13), yaw=30, scale=2.4)
    s.cam((0.5, 0.75, 2.0), 4.8, az=-27, el=2, fov=40, shift=(0.35, 0.1))
    s.ridges(3, 0.13)
    for i in range(4):
        s.smoke((0.9 + 0.25 * i, 0.05, 1.2 + i * 2.7), 5, 26, 22, 50, lin((0.6, 0.5, 0.36)), 0.28)
    s.sigil(symbols.face_defence(), (0.14, 0.24), 54, DEFENCE, 0.25)


# =======================================================================================
# Боевые карты: Багровый Хор


def call_to_the_choir(s):
    s.ground("ash")
    s.mood("dusk", tint=0.5)
    for i in range(9):
        s.unit("novice", (-2.4 + (i % 5) * 1.2 + 0.4 * (i // 5), -(i // 5) * 1.3 - 0.2 * (i % 2)), yaw=175 + 4 * (i % 3))
    ship = s.unit("herald_corvette", (0, 4.4, 8), yaw=0, pitch=-24, scale=3.4)
    s.rings(ship.point(0, 0.5, -1), (0, -0.42, -1), 4, 0.7, 1.0, 0.5)
    s.cam((0, 2.3, 2.0), 7.4, az=8, el=8, fov=44)
    s.ridges(2, 0.12)
    s.sigil(symbols.face_morale(), (0.14, 0.2), 50, MORALE, 0.28)


def cutting_note(s):
    s.ground("basalt")
    s.mood("ember", tint=0.45, sun=(60, 30))
    c = s.unit("blade_cantor", (0, 0), yaw=-30, pose="attack", t=0.32)
    s.cam((0, 0.85, 0), 2.3, az=10, el=-6, shift=(0.15, 0.05))
    for i, r in enumerate((1.0, 1.35, 1.7)):
        s.ring(c.point(0, 0.6, 0) + np.array([0, 0, 0.35]), r, "z", 0.022 - 0.004 * i, mix(OFFENCE, WHITE, 0.5 - 0.15 * i),
               2.6 - 0.6 * i, arc=95, start=-40 + 12 * i)
    s.ridges(2, 0.1, 2.0)
    s.sparks(c.point(-0.9, 0.75, -0.6), 26, 24, mix(OFFENCE, WHITE, 0.4), (-1, -0.3), 10)


def throng_masks(s):
    s.ground("ash")
    s.mood("night", tint=0.6, fog=0.12, sun=(-40, 30))
    for row in range(3):
        for i in range(6 + row):
            s.unit("novice", (-2.6 - 0.4 * row + i * 0.95, row * 0.95), yaw=-10 + 5 * ((i + row) % 3))
    s.cam((0, 0.82, 0.2), 2.5, az=-8, el=0, fov=44)
    s.motes(30, mix(s.color, WHITE, 0.3), 0.5)
    s.sigil(symbols.face_defence(), (0.5, 0.17), 44, DEFENCE, 0.22)


def spreading_chant(s):
    s.ground("moss", relief=0.6, flat=9)
    s.mood("dusk", tint=0.45)
    spots = [(0, 0), (2.2, 2.6), (-2.6, 2.0), (4.6, 5.8), (-1.0, 6.2), (-6, 7.5), (2, 10.5), (8, 12), (-4.5, 13)]
    for i, (x, z) in enumerate(spots):
        s.unit("novice", (x, z), yaw=-20 + 15 * (i % 3))
        s.ring((x, 0.04, z), 0.7, color=mix(MORALE, s.color, 0.4), power=1.6, thickness=0.022)
        if i < 5:
            s.ring((x, 0.04, z), 1.25, color=s.color, power=0.8, thickness=0.015)
    s.cam((0.4, 0.4, 3.4), 7.0, az=-22, el=22, fov=40)
    s.ridges(3, 0.12).disc((0.8, 0.14), 26, (0.95, 0.6, 0.5), halo=0.5)


def frenzied_hymn(s):
    s.ground("rust")
    s.mood("ember", tint=0.5, sun=(100, 25))
    for i, (x, z) in enumerate([(0, 0), (1.0, 0.6), (-1.1, 0.5), (0.3, 1.4), (2.0, 1.5), (-2.0, 1.6), (-0.8, 2.2), (1.2, 2.5)]):
        s.unit("novice", (x, z), yaw=-15 + 20 * (i % 3) - 10, pose="attack", t=0.2 + 0.05 * (i % 4))
    s.cam((0, 0.7, 0.6), 3.3, az=-18, el=-5, roll=-11, fov=42)
    s.ridges(2, 0.1, 2.5)
    s.sparks((0, 0.3, 0.5), 70, 150, FIRE, (0.3, -1), 8)
    s.streaks(78, 16, mix(s.color, FIRE, 0.5), 0.3, 90)


def one_voice(s):
    s.ground("ash")
    s.mood("rift", tint=0.5)
    s.unit("novice", (-1.6, -0.4), yaw=14)
    s.unit("blade_cantor", (0, -0.6), yaw=0)
    r = s.unit("bone_reaper", (2.0, 0.3), yaw=-25, scale=1.25)
    s.ring((0.2, 1.5, 1.6), 2.5, "z", 0.06, mix(s.color, MORALE, 0.35), 2.0)
    s.ring((0.2, 1.5, 1.7), 1.9, "z", 0.025, s.color, 1.2)
    s.cam((0.3, 0.95, 0), 5.0, az=4, el=1, fov=38)
    s.ridges(2, 0.08).stars(100)


def bone_tithe(s):
    s.ground("basalt")
    s.mood("ember", tint=0.5, sun=(-70, 30))
    r = s.unit("bone_reaper", (0, 0), yaw=-35, pose="attack", t=0.3, scale=1.3)
    s.unit("novice", (-1.3, -1.5), yaw=60, pose="death")
    s.unit("cathedral_cruiser", (6, 7, -14), yaw=-100, scale=2.6)
    s.cam((-0.4, 0.75, -0.6), 3.9, az=-2, el=-3)
    s.ridges(2, 0.1, 2.0)
    s.glow((-1.3, 0.3, -1.5), 50, OFFENCE, 0.6)
    s.sparks((-1.3, 0.4, -1.5), 40, 30, mix(OFFENCE, FIRE, 0.5), (0, -1), 12)


def copper_hide(s):
    s.space().mood("void", sun=(-50, 25))
    c = s.unit("cathedral_cruiser", (0, 0, 0), yaw=118, roll=8, scale=1.5)
    s.dome(c.centre, 3.0, mix(lin((0.74, 0.4, 0.22)), DEFENCE, 0.4), 0.012, half=False)
    s.planet((-11, 5, 14), 6.0, (0.55, 0.3, 0.25))
    s.cam(c.centre, 7.6, az=20, el=10)
    s.stars().nebula(power=0.3, at=(0.7, 0.6))
    for p in ((2.6, 0.9, -1.2), (2.2, -0.9, -2.0), (1.5, 1.8, -2.0)):
        s.flash(c.centre + np.array(p), 13, DEFENCE, 4)
        s.volley(c.centre + np.array(p) * 3.4, -np.array(p), 1, 4.5, 0.05, 0.02, gap=3.5)


def seal_of_rapture(s):
    s.ground("violet")
    s.mood("rift", tint=0.4)
    s.unit("blade_cantor", (0, 0), yaw=-20)
    for i in range(3):
        a = math.radians(120 * i + 30)
        s.unit("novice", (math.sin(a) * 1.9, -math.cos(a) * 1.9), yaw=-math.degrees(a) + 180)
    gold = mix(MORALE, s.color, 0.3)
    s.ring((0, 0.04, 0), 1.2, color=gold, power=2.0)
    s.ring((0, 0.04, 0), 2.6, color=s.color, power=1.4, thickness=0.022)
    for i in range(6):
        a = math.radians(60 * i)
        s.beam((math.sin(a) * 1.2, 0.04, math.cos(a) * 1.2), (math.sin(a) * 2.6, 0.04, math.cos(a) * 2.6), 0.018, gold, 1.6, core=False)
    s.cam((0, 0.3, 0), 6.4, az=20, el=46, fov=36)


def requiem(s):
    s.ground("ash")
    s.mood("night", tint=0.55, sun=(120, 30))
    v = s.unit("rift_voice", (0, 0), yaw=30, scale=1.15)
    s.unit("plated_guard", (-2.4, -3.6), yaw=200, pose="death", faction="wardens")
    s.unit("watcher", (-3.6, -2.6), yaw=160, pose="rout", faction="wardens")
    s.rings(v.point(0, 0.74, -0.8), forward(30, -8), 5, 0.5, 0.7, 0.42, mix(OFFENCE, s.color, 0.4))
    s.cam((-0.4, 1.4, -0.6), 6.4, az=52, el=-5, shift=(0, 0.2))
    s.stars().ridges(2, 0.1)


def rift_crescendo(s):
    s.ground("violet", relief=0.7, flat=7)
    s.mood("rift", tint=0.35)
    s.unit("rift_voice", (0, 9), yaw=0, scale=1.5)
    s.unit("cathedral_cruiser", (-6, 9, 22), yaw=20, scale=3.2)
    for i in range(5):
        s.ring((0, 0.05, 9), 2.2 + 1.7 * i, color=mix(s.color, MORALE, 0.25), power=2.0 - 0.25 * i, thickness=0.04)
    for i, (x, z) in enumerate([(-1.5, 0.2), (0.2, 0.9), (1.7, 0.1), (2.9, 1.3), (-2.8, 1.2)]):
        s.unit(["watcher", "plated_guard"][i % 2], (x, z), yaw=180 + 15 * (i - 2), pose="rout", faction="wardens", look="dark")
    s.cam((0, 1.2, 3.5), 7.2, az=3, el=7, fov=44)
    s.ridges(2, 0.1)


def seal_of_insight(s):
    s.ground("basalt")
    s.mood("night", tint=0.5, sun=(20, 40))
    s.unit("novice", (-1.25, 0), yaw=-90)
    s.unit("blade_cantor", (1.25, 0), yaw=90)
    s.unit("blade_cantor", (-1.25, 0), yaw=-90, look="ghost")
    gold = mix(MORALE, WHITE, 0.2)
    s.ring((0, 0.95, 0), 0.62, "x", 0.035, gold, 2.4)
    s.ring((0, 0.95, 0), 0.9, "x", 0.015, s.color, 1.4)
    s.cam((0, 0.85, 0), 4.0, az=8, el=3)
    s.stars().ridges(2, 0.08)
    s.sigil(symbols.face_morale(), (0.5, 0.2), 54, MORALE, 0.3)


def seal_of_endurance(s):
    s.ground("ash")
    s.mood("dusk", tint=0.5, sun=(200, 20))
    for x in (-0.9, 0.2, 1.3):
        s.unit("blade_cantor", (x, 0.2 * abs(x)), yaw=0)
    s.ring((0.2, 1.0, -1.7), 1.7, "z", 0.05, mix(DEFENCE, s.color, 0.4), 2.0)
    s.ring((0.2, 1.0, -1.7), 1.25, "z", 0.02, mix(DEFENCE, WHITE, 0.4), 1.6)
    s.cam((0.2, 1.0, -1.2), 4.4, az=160, el=10, fov=42)
    s.volley((0.2, 1.3, -9), (0, -0.03, 1), 9, 6.5, 0.7, 0.025)
    s.ridges(2, 0.12)
    for p in ((-0.5, 1.4), (0.9, 0.7), (0.1, 1.9)):
        s.flash((p[0], p[1], -1.7), 12, DEFENCE, 4)


def seal_of_wrath(s):
    s.ground("rust")
    s.mood("ember", tint=0.4, sun=(-110, 25))
    ship = s.unit("herald_corvette", (-0.5, 2.6, 0.5), yaw=-48, pitch=-18, roll=-14, scale=1.7)
    s.squad("blade_cantor", 4, (1.6, -1.5), yaw=-48, pose="attack", rows=2)
    aim = forward(-48, -18)
    s.volley(ship.nose, aim, 7, 5.0, 0.2, 0.028)
    s.cam((0.3, 1.4, -0.4), 5.4, az=22, el=-2, roll=7, fov=42)
    s.ridges(2, 0.12, 2.0)
    s.flash(ship.nose, 22, FIRE, 6)
    s.streaks(-24, 20, mix(OFFENCE, WHITE, 0.3), 0.25, 120)


# =======================================================================================
# Боевые карты: Наследие Ашар


def echo_of_light(s):
    s.ground("ice")
    s.mood("night", tint=0.5, sun=(-30, 40))
    s.unit("glass_husk", (0, 0), yaw=-25, t=1.0)
    for i in range(1, 4):
        s.unit("glass_husk", (i * 0.85, i * 0.15), yaw=-25, look="ghost", t=1.0)
    s.ring((0, 0.95, 0.4), 0.95, "z", 0.02, mix(s.color, MORALE, 0.4), 1.8)
    s.cam((1.0, 0.7, 0), 3.5, az=14, el=2)
    s.stars().ridges(2, 0.08).aurora(power=0.3)
    s.motes(40, mix(s.color, WHITE, 0.5), 0.7)


def glass_veil(s):
    s.ground("salt")
    s.mood("pale", tint=0.4)
    for i in range(4):
        s.unit("glass_husk", (-1.5 + i * 1.0, 0.5 + 0.3 * (i % 2)), yaw=-15)
    pane = s.scene.material(mix(s.color, WHITE, 0.6), 0.2, 0.05, s.color * 0.3, 0.16, shadow=False, rim=0.6)
    for i in range(5):
        tris = kit.xf(kit.shard(0.62, 2.0 + 0.3 * math.sin(i * 2.1), 4, 0.5, phase=45, sz=0.06), rot=(0, 8 * (i - 2), 4 * (i - 2)),
                      at=(-2.2 + i * 1.1, -0.2, -0.8))
        s.mesh(tris, pane)
    s.unit("shard_skiff", (4, 4.5, -8), yaw=-60, scale=2.2, roll=15)
    s.cam((0, 0.85, 0), 4.3, az=-24, el=4)
    s.ridges(2, 0.1)
    s.volley((-5.0, 1.0, -7), (0.55, 0, 1), 4, 5, 0.3, 0.02, gap=2.5)


def fading_step(s):
    s.ground("violet")
    s.mood("dusk", tint=0.4)
    s.unit("lightbearer", (0, 0), yaw=90, t=0.5)
    for i in range(1, 5):
        s.unit("lightbearer", (i * 0.75, 0), yaw=90, look="ghost", t=0.5 + 0.4 * i)
    s.cam((1.0, 0.8, 0), 6.0, az=-10, el=24, fov=30)
    s.ridges(2, 0.1)
    s.streaks(0, 18, mix(s.color, WHITE, 0.4), 0.3, 110, region=(0.45, 0.3, 1.0, 0.8))
    s.sigil(symbols.face_defence(), (0.14, 0.24), 46, DEFENCE, 0.25)


def needle_light(s):
    s.space().mood("void", sun=(-120, 35))
    k = s.unit("shard_skiff", (0, 0, 0), yaw=112, pitch=3, roll=18, scale=1.4)
    s.planet((-3, -13.5, 6), 12.0, (0.3, 0.45, 0.5))
    aim = forward(112, 3)
    s.beam(k.nose, k.nose + aim * 40, 0.022, mix(s.color, WHITE, 0.7), 4.5)
    s.cam((-0.8, 0.1, 0), 4.4, az=-14, el=16, shift=(-0.5, 0.1))
    s.stars().nebula(power=0.28, at=(0.2, 0.3))
    s.flash(k.nose, 16, mix(s.color, WHITE, 0.7), 4)


def drifting_shards(s):
    s.space().mood("void", sun=(40, 50))
    for i, (x, y, z) in enumerate([(0, 0, 0), (2.1, 0.5, 1.6), (-1.9, -0.4, 2.2)]):
        s.unit("shard_skiff", (x, y, z), yaw=-35 + 6 * i, roll=-12 + 10 * i, scale=1.0)
    s.shards((0.3, 0, 1.0), 26, 2.6, 0.26, flat=0.5)
    s.cam((0.1, 0, 1.0), 6.4, az=-30, el=38, fov=36)
    s.stars().nebula(power=0.4, at=(0.6, 0.6), cell=150)


def lucent_tide(s):
    s.ground("basalt", relief=1.6, flat=1.5, glow=s.color * 1.2)
    s.mood("night", tint=0.55, fog=0.05)
    m = s.unit("mirror_strider", (0, 0), yaw=-28, scale=1.35)
    s.unit("mirror_strider", (-3.4, 4.0), yaw=-20, scale=1.35)
    s.unit("nacre_spire", (5, 6, -15), yaw=-70, scale=2.8)
    for i in range(4):
        s.ring((0, 0.03, 0), 1.0 + 0.9 * i, color=mix(s.color, WHITE, 0.3), power=1.5 - 0.3 * i, thickness=0.02, arc=200,
               start=200 + 20 * i)
    s.cam((0, 0.75, 0), 3.9, az=16, el=-4, shift=(0.15, 0.15))
    s.stars().ridges(2, 0.1)
    s.motes(60, mix(s.color, WHITE, 0.3), 0.6, (0, 0.6, 1, 1))


def shattered_mirror(s):
    s.ground("ice")
    s.mood("pale", tint=0.5, sun=(60, 40))
    m = s.unit("mirror_strider", (0, 0), yaw=35, pose="attack", scale=1.3)
    centre = m.point(0, 0.75, -1.0)
    s.shards(centre + np.array([-0.4, 0, -0.5]), 34, 0.9, 0.3)
    s.cam((-0.3, 0.85, -0.3), 2.9, az=-30, el=2)
    s.ridges(2, 0.1)
    s.flash(centre + np.array([-0.5, 0.1, -0.6]), 34, mix(s.color, WHITE, 0.7), 10)
    s.sparks(centre + np.array([-0.5, 0.1, -0.6]), 40, 60, mix(s.color, WHITE, 0.6), (-0.7, -0.4), 9)


def sovereign_recall(s):
    s.ground("violet")
    s.mood("rift", tint=0.5)
    v = s.unit("hollow_sovereign", (0, 0), yaw=-10)
    for i in range(5):
        a = math.radians(-70 + 35 * i)
        s.playing_card((math.sin(a) * 2.3, 1.5 + 0.9 * math.cos(a), 0.9), yaw=-math.degrees(a) * 0.4 + 180,
                       pitch=-8, roll=14 * (i - 2), scale=0.8, face=i % 2 == 1)
    s.cam((0, 1.3, 0), 5.0, az=-4, el=3, fov=40)
    s.ridges(2, 0.09).stars(120)
    s.glow(v.point(0, 0.6, -0.3), 40, mix(s.color, WHITE, 0.4), 0.5)


def hollow_verdict(s):
    s.ground("ash")
    s.mood("night", tint=0.55, sun=(-140, 30), backlit=True)
    v = s.unit("hollow_sovereign", (0, 0), yaw=18, scale=1.1)
    foe = s.unit("scrapper", (-1.6, -3.0), yaw=160, pose="rout", faction="clans")
    hand = v.point(-0.5, 0.55, -0.6)
    s.beam(hand, foe.point(0, 0.8, 0), 0.03, mix(OFFENCE, WHITE, 0.4), 3.5)
    s.playing_card(foe.point(0.9, 1.5, 0), yaw=30, pitch=30, roll=50, scale=0.42, face=True, hot=True)
    s.playing_card(foe.point(-0.8, 1.2, 0.2), yaw=70, pitch=-40, roll=-20, scale=0.42, hot=True)
    s.cam((-0.6, 1.25, -1.2), 5.2, az=48, el=-6, shift=(0, 0.15))
    s.stars().ridges(2, 0.1)
    s.flash(foe.point(0, 0.8, 0), 18, OFFENCE, 6)


def still_moment(s):
    s.ground("salt")
    s.mood("pale", tint=0.35, sun=(0, 70))
    s.unit("lightbearer", (0, 0), yaw=0, t=0)
    s.ring((0, 0.9, 0), 2.2, "z", 0.03, mix(s.color, WHITE, 0.5), 2.2)
    s.ring((0, 0.9, 0), 2.9, "z", 0.012, s.color, 1.4)
    for i in range(12):
        a = math.radians(30 * i)
        s.beam((math.sin(a) * 2.5, 0.9 + math.cos(a) * 2.5, 0), (math.sin(a) * 2.78, 0.9 + math.cos(a) * 2.78, 0), 0.02,
               mix(s.color, WHITE, 0.5), 1.8, core=False)
    for i in range(8):
        a = math.radians(45 * i + 20)
        p = np.array([math.sin(a) * 1.5, 0.9 + math.cos(a) * 1.1, -0.5 - 0.3 * (i % 3)])
        s.beam(p, p + np.array([math.sin(a), math.cos(a), 0]) * 0.35, 0.02, mix(OFFENCE, WHITE, 0.3), 2.5)
    s.cam((0, 0.95, 0), 5.6, az=0, el=1, fov=40)
    s.ridges(2, 0.08)


def pale_ward(s):
    s.ground("ice")
    s.mood("night", tint=0.5, sun=(70, 45))
    lb = s.unit("lightbearer", (0, 0), yaw=-35)
    s.unit("glass_husk", (1.0, 0.7), yaw=-10, pose="rout")
    s.unit("glass_husk", (-0.9, 0.9), yaw=-50)
    s.dome((0.1, 0, 0.5), 2.0, mix(s.color, DEFENCE, 0.5), 0.04)
    s.unit("nacre_spire", (-6, 6.5, -14), yaw=60, scale=2.6)
    s.cam((0.1, 0.75, 0.3), 4.6, az=28, el=6)
    s.stars().ridges(2, 0.1).aurora(power=0.25)
    s.flash(lb.point(-0.8, 0.98, -0.2), 16, mix(MORALE, WHITE, 0.4), 6)


def keen_edge(s):
    s.space().mood("void", sun=(150, 30), backlit=True)
    k = s.unit("shard_skiff", (0, 0, 0), yaw=-90, roll=-8, scale=1.8)
    s.unit("nacre_spire", (3, 2.5, -9), yaw=-80, scale=1.6)
    s.cam((0.2, 0.05, 0), 3.6, az=0, el=5, fov=36)
    s.stars().nebula(power=0.35, at=(0.5, 0.5), cell=160)
    s.flash(k.nose, 30, mix(s.color, WHITE, 0.8), 4, power=1.2)
    s.streaks(0, 22, mix(s.color, WHITE, 0.4), 0.35, 170, region=(0.1, 0.25, 1.0, 0.75))
    s.sigil(symbols.face_offence(), (0.9, 0.22), 46, OFFENCE, 0.3)


def mirror_guard(s):
    s.ground("basalt")
    s.mood("rift", tint=0.4, sun=(-60, 40))
    for i in range(3):
        s.unit("glass_husk", (-1.1 + i * 1.1, 0.8), yaw=-6 + 6 * i)
    plate = s.scene.material(lin((0.86, 0.9, 0.95)), 0.9, 0.05, s.color * 0.25)
    for i in range(3):
        x = -1.1 + i * 1.1
        tris = kit.xf(kit.shard(0.42, 1.5, 4, 0.5, phase=45, sz=0.08), rot=(0, 10 * (i - 1), 0), at=(x, 0.25, -0.5))
        s.mesh(tris, plate)
        hit = np.array([x, 1.0, -0.56])
        s.beam(hit + np.array([-1.5 + i, 1.8, -7.0]), hit, 0.025, mix(OFFENCE, WHITE, 0.35), 3.0)
        s.beam(hit, hit + np.array([2.5 - i * 2.2, 3.5, -5.0]), 0.02, mix(OFFENCE, WHITE, 0.5), 2.0)
        s.flash(hit, 13, mix(DEFENCE, WHITE, 0.5), 4)
    s.cam((0, 0.95, 0), 4.6, az=24, el=7, fov=40)
    s.ridges(2, 0.09).stars(80)


def blinding_flare(s):
    s.ground("salt")
    s.mood("night", tint=0.3, backlit=True, exposure=1.1)
    for i, (x, z) in enumerate([(-1.2, 0), (0, -0.3), (1.3, 0.2), (2.4, -0.4)]):
        s.unit("glass_husk", (x, z), yaw=0, look="dark" if i != 1 else None)
    flare = (0.3, 2.3, -9.0)
    s.unit("shard_skiff", (0.3, 3.3, -6.5), yaw=180, pitch=-15, scale=1.4, look="dark")
    s.cam((0.3, 1.1, -1.0), 4.4, az=176, el=3, fov=44)
    s.ridges(2, 0.08)
    s.rays(flare, 18, 360, WHITE, 0.4)
    s.glow(flare, 90, mix(s.color, WHITE, 0.7), 2.2, behind=True)
    s.flash(flare, 60, WHITE, 12, behind=True, power=1.4)


# =======================================================================================
# Боевые карты: Ржавые кланы


def grinding_advance(s):
    s.ground("rust")
    s.mood("day", tint=0.3, sun=(-50, 30))
    for row in range(3):
        for i in range(4 + row):
            s.unit("scrapper", (-1.6 - 0.5 * row + i * 1.05, row * 1.2), yaw=-4 + 6 * ((i + row) % 3),
                   pose="attack" if (i + row) % 3 == 0 else "idle")
    s.cam((0, 0.6, 0.5), 3.5, az=-16, el=-4, fov=46)
    s.ridges(2, 0.12, 2.0)
    s.smoke((0, 0.05, 3.2), 8, 46, 30, 120, lin((0.5, 0.36, 0.22)), 0.33)
    s.sparks((-0.9, 0.5, -0.2), 26, 22, FIRE, (-0.5, -0.8), 8)
    s.sigil(symbols.face_offence(), (0.86, 0.2), 52, OFFENCE, 0.3)


def dirty_trick(s):
    s.space().mood("void", sun=(30, 35))
    raft = s.unit("hulk_raft", (0, 0, 0), yaw=-40, roll=10, scale=1.4)
    foe = s.unit("shard_skiff", (-3.0, 0.4, -2.6), yaw=130, roll=-30, scale=1.3, faction="remnant")
    s.prop("debris_ship", (-1.7, 0.2, -1.5), yaw=40, scale=0.12, roll=40)
    blast = np.array([-1.8, 0.25, -1.6])
    s.die((1.3, 1.1, -1.2), (25, 40, 10), 0.42)
    s.cam((-0.9, 0.2, -0.8), 5.6, az=-8, el=20)
    s.stars().nebula(lin((0.6, 0.4, 0.2)), 0.25, at=(0.3, 0.5))
    s.flash(blast, 44, FIRE, 9)
    s.sparks(blast, 60, 44, FIRE, (0, 0), 10)


def scrap_howl(s):
    s.ground("dunes")
    s.mood("dusk", tint=0.35, sun=(-60, 30))
    h = s.unit("scrapper", (0, 0), yaw=18, pose="attack", t=0.15)
    s.squad("scrapper", 4, (0.9, 1.9), yaw=10, rows=2)
    s.unit("hulk_raft", (4.5, 5.0, -10), yaw=-75, scale=2.6)
    s.cam((0, 0.7, 0), 2.2, az=-12, el=-12, shift=(0.1, 0.12))
    s.ridges(2, 0.1)
    s.rays(h.point(0, 0.86, -0.4), 16, 150, mix(MORALE, WHITE, 0.2), 0.3, width=0.035, behind=False)
    s.sigil(symbols.face_morale(), (0.82, 0.24), 56, MORALE, 0.28)


def plate_shove(s):
    s.ground("rust")
    s.mood("day", tint=0.3, sun=(130, 35))
    for i in range(4):
        s.unit("scrapper", (0.25 * (i % 2), -1.6 + i * 1.05), yaw=90, pose="attack", t=0.28)
        s.prop("wall_segment", (-0.95, -1.6 + i * 1.05), yaw=0, scale=0.26)
    s.wall((-1.3, 0, 0), 4.6, 1.6, yaw=90, color=mix(DEFENCE, s.color, 0.5), cells=5)
    s.cam((-0.6, 0.7, 0), 5.0, az=24, el=8)
    s.ridges(3, 0.12)
    s.volley((-7, 0.9, 0.2), (1, 0, 0), 6, 4.5, 0.5, 0.022, gap=1.2)
    s.smoke((0.6, 0.05, 0.5), 5, 24, 18, 40, lin((0.5, 0.38, 0.25)), 0.25)


def loot_the_dead(s):
    s.ground("ash")
    s.mood("dusk", tint=0.3)
    s.prop("wreck_ground", (0.3, 0.3), yaw=25, scale=0.75)
    s.unit("plated_guard", (-1.5, -0.8), yaw=70, pose="death", faction="wardens")
    s.unit("scrapper", (-0.8, -1.7), yaw=150)
    s.unit("scrapper", (-2.4, -0.2), yaw=-110, pose="attack", t=0.2)
    s.unit("scrapper", (1.7, -1.3), yaw=-160)
    s.token("asset_cache", (-1.9, 0.02, -2.2), yaw=30, scale=0.55)
    s.cam((-0.5, 0.35, -0.6), 5.4, az=-18, el=30, fov=36)
    s.smoke((0.6, 0.6, 0.6), 7, 20, 90, 30, density=0.45, hot=FIRE * 0.4)
    s.sigil(symbols.face_morale(), (0.86, 0.2), 44, MORALE, 0.26)


def wreckers_due(s):
    s.ground("basalt")
    s.mood("ember", tint=0.35, sun=(-100, 25))
    w = s.unit("furnace_walker", (0, 0), yaw=-22, pose="attack", t=0.3)
    for i, (x, y, z) in enumerate([(-1.9, 1.5, -1.6), (-2.5, 0.8, -1.0), (-1.4, 0.5, -2.2)]):
        s.playing_card((-x * 0.9, y + 0.3, z + 0.6), yaw=40 * i, pitch=30 - 30 * i, roll=25 * i - 20, scale=0.5, face=i == 1,
                       color=lin((0.25, 0.4, 0.95)), hot=True)
    s.cam((-0.5, 1.2, -0.4), 5.0, az=-8, el=-9, shift=(0, 0.1))
    s.ridges(2, 0.12, 2.0)
    s.smoke(w.point(0.2, 1.0, 0.3), 8, 22, 100, -50, density=0.5)
    s.sparks((1.8, 1.3, -1.0), 70, 46, FIRE, (0.2, -1), 9)
    s.glow(w.point(0, 0.45, -0.9), 36, FIRE, 0.8)


def scrap_toll(s):
    s.space().mood("void", sun=(-40, 30))
    h = s.unit("chain_hulk", (0, 0, 0), yaw=-112, roll=-6, scale=1.4)
    s.planet((10, -6, 16), 7.0, (0.5, 0.42, 0.3))
    for i, (x, y, z) in enumerate([(-2.6, 1.0, -1.6), (-3.3, -0.3, -1.0), (-2.2, -0.9, -2.2)]):
        s.die((x, y, z), (20 + 40 * i, 30 + 50 * i, 15 * i), 0.5)
    s.cam((-0.7, 0, -0.4), 6.2, az=6, el=12)
    s.stars().nebula(lin((0.7, 0.45, 0.15)), 0.25, at=(0.7, 0.3))
    s.sigil(symbols.face_defence(), (0.9, 0.82), 40, DEFENCE, 0.3, behind=False)


def ram_charge(s):
    s.ground("dunes")
    s.mood("day", tint=0.3, sun=(50, 30))
    s.unit("junk_crawler", (0, 0), yaw=8, pose="attack", t=0.3, scale=1.3)
    for i, x in enumerate((-2.6, 2.4, 3.6)):
        s.unit("glass_husk", (x, -3.6 - 0.6 * i), yaw=150 + 20 * i, pose="rout", faction="remnant")
    s.cam((0, 0.55, -0.4), 3.0, az=-9, el=-5, fov=50)
    s.ridges(2, 0.1)
    s.smoke((-1.5, 0.05, 1.0), 6, 40, 36, -70, lin((0.6, 0.48, 0.3)), 0.4)
    s.smoke((1.5, 0.05, 1.0), 6, 40, 36, 70, lin((0.6, 0.48, 0.3)), 0.4)
    s.streaks(90, 14, WHITE, 0.2, 80, region=(0, 0, 1, 0.5))


def salvage_wall(s):
    s.ground("rust")
    s.mood("dusk", tint=0.3, sun=(40, 30))
    s.unit("junk_crawler", (0.6, 1.4), yaw=90, scale=1.2)
    for i in range(3):
        s.prop(["wall_ruin", "wreck_ground", "wall_ruin"][i], (-2.6 + i * 2.6, -0.9), yaw=90 + 12 * i, scale=0.36)
    s.token("asset_reinforcement", (-0.2, 1.25, -1.0), pitch=90, yaw=0, scale=0.8)
    s.wall((0, 0, -1.7), 7.5, 1.5, color=mix(DEFENCE, s.color, 0.5), cells=6)
    s.cam((0, 0.8, 0), 5.6, az=-14, el=8)
    s.ridges(2, 0.12, 1.6)
    s.glow((-0.2, 1.25, -1.0), 30, lin((0.45, 0.7, 1.0)), 0.5)


def rust_tide(s):
    s.ground("dunes", relief=0.6, flat=10)
    s.mood("dawn", tint=0.35, sun=(140, 18))
    for i in range(26):
        s.unit("scrapper", (s.rng.uniform(-6, 6), s.rng.uniform(-1, 13)), yaw=s.rng.uniform(-12, 12),
               pose="attack" if i % 4 == 0 else "idle")
    for i in range(3):
        s.unit("hulk_raft", (-7 + 7 * i, 5.5 + i * 0.8, 16 + 3 * i), yaw=5 * (i - 1), scale=2.6)
    s.cam((0, 0.7, 2.5), 5.2, az=-10, el=9, fov=46)
    s.ridges(3, 0.12)
    s.smoke((0, 0.1, 9), 8, 60, 30, 100, lin((0.62, 0.5, 0.34)), 0.3)
    s.sigil(symbols.face_morale(), (0.5, 0.15), 60, MORALE, 0.35)


def din_of_engines(s):
    s.space().mood("void", sun=(210, 20))
    raft = s.unit("hulk_raft", (0, 0, 0), yaw=160, pitch=4, roll=-10, scale=1.6)
    for i, x in enumerate((-0.9, 0, 0.9)):
        s.glow(raft.point(x, 0.5, 1.0), 26, FIRE, 1.2, behind=False)
        s.beam(raft.point(x, 0.5, 1.0), raft.point(x, 0.5, 1.0) - forward(160, 4) * 3.5, 0.09, FIRE, 2.2, core=False)
    for i, (x, y, z) in enumerate([(-2.4, 1.3, -1.6), (2.3, 1.0, -1.4), (2.0, -1.2, -2.2), (-2.2, -0.8, -2.4)]):
        s.die((x, y, z), (30 * i, 45 + 70 * i, 20 * i), 0.46)
    s.cam((0, 0.1, 0), 5.6, az=6, el=12, fov=40)
    s.stars().nebula(lin((0.8, 0.4, 0.15)), 0.3)


def scrap_heap(s):
    s.ground("rust", relief=1.3)
    s.mood("dusk", tint=0.3)
    s.prop("debris_ship", (0, 0.5, 0.2), yaw=20, scale=0.34, roll=14)
    s.prop("wreck_ground", (-1.5, 0.5), yaw=80, scale=0.7)
    s.prop("wreck_ground", (1.6, 0.2), yaw=-40, scale=0.6)
    s.prop("rock_b", (0.8, -1.0), yaw=10, scale=0.8)
    s.unit("scrapper", (-1.2, 1.25, 0.2), yaw=-20, pose="attack", t=0.15)
    s.token("asset_reinforcement", (0.9, 2.3, 0.2), pitch=80, yaw=20, scale=0.9)
    s.cam((0, 1.1, 0), 5.6, az=-12, el=4)
    s.ridges(3, 0.14, 2.0)
    s.rays((0.9, 2.3, 0.2), 10, 110, lin((0.45, 0.7, 1.0)), 0.22, behind=False)
    s.smoke((1.8, 0.8, 0.3), 6, 16, 70, 30, density=0.4)


def shaking_salvo(s):
    s.ground("ash")
    s.mood("ember", tint=0.35, sun=(110, 30))
    actors = [s.unit("welder", (x, z), yaw=-40, pose="attack", t=0.14) for x, z in ((0, 0), (1.3, 0.7), (-1.2, 0.9))]
    s.unit("hulk_raft", (5, 5, -9), yaw=-70, scale=2.4)
    s.cam((-0.3, 0.9, -0.2), 3.6, az=14, el=2, roll=9)
    aim = forward(-40)
    for a in actors:
        muzzle = a.point(-0.5, 0.62, -0.9)
        s.volley(muzzle, aim, 3, 3.0, 0.12, 0.022, gap=0.5)
        s.flash(muzzle, 17, FIRE, 6)
    s.ridges(2, 0.12, 2.0)
    s.streaks(12, 10, WHITE, 0.2, 60)


def jolting_ram(s):
    s.space().mood("void", sun=(-30, 40))
    raft = s.unit("hulk_raft", (0.6, 0, 0), yaw=90, roll=6, scale=1.5)
    foe = s.unit("herald_corvette", (-2.5, 0.3, 0.3), yaw=200, roll=38, pitch=14, scale=1.6, faction="choir")
    hit = raft.nose + np.array([-0.1, 0, 0])
    s.wall(hit + np.array([0.25, -0.8, 0]), 2.6, 1.7, yaw=90, color=mix(DEFENCE, s.color, 0.4), cells=3)
    s.cam((-0.9, 0.1, 0), 6.0, az=4, el=14)
    s.stars().nebula(lin((0.6, 0.3, 0.2)), 0.25, at=(0.3, 0.4))
    s.flash(hit, 40, FIRE, 10)
    s.sparks(hit, 70, 40, FIRE, (-0.6, 0), 10)
    s.streaks(0, 12, WHITE, 0.22, 130, region=(0.5, 0.2, 1.0, 0.8))


# =======================================================================================
# Улучшения приказов: жетон приказа крупно, эмблема фракции, сцена приказа


def order_set(s, order, token_at, token_tilt=(62, 20, 8), emblem_at=None, token_scale=1.4, emblem_scale=1.4, emblem_yaw=180):
    """Общая часть картинок приказов: жетон приказа лицом к зрителю и эмблема фракции."""
    pitch, yaw, roll = token_tilt
    # Жетон держится ближе к середине: карта обрезает картинку по краям.
    token_at = (token_at[0] * 0.74, token_at[1], token_at[2])
    s.token("order_" + order, token_at, yaw=yaw, pitch=pitch, roll=roll, scale=token_scale)
    if emblem_at is not None:
        s.emblem(emblem_at, yaw=emblem_yaw, scale=emblem_scale)


def landing_under_fire(s):
    s.ground("rust")
    s.mood("ember", tint=0.35, sun=(-120, 30))
    for i, (x, z) in enumerate([(0.6, 0.6), (2.0, 1.6), (3.2, 0.4)]):
        s.unit("plated_guard", (x, 0.3 * (i == 1), z), yaw=-20, pose="attack" if i == 0 else "idle")
        s.beam((x, 0, z), (x + 0.6, 16, z + 2), 0.3, mix(s.color, WHITE, 0.4), 0.5, core=False)
        s.ring((x, 0.04, z), 0.6, color=mix(s.color, WHITE, 0.4), power=1.6)
    s.volley((-7, 2.4, -6), (1, -0.22, 0.75), 9, 7, 0.9, 0.026, gap=1.0)
    order_set(s, "advance", (-2.3, 0.75, -0.2), (68, -24, 0), (5.5, 2.0, 9.0), 1.3, 1.6, 160)
    s.cam((0.5, 0.95, 0), 4.9, az=-14, el=3, fov=42)
    s.ridges(2, 0.12, 2.0)
    s.flash((2.6, 0.2, -1.6), 22, FIRE, 6)
    s.smoke((2.6, 0.1, -1.6), 6, 18, 70, 30, density=0.45)


def searing_volley(s):
    s.space().mood("void", sun=(50, 40))
    s.planet((0, -12.5, 4), 11.0, (0.5, 0.36, 0.3))
    for i, x in enumerate((-1.5, 1.7)):
        f = s.unit("lantern_frigate", (x, 1.5 + 0.4 * i, 0.6 * i), yaw=-70 - 10 * i, pitch=-24, scale=1.25)
        s.volley(f.nose, forward(-70 - 10 * i, -24) + np.array([0, -0.5, 0]), 6, 3.6, 0.16, 0.024, gap=0.3)
        s.flash(f.nose, 16, FIRE, 4)
    order_set(s, "advance", (-3.3, 0.6, -2.2), (74, -30, -6), (3.6, 2.3, 4.5), 1.5, 0.75, 170)
    s.cam((0, 0.6, 0), 7.2, az=2, el=8)
    s.stars().nebula(power=0.25, at=(0.75, 0.25))


def stronghold_refit(s):
    s.ground("salt")
    s.mood("dawn", tint=0.35)
    s.structure("bastion", (-2.5, 2.5), yaw=20, scale=2.6)
    s.structure("factory", (2.6, 2.5), yaw=-20, scale=2.6)
    s.ring((0, 1.5, 2.5), 2.6, "z", 0.04, mix(s.color, MORALE, 0.4), 2.0, arc=120, start=30)
    s.ring((0, 1.2, 2.5), 2.6, "z", 0.04, mix(s.color, WHITE, 0.4), 2.0, arc=120, start=210)
    order_set(s, "strategize", (0, 0.7, -1.4), (70, 0, 0), (0, 3.6, 12), 1.5, 1.8)
    s.cam((0, 1.25, 1.0), 7.0, az=0, el=6, fov=40)
    s.ridges(2, 0.1)


def bastion_forges(s):
    s.ground("basalt")
    s.mood("ember", tint=0.4, sun=(60, 30))
    b = s.structure("bastion", (1.1, 1.5), yaw=-25, scale=3.0)
    s.token("asset_forge", (-1.2, 1.0, 0.2), pitch=80, yaw=-10, scale=1.0)
    order_set(s, "deploy", (-2.3, 0.7, -1.6), (66, -22, 6), (-5.5, 2.6, 9), 1.45, 1.6, 200)
    s.cam((0, 1.25, 0.4), 6.0, az=-12, el=5)
    s.ridges(2, 0.12, 1.8)
    s.glow((-1.2, 1.0, 0.2), 42, lin((0.95, 0.55, 0.25)), 0.7)
    s.sparks((-1.2, 1.2, 0.2), 60, 40, FIRE, (0.2, -1), 9)
    s.smoke(b.top + np.array([0.6, -0.4, 0]), 7, 18, 80, 40, density=0.4, hot=FIRE * 0.3)


def distant_campaign(s):
    s.space().mood("void", sun=(-60, 35))
    ship = s.unit("beacon_ship", (-0.6, 0, 0), yaw=150, roll=6, scale=1.1)
    s.planet((6, 2.2, 14), 2.6, (0.4, 0.5, 0.7))
    for i in range(7):
        p = np.array([0.8 + i * 0.8, 0.3 + 0.32 * i, 1.6 + i * 1.7])
        s.mesh(kit.xf(kit.sphere(0.07, 8, 4), at=p), s.glow_material(mix(s.color, WHITE, 0.6), 3.0))
    order_set(s, "advance", (-3.0, -1.1, -2.0), (80, -28, -4), (-3.4, 2.0, 5), 1.4, 0.8, 190)
    s.cam((0.6, 0.3, 0.4), 6.6, az=-6, el=6)
    s.stars(340).nebula(power=0.3, at=(0.7, 0.4))


def crushing_chorale(s):
    s.ground("ash")
    s.mood("night", tint=0.5, sun=(60, 35))
    target = s.structure("city", (1.4, 2.6), yaw=20, scale=2.6, faction="neutral")
    ship = s.unit("cathedral_cruiser", (1.0, 7.6, 2.5), yaw=160, pitch=-8, scale=2.4)
    s.rings((1.4, 6.6, 2.6), (0, -1, 0), 5, 0.6, 0.8, 0.45, mix(OFFENCE, s.color, 0.4))
    order_set(s, "advance", (-2.3, 0.7, -1.3), (68, -20, 4), (-5.5, 2.8, 8), 1.5, 1.5, 200)
    s.cam((0.2, 2.0, 0.8), 7.4, az=-10, el=-2, fov=46)
    s.stars().ridges(2, 0.1)
    s.flash(target.top, 26, FIRE, 8)
    s.sparks(target.centre, 60, 50, FIRE, (0, -0.7), 10)
    s.smoke(target.centre, 6, 26, 60, 40, density=0.4)


def orbital_wail(s):
    s.space().mood("void", sun=(-40, 45))
    s.planet((0, -13.5, 4), 12.0, (0.36, 0.3, 0.42))
    ship = s.unit("herald_corvette", (0.6, 1.4, 0.4), yaw=-60, pitch=-40, scale=1.5)
    s.rings(ship.nose, forward(-60, -40), 6, 0.4, 0.5, 0.32)
    order_set(s, "advance", (-3.2, 0.9, -2.0), (76, -28, -4), (3.9, 2.5, 4), 1.5, 0.75, 170)
    s.cam((0, 0.4, 0), 7.0, az=4, el=9)
    s.stars().nebula(power=0.3, at=(0.3, 0.2))


def summoning_rite(s):
    s.ground("violet")
    s.mood("rift", tint=0.45)
    for i in range(7):
        a = math.radians(360 / 7 * i + 12)
        s.unit("novice", (math.sin(a) * 2.2 + 0.8, 1.5 - math.cos(a) * 2.2), yaw=-math.degrees(a) + 180)
    s.ring((0.8, 0.05, 1.5), 1.2, color=mix(MORALE, s.color, 0.4), power=2.2)
    s.unit("bone_reaper", (0.8, 0.1, 1.5), yaw=-30, look="ghost", scale=1.2)
    s.beam((0.8, 0, 1.5), (0.8, 12, 1.5), 0.5, mix(s.color, WHITE, 0.3), 0.35, core=False)
    order_set(s, "deploy", (-2.4, 0.7, -1.6), (64, -22, 6), None, 1.5)
    s.emblem((-5.0, 2.6, 9), yaw=200, scale=1.5)
    s.cam((0, 0.9, 0.4), 6.6, az=-10, el=14, fov=40)
    s.ridges(2, 0.1).stars(100)


def whispered_designs(s):
    s.ground("basalt")
    s.mood("night", tint=0.55, fog=0.08)
    s.unit("novice", (0.9, 0.6), yaw=-22)
    for i in range(4):
        s.playing_card((0.1 + i * 0.5, 0.75 + 0.07 * i, -0.9 + 0.1 * i), yaw=150 - 14 * i, pitch=-6, roll=-18 + 12 * i, scale=0.8,
                       face=i == 2)
    s.rings((0.9, 0.9, 0.3), (-0.3, 0, -1), 3, 0.25, 0.35, 0.2, thickness=0.012, power=1.2)
    order_set(s, "strategize", (-1.7, 0.6, -1.0), (70, -26, 4), (-3.5, 1.9, 5.5), 1.2, 1.2, 205)
    s.cam((0, 0.85, 0), 3.9, az=-12, el=4)
    s.stars(140)


def storm_hymn(s):
    s.space().mood("void", sun=(30, 40), tint=0.3)
    storm_wall(s, (0.6, -1.9, 2.0), yaw=58, scale=0.75)
    ship = s.unit("herald_corvette", (0.2, 0.2, 0.4), yaw=-34, roll=-12, scale=1.5)
    s.rings(ship.nose, forward(-34), 4, 0.45, 0.5, 0.3)
    order_set(s, "advance", (-3.0, -0.9, -2.2), (80, -30, -4), (-3.6, 2.2, 4.5), 1.4, 0.75, 195)
    s.cam((0, 0.3, 0), 6.6, az=-4, el=10)
    s.stars().nebula(RIFT, 0.4, at=(0.65, 0.5))


def veiled_withdrawal(s):
    s.space().mood("void", sun=(140, 30))
    s.planet((-8, -6, 12), 7.5, (0.3, 0.45, 0.42))
    for i in range(4):
        s.unit("shard_skiff", (0.6 + i * 1.0, 0.3 + 0.3 * i, 0.5 + i * 1.3), yaw=205, roll=10, scale=1.1,
               look=None if i == 0 else "ghost")
    veil = s.scene.material(mix(s.color, WHITE, 0.5), 0.1, 0.1, s.color * 0.2, 0.015, shadow=False, rim=0.4)
    s.mesh(kit.xf(kit.sphere(1.6, 14, 8), scale=(1.6, 0.9, 1.6), at=(2.6, 0.9, 3.0)), veil)
    order_set(s, "advance", (-2.9, -0.8, -2.0), (80, -28, -4), (-2.8, 2.3, 5), 1.4, 0.8, 195)
    s.cam((0.4, 0.4, 0.6), 6.4, az=-8, el=10)
    s.stars().nebula(power=0.3, at=(0.75, 0.3))


def guided_lance(s):
    s.space().mood("void", sun=(60, 40))
    s.planet((0, -13.5, 4), 12.0, (0.44, 0.4, 0.34))
    ship = s.unit("nacre_spire", (1.6, 2.2, 0), yaw=-90, pitch=-50, scale=1.2)
    hit = np.array([-1.2, -1.75, 1.2])
    s.beam(ship.nose, hit, 0.03, mix(s.color, WHITE, 0.6), 4.0)
    for r in (0.5, 0.85):
        s.ring(hit + np.array([0, 0.12, 0]), r, "y", 0.018, mix(OFFENCE, WHITE, 0.3), 2.4, tilt=(-12, 0, 6))
    order_set(s, "advance", (-3.3, 1.2, -2.0), (74, -28, -4), (4.0, -0.2, 2), 1.5, 0.7, 165)
    s.cam((0, 0.4, 0), 7.0, az=2, el=10)
    s.stars().nebula(power=0.22, at=(0.25, 0.2))
    s.flash(hit, 20, mix(OFFENCE, WHITE, 0.5), 4)


def distant_counsel(s):
    s.ground("ice", relief=1.4)
    s.mood("night", tint=0.45, sun=(-50, 40))
    lb = s.unit("lightbearer", (0.9, 0.4), yaw=160)
    order_set(s, "strategize", (-1.6, 0.6, -0.9), (70, -22, 4), None, 1.25)
    s.emblem((3.4, 1.8, 6.5), yaw=160, scale=1.2)
    s.cam((0, 1.0, 0), 4.2, az=-14, el=-6, fov=44)
    s.stars(300).ridges(3, 0.14)
    # Созвездие над миром: совет держат издалека.
    rng = s.rng
    points = [(0.3 + 0.1 * i + rng.uniform(-0.03, 0.03), 0.12 + 0.2 * rng.random()) for i in range(6)]

    def constellation(canvas, xs, ys, stage):
        import render
        colour = mix(stage.color, WHITE, 0.6)
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            d, _ = render.segment_distance(xs, ys, (x0 * 512, y0 * 320), (x1 * 512, y1 * 320))
            canvas += (np.exp(-(d / 0.9) ** 2) * 0.45)[..., None] * colour
        for x, y in points:
            canvas += np.exp(-(np.hypot(xs - x * 512, ys - y * 320) / 3.0) ** 2)[..., None] * colour * 2.5
    s._add(constellation, True)
    s.beam(lb.point(-0.8, 1.0, 0), lb.point(-0.8, 1.0, 0) + np.array([2.0, 14, 9]), 0.03, mix(s.color, WHITE, 0.5), 1.2, core=False)


def twin_foundations(s):
    s.ground("moss")
    s.mood("dawn", tint=0.4)
    s.structure("city", (-0.6, 2.4), yaw=15, scale=2.7)
    s.structure("factory", (2.9, 2.0), yaw=-30, scale=2.7)
    s.ring((1.1, 0.05, 2.2), 3.7, color=mix(s.color, WHITE, 0.3), power=1.4, thickness=0.03)
    order_set(s, "deploy", (-2.2, 0.7, -1.4), (66, -22, 6), (-5.6, 2.6, 9), 1.45, 1.5, 200)
    s.cam((0.4, 1.2, 0.8), 6.6, az=-10, el=7)
    s.ridges(3, 0.12).disc((0.84, 0.2), 30, (0.8, 0.9, 0.9), halo=0.4)


def afterglow_strike(s):
    s.ground("ash")
    s.mood("dusk", tint=0.35, sun=(-150, 16))
    s.prop("wreck_ground", (1.6, 1.8), yaw=30, scale=0.7)
    s.prop("wall_ruin", (3.6, 3.2), yaw=-20, scale=0.7)
    ship = s.unit("nacre_spire", (-1.5, 8.5, 9), yaw=180, pitch=-30, scale=2.6)
    hit = np.array([1.9, 0.3, 2.0])
    s.beam(ship.nose, hit, 0.06, mix(s.color, WHITE, 0.6), 3.6)
    order_set(s, "advance", (-2.0, 0.7, -1.3), (68, -20, 4), (-5.6, 2.6, 8), 1.45, 1.4, 200)
    s.cam((0.2, 1.7, 0.6), 6.6, az=-8, el=-1, fov=46)
    s.ridges(2, 0.12)
    s.flash(hit, 34, mix(s.color, WHITE, 0.7), 8)
    s.smoke((1.2, 0.3, 1.6), 7, 20, 90, -30, density=0.45, hot=FIRE * 0.35)
    s.motes(60, FIRE, 0.7, (0.2, 0.3, 1, 1), fall=2)


def plunder_run(s):
    s.space().mood("void", sun=(-40, 35))
    s.planet((-9, -5, 13), 7.0, (0.5, 0.4, 0.3))
    raft = s.unit("hulk_raft", (0.8, 0.2, 0), yaw=-62, roll=-8, scale=1.4)
    for i, name in enumerate(("asset_cache", "asset_forge", "asset_cache")):
        p = raft.point(0, 0.3, 1.0) + np.array([-0.9 - 0.75 * i, -0.25 - 0.1 * i, 0.55 + 0.45 * i])
        s.token(name, p, pitch=70, yaw=-30 + 30 * i, roll=20 * i, scale=0.6)
        s.beam(raft.point(0, 0.3, 0.9), p, 0.012, lin((0.5, 0.45, 0.4)), 0.4, core=False)
    order_set(s, "advance", (-3.0, 1.2, -2.0), (74, -28, -4), (-3.6, -1.2, 3), 1.4, 0.7, 195)
    s.cam((0, 0.2, 0), 6.4, az=-4, el=10)
    s.stars().nebula(lin((0.7, 0.45, 0.2)), 0.25, at=(0.7, 0.3))
    s.streaks(-14, 14, WHITE, 0.2, 120, region=(0, 0.2, 0.7, 0.9))


def skim_raid(s):
    s.ground("dunes", relief=0.5, flat=12)
    s.mood("day", tint=0.3, sun=(60, 25))
    raft = s.unit("hulk_raft", (1.0, 1.5, 0.5), yaw=-74, roll=-12, pitch=-3, scale=1.8)
    s.volley(raft.nose, forward(-74, -12), 5, 4, 0.2, 0.024)
    order_set(s, "advance", (-2.3, 0.7, -1.3), (68, -20, 4), (-6.6, 2.6, 9), 1.5, 1.5, 200)
    s.cam((0, 1.0, 0), 5.8, az=-8, el=1, fov=44)
    s.ridges(3, 0.12)
    s.smoke((2.4, 0.1, 1.2), 7, 34, 20, 130, lin((0.66, 0.52, 0.34)), 0.4)
    s.streaks(0, 24, WHITE, 0.25, 150, region=(0, 0.3, 1, 0.9))


def scrap_orders(s):
    s.ground("rust")
    s.mood("dusk", tint=0.3)
    s.prop("sandbags", (0.4, 0.4), yaw=80, scale=0.55)
    s.unit("scrapper", (1.9, 0.9), yaw=-40)
    spots = [("strategize", (-0.2, 1.05, -0.9), (72, -6, 0), 1.25), ("advance", (-1.6, 0.4, -0.6), (30, -40, 10), 0.9),
             ("deploy", (1.2, 0.4, -1.3), (40, 30, -12), 0.9), ("dominate", (0.2, 0.16, -1.9), (8, 10, 0), 0.9)]
    for name, at, tilt, size in spots:
        s.token("order_" + name, at, yaw=tilt[1], pitch=tilt[0], roll=tilt[2], scale=size)
    s.emblem((-3.8, 2.0, 6), yaw=205, scale=1.25)
    s.cam((0, 0.7, -0.4), 4.0, az=-6, el=12)
    s.ridges(2, 0.12, 2.0)


def scaffold_first(s):
    s.ground("rust")
    s.mood("day", tint=0.3, sun=(50, 35))
    s.structure("factory", (1.2, 2.0), yaw=-20, scale=2.9)
    iron = s.scene.material(lin((0.24, 0.23, 0.22)), 0.7, 0.6)
    for x in (-1.0, 0.6, 2.2, 3.8):
        for z in (0.2, 3.6):
            s.mesh(kit.rod(np.array([x, 0.0, z]), np.array([x, 4.4, z]), 0.05, 0.05, 5), iron)
    for y in (1.4, 2.9, 4.4):
        for z in (0.2, 3.6):
            s.mesh(kit.rod(np.array([-1.0, y, z]), np.array([3.8, y, z]), 0.04, 0.04, 5), iron)
        for x in (-1.0, 3.8):
            s.mesh(kit.rod(np.array([x, y, 0.2]), np.array([x, y, 3.6]), 0.04, 0.04, 5), iron)
    s.unit("welder", (-1.0, 1.42, 0.2), yaw=-70, pose="attack")
    order_set(s, "deploy", (-2.4, 0.7, -1.5), (66, -22, 6), (-6.0, 2.6, 8), 1.45, 1.4, 200)
    s.cam((0.3, 1.9, 0.6), 7.0, az=-12, el=2, fov=44)
    s.ridges(2, 0.12)
    s.flash((-1.25, 2.0, -0.1), 14, lin((0.7, 0.85, 1.0)), 6)
    s.sparks((-1.25, 2.0, -0.1), 50, 16, lin((0.9, 0.9, 1.0)), (0, 1.2), 9)


def hull_bridge(s):
    s.space().mood("void", sun=(50, 30))
    s.planet((-9.5, -1.5, 6), 5.0, (0.5, 0.42, 0.3))
    s.planet((10.5, 2.5, 12), 5.6, (0.3, 0.4, 0.5))
    for i in range(4):
        s.unit("chain_hulk" if i % 2 == 0 else "hulk_raft", (-3.6 + i * 2.5, -0.2 + 0.45 * i, 2.0 + i * 1.3), yaw=-104,
               roll=6 * (i - 1.5), scale=1.0 if i % 2 == 0 else 1.2)
    order_set(s, "advance", (-2.6, -1.3, -2.2), (80, -24, -4), (2.9, 2.5, 3), 1.4, 0.7, 170)
    s.cam((0.2, 0.4, 1.6), 7.6, az=-2, el=12)
    s.stars().nebula(lin((0.7, 0.5, 0.2)), 0.22)


# =======================================================================================
# События: Конклав Стражей


def garrison_call(s):
    s.ground("salt")
    s.mood("dawn", tint=0.35)
    s.structure("bastion", (0, 3.4), yaw=10, scale=3.3)
    for i in range(4):
        s.unit("plated_guard", (-2.0 + i * 1.3, -0.4 - 0.25 * (i % 2)), yaw=8 * (i - 1.5))
    for i in range(3):
        s.unit("watcher", (-3.4 + i * 3.3, -2.3), yaw=20 * (i - 1))
    s.cam((0, 1.2, 0.6), 8.6, az=18, el=20, fov=36)
    s.ridges(2, 0.1)
    s.rays((0, 3.9, 3.4), 12, 200, mix(s.color, WHITE, 0.6), 0.22, behind=False)


def raise_the_bulwark(s):
    s.ground("ice", relief=1.2)
    s.mood("dawn", tint=0.3, sun=(150, 14))
    b = s.structure("bastion", (0, 0), yaw=-30, scale=3.6)
    s.squad("watcher", 3, (2.9, -1.6), yaw=-60, rows=3)
    s.cam((0, 1.7, 0), 6.6, az=-24, el=-10, fov=44)
    s.ridges(3, 0.16)
    s.rays(b.top + np.array([0, 0, 14]), 14, 300, lin((1.0, 0.86, 0.66)), 0.3)
    for i in range(3):
        s.ring((0, 0.05 + 1.0 * i, 0), 2.9 - 0.5 * i, color=mix(s.color, WHITE, 0.4), power=1.2, thickness=0.018, arc=140,
               start=150 + 40 * i)


def orders_vow(s):
    s.ground("basalt")
    s.mood("night", tint=0.5, sun=(-60, 40))
    s.structure("bastion", (0, 5.0), yaw=0, scale=3.0)
    for i, name in enumerate(("advance", "deploy", "strategize", "dominate")):
        x = -2.25 + i * 1.5
        s.token("order_" + name, (x, 0.75, 0.3 * abs(i - 1.5)), pitch=80, yaw=-10 * (i - 1.5), scale=1.2)
        s.ring((x, 0.04, 0.3 * abs(i - 1.5)), 0.5, color=mix(s.color, WHITE, 0.3), power=1.4, thickness=0.02)
    s.unit("plated_guard", (-3.6, 1.4), yaw=30)
    s.unit("plated_guard", (3.6, 1.4), yaw=-30)
    s.cam((0, 1.05, 1.0), 6.6, az=0, el=6, fov=40)
    s.stars().ridges(2, 0.08)
    s.rays((0, 4.0, 5.0), 9, 180, mix(s.color, WHITE, 0.5), 0.2, spread=180, start=180)


def tithe(s):
    s.space().mood("void", sun=(40, 40))
    s.planet((0, -12.2, 3), 11.0, (0.36, 0.46, 0.4))
    ship = s.unit("lantern_frigate", (2.6, 2.3, 0), yaw=64, pitch=18, scale=1.2)
    path = [np.array([-2.4 + 0.95 * i, -0.75 + 0.07 * i * i, 1.4 - 0.25 * i]) for i in range(5)]
    for i, p in enumerate(path):
        s.token(["asset_forge", "asset_cache", "asset_reinforcement"][i % 3], p, pitch=70 - 6 * i, yaw=25 * i, roll=10 * i, scale=0.62)
    s.beam(path[0] + np.array([0, -0.4, 0]), ship.centre, 0.3, mix(s.color, WHITE, 0.4), 0.35, core=False)
    s.cam((0, 0.5, 0), 6.6, az=4, el=10)
    s.stars().nebula(power=0.25, at=(0.2, 0.2))


def beacon_ray(s):
    s.ground("ash", relief=1.3)
    s.mood("night", tint=0.5, sun=(180, 60))
    ship = s.unit("beacon_ship", (0.5, 9.5, 7), yaw=95, scale=2.6, pitch=4)
    hit = np.array([0.6, 0.1, 6.0])
    s.beam(ship.point(0, 0.1, 0), hit, 0.36, mix(s.color, WHITE, 0.55), 3.0)
    for i, (x, z) in enumerate([(-2.2, 4.6), (2.9, 5.2), (-0.6, 3.4)]):
        s.unit("novice", (x, z), yaw=200 + 40 * i, pose="rout", faction="choir", look="dark")
    s.unit("watcher", (-1.3, 0), yaw=180)
    s.unit("watcher", (1.4, 0.5), yaw=170, look="dark")
    s.ring(hit, 1.5, color=mix(OFFENCE, WHITE, 0.5), power=2.4)
    s.cam((0, 2.4, 3.0), 7.4, az=176, el=-2, fov=50)
    s.stars().ridges(2, 0.1)
    s.flash(hit, 60, mix(s.color, WHITE, 0.8), 10)


def signal_fire(s):
    s.ground("moss")
    s.mood("night", tint=0.35, sun=(-30, 30))
    s.prop("rock_b", (0, 0), scale=0.6)
    fire = np.array([0, 0.75, 0])
    s.unit("watcher", (-1.2, -0.2), yaw=-80)
    s.unit("plated_guard", (1.3, 0.2), yaw=70, pose="rout", t=0.4)
    s.mesh(kit.xf(kit.shard(0.22, 0.9, 5, 0.25), at=(0, 0.55, 0)), s.glow_material(FIRE, 3.0))
    s.cam((0, 0.75, 0), 3.5, az=10, el=3)
    s.stars().ridges(2, 0.1)
    s.glow(fire + np.array([0, 0.3, 0]), 60, FIRE, 0.9)
    s.sparks(fire + np.array([0, 0.9, 0]), 60, 22, FIRE, (0.15, -1.4), 9)
    s.sigil(symbols.face_morale(), (0.82, 0.22), 50, MORALE, 0.28)


def long_vigil(s):
    s.ground("basalt", relief=2.0, flat=1.2)
    s.mood("night", tint=0.6, backlit=True)
    for i in range(7):
        x = -6 + i * 2.0
        w = s.unit("watcher", (x, 0.25 * math.sin(i * 1.3), 0.3 * math.cos(i)), yaw=90, look="dark")
        s.mesh(kit.xf(kit.sphere(0.07, 8, 4), at=w.point(0, 0.95, -0.9)), s.glow_material(mix(MORALE, WHITE, 0.3), 4.0))
    s.cam((0, 1.0, 0), 9.4, az=0, el=-2, fov=34)
    s.stars(420).disc((0.72, 0.3), 54, (0.7, 0.78, 1.0), halo=0.5).aurora(power=0.3, y=0.3)


def forged_aegis(s):
    s.ground("basalt")
    s.mood("ember", tint=0.4, sun=(-50, 35))
    s.structure("factory", (2.6, 3.0), yaw=-25, scale=2.8)
    s.token("asset_forge", (-0.6, 0.06, 0), yaw=10, scale=1.7)
    s.unit("plated_guard", (-2.3, 0.6), yaw=-70)
    s.cam((-0.3, 1.0, 0), 5.0, az=-10, el=12)
    s.ridges(2, 0.1)
    s.sigil(symbols.face_defence(), anchor=(-0.6, 1.45, 0), size=92, color=mix(DEFENCE, WHITE, 0.2), power=0.75, behind=False)
    s.sparks((-0.6, 0.6, 0), 70, 50, FIRE, (0, -1), 9)
    s.glow((-0.6, 0.3, 0), 50, FIRE, 0.6)


# =======================================================================================
# События: Багровый Хор


def new_voices(s):
    s.ground("ash")
    s.mood("pale", tint=0.6, fog=0.14)
    for i in range(12):
        s.unit("novice", ((i % 4) * 1.5 - 2.2 + 0.5 * ((i // 4) % 2), (i // 4) * 2.3), yaw=-8 + 6 * (i % 3))
    s.cam((0, 0.8, 1.0), 4.0, az=6, el=1, fov=42)
    s.rings((0, 0.9, 6), (0, 0, -1), 4, 0.8, 1.2, 0.6, power=1.2)
    s.motes(40, mix(s.color, WHITE, 0.4), 0.5)


def rift_offering(s):
    s.ground("violet")
    s.mood("rift", tint=0.2)
    storm_wall(s, (0, 0, -7), yaw=0, scale=1.6)
    s.unit("novice", (0, 0), yaw=0)
    s.ring((0, 0.04, 0), 0.8, color=mix(RIFT, WHITE, 0.3), power=1.8, thickness=0.02)
    s.token("order_back", (0.9, 0.5, -1.3), pitch=70, yaw=20, scale=0.8)
    s.cam((0, 1.3, -2.0), 5.0, az=172, el=10, fov=48)
    s.motes(70, RIFT, 0.9, fall=3)


def rift_echo(s):
    s.space().mood("void", tint=0.4)
    for i in range(5):
        s.playing_card((-1.9 + i * 0.95, 0.5 - 0.18 * i, i * 1.1), yaw=160, pitch=-10, roll=-14 + 7 * i, scale=0.95 - 0.08 * i,
                       face=i == 0)
    for i in range(4):
        s.ring((-1.9, 0.9, 0.2), 0.9 + 0.7 * i, "z", 0.02, mix(s.color, WHITE, 0.3), 1.6 - 0.3 * i, tilt=(0, -20, 0))
    s.unit("herald_corvette", (3.6, 2.1, 5), yaw=-120, scale=1.2)
    s.cam((0, 0.6, 1.2), 5.4, az=-8, el=6)
    s.stars().nebula(RIFT, 0.4, at=(0.6, 0.4))


def gifts_of_the_flock(s):
    s.ground("moss")
    s.mood("dusk", tint=0.4)
    s.structure("city", (0.6, 4.4), yaw=15, scale=2.9)
    for i, name in enumerate(("asset_forge", "asset_cache", "asset_reinforcement")):
        x = -1.5 + i * 1.5
        s.token(name, (x, 0.95, -0.6), pitch=78, yaw=-12 * (i - 1), scale=0.95)
        s.unit("novice", (x + 0.15, 0.5), yaw=-10 * (i - 1))
    s.cam((0, 1.1, 0.6), 6.0, az=10, el=8, fov=42)
    s.ridges(2, 0.1)
    for i in range(3):
        s.glow((-1.5 + i * 1.5, 0.95, -0.6), 26, [lin((0.95, 0.55, 0.25)), lin((0.55, 0.85, 0.45)), lin((0.45, 0.7, 1.0))][i], 0.4)


def void_hum(s):
    s.space().mood("void", tint=0.35, sun=(0, 50))
    storm_wall(s, (0, -1.6, 0.5), yaw=90, scale=0.8)
    ship = s.unit("cathedral_cruiser", (0, 0.5, 0.5), yaw=10, scale=1.3)
    s.rings(ship.point(0, 0.5, -1), forward(10), 4, 0.6, 0.6, 0.4, mix(MORALE, s.color, 0.5))
    s.cam((0, 0.4, -0.6), 6.0, az=24, el=28, fov=40)
    s.stars().nebula(RIFT, 0.35, at=(0.4, 0.6))
    s.sigil(symbols.face_morale(), (0.86, 0.2), 48, MORALE, 0.3)


def discordant_chorus(s):
    s.ground("ash")
    s.mood("night", tint=0.5, sun=(70, 30))
    a = s.unit("blade_cantor", (1.6, 2.6), yaw=-10, pose="attack", t=0.2)
    b = s.unit("blade_cantor", (-0.4, 3.2), yaw=14, pose="attack", t=0.3)
    s.unit("plated_guard", (0.5, -0.4), yaw=170, pose="rout", faction="wardens")
    for actor, tilt in ((a, 25), (b, -20)):
        for i in range(3):
            s.ring(actor.point(0, 0.8, -1) + forward(0) * (0.6 + 0.6 * i), 0.4 + 0.3 * i, "z", 0.02, mix(s.color, MORALE, 0.3),
                   1.8 - 0.3 * i, arc=250, start=40 * i, tilt=(tilt * (i - 1), 0, tilt))
    s.cam((0.5, 0.8, 0.8), 4.8, az=-150, el=6, fov=44)
    s.stars().ridges(2, 0.1, 2.0)
    s.streaks(58, 12, mix(s.color, WHITE, 0.3), 0.22, 70)


def ash_hymn(s):
    s.ground("ash", relief=1.2)
    s.mood("pale", tint=0.25, fog=0.07)
    b = s.structure("bastion", (0.6, 2.0), yaw=-20, scale=3.2)
    s.rings(b.top + np.array([0, -0.4, 0]), (0, 1, 0), 4, 0.6, 0.6, 0.6, mix(s.color, WHITE, 0.2))
    for i, (x, z) in enumerate([(-2.6, -1.0), (-1.3, -2.2), (2.8, -1.6)]):
        s.unit(GRUNT["wardens"], (x, z), yaw=150 + 30 * i, pose="rout", faction="wardens")
    s.cam((0, 1.6, 0), 7.6, az=-16, el=4, fov=42)
    s.ridges(3, 0.14)
    s.motes(160, lin((0.75, 0.73, 0.72)), 0.7, fall=6, size=0.9, behind=False)


def storm_turn(s):
    s.space().mood("void", tint=0.3, sun=(30, 60))
    storm_wall(s, (-2.2, -0.6, 0), yaw=90, scale=0.52)
    storm_wall(s, (1.2, -0.6, -2.4), yaw=0, scale=0.52, )
    s.unit("rift_voice", (-2.2, -0.2, -2.6), yaw=-135, scale=0.8)
    s.ring((-2.2, -0.5, -2.4), 3.3, color=mix(RIFT, WHITE, 0.3), power=1.8, thickness=0.03, arc=80, start=5)
    s.cam((-0.4, 0, -0.9), 9.0, az=18, el=48, fov=36)
    s.stars().nebula(RIFT, 0.3)


# =======================================================================================
# События: Наследие Ашар


def silent_flotilla(s):
    s.space().mood("void", tint=0.2, sun=(-70, 20))
    for i in range(6):
        s.unit("shard_skiff", (-4.5 + i * 1.9, 0.5 * math.sin(i * 1.4), 1.8 * math.cos(i * 0.9)), yaw=-90, roll=6 * (i % 3) - 6,
               scale=0.62)
    s.cam((0, 0, 0), 9.8, az=-8, el=6, fov=30)
    s.stars(480, 1.2).nebula(power=0.22, at=(0.5, 0.75), cell=180).disc((0.14, 0.26), 30, (0.6, 0.72, 0.75), halo=0.3)


def relic_exchange(s):
    s.ground("salt")
    s.mood("dusk", tint=0.4)
    s.structure("city", (0, 4.6), yaw=10, scale=2.9)
    s.unit("lightbearer", (-1.3, 0), yaw=-90)
    s.unit("lightbearer", (1.3, 0), yaw=90)
    s.mesh(kit.xf(kit.shard(0.16, 0.7, 4, 0.4), at=(0, 0.75, 0)), s.glow_material(mix(s.color, WHITE, 0.5), 3.0))
    s.playing_card((0, 1.75, 0.1), yaw=180, pitch=-10, roll=8, scale=0.6, face=True)
    s.ring((0, 1.1, 0), 0.5, "y", 0.014, mix(s.color, MORALE, 0.4), 1.8)
    s.cam((0, 1.0, 0), 4.6, az=-4, el=4, fov=40)
    s.ridges(2, 0.1)
    s.glow((0, 1.1, 0), 40, mix(s.color, WHITE, 0.5), 0.6)


def glass_forges(s):
    s.ground("basalt", glow=s.color)
    s.mood("night", tint=0.5, sun=(60, 40))
    f = s.structure("factory", (0.7, 1.0), yaw=-30, scale=3.4)
    s.token("asset_forge", (-2.0, 0.85, -1.2), pitch=76, yaw=-20, scale=1.0)
    s.shards(f.top + np.array([0, 0.6, 0]), 14, 1.2, 0.22)
    s.cam((0, 1.3, 0), 6.0, az=-16, el=3)
    s.stars().ridges(2, 0.1)
    s.glow(f.centre, 70, mix(s.color, WHITE, 0.3), 0.5)
    s.glow((-2.0, 0.85, -1.2), 28, lin((0.95, 0.55, 0.25)), 0.5)


def lightborne_city(s):
    s.ground("moss", relief=1.2)
    s.mood("dawn", tint=0.35, sun=(-40, 30))
    c = s.structure("city", (0, 2.3, 0), yaw=25, scale=3.0)
    s.beam((0, 0, 0), (0, 16, 0), 1.3, mix(s.color, WHITE, 0.5), 0.3, core=False)
    for i in range(3):
        s.ring((0, 0.06 + 0.75 * i, 0), 2.0 - 0.3 * i, color=mix(s.color, WHITE, 0.4), power=1.6 - 0.3 * i, thickness=0.022)
    s.squad("glass_husk", 3, (3.2, -1.2), yaw=-70, rows=3)
    s.cam((0, 2.5, 0), 9.0, az=-18, el=-3, fov=42)
    s.ridges(3, 0.14).disc((0.84, 0.22), 26, (0.9, 0.9, 0.8), halo=0.4)
    s.motes(50, mix(s.color, WHITE, 0.5), 0.7, (0.3, 0, 0.7, 1))


def vanishing_light(s):
    s.ground("salt")
    s.mood("pale", tint=0.45)
    for i, (x, z) in enumerate([(-1.8, 0.2), (-0.6, -0.3), (0.7, 0.1), (1.9, -0.2), (0, 1.3)]):
        s.unit(["glass_husk", "lightbearer"][i % 2], (x, 0.12 * i, z), yaw=180 + 10 * (i - 2), look="ghost" if i != 2 else None)
        s.beam((x, 0, z), (x, 7, z), 0.1, mix(s.color, WHITE, 0.6), 0.6, core=False)
    s.cam((0, 0.9, 0.4), 4.6, az=6, el=3, fov=42)
    s.ridges(2, 0.08)
    s.motes(120, mix(s.color, WHITE, 0.6), 1.0, fall=-6, behind=False)
    s.streaks(90, 20, mix(s.color, WHITE, 0.6), 0.25, 80)


def foreseen_path(s):
    s.ground("basalt")
    s.mood("night", tint=0.5, sun=(-50, 50))
    names = ("order_back", "order_back", "order_strategize")
    for i, name in enumerate(names):
        s.token(name, (0.1 * i, 0.02 + 0.2 * i, 0), yaw=20 * i, scale=1.5)
    s.token("order_advance", (1.9, 0.75, 0.2), pitch=60, yaw=30, roll=-20, scale=1.5)
    s.ring((0, 0.32, 0), 1.0, "y", 0.016, mix(s.color, WHITE, 0.4), 2.0, arc=130, start=-40)
    s.cam((0.6, 0.45, 0), 3.5, az=-18, el=24)
    s.stars(120)
    s.flash((1.9, 1.3, 0.2), 22, mix(s.color, WHITE, 0.7), 4)


def woven_passage(s):
    s.ground("violet")
    s.mood("rift", tint=0.4)
    for x, look in ((-2.2, None), (2.4, "ghost")):
        s.ring((x, 1.2, 0), 1.25, "x", 0.05, mix(s.color, WHITE, 0.4), 2.4)
        s.ring((x, 1.2, 0), 1.0, "x", 0.015, s.color, 1.4)
        disc = s.scene.material(s.color, 0, 0.2, s.color * 0.5, 0.1, shadow=False)
        s.mesh(kit.xf(kit.cyl(1.2, 0.02, 24), rot=(0, 0, 90), at=(x, 1.2, 0)), disc)
    s.unit("mirror_strider", (-2.9, 0), yaw=-90, scale=1.2)
    s.unit("mirror_strider", (3.1, 0), yaw=-90, scale=1.2, look="ghost")
    s.beam((-2.2, 1.2, 0), (2.4, 1.2, 0), 0.02, mix(s.color, WHITE, 0.5), 1.4, core=False)
    s.cam((0, 1.0, 0), 7.0, az=-22, el=6, fov=40)
    s.ridges(2, 0.1).stars(100)


def sky_lens(s):
    s.space().mood("void", sun=(-50, 40))
    s.planet((0, -13.5, 4), 12.0, (0.4, 0.42, 0.5))
    lens = s.scene.material(mix(s.color, WHITE, 0.6), 0.2, 0.05, s.color * 0.3, 0.14, shadow=False, rim=0.6)
    s.mesh(kit.xf(kit.sphere(1.3, 20, 8, sy=0.16), rot=(0, 0, 14), at=(0.3, 1.0, 0)), lens, smooth=True)
    s.ring((0.3, 1.0, 0), 1.32, "y", 0.04, mix(s.color, WHITE, 0.4), 2.0, tilt=(0, 0, 14))
    hit = np.array([-0.2, -1.75, 1.0])
    for dx in (-0.9, -0.3, 0.3, 0.9):
        s.beam((0.3 + dx * 1.3, 4.6, 0), (0.3 + dx, 1.05, 0), 0.02, mix(s.color, WHITE, 0.5), 1.6, core=False)
    s.beam((0.3, 1.0, 0), hit, 0.05, mix(s.color, WHITE, 0.7), 3.6)
    s.die((2.6, 0.2, -1.2), (20, 35, 10), 0.6)
    s.unit("nacre_spire", (-3.4, 2.0, 2), yaw=-110, scale=0.9)
    s.cam((0, 0.8, 0), 7.2, az=6, el=8)
    s.stars().nebula(power=0.22, at=(0.8, 0.25))
    s.flash(hit, 22, mix(s.color, WHITE, 0.7), 6)


# =======================================================================================
# События: Ржавые кланы


def spare_hands(s):
    s.ground("rust")
    s.mood("day", tint=0.3)
    for i in range(3):
        s.token("asset_reinforcement", (-0.4 + 0.08 * i, 0.03 + 0.14 * i, -0.3), yaw=25 * i, scale=1.2)
    s.token("asset_reinforcement", (0.9, 0.62, -0.5), pitch=74, yaw=24, scale=1.2)
    s.unit("scrapper", (-1.9, 0.3), yaw=-60, pose="attack", t=0.15)
    s.unit("scrapper", (2.2, 0.6), yaw=40)
    s.unit("welder", (0.4, 1.5), yaw=-5)
    s.cam((0, 0.6, 0), 4.0, az=-8, el=12)
    s.ridges(3, 0.12)
    s.glow((0.2, 0.5, -0.4), 46, lin((0.45, 0.7, 1.0)), 0.3)


def drop_crew(s):
    s.ground("dunes", relief=1.0, flat=8)
    s.mood("day", tint=0.3, sun=(-40, 50))
    raft = s.unit("hulk_raft", (0.4, 6.4, 1.5), yaw=-30, roll=8, scale=2.2)
    chain = s.scene.material(lin((0.24, 0.23, 0.22)), 0.7, 0.6)
    for i, (x, y, z) in enumerate([(-1.3, 3.5, 0.3), (0.3, 2.0, -0.3), (1.7, 3.9, 0.5), (-0.4, 4.9, 1.0)]):
        s.unit("scrapper", (x, y, z), yaw=-20 + 30 * i, roll=14 * (i - 1.5), pose="attack" if i % 2 else "idle")
        s.mesh(kit.rod(np.array([x, y + 1.0, z]), np.array([x * 0.4 + 0.3, 6.3, z * 0.5 + 1.2]), 0.02, 0.02, 4), chain)
    s.cam((0.2, 3.2, 0.5), 7.6, az=-12, el=-14, fov=46)
    s.ridges(3, 0.1)
    s.streaks(90, 20, WHITE, 0.25, 70)


def fresh_recruits(s):
    s.ground("rust")
    s.mood("dawn", tint=0.3)
    s.structure("city", (2.8, 4.0), yaw=-30, scale=3.0)
    s.unit("welder", (-1.5, -0.8), yaw=-150)
    for i in range(6):
        s.unit("scrapper", (-0.4 + i * 0.75, -0.2 + i * 0.7), yaw=35 + 6 * (i % 2), pose="idle")
    s.cam((0.3, 0.8, 0.6), 5.0, az=-36, el=7, fov=42)
    s.ridges(2, 0.12)
    s.smoke((2.0, 0.05, 2.2), 5, 30, 16, 40, lin((0.6, 0.48, 0.32)), 0.25)


def shakedown(s):
    s.ground("ash")
    s.mood("dusk", tint=0.3, sun=(140, 25))
    s.unit("scrapper", (0, 0.6), yaw=10, pose="attack", t=0.15, scale=1.15)
    s.unit("welder", (1.6, 1.5), yaw=-20, look="dark")
    s.structure("city", (-4, 8), yaw=20, scale=2.6, faction="neutral")
    for i, name in enumerate(("asset_cache", "asset_forge", "asset_cache")):
        s.token(name, (-0.5 + 0.6 * i, 0.03 + 0.12 * (i == 1), -1.0 - 0.15 * i), yaw=30 * i, pitch=8 * i, scale=0.5)
    s.cam((0, 0.6, -0.4), 3.2, az=-8, el=4, fov=46)
    s.ridges(2, 0.12)
    s.glow((0.1, 0.1, -1.1), 30, MORALE, 0.4)


def torch_the_works(s):
    s.ground("ash")
    s.mood("ember", tint=0.25, sun=(170, 20))
    f = s.structure("factory", (0.4, 4.0), yaw=20, scale=3.2, faction="neutral")
    for i, (x, z) in enumerate([(-2.2, -0.6), (-0.6, -1.2), (2.2, -0.8)]):
        a = s.unit("scrapper", (x, z), yaw=170 + 12 * i, pose="attack", t=0.15, look="dark")
        s.mesh(kit.xf(kit.shard(0.07, 0.3, 4, 0.3), at=a.point(0.7, 1.05, -0.2)), s.glow_material(FIRE, 3.5))
    s.cam((0, 1.5, 1.4), 7.0, az=6, el=2, fov=44)
    s.ridges(2, 0.1)
    for i, dx in enumerate((-0.7, -0.2, 0.3, 0.75)):
        p = f.point(dx, 0.55 + 0.12 * (i % 2), -0.3)
        for k in range(3):
            s.mesh(kit.xf(kit.shard(0.22 - 0.05 * k, 1.1 - 0.2 * k, 4, 0.25), rot=(0, 40 * k, 8 * (k - 1)), at=p + np.array([0.18 * (k - 1), 0, 0])),
                   s.glow_material(mix(FIRE, MORALE, 0.3 * k), 2.6, 0.85))
        s.smoke(p + np.array([0, 1.0, 0]), 8, 20, 120, 30 * dx, density=0.5, hot=FIRE * 0.3)
        s.sparks(p + np.array([0, 1.0, 0]), 30, 26, FIRE, (0.2, -1.2), 9)
    s.glow(f.centre, 110, FIRE, 0.5, behind=True)


def sudden_raid(s):
    s.ground("dunes", relief=2.2, flat=1.6)
    s.mood("dusk", tint=0.3, sun=(150, 20))
    s.unit("junk_crawler", (0.6, 0.3, 0.6), yaw=-14, pitch=-10, pose="attack", scale=1.25)
    for i, (x, z) in enumerate([(-1.5, -0.4), (-2.6, 0.5), (2.6, -0.2), (-0.6, -1.4)]):
        s.unit("scrapper", (x, z), yaw=-10 + 8 * i, pose="attack", t=0.22 + 0.04 * i)
    s.cam((0, 0.7, -0.2), 3.6, az=-4, el=-10, roll=-8, fov=50)
    s.ridges(2, 0.12)
    s.smoke((0.6, 0.1, 1.6), 7, 46, 40, 60, lin((0.62, 0.48, 0.3)), 0.4)
    s.streaks(84, 14, WHITE, 0.2, 80, region=(0, 0, 1, 0.5))


def no_quarter(s):
    s.ground("basalt")
    s.mood("ember", tint=0.3, sun=(-120, 30))
    w = s.unit("furnace_walker", (0.5, 0.8), yaw=-25, pose="attack", t=0.3)
    foe = s.unit("lightbearer", (-1.5, -1.6), yaw=140, pose="rout", faction="remnant")
    s.cam((-0.5, 0.9, -0.4), 4.8, az=46, el=-4, shift=(0, 0.2))
    s.ridges(2, 0.1, 2.0)
    s.glow(w.point(0, 0.45, -0.9), 40, FIRE, 0.9)
    s.sparks(foe.point(0, 0.9, 0), 40, 26, mix(OFFENCE, FIRE, 0.5), (0.3, -0.8), 9)
    s.sigil(symbols.face_offence(), (0.13, 0.24), 52, OFFENCE, 0.3)


def bulk_haggle(s):
    s.ground("rust")
    s.mood("day", tint=0.3, sun=(30, 40))
    s.unit("scrapper", (-2.6, 0), yaw=0)
    s.unit("scrapper", (-1.7, 0.3), yaw=-10)
    s.unit("welder", (-0.5, 0), yaw=0)
    s.unit("junk_crawler", (1.6, 0.6), yaw=40, scale=1.1)
    for i in range(4):
        s.token("asset_reinforcement", (-2.4 + i * 1.3, 0.03, -1.5), yaw=20 * i, scale=0.7)
    s.unit("hulk_raft", (-5, 5, 12), yaw=-60, scale=2.4)
    s.cam((-0.3, 0.6, 0), 5.2, az=-6, el=14, fov=40)
    s.ridges(3, 0.12)


# =======================================================================================
# Сцена по умолчанию


def fallback(s, info):
    """Картинка для карты без своей сцены: отряды карты (или пехота фракции) перед камерой,
    угол и настроение — по зерну карты; у улучшения приказа — жетон приказа и эмблема."""
    rng = s.rng
    s.ground(["ash", "ice", "dunes", "moss", "basalt", "salt", "rust", "violet"][int(rng.integers(8))])
    s.mood(["night", "dusk", "dawn", "day", "rift", "ember"][int(rng.integers(6))])
    units = [u for u in info.get("units", []) if u != "bastion"] or [GRUNT.get(s.faction, "watcher")]
    for i, kind in enumerate(units[:3]):
        s.unit(kind, (-1.4 * (len(units[:3]) - 1) / 2 + 1.4 * i, 0.3 * (i % 2)), yaw=float(rng.uniform(-30, 30)))
    if "bastion" in info.get("units", []):
        s.structure("bastion", (0, 4.5), scale=3.0)
    if info.get("order"):
        order_set(s, info["order"], (-2.2, 0.7, -1.4), (66, -22, 6), (-5.0, 2.6, 8), 1.4, 1.4, 200)
    s.cam((0, 0.8, 0), 4.6 + 0.6 * len(units[:3]), az=float(rng.uniform(-35, 35)), el=float(rng.uniform(-4, 16)))
    s.stars(160).ridges(2, 0.12)
