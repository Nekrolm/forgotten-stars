"""Скелет двуногой фигуры: точки суставов для пехоты и шагоходов. Чертёж в метрах
(рост около 1,8), нос в −Z; готовая модель приводится к размеру карты через `Model.fit`."""

import numpy as np

from kit import ik, sheet


def fin(poly_zy, thickness, taper=1.0):
    """Пластина в продольной плоскости: многоугольник задан в координатах (z, y)."""
    from kit import prism, xf
    return xf(prism(poly_zy, thickness, taper), rot=(0, -90, 0))


def biped(h=1.8, shoulder=0.24, hip=0.11, stance=0.15, stride=0.12, lean=0.0, hands=None, crouch=0.0):
    """Суставы фигуры ростом h. `hands` — положения кистей (левая, правая) или None."""
    j = {}
    hip_y = h * (0.52 - crouch)
    drop = h * crouch
    j["pelvis"] = np.array([0.0, hip_y, 0.0])
    j["chest"] = np.array([0.0, h * 0.72 - drop, -lean])
    j["neck"] = np.array([0.0, h * 0.84 - drop, -lean * 1.3])
    j["head"] = np.array([0.0, h * 0.92 - drop, -lean * 1.5])
    for side, sign in (("l", -1.0), ("r", 1.0)):
        foot = np.array([sign * stance, 0.0, -sign * stride])
        ankle = foot + np.array([0.0, h * 0.045, 0.0])
        hip_point = np.array([sign * hip, hip_y, 0.0])
        j["foot_" + side], j["ankle_" + side], j["hip_" + side] = foot, ankle, hip_point
        j["knee_" + side] = ik(hip_point, ankle, h * 0.255, h * 0.255, (sign * 0.15, 0.0, -1.0))
        shoulder_point = np.array([sign * shoulder, h * 0.8 - drop, -lean * 1.2])
        j["shoulder_" + side] = shoulder_point
        if hands is not None:
            hand = np.asarray(hands[0 if sign < 0 else 1], dtype=float)
        else:
            hand = shoulder_point + np.array([sign * 0.08, -h * 0.33, -0.05])
        j["hand_" + side] = hand
        j["elbow_" + side] = ik(shoulder_point, hand, h * 0.17, h * 0.17, (sign * 1.0, -0.6, 0.8))
    return j


def cloak(top_y, hem_y, r_top, r_hem, a0=20.0, a1=160.0, cols=13, rows=5, folds=3.0, depth=0.04, thickness=0.025,
          sz=0.85, sweep=0.0, centre=(0.0, 0.0), ragged=0.0):
    """Плащ или юбка: лист по дуге вокруг оси Y от угла a0 до a1 (90° — за спиной, +Z), от
    `top_y` до подола `hem_y`. `folds` — число складок, `depth` — их глубина у подола,
    `sweep` — отлёт подола назад, `ragged` — зубцы по подолу (доля высоты)."""
    grid = np.zeros((rows, cols, 3))
    for i in range(rows):
        t = i / (rows - 1)
        radius = r_top + (r_hem - r_top) * t ** 0.8
        for k in range(cols):
            s = k / (cols - 1)
            a = np.radians(a0 + (a1 - a0) * s)
            wave = np.cos(folds * 2 * np.pi * s)
            rr = radius + depth * t * wave
            y = top_y + (hem_y - top_y) * t
            if i == rows - 1 and ragged:
                y += (top_y - hem_y) * ragged * (0.5 + 0.5 * wave)
            grid[i, k] = (centre[0] + rr * np.cos(a), y, centre[1] + rr * np.sin(a) * sz + sweep * t * t)
    return sheet(grid, thickness)
