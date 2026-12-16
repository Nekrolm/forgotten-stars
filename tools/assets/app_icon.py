"""Значок приложения: `game/icon.png` (256×256) и `game/icon.ico` для Windows.

Знак нейтральный, ни одной фракции не принадлежит: четырёхлучевая звезда над изломанной
линией Разлома в тёмном круге с тонким ободом. Рисуется кодом (маски многоугольников
с избыточной выборкой), без чужих файлов и шрифтов. PNG и ICO пишутся вручную
(`zlib` и `struct`), поэтому кроме numpy ничего не нужно.

Запуск: `python3 tools/assets/app_icon.py`."""

import os
import struct
import zlib

import numpy as np

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), "..", ".."))
SIZES = [16, 32, 48, 64, 128, 256]
SUPER = 4

BACK = np.array([0.07, 0.08, 0.16])
BACK_EDGE = np.array([0.13, 0.16, 0.30])
RIM = np.array([0.55, 0.62, 0.78])
STAR = np.array([0.98, 0.90, 0.66])
RIFT = np.array([0.42, 0.78, 0.92])


def polygon_mask(xs, ys, poly):
    """Точки внутри многоугольника (чётно-нечётное правило)."""
    inside = np.zeros(xs.shape, dtype=bool)
    n = len(poly)
    for i in range(n):
        x1, y1 = poly[i]
        x2, y2 = poly[(i + 1) % n]
        cond = (y1 > ys) != (y2 > ys)
        with np.errstate(divide="ignore", invalid="ignore"):
            cross = (x2 - x1) * (ys - y1) / (y2 - y1) + x1
        inside ^= cond & (xs < cross)
    return inside


def star(cx, cy, outer, inner, points=4, turn=0.0):
    poly = []
    for i in range(points * 2):
        r = outer if i % 2 == 0 else inner
        a = turn + np.pi * i / points
        poly.append((cx + r * np.sin(a), cy - r * np.cos(a)))
    return poly


def thick_polyline(points, width):
    """Ломаная толщиной `width` как набор четырёхугольников."""
    quads = []
    for (x1, y1), (x2, y2) in zip(points, points[1:]):
        dx, dy = x2 - x1, y2 - y1
        length = max(np.hypot(dx, dy), 1e-6)
        nx, ny = -dy / length * width / 2, dx / length * width / 2
        quads.append([(x1 + nx, y1 + ny), (x2 + nx, y2 + ny), (x2 - nx, y2 - ny), (x1 - nx, y1 - ny)])
    return quads


def render(size):
    n = size * SUPER
    coords = (np.arange(n) + 0.5) / n
    xs, ys = np.meshgrid(coords, coords)
    r = np.hypot(xs - 0.5, ys - 0.5)
    rgb = np.zeros((n, n, 3))
    alpha = np.zeros((n, n))
    disc = r <= 0.48
    t = np.clip(r / 0.48, 0, 1)[..., None]
    rgb[disc] = (BACK * (1 - t) + BACK_EDGE * t)[disc]
    alpha[disc] = 1.0
    rim = (r <= 0.48) & (r >= 0.445)
    rgb[rim] = RIM
    # Линия Разлома: излом поперёк круга ниже центра.
    rift_points = [(0.12, 0.70), (0.32, 0.62), (0.44, 0.71), (0.58, 0.60), (0.70, 0.67), (0.88, 0.58)]
    for quad in thick_polyline(rift_points, 0.035):
        mask = polygon_mask(xs, ys, quad) & disc
        rgb[mask] = RIFT
    # Звезда: четыре длинных луча и четыре коротких.
    small = polygon_mask(xs, ys, star(0.5, 0.42, 0.17, 0.05, turn=np.pi / 4))
    rgb[small & disc] = STAR * 0.8
    big = polygon_mask(xs, ys, star(0.5, 0.42, 0.30, 0.065))
    rgb[big & disc] = STAR
    # Уменьшение с усреднением: гладкие края.
    rgba = np.concatenate([rgb * alpha[..., None], alpha[..., None]], axis=2)
    rgba = rgba.reshape(size, SUPER, size, SUPER, 4).mean(axis=(1, 3))
    out = np.zeros_like(rgba)
    a = rgba[..., 3:4]
    out[..., :3] = np.where(a > 0, rgba[..., :3] / np.maximum(a, 1e-6), 0)
    out[..., 3:4] = a
    return (np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8)


def png_bytes(pixels):
    height, width, _ = pixels.shape
    raw = b"".join(b"\x00" + pixels[y].tobytes() for y in range(height))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def ico_bytes(images):
    """ICO с картинками PNG внутри (так умеют Windows Vista и новее)."""
    header = struct.pack("<HHH", 0, 1, len(images))
    entries = b""
    data = b""
    offset = 6 + 16 * len(images)
    for size, png in images:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset)
        data += png
        offset += len(png)
    return header + entries + data


def main():
    images = [(size, png_bytes(render(size))) for size in SIZES]
    with open(os.path.join(ROOT, "game", "icon.png"), "wb") as handle:
        handle.write(dict(images)[256])
    with open(os.path.join(ROOT, "game", "icon.ico"), "wb") as handle:
        handle.write(ico_bytes(images))
    print("game/icon.png, game/icon.ico:", ", ".join(str(size) for size, _ in images))


if __name__ == "__main__":
    main()
