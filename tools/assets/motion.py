"""Общие анимации отрядов. Вызываются после `Model.fit`, в единицах готовой модели.

`standard(model)` собирает всю модель под один узел (`Rig` у наземных, `Hull` у кораблей)
и добавляет к нему дорожки: `idle` (зацикленная, 4 с: дыхание и покачивание либо парение),
`attack` (0,8 с: выпад или отдача), `rout` (0,8 с: отшатнуться и осесть), `death` (1,2 с:
упасть либо завалиться и уйти вниз). Узлы подвижных частей, объявленные в самой модели
(фонарь, зеркала, крылья), остаются детьми общего узла и качаются своими дорожками тех же
анимаций; их период должен делить 4 с, чтобы петля сходилась."""

import math

IDLE = 4.0


def wave(period, amplitude, steps=8, phase=0.0, length=IDLE):
    """Ключи синусоиды по одной оси: список (время, значение)."""
    count = int(round(length / period * steps))
    return [(length * i / count, amplitude * math.sin(2 * math.pi * (i / steps) + phase)) for i in range(count + 1)]


def sway(model, node, axis, degrees, period=IDLE, phase=0.0, animation="idle"):
    """Покачивание узла вокруг оси (0 — X, 1 — Y, 2 — Z)."""
    keys = []
    for t, v in wave(period, degrees, phase=phase):
        rot = [0.0, 0.0, 0.0]
        rot[axis] = v
        keys.append((t, tuple(rot)))
    model.animate(animation, node, "rotation", keys)


def bob(model, node, amount, period=IDLE, phase=0.0, axis=1, animation="idle"):
    """Плавное смещение узла вдоль оси туда-обратно (единицы чертежа до `fit`)."""
    keys = []
    for t, v in wave(period, amount, phase=phase):
        move = [0.0, 0.0, 0.0]
        move[axis] = v
        keys.append((t, tuple(move)))
    model.animate(animation, node, "translation", keys)


def spin(model, node, axis=1, period=IDLE, turns=1, animation="idle"):
    """Ровное вращение узла: за `period` целое число оборотов."""
    steps = 8 * abs(turns) * int(round(IDLE / period))
    keys = []
    for i in range(steps + 1):
        rot = [0.0, 0.0, 0.0]
        rot[axis] = 360.0 * turns * (IDLE / period) * i / steps
        keys.append((IDLE * i / steps, tuple(rot)))
    model.animate(animation, node, "rotation", keys)


def pulse(model, node, amount, period=2.0, animation="idle"):
    """Пульс масштаба узла (свет, раструб)."""
    model.animate(animation, node, "scale", [(t, 1.0 + amount * 0.5 + v * 0.5) for t, v in wave(period, amount)])


def standard(model):
    low, high = model.bounds()
    height = float(high[1] - low[1])
    length = float(high[2] - low[2])
    if model.hover:
        node = "Hull"
        model.wrap(node, (0.0, float(low[1] + high[1]) / 2, 0.0))
        bob(model, node, length * 0.014)
        model.animate("idle", node, "rotation", [(IDLE * i / 16, (0.8 * math.sin(2 * math.pi * i / 16), 0.0, 1.6 * math.cos(2 * math.pi * i / 16))) for i in range(17)])
        # Отдача: корма проседает, нос вскидывается и возвращается.
        model.animate("attack", node, "translation", [(0, (0, 0, 0)), (0.12, (0, 0, length * 0.05)), (0.45, (0, 0, length * 0.015)), (0.8, (0, 0, 0))])
        model.animate("attack", node, "rotation", [(0, (0, 0, 0)), (0.12, (4, 0, 0)), (0.45, (1, 0, 0)), (0.8, (0, 0, 0))])
        model.animate("rout", node, "rotation", [(0, (0, 0, 0)), (0.3, (-6, 0, 10)), (0.8, (-3, 0, 14))])
        model.animate("rout", node, "translation", [(0, (0, 0, 0)), (0.8, (0, -length * 0.03, length * 0.05))])
        model.animate("death", node, "rotation", [(0, (0, 0, 0)), (0.4, (-10, 5, 30)), (1.2, (-35, 15, 100))])
        model.animate("death", node, "translation", [(0, (0, 0, 0)), (0.4, (0, -length * 0.02, 0)), (1.2, (0, -length * 0.3, length * 0.1))])
        model.animate("death", node, "scale", [(0, 1.0), (0.8, 1.0), (1.2, 0.6)])
    else:
        node = "Rig"
        model.wrap(node, (0.0, float(low[1]), 0.0))
        tall = height > length * 1.2
        a, b = (1.0, 0.7) if tall else (0.4, 0.3)
        model.animate("idle", node, "rotation", [(IDLE * i / 16, (b * math.sin(4 * math.pi * i / 16), 0.0, a * math.sin(2 * math.pi * i / 16))) for i in range(17)])
        model.animate("idle", node, "scale", [(t, (1.0, 1.0 + 0.006 + v, 1.0)) for t, v in wave(2.0, 0.006)])
        # Выпад вперёд (нос в −Z) с наклоном и возврат.
        reach = min(height, length) * 0.12
        if getattr(model, "floating", False):
            # Парящая фигура: медленно ходит вверх-вниз.
            bob(model, node, height * 0.02)
        model.animate("attack", node, "translation", [(0, (0, 0, 0)), (0.15, (0, 0, reach * 0.3)), (0.32, (0, 0, -reach)), (0.5, (0, 0, -reach * 0.6)), (0.8, (0, 0, 0))])
        model.animate("attack", node, "rotation", [(0, (0, 0, 0)), (0.15, (5, 0, 0)), (0.32, (-9, 0, 0)), (0.5, (-5, 0, 0)), (0.8, (0, 0, 0))])
        model.animate("rout", node, "rotation", [(0, (0, 0, 0)), (0.25, (10, 0, -3)), (0.8, (14, 0, -5))])
        model.animate("rout", node, "scale", [(0, 1.0), (0.8, (1.0, 0.93, 1.0))])
        model.animate("death", node, "rotation", [(0, (0, 0, 0)), (0.3, (12, 0, -6)), (0.9, (78, 0, -14)), (1.2, (84, 0, -14))])
        model.animate("death", node, "translation", [(0, (0, 0, 0)), (0.9, (0, height * 0.03, 0)), (1.2, (0, height * 0.02, 0))])
    return model
