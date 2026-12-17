"""Программный рендер для картинок карт: только numpy, без Godot и видеокарты.

Сцена — треугольники с материалами. Сначала растеризуются буферы (глубина, номер
треугольника, барицентрические веса), затем весь кадр освещается разом: ключевой свет с
тенью по карте теней, заполняющий свет, контровой блик, небо и земля как рассеянный свет,
блик по шероховатости, свечение. Полупрозрачные материалы идут вторым проходом. Картинка
детерминирована: те же входные данные дают тот же файл байт в байт.

Здесь же запись и чтение PNG (zlib из стандартной библиотеки) и плоские помощники для
эффектов: светящиеся отрезки, пятна, кольца, заливка многоугольников, шум."""

import struct
import zlib

import numpy as np

# ---------------------------------------------------------------------------------------
# PNG


def write_png(path: str, image: np.ndarray):
    """Записать картинку uint8 (H×W×3 или H×W×4). Строки фильтруются без фильтра, разностью
    слева или сверху — что короче; такие файлы читает и `read_png` без построчного цикла."""
    h, w, channels = image.shape
    raw = image.astype(np.int16)
    left = raw.copy()
    left[:, 1:] -= raw[:, :-1]
    up = raw.copy()
    up[1:] -= raw[:-1]
    options = [raw, left, up]
    costs = np.stack([np.abs(((o + 128) % 256) - 128).reshape(h, -1).sum(axis=1) for o in options])
    choice = np.argmin(costs, axis=0)
    rows = np.empty((h, 1 + w * channels), dtype=np.uint8)
    rows[:, 0] = choice
    for kind, option in enumerate(options):
        picked = choice == kind
        rows[picked, 1:] = (option[picked] % 256).astype(np.uint8).reshape(-1, w * channels)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", w, h, 8, 2 if channels == 3 else 6, 0, 0, 0)
    with open(path, "wb") as handle:
        handle.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows.tobytes(), 9))
                     + chunk(b"IEND", b""))


def read_png(path: str) -> np.ndarray:
    """Прочитать PNG, записанный `write_png` (8 бит, RGB или RGBA, фильтры 0–2)."""
    data = open(path, "rb").read()
    at, parts, size = 8, [], None
    while at < len(data):
        length, tag = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + length]
        if tag == b"IHDR":
            w, h, _, kind = struct.unpack(">IIBB", body[:10])
            size = (h, w, 3 if kind == 2 else 4)
        elif tag == b"IDAT":
            parts.append(body)
        at += 12 + length
    h, w, channels = size
    rows = np.frombuffer(zlib.decompress(b"".join(parts)), dtype=np.uint8).reshape(h, 1 + w * channels)
    out = np.zeros((h, w, channels), dtype=np.uint8)
    for y in range(h):
        line = rows[y, 1:].reshape(w, channels)
        if rows[y, 0] == 1:
            line = np.cumsum(line, axis=0, dtype=np.uint32).astype(np.uint8)
        elif rows[y, 0] == 2:
            line = line + (out[y - 1] if y else 0)
        elif rows[y, 0] != 0:
            raise ValueError(f"{path}: фильтр {rows[y, 0]} не поддержан")
        out[y] = line
    return out


# ---------------------------------------------------------------------------------------
# Векторы


def normalize(v):
    v = np.asarray(v, dtype=np.float64)
    return v / max(float(np.linalg.norm(v)), 1e-12)


def srgb_to_linear(color):
    return np.asarray(color, dtype=np.float64) ** 2.2


class Camera:
    """Перспективная камера: точка, цель, вертикальный угол обзора, крен в градусах."""

    def __init__(self, eye, target, fov=40.0, roll=0.0, near=0.05):
        self.eye = np.asarray(eye, dtype=np.float64)
        self.target = np.asarray(target, dtype=np.float64)
        forward = normalize(self.target - self.eye)
        right = normalize(np.cross(forward, (0.0, 1.0, 0.0)))
        up = np.cross(right, forward)
        angle = np.radians(roll)
        self.right = right * np.cos(angle) + up * np.sin(angle)
        self.up = up * np.cos(angle) - right * np.sin(angle)
        self.forward = forward
        self.focal = 1.0 / np.tan(np.radians(fov) / 2)
        self.near = near

    def project(self, points, width, height):
        """Точки мира → (x, y в точках экрана, глубина вдоль взгляда)."""
        rel = np.asarray(points, dtype=np.float64) - self.eye
        depth = rel @ self.forward
        safe = np.maximum(depth, 1e-6)
        x = (rel @ self.right) * self.focal / safe
        y = (rel @ self.up) * self.focal / safe
        return np.stack([(x * height / width * 0.5 + 0.5) * width, (0.5 - y * 0.5) * height, depth], axis=-1)


# ---------------------------------------------------------------------------------------
# Растеризация


def rasterize(screen: np.ndarray, value: np.ndarray, width: int, height: int, start=None):
    """Закрасить треугольники в буферы. `screen` — (N, 3, 2) в точках, `value` — (N, 3):
    величина для проверки глубины, ближе — больше (у перспективы это 1/глубина). `start` —
    готовый буфер глубины, с которым сверяются, не записывая в него (второй проход).
    Возвращает (глубина, номер треугольника или −1, вес первой вершины, вес второй)."""
    zbuf = np.full((height, width), -np.inf) if start is None else start.copy()
    ids = np.full((height, width), -1, dtype=np.int32)
    ubuf = np.zeros((height, width))
    vbuf = np.zeros((height, width))
    a, b, c = screen[:, 0], screen[:, 1], screen[:, 2]
    area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    low = np.floor(screen.min(axis=1)).astype(np.int64)
    high = np.ceil(screen.max(axis=1)).astype(np.int64)
    x0 = np.clip(low[:, 0], 0, width)
    x1 = np.clip(high[:, 0] + 1, 0, width)
    y0 = np.clip(low[:, 1], 0, height)
    y1 = np.clip(high[:, 1] + 1, 0, height)
    keep = (np.abs(area) > 1e-9) & (x1 > x0) & (y1 > y0)
    inv = 1.0 / np.where(keep, area, 1.0)
    # Вес вершины a: площадь (p, b, c) / площадь; вес b: площадь (a, p, c) / площадь.
    ua = (b[:, 1] - c[:, 1]) * inv
    ub = (c[:, 0] - b[:, 0]) * inv
    uc = (b[:, 0] * c[:, 1] - c[:, 0] * b[:, 1]) * inv
    va = (c[:, 1] - a[:, 1]) * inv
    vb = (a[:, 0] - c[:, 0]) * inv
    vc = (c[:, 0] * a[:, 1] - a[:, 0] * c[:, 1]) * inv
    xs = np.arange(width) + 0.5
    ys = (np.arange(height) + 0.5)[:, None]
    for i in np.nonzero(keep)[0]:
        sx = slice(x0[i], x1[i])
        sy = slice(y0[i], y1[i])
        px, py = xs[sx], ys[sy]
        u = ua[i] * px + ub[i] * py + uc[i]
        v = va[i] * px + vb[i] * py + vc[i]
        w = 1.0 - u - v
        z = u * value[i, 0] + v * value[i, 1] + w * value[i, 2]
        zb = zbuf[sy, sx]
        hit = (u >= 0) & (v >= 0) & (w >= 0) & (z > zb)
        if not hit.any():
            continue
        zb[hit] = z[hit]
        ids[sy, sx][hit] = i
        ubuf[sy, sx][hit] = u[hit]
        vbuf[sy, sx][hit] = v[hit]
    return zbuf, ids, ubuf, vbuf


class Scene:
    """Треугольники сцены с материалами."""

    def __init__(self):
        self.tris: list[np.ndarray] = []
        self.normals: list[np.ndarray] = []
        self.material_of: list[np.ndarray] = []
        self.shades: list[np.ndarray] = []
        self.materials: list[dict] = []
        self._index: dict = {}

    def material(self, color, metallic=0.0, roughness=0.6, emissive=(0.0, 0.0, 0.0), alpha=1.0, shadow=True,
                 rim=0.0) -> int:
        """Материал: цвета линейные. `shadow` — отбрасывает ли тень; `rim` — добавка
        непрозрачности на скользящих углах (купола, стекло)."""
        key = (tuple(np.round(color, 5)), metallic, roughness, tuple(np.round(emissive, 5)), alpha, shadow, rim)
        if key not in self._index:
            self._index[key] = len(self.materials)
            self.materials.append({"color": np.asarray(color, dtype=np.float64), "metallic": metallic,
                                   "roughness": roughness, "emissive": np.asarray(emissive, dtype=np.float64),
                                   "alpha": alpha, "shadow": shadow, "rim": rim})
        return self._index[key]

    def add(self, tris: np.ndarray, normals: np.ndarray, material: int, shade: np.ndarray | None = None):
        """`shade` — запечённое затенение вершин (N, 3), множитель отражённого света."""
        if len(tris):
            self.tris.append(np.asarray(tris, dtype=np.float64))
            self.normals.append(np.asarray(normals, dtype=np.float64))
            self.material_of.append(np.full(len(tris), material, dtype=np.int32))
            self.shades.append(np.ones((len(tris), 3)) if shade is None else np.asarray(shade, dtype=np.float64))

    def arrays(self):
        if not self.tris:
            return np.zeros((0, 3, 3)), np.zeros((0, 3, 3)), np.zeros(0, dtype=np.int32), np.zeros((0, 3))
        return (np.concatenate(self.tris), np.concatenate(self.normals), np.concatenate(self.material_of),
                np.concatenate(self.shades))


class Light:
    """Свет сцены. Направления — на источник; цвета линейные."""

    def __init__(self, key_dir=(0.5, 0.8, -0.4), key=(1.0, 0.96, 0.9), fill_dir=(-0.6, 0.2, 0.5), fill=(0.2, 0.25, 0.4),
                 sky=(0.25, 0.3, 0.45), ground=(0.08, 0.07, 0.06), rim=(0.6, 0.7, 1.0), fog=(0.1, 0.12, 0.2),
                 fog_density=0.03, shadow=0.75):
        self.key_dir = normalize(key_dir)
        self.key = np.asarray(key, dtype=np.float64)
        self.fill_dir = normalize(fill_dir)
        self.fill = np.asarray(fill, dtype=np.float64)
        self.sky = np.asarray(sky, dtype=np.float64)
        self.ground = np.asarray(ground, dtype=np.float64)
        self.rim = np.asarray(rim, dtype=np.float64)
        self.fog = np.asarray(fog, dtype=np.float64)
        self.fog_density = fog_density
        self.shadow = shadow


def _shadow_map(tris, casts, light: Light, size=640):
    """Карта теней: глубина от ключевого света в прямоугольной проекции."""
    chosen = tris[casts]
    if not len(chosen):
        return None
    forward = -light.key_dir
    right = normalize(np.cross(forward, (0.0, 1.0, 0.0) if abs(forward[1]) < 0.95 else (1.0, 0.0, 0.0)))
    up = np.cross(right, forward)
    flat = chosen.reshape(-1, 3)
    coords = np.stack([flat @ right, flat @ up, flat @ forward], axis=1)
    low, high = coords.min(axis=0), coords.max(axis=0)
    span = np.maximum(high[:2] - low[:2], 1e-6) * 1.02
    origin = (low[:2] + high[:2]) / 2 - span / 2
    screen = ((coords[:, :2] - origin) / span * size).reshape(-1, 3, 2)
    depth = -coords[:, 2].reshape(-1, 3)
    zbuf, _, _, _ = rasterize(screen, depth, size, size)
    return {"right": right, "up": up, "forward": forward, "origin": origin, "span": span, "size": size, "depth": zbuf}


def _shade(points, normals, view, material, light: Light, shadow_map, distance, shade=None):
    """Осветить точки: возвращает (цвет, свечение, непрозрачность)."""
    color, metallic, roughness = material["color"], material["metallic"], material["roughness"]
    n_dot_l = normals @ light.key_dir
    lit = np.ones(len(points))
    if shadow_map is not None:
        size = shadow_map["size"]
        sx = ((points @ shadow_map["right"]) - shadow_map["origin"][0]) / shadow_map["span"][0] * size
        sy = ((points @ shadow_map["up"]) - shadow_map["origin"][1]) / shadow_map["span"][1] * size
        depth = -(points @ shadow_map["forward"])
        inside = (sx >= 0) & (sx < size) & (sy >= 0) & (sy < size)
        total = np.zeros(len(points))
        for dx, dy in ((-0.6, -0.6), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6)):
            ix = np.clip((sx + dx).astype(np.int64), 0, size - 1)
            iy = np.clip((sy + dy).astype(np.int64), 0, size - 1)
            total += (shadow_map["depth"][iy, ix] > depth + 0.035).astype(np.float64)
        lit = np.where(inside, 1.0 - total / 4 * light.shadow, 1.0)
    diffuse = np.clip(n_dot_l, 0, 1) * lit
    half_sky = normals[:, 1] * 0.5 + 0.5
    ambient = light.ground + (light.sky - light.ground) * half_sky[:, None]
    fill = np.clip(normals @ light.fill_dir, 0, 1)
    base = color * (1.0 - 0.6 * metallic)
    out = base * (diffuse[:, None] * light.key + ambient + fill[:, None] * light.fill)
    # Блик: чем глаже материал, тем он уже и ярче; у металла блик цвета самого металла.
    half = view + light.key_dir
    half /= np.maximum(np.linalg.norm(half, axis=1, keepdims=True), 1e-9)
    shine = 4.0 + (1.0 - roughness) ** 2 * 180.0
    spec = np.clip(np.sum(normals * half, axis=1), 0, 1) ** shine * (0.15 + (1.0 - roughness) * 1.6) * lit
    spec_color = 0.08 + (color - 0.08) * metallic
    out += spec[:, None] * spec_color * light.key
    # Отражение неба у металла и стекла.
    n_dot_v = np.clip(np.sum(normals * view, axis=1), 0, 1)
    reflect_y = 2 * n_dot_v * normals[:, 1] - view[:, 1]
    env = light.ground + (light.sky - light.ground) * np.clip(reflect_y * 0.5 + 0.5, 0, 1)[:, None]
    out += env * spec_color * metallic * (1.2 - roughness) * 1.5
    # Контровой свет по краю силуэта, со стороны неба.
    fresnel = (1.0 - n_dot_v) ** 3
    out += (fresnel * np.clip(normals[:, 1] * 0.5 + 0.7, 0, 1))[:, None] * light.rim * 0.6
    if shade is not None:
        out *= shade[:, None]
    glow = np.broadcast_to(material["emissive"], out.shape).copy()
    alpha = np.clip(material["alpha"] + material["rim"] * (1.0 - n_dot_v) ** 2, 0, 1)
    # Дымка по расстоянию.
    haze = 1.0 - np.exp(-distance * light.fog_density)
    out = out * (1 - haze[:, None]) + light.fog * haze[:, None]
    glow *= (1 - haze[:, None] * 0.7)
    return out, glow, alpha


def render(scene: Scene, camera: Camera, light: Light, width: int, height: int):
    """Нарисовать сцену. Возвращает (цвет H×W×3, свечение H×W×3, покрытие H×W, глубина H×W;
    глубина — расстояние вдоль взгляда, бесконечность там, где пусто). Значения линейные."""
    tris, normals, material_of, shades = scene.arrays()
    color = np.zeros((height, width, 3))
    glow = np.zeros((height, width, 3))
    cover = np.zeros((height, width))
    depth = np.full((height, width), np.inf)
    if not len(tris):
        return color, glow, cover, depth
    projected = camera.project(tris.reshape(-1, 3), width, height).reshape(-1, 3, 3)
    front = (projected[:, :, 2] > camera.near).all(axis=1)
    opaque_material = np.array([m["alpha"] >= 1.0 and m["rim"] == 0.0 for m in scene.materials])
    casts_material = np.array([m["shadow"] for m in scene.materials])
    is_opaque = opaque_material[material_of]
    shadow_map = _shadow_map(tris, casts_material[material_of] & is_opaque, light)
    screen = projected[:, :, :2]
    inverse = 1.0 / np.maximum(projected[:, :, 2], 1e-6)
    # Замкнутые тела: задние грани непрозрачных материалов не рисуются.
    winding = (screen[:, 1, 0] - screen[:, 0, 0]) * (screen[:, 2, 1] - screen[:, 0, 1]) \
        - (screen[:, 1, 1] - screen[:, 0, 1]) * (screen[:, 2, 0] - screen[:, 0, 0])
    zbuf = None
    for opaque in (True, False):
        chosen = np.nonzero(front & (is_opaque == opaque) & ((winding < 0) | ~is_opaque))[0]
        if not len(chosen):
            if opaque:
                zbuf = np.full((height, width), -np.inf)
            continue
        z, ids, ubuf, vbuf = rasterize(screen[chosen], inverse[chosen], width, height, None if opaque else zbuf)
        if opaque:
            zbuf = z
        ys, xs = np.nonzero(ids >= 0)
        if not len(ys):
            continue
        tri = chosen[ids[ys, xs]]
        u, v = ubuf[ys, xs], vbuf[ys, xs]
        weights = np.stack([u, v, 1.0 - u - v], axis=1) * inverse[tri]
        weights /= weights.sum(axis=1, keepdims=True)
        points = np.einsum("nk,nkd->nd", weights, tris[tri])
        normal = np.einsum("nk,nkd->nd", weights, normals[tri])
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        shade = np.einsum("nk,nk->n", weights, shades[tri])
        view = camera.eye - points
        distance = np.linalg.norm(view, axis=1)
        view /= np.maximum(distance[:, None], 1e-9)
        if not opaque:
            # Полупрозрачное видно с обеих сторон.
            flip = np.sum(normal * view, axis=1) < 0
            normal[flip] = -normal[flip]
        materials = material_of[tri]
        shaded = np.zeros((len(ys), 3))
        emitted = np.zeros((len(ys), 3))
        alpha = np.ones(len(ys))
        for index in np.unique(materials):
            pick = materials == index
            shaded[pick], emitted[pick], alpha[pick] = _shade(points[pick], normal[pick], view[pick],
                                                              scene.materials[index], light, shadow_map, distance[pick],
                                                              shade[pick])
        if opaque:
            color[ys, xs] = shaded
            glow[ys, xs] = emitted
            cover[ys, xs] = 1.0
            depth[ys, xs] = 1.0 / z[ys, xs]
        else:
            a = alpha[:, None]
            color[ys, xs] = color[ys, xs] * (1 - a) + shaded * a
            glow[ys, xs] = glow[ys, xs] * (1 - a * 0.5) + emitted * a
            cover[ys, xs] = np.maximum(cover[ys, xs], alpha)
    return color, glow, cover, depth


# ---------------------------------------------------------------------------------------
# Плоские помощники


def downsample(image: np.ndarray, factor: int) -> np.ndarray:
    h, w = image.shape[0] // factor, image.shape[1] // factor
    shape = (h, factor, w, factor) + image.shape[2:]
    return image[:h * factor, :w * factor].reshape(shape).mean(axis=(1, 3))


def blur(image: np.ndarray, radius: int, passes=3) -> np.ndarray:
    """Размытие: несколько проходов усреднения окном (близко к гауссову)."""
    if radius < 1:
        return image
    out = image
    for _ in range(passes):
        for axis in (0, 1):
            pad = [(0, 0)] * out.ndim
            pad[axis] = (radius + 1, radius)
            total = np.cumsum(np.pad(out, pad, mode="edge"), axis=axis)
            n = out.shape[axis]
            upper = np.take(total, np.arange(2 * radius + 1, 2 * radius + 1 + n), axis=axis)
            lower = np.take(total, np.arange(0, n), axis=axis)
            out = (upper - lower) / (2 * radius + 1)
    return out


def grid(width: int, height: int):
    """Координаты центров точек: (x, y) массивы H×W."""
    return np.meshgrid(np.arange(width) + 0.5, np.arange(height) + 0.5)


def segment_distance(xs, ys, p0, p1):
    """Расстояние от точек до отрезка и положение вдоль него (0…1)."""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    length = dx * dx + dy * dy
    t = np.clip(((xs - p0[0]) * dx + (ys - p0[1]) * dy) / max(length, 1e-9), 0, 1)
    return np.hypot(xs - (p0[0] + t * dx), ys - (p0[1] + t * dy)), t


def polygon_mask(xs, ys, polygon) -> np.ndarray:
    """Точки внутри многоугольника (правило чётности)."""
    inside = np.zeros(xs.shape, dtype=bool)
    points = np.asarray(polygon, dtype=np.float64)
    for (ax, ay), (bx, by) in zip(points, np.roll(points, -1, axis=0)):
        if ay == by:
            continue
        crosses = ((ay > ys) != (by > ys)) & (xs < (bx - ax) * (ys - ay) / (by - ay) + ax)
        inside ^= crosses
    return inside


def value_noise(rng, width: int, height: int, cell: float, octaves=4, ratio=None) -> np.ndarray:
    """Плавный шум 0…1: сумма октав случайных решёток с гладкой интерполяцией."""
    total = np.zeros((height, width))
    amplitude, norm = 1.0, 0.0
    ratio = ratio or (1.0, 1.0)
    for _ in range(octaves):
        gw = int(np.ceil(width / (cell * ratio[0]))) + 2
        gh = int(np.ceil(height / (cell * ratio[1]))) + 2
        lattice = rng.random((gh, gw))
        gx = (np.arange(width) + 0.5) / (cell * ratio[0])
        gy = (np.arange(height) + 0.5) / (cell * ratio[1])
        ix, iy = gx.astype(np.int64), gy.astype(np.int64)
        fx, fy = gx - ix, gy - iy
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        top = lattice[iy][:, ix] * (1 - fx) + lattice[iy][:, ix + 1] * fx
        bottom = lattice[iy + 1][:, ix] * (1 - fx) + lattice[iy + 1][:, ix + 1] * fx
        total += (top * (1 - fy[:, None]) + bottom * fy[:, None]) * amplitude
        norm += amplitude
        amplitude *= 0.5
        cell = max(cell / 2, 1.0)
    return total / norm


def tone_map(linear: np.ndarray, exposure=1.0) -> np.ndarray:
    """Линейный цвет → sRGB 0…1: мягкое сжатие ярких мест."""
    x = np.maximum(linear * exposure, 0.0)
    mapped = x * (1.0 + x / 6.0) / (1.0 + x)
    return np.clip(mapped, 0, 1) ** (1 / 2.2)
