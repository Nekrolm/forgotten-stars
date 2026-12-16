"""Плоские знаки: приказы, жетоны ресурсов, грани кубика, постройки. Один и тот же рисунок
идёт и на объёмные жетоны (`tabletop.py`), и в значки интерфейса (`icons.py`).

Знак — список многоугольников в квадрате −0,5…0,5, ось Y вверх. Все знаки свои: простые
силуэты и геометрические фигуры без чужой символики (см. docs/ip-guidelines.md)."""

import math


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def circle(r, cx=0.0, cy=0.0, seg=28, ry=None):
    ry = r if ry is None else ry
    return [(cx + r * math.cos(2 * math.pi * i / seg), cy + ry * math.sin(2 * math.pi * i / seg)) for i in range(seg)]


def arc_band(r_in, r_out, a0, a1, cx=0.0, cy=0.0, seg=16):
    """Дуга кольца между углами a0 и a1 (градусы)."""
    outer = [(cx + r_out * math.cos(math.radians(a0 + (a1 - a0) * i / seg)), cy + r_out * math.sin(math.radians(a0 + (a1 - a0) * i / seg))) for i in range(seg + 1)]
    inner = [(cx + r_in * math.cos(math.radians(a0 + (a1 - a0) * i / seg)), cy + r_in * math.sin(math.radians(a0 + (a1 - a0) * i / seg))) for i in range(seg, -1, -1)]
    return outer + inner


def move(poly, dx=0.0, dy=0.0, scale=1.0, angle=0.0):
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    sx, sy = (scale, scale) if not isinstance(scale, tuple) else scale
    return [((x * sx) * c - (y * sy) * s + dx, (x * sx) * s + (y * sy) * c + dy) for x, y in poly]


def star(points, r_out, r_in, phase=90.0):
    result = []
    for i in range(points * 2):
        r = r_out if i % 2 == 0 else r_in
        a = math.radians(phase + 180.0 * i / points)
        result.append((r * math.cos(a), r * math.sin(a)))
    return result


def chevron(width, height, thickness):
    w = width / 2
    return [(-w, -height / 2), (0, height / 2), (w, -height / 2), (w, -height / 2 - thickness), (0, height / 2 - thickness), (-w, -height / 2 - thickness)]


# --- Приказы -----------------------------------------------------------------------------

def order_advance():
    """Наступление: два шеврона вперёд."""
    return [move(chevron(0.7, 0.3, 0.2), dy=0.26), move(chevron(0.7, 0.3, 0.2), dy=-0.12)]


def order_deploy():
    """Развёртывание: клин опускается на площадку с бортами."""
    return [[(-0.26, 0.42), (0.26, 0.42), (0.0, -0.06)],
            [(-0.42, 0.02), (-0.28, 0.02), (-0.28, -0.26), (0.28, -0.26), (0.28, 0.02), (0.42, 0.02), (0.42, -0.42), (-0.42, -0.42)]]


def order_dominate():
    """Господство: венец из трёх зубцов над миром."""
    return [[(-0.42, -0.08), (-0.42, 0.4), (-0.2, 0.14), (0.0, 0.44), (0.2, 0.14), (0.42, 0.4), (0.42, -0.08)],
            rect(-0.42, -0.26, 0.42, -0.15),
            circle(0.09, 0.0, -0.38, 14)]


def order_strategize():
    """Стратегия: четырёхлучевая звезда с четырьмя точками между лучами."""
    dots = [circle(0.075, 0.3 * sx, 0.3 * sy, 12) for sx in (-1, 1) for sy in (-1, 1)]
    return [star(4, 0.46, 0.13)] + dots


# --- Жетоны ресурсов ---------------------------------------------------------------------

def asset_forge():
    """Кузня: наковальня с рогом."""
    return [[(-0.44, 0.3), (0.3, 0.3), (0.46, 0.18), (0.3, 0.06), (0.12, 0.06), (0.1, -0.14), (0.3, -0.24), (0.3, -0.4),
             (-0.3, -0.4), (-0.3, -0.24), (-0.1, -0.14), (-0.12, 0.06), (-0.44, 0.06)]]


def asset_cache():
    """Тайник: ящик с крышкой и ремнём."""
    return [rect(-0.4, 0.14, 0.4, 0.36), rect(-0.4, -0.38, -0.1, 0.06), rect(0.1, -0.38, 0.4, 0.06),
            [(-0.04, 0.06), (0.04, 0.06), (0.04, -0.38), (-0.04, -0.38)]]


def asset_reinforcement():
    """Подкрепление: крест в разомкнутом кольце."""
    cross = [(-0.09, 0.26), (0.09, 0.26), (0.09, 0.09), (0.26, 0.09), (0.26, -0.09), (0.09, -0.09), (0.09, -0.26),
             (-0.09, -0.26), (-0.09, -0.09), (-0.26, -0.09), (-0.26, 0.09), (-0.09, 0.09)]
    return [cross] + [arc_band(0.36, 0.46, a + 8, a + 82, seg=8) for a in (0, 90, 180, 270)]


def asset_any():
    """На выбор: три малых ромба вокруг точки."""
    gem = [(0, 0.17), (0.12, 0), (0, -0.17), (-0.12, 0)]
    return [move(gem, 0.34 * math.cos(math.radians(a)), 0.34 * math.sin(math.radians(a)) - 0.04, angle=a - 90) for a in (90, 210, 330)] + [circle(0.09, 0, -0.04, 12)]


def capacity():
    """Вместимость: площадка под фигуру — уголки рамки и опора."""
    corners = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            corners.append([(sx * 0.44, sy * 0.44), (sx * 0.14, sy * 0.44), (sx * 0.14, sy * 0.32), (sx * 0.32, sy * 0.32), (sx * 0.32, sy * 0.14), (sx * 0.44, sy * 0.14)])
    return corners + [rect(-0.14, -0.14, 0.14, 0.14)]


def materiel():
    """Снабжение: стопка из трёх слитков."""
    bar = [(-0.2, -0.09), (0.2, -0.09), (0.15, 0.09), (-0.15, 0.09)]
    return [move(bar, -0.22, -0.28), move(bar, 0.22, -0.28), move(bar, 0, -0.04), move(star(4, 0.17, 0.06), 0, 0.3)]


def command():
    """Командование: три шеврона-ступени, как нашивка звания (тот же знак, что у `Glyph`)."""
    return [move(chevron(0.8, 0.24, 0.12), dy=0.3 - 0.26 * i) for i in range(3)]


def objective():
    """Цель: клин вершиной вниз с вырезанным уголком сверху."""
    return [[(-0.44, 0.36), (-0.14, 0.36), (0.0, 0.14), (0.14, 0.36), (0.44, 0.36), (0.0, -0.44)]]


# --- Грани кубика: меч, щит, птица --------------------------------------------------------
# Рисунки свои, без чужой геральдики. Клиентская заглушка `FaceIcon` должна рисовать эти же
# многоугольники (квадрат −0,5…0,5, ось Y вверх).

def mirrored(half):
    """Замкнуть симметричный контур: `half` — правая половина сверху вниз (x ≥ 0), точки на
    оси (x = 0) не удваиваются."""
    left = [(-x, y) for x, y in reversed(half) if x > 1e-9]
    return list(half) + left


def rounded(poly, passes=1):
    """Сгладить замкнутый контур срезанием углов (Чайкин)."""
    for _ in range(passes):
        result = []
        for i, (x0, y0) in enumerate(poly):
            x1, y1 = poly[(i + 1) % len(poly)]
            result.append((0.75 * x0 + 0.25 * x1, 0.75 * y0 + 0.25 * y1))
            result.append((0.25 * x0 + 0.75 * x1, 0.25 * y0 + 0.75 * y1))
        poly = result
    return poly


def face_offence():
    """Атака: прямой меч остриём вверх — длинный сужающийся клинок, крестовина с загнутыми
    к клинку концами, рукоять, круглое навершие."""
    blade = [(0.0, 0.49), (0.075, 0.37), (0.1, -0.1), (0.2, -0.1), (0.29, -0.04), (0.31, -0.13), (0.22, -0.21),
             (0.05, -0.21), (0.05, -0.33)]
    pommel = [(0.1 * math.sin(math.radians(a)), -0.4 + 0.09 * math.cos(math.radians(a))) for a in (50, 90, 125, 155, 180)]
    return [mirrored(blade + pommel)]


def face_defence():
    """Защита: треугольный щит с прямым верхом, разделённый шевроном на главу и поле."""
    chief = mirrored([(0.0, 0.43), (0.38, 0.43), (0.38, 0.17), (0.0, -0.07)])
    field = mirrored([(0.0, -0.2), (0.38, 0.04), (0.365, -0.07), (0.31, -0.2), (0.21, -0.33), (0.1, -0.42), (0.0, -0.48)])
    return [chief, field]


def face_morale():
    """Боевой дух: парящая птица, вид снизу — голова вперёд (вверх), оба крыла раскинуты в
    стороны, три ступени маховых перьев, хвост веером. Одна голова, круглые мягкие крылья."""
    half = [(0.0, 0.36), (0.045, 0.29), (0.055, 0.2), (0.11, 0.15), (0.24, 0.22), (0.37, 0.21), (0.46, 0.14),
            (0.5, 0.03), (0.44, 0.04), (0.455, -0.08), (0.385, -0.02), (0.385, -0.14), (0.32, -0.05), (0.22, -0.03),
            (0.12, -0.04), (0.085, -0.15), (0.075, -0.24), (0.17, -0.43), (0.06, -0.4), (0.0, -0.44)]
    return [rounded(mirrored(half))]


# --- Постройки ---------------------------------------------------------------------------

def structure_bastion():
    """Бастион: башня с зубцами, расширенным основанием и воротами."""
    return [[(-0.44, -0.44), (-0.3, -0.2), (-0.3, 0.18), (-0.4, 0.18), (-0.4, 0.44), (-0.22, 0.44), (-0.22, 0.3), (-0.09, 0.3),
             (-0.09, 0.44), (0.09, 0.44), (0.09, 0.3), (0.22, 0.3), (0.22, 0.44), (0.4, 0.44), (0.4, 0.18), (0.3, 0.18),
             (0.3, -0.2), (0.44, -0.44), (0.1, -0.44), (0.1, -0.2), (0.0, -0.08), (-0.1, -0.2), (-0.1, -0.44)]]


def structure_city():
    """Город: три башни разной высоты, средняя со шпилем."""
    return [rect(-0.44, -0.44, -0.2, 0.06), [(-0.14, -0.44), (-0.14, 0.2), (0.0, 0.46), (0.14, 0.2), (0.14, -0.44)],
            rect(0.2, -0.44, 0.44, -0.1), [(0.2, -0.04), (0.44, -0.04), (0.32, 0.16)]]


def structure_factory():
    """Фабрика: цех с пилообразной крышей и трубой с дымом."""
    return [[(-0.44, -0.44), (-0.44, 0.06), (-0.16, -0.14), (-0.16, 0.06), (0.12, -0.14), (0.12, -0.44)],
            rect(0.2, -0.44, 0.42, 0.2), circle(0.1, 0.24, 0.36, 12)]


ORDERS = {"advance": order_advance, "deploy": order_deploy, "dominate": order_dominate, "strategize": order_strategize}
ASSETS = {"forge": asset_forge, "cache": asset_cache, "reinforcement": asset_reinforcement}
RESOURCES = {"forge": asset_forge, "cache": asset_cache, "reinforcement": asset_reinforcement, "any": asset_any,
             "capacity": capacity, "materiel": materiel, "objective": objective, "command": command}
FACES = {"offence": face_offence, "defence": face_defence, "morale": face_morale}
STRUCTURES = {"bastion": structure_bastion, "city": structure_city, "factory": structure_factory}
