"""Постановка картинки карты: сцена из готовых моделей, свет, фон и эффекты.

`Stage` — маленький язык описания кадра. Сцена карты (см. `card_scenes.py`) ставит
отряды, постройки, жетоны и кубики из тех же функций, что собирают файлы `.glb`, выбирает
камеру и настроение, добавляет знаки эффекта: лучи, купола, кольца звука, вспышки, дым.
Объёмные эффекты (лучи, кольца, купола) — светящиеся тела в самой сцене, их правильно
заслоняют фигуры; плоские (вспышки, искры, дым, знаки в небе) рисуются поверх кадра.

Единицы: метр сцены — рост лёгкой пехоты; модели карты увеличены в `K` раз. Отряд смотрит
в −Z. Положение камеры задаётся вокруг точки внимания: азимут 0 — камера перед отрядом,
90 — справа от него (в +X), 180 — за спиной."""

import math

import numpy as np

import kit
import motion
import render
import symbols
from materials import MATERIALS

WIDTH, HEIGHT = 512, 320
SUPERSAMPLE = 2
# Во сколько раз модели карты крупнее в сцене: лёгкая пехота (0,55) получает рост около 1.
K = 1.8

# Цвета фракций — как `SectorMap.FACTION_COLORS` у клиента (sRGB).
FACTION_COLORS = {
    "wardens": (0.25, 0.4, 0.95),
    "choir": (0.7, 0.1, 0.22),
    "remnant": (0.45, 0.92, 0.72),
    "clans": (1.0, 0.78, 0.2),
    "neutral": (0.6, 0.6, 0.6),
}
# Цвета граней кубика — как `FaceIcon.COLORS`.
FACE_COLORS = {"offence": (0.92, 0.32, 0.22), "defence": (0.32, 0.56, 0.96), "morale": (0.96, 0.8, 0.3)}

# Настроение кадра: верх неба, небо у горизонта, ключевой свет, плотность дымки. Цвета sRGB.
MOODS = {
    "night": ((0.02, 0.03, 0.09), (0.1, 0.14, 0.3), (0.62, 0.72, 1.0), 0.035),
    "dusk": ((0.1, 0.07, 0.22), (0.86, 0.45, 0.3), (1.0, 0.68, 0.45), 0.03),
    "dawn": ((0.2, 0.3, 0.52), (0.98, 0.78, 0.58), (1.0, 0.9, 0.76), 0.03),
    "day": ((0.22, 0.4, 0.7), (0.72, 0.82, 0.9), (1.0, 0.98, 0.94), 0.02),
    "rift": ((0.1, 0.05, 0.2), (0.5, 0.3, 0.72), (0.85, 0.75, 1.0), 0.035),
    "ember": ((0.07, 0.03, 0.03), (0.75, 0.3, 0.12), (1.0, 0.62, 0.36), 0.04),
    "pale": ((0.42, 0.52, 0.58), (0.86, 0.92, 0.9), (1.0, 1.0, 0.95), 0.045),
    "void": ((0.012, 0.014, 0.03), (0.03, 0.035, 0.07), (1.0, 0.97, 0.92), 0.0),
}
BIOMES = {
    "ash": (0.24, 0.23, 0.24), "ice": (0.66, 0.74, 0.82), "dunes": (0.66, 0.48, 0.3), "moss": (0.25, 0.34, 0.22),
    "basalt": (0.14, 0.14, 0.18), "salt": (0.78, 0.75, 0.7), "rust": (0.42, 0.24, 0.15), "violet": (0.3, 0.22, 0.4),
}


def lin(color):
    return np.asarray(color, dtype=np.float64) ** 2.2


def mix(a, b, t):
    return np.asarray(a, dtype=np.float64) * (1 - t) + np.asarray(b, dtype=np.float64) * t


# ---------------------------------------------------------------------------------------
# Модели и позы

_catalogue: dict = {}
_models: dict = {}
_posed: dict = {}


def set_catalogue(items: dict):
    """Словарь сборки: ключ файла → функция модели (как в `build.catalogue`)."""
    _catalogue.clear()
    _catalogue.update(items)


def model(key: str):
    if key not in _models:
        built = _catalogue[key]()
        if key.startswith("models/units/"):
            built.scale_anchor()
            motion.standard(built)
        if key.startswith(kit.BAKED):
            built.bake(MATERIALS)
        built.finish()
        _models[key] = built
    return _models[key]


def _track(channels, node, path, t):
    for name, kind, times, values in channels:
        if name == node and kind == path:
            if t <= times[0]:
                return values[0]
            if t >= times[-1]:
                return values[-1]
            i = int(np.searchsorted(times, t, side="right")) - 1
            f = (t - times[i]) / max(times[i + 1] - times[i], 1e-9)
            return values[i] * (1 - f) + values[i + 1] * f
    return None


def posed(key: str, animation: str | None, t: float):
    """Части модели в позе анимации на момент t: список (треугольники, нормали, материал,
    затенение вершин или None)."""
    cache_key = (key, animation, round(t, 3))
    if cache_key in _posed:
        return _posed[cache_key]
    built = model(key)
    channels = built.animations.get(animation, []) if animation else []
    transforms: dict = {}

    def transform(node):
        """Матрица и сдвиг: точка покоя p → положение в позе."""
        if node is None:
            return np.eye(3), np.zeros(3)
        if node in transforms:
            return transforms[node]
        spec = built.nodes[node]
        pivot = spec["pivot"]
        move = _track(channels, node, "translation", t)
        turn = _track(channels, node, "rotation", t)
        scale = _track(channels, node, "scale", t)
        local = kit.rotation(*(turn if turn is not None else (0, 0, 0))) @ np.diag(scale if scale is not None else (1, 1, 1))
        offset = pivot + (move if move is not None else 0) - local @ pivot
        parent_matrix, parent_offset = transform(spec["parent"])
        transforms[node] = (parent_matrix @ local, parent_matrix @ offset + parent_offset)
        return transforms[node]

    result = []
    for index, (tris, normals, material, node) in enumerate(built.parts):
        matrix, offset = transform(node)
        turned = normals @ matrix.T
        turned /= np.maximum(np.linalg.norm(turned, axis=-1, keepdims=True), 1e-9)
        result.append((tris @ matrix.T + offset, turned, material, built.shade[index] if built.shade is not None else None))
    _posed[cache_key] = result
    return result


def face_normals(tris: np.ndarray) -> np.ndarray:
    n = np.cross(tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
    return np.repeat(n[:, None, :], 3, axis=1)


class Actor:
    """Поставленная модель: где она и куда смотрит."""

    def __init__(self, at, matrix, scale, low, high):
        self.at = np.asarray(at, dtype=np.float64)
        self.matrix, self.scale, self.low, self.high = matrix, scale, low, high

    def point(self, x=0.0, y=0.5, z=0.0):
        """Точка в долях габаритов модели: x, z от −1 до 1 от середины, y от 0 до 1 по высоте;
        z = −1 — нос."""
        centre = (self.low + self.high) / 2
        half = (self.high - self.low) / 2
        local = np.array([centre[0] + x * half[0], self.low[1] + y * (self.high[1] - self.low[1]), centre[2] + z * half[2]])
        return self.matrix @ (local * self.scale) + self.at

    @property
    def top(self):
        return self.point(0, 1, 0)

    @property
    def centre(self):
        return self.point(0, 0.5, 0)

    @property
    def nose(self):
        return self.point(0, 0.6, -1)

    @property
    def forward(self):
        return self.matrix @ np.array([0.0, 0.0, -1.0])

    @property
    def height(self):
        return float(self.high[1] - self.low[1]) * self.scale


# ---------------------------------------------------------------------------------------
# Постановка


class Stage:
    def __init__(self, card: str, faction: str, seed: int):
        self.card, self.faction = card, faction
        self.rng = np.random.default_rng(seed)
        self.color = lin(FACTION_COLORS.get(faction, FACTION_COLORS["neutral"]))
        self.scene = render.Scene()
        self.camera = None
        self.cam_az = 0.0
        self.mood_name = "night"
        self.tint = 0.35
        self.sun = None
        self.back: list = []
        self.front: list = []
        self.exposure = 1.0
        self.ground_y = None
        self.is_space = False
        self.mood("night")

    # --- свет и фон --------------------------------------------------------------------

    def mood(self, name: str, tint=0.35, sun=None, fog=None, backlit=False, exposure=1.0):
        """Настроение: небо, свет, дымка. `tint` — доля цвета фракции в небе у горизонта;
        `sun` — (азимут, высота) ключевого света в градусах, азимут как у камеры."""
        self.mood_name, self.tint, self.exposure = name, tint, exposure
        self.sun = sun
        self.backlit = backlit
        self.fog_override = fog
        return self

    def _setup_light(self):
        top, low, key, density = MOODS[self.mood_name]
        top, low, key = lin(top), lin(low), lin(key)
        tint = min(self.tint, 0.12) if self.mood_name == "void" else self.tint
        low = mix(low, self.color * 0.8 + 0.02, tint)
        top = mix(top, self.color * 0.25, tint * 0.6)
        self.sky_top, self.sky_low = top, low
        az, el = self.sun if self.sun else (self.cam_az + (160 if self.backlit else 55), 38)
        a, e = math.radians(az), math.radians(el)
        key_dir = (math.sin(a) * math.cos(e), math.sin(e), -math.cos(a) * math.cos(e))
        power = {"night": 1.1, "void": 1.7, "rift": 1.2, "ember": 1.3}.get(self.mood_name, 1.5)
        fill_a = math.radians(az + 150)
        if self.fog_override is not None:
            density = self.fog_override
        self.light = render.Light(
            key_dir=key_dir, key=key * power,
            fill_dir=(math.sin(fill_a), 0.25, -math.cos(fill_a)), fill=mix(low, self.color, 0.5) * 0.55,
            sky=mix(top, low, 0.5) * 0.9 + 0.03, ground=low * 0.18 + 0.012,
            rim=mix(low, self.color, 0.4) * 1.6 + 0.1, fog=mix(low, top, 0.25), fog_density=density)

    def cam(self, focus=(0, 0.6, 0), dist=4.0, az=30.0, el=10.0, fov=38.0, roll=0.0, shift=(0.0, 0.0)):
        """Камера вокруг точки внимания. `shift` сдвигает кадр: (вправо, вверх) в метрах
        сцены на расстоянии точки внимания."""
        focus = np.asarray(focus, dtype=np.float64)
        a, e = math.radians(az), math.radians(el)
        eye = focus + dist * np.array([math.sin(a) * math.cos(e), math.sin(e), -math.cos(a) * math.cos(e)])
        if self.ground_y is not None:
            eye[1] = max(eye[1], self.ground_y + 0.12)
        probe = render.Camera(eye, focus, fov, roll)
        move = probe.right * shift[0] + probe.up * shift[1]
        self.camera = render.Camera(eye + move, focus + move, fov, roll)
        self.cam_az = az
        return self

    def screen(self, point):
        """Точка мира → точки готовой картинки (x, y) и глубина."""
        return self.camera.project(np.asarray(point, dtype=np.float64), WIDTH, HEIGHT)

    # --- материалы -----------------------------------------------------------------------

    def _material(self, name: str, color, look: str | None):
        spec = MATERIALS[name]
        base = lin(spec["color"])
        emissive = lin(spec["emissive"]) * 1.6 if "emissive" in spec else np.zeros(3)
        metallic, roughness, alpha = spec.get("metallic", 0.0), spec.get("roughness", 0.6), spec.get("alpha", 1.0)
        if name.startswith("faction_dark"):
            base = color * 0.45
        elif name.startswith("faction_light"):
            base = mix(color, (1, 1, 1), 0.45)
        elif name.startswith("faction"):
            base = color
        elif name.startswith("glow"):
            base = mix(color, (1, 1, 1), 0.4)
            emissive = mix(color, (1, 1, 1), 0.3) * 2.4
        if look == "ghost":
            return self.scene.material(mix(base, color, 0.6), 0.0, 0.4, mix(base, color, 0.7) * 0.5 + emissive * 0.3, 0.2,
                                       shadow=False, rim=0.75)
        if look == "dark":
            return self.scene.material(base * 0.06, 0.0, 0.9, emissive * 0.25, alpha, shadow=True)
        if look == "hot":
            emissive = emissive + base * 0.5
        return self.scene.material(base, metallic, roughness, emissive, alpha, shadow=alpha >= 1.0,
                                   rim=0.35 if alpha < 1.0 else 0.0)

    def glow_material(self, color, power=2.5, alpha=1.0):
        return self.scene.material(np.asarray(color) * 0.5, 0.0, 0.5, np.asarray(color) * power, alpha, shadow=False)

    # --- модели --------------------------------------------------------------------------

    def place(self, key: str, at=(0, 0, 0), yaw=0.0, pitch=0.0, roll=0.0, scale=1.0, faction=None, look=None,
              pose=None, t=None):
        """Поставить модель по ключу сборки. Возвращает `Actor`."""
        if pose == "idle" and t is None:
            t = float(self.rng.uniform(0, 4))
        elif pose == "attack" and t is None:
            t = 0.3
        elif pose in ("rout", "death") and t is None:
            t = 5.0
        parts = posed(key, pose, t or 0.0)
        color = lin(FACTION_COLORS[faction]) if faction else self.color
        matrix = kit.rotation(pitch, yaw, roll)
        at = np.asarray(at, dtype=np.float64)
        size = scale * K
        low = np.full(3, np.inf)
        high = np.full(3, -np.inf)
        for tris, normals, material, shade in parts:
            self.scene.add((tris * size) @ matrix.T + at, normals @ matrix.T, self._material(material, color, look), shade)
            flat = tris.reshape(-1, 3)
            low, high = np.minimum(low, flat.min(axis=0)), np.maximum(high, flat.max(axis=0))
        return Actor(at, matrix, size, low, high)

    def unit(self, kind: str, at=(0, 0), yaw=0.0, pose="idle", t=None, scale=1.0, faction=None, look=None,
             pitch=0.0, roll=0.0):
        """Отряд. `at` — (x, z) на земле или (x, y, z)."""
        at = (at[0], self.ground_y or 0.0, at[1]) if len(at) == 2 else at
        return self.place("models/units/" + kind, at, yaw, pitch, roll, scale, faction, look, pose, t)

    def squad(self, kind: str, count: int, at=(0, 0), spread=0.9, yaw=0.0, pose="idle", rows=2, jitter=0.25,
              scale=1.0, faction=None, look=None, yaw_jitter=12.0):
        """Отделение: клин или шеренги с лёгким разбросом. Первый — вожак, стоит в `at`."""
        actors = []
        heading = kit.rotation(0, yaw, 0)
        for i in range(count):
            if i == 0:
                offset = np.zeros(3)
            else:
                row = 1 + (i - 1) // max(rows, 1)
                side = ((i - 1) % max(rows, 1)) - (max(rows, 1) - 1) / 2
                offset = np.array([side * spread * (1 + 0.35 * row) + self.rng.uniform(-jitter, jitter), 0,
                                   row * spread * 0.9 + self.rng.uniform(-jitter, jitter)])
            p = heading @ offset
            actors.append(self.unit(kind, (at[0] + p[0], at[1] + p[2]), yaw + self.rng.uniform(-yaw_jitter, yaw_jitter),
                                    pose, None if pose == "idle" else (0.3 + self.rng.uniform(-0.1, 0.12) if pose == "attack" else None),
                                    scale, faction, look))
        return actors

    def structure(self, kind: str, at=(0, 0), yaw=0.0, scale=3.0, faction=None, look=None):
        """Постройка фракции (или общая, если `faction` — "neutral")."""
        owner = faction or self.faction
        key = f"models/structures/{owner}/{kind}" if owner != "neutral" else f"models/structures/{kind}"
        at = (at[0], self.ground_y or 0.0, at[1]) if len(at) == 2 else at
        return self.place(key, at, yaw, 0, 0, scale, owner, look)

    def prop(self, name: str, at=(0, 0), yaw=0.0, scale=0.5, pitch=0.0, roll=0.0, faction=None, look=None):
        """Деталь арены (`rock_a`, `wall_ruin`…): метры арены приводятся к сцене."""
        at = (at[0], self.ground_y or 0.0, at[1]) if len(at) == 2 else at
        return self.place("models/arena/" + name, at, yaw, pitch, roll, scale / K, faction, look)

    def token(self, name: str, at, yaw=0.0, pitch=0.0, roll=0.0, scale=1.0, faction=None):
        """Жетон (`order_advance`, `asset_forge`, `objective`…) поперечником `scale`. Лежит
        рисунком вверх, верхом рисунка от камеры; `pitch` около 70 ставит его лицом к камере,
        стоящей перед сценой (азимут 0)."""
        return self.place("models/tokens/" + name, at, yaw + 180.0, pitch, roll, scale / K, faction)

    def die(self, at, rot=(20, 30, 10), scale=0.5):
        return self.place("models/dice/die", at, rot[1], rot[0], rot[2], scale / K)

    def emblem(self, at, yaw=180.0, pitch=0.0, scale=1.0, faction=None, look=None):
        """Эмблема фракции (высота около 2,6·scale), лицом в −Z при yaw = 180."""
        return self.place("emblems/" + (faction or self.faction), at, yaw, pitch, 0, scale / K, faction, look)

    def mesh(self, tris, material: int, smooth=False):
        tris = np.asarray(tris, dtype=np.float64)
        normals = kit.vertex_normals(tris, 60.0) if smooth else face_normals(tris)
        self.scene.add(tris, normals, material)

    def playing_card(self, at, yaw=0.0, pitch=0.0, roll=0.0, scale=1.0, face=False, color=None, hot=False):
        """Игральная карта: тонкая плитка 0,62×0,88 с каймой; рубашка цвета фракции."""
        color = self.color if color is None else color
        body = kit.xf(kit.box(0.62, 0.88, 0.02, center=True), rot=(pitch, yaw, roll), scale=scale, at=at)
        inner = kit.xf(kit.box(0.52, 0.78, 0.03, center=True), rot=(pitch, yaw, roll), scale=scale, at=at)
        gem = kit.xf(kit.shard(0.1, 0.36, 4, 0.5, sz=0.12), at=(0, -0.18, 0))
        self.mesh(kit.xf(gem, rot=(pitch, yaw, roll), scale=scale, at=at), self.scene.material(lin((0.86, 0.82, 0.7)), 0.5, 0.35))
        edge = self.scene.material(lin((0.86, 0.82, 0.7)), 0.5, 0.35)
        fill = self.scene.material(lin((0.1, 0.11, 0.15)) if face else color * 0.7, 0.2, 0.45,
                                   (np.array([1.0, 0.35, 0.08]) * 1.5 if hot else color * 0.12))
        self.mesh(body, edge)
        self.mesh(inner, fill)

    # --- земля ---------------------------------------------------------------------------

    def ground(self, biome="ash", relief=1.0, flat=3.5, size=70.0, glow=None, tint=0.12):
        """Поверхность мира: ровная площадка в середине, дальше холмы. `glow` — цвет
        светящихся прожилок в низинах."""
        self.ground_y = 0.0
        n = 56
        axis = np.sign(np.linspace(-1, 1, n + 1)) * np.abs(np.linspace(-1, 1, n + 1)) ** 1.8 * size / 2
        xs, zs = np.meshgrid(axis, axis)
        noise = render.value_noise(self.rng, n + 1, n + 1, 9.0, 3) - 0.5
        fine = render.value_noise(self.rng, n + 1, n + 1, 2.5, 2) - 0.5
        radius = np.hypot(xs, zs)
        rise = np.clip((radius - flat) / (flat * 2.5), 0, 1) ** 1.5
        ys = (noise * 5.0 * rise + fine * (0.12 + 0.9 * rise)) * relief
        grid = np.stack([xs, ys, zs], axis=-1)
        a, b, c, d = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
        tris = np.concatenate([np.stack([a, d, c], axis=2).reshape(-1, 3, 3), np.stack([a, c, b], axis=2).reshape(-1, 3, 3)])
        base = mix(lin(BIOMES[biome]), self.color, tint)
        shade = (tris[:, :, 1].mean(axis=1) * 0.35 + self.rng.random(len(tris)) * 0.9)
        bands = np.clip((shade * 2.2 + 1.5).astype(np.int64), 0, 3)
        for band in range(4):
            material = self.scene.material(base * (0.7 + 0.14 * band), 0.0, 0.92, shadow=False)
            self.mesh(tris[bands == band], material)
        if glow is not None:
            low = tris[:, :, 1].mean(axis=1) < np.quantile(tris[:, :, 1].mean(axis=1), 0.12)
            lifted = tris[low] + np.array([0, 0.015, 0])
            self.mesh(lifted, self.glow_material(glow, 1.2))
        return self

    def space(self):
        self.is_space = True
        self.ground_y = None
        return self

    # --- объёмные эффекты ------------------------------------------------------------------

    def beam(self, p0, p1, width=0.05, color=None, power=3.0, core=True):
        """Луч между точками мира: светящийся стержень с белой сердцевиной."""
        color = mix(self.color, (1, 1, 1), 0.25) if color is None else np.asarray(color)
        p0, p1 = np.asarray(p0, dtype=np.float64), np.asarray(p1, dtype=np.float64)
        # Длинный луч режется на куски: кусок, ушедший за камеру, пропадает один, а не весь луч.
        pieces = max(int(np.linalg.norm(p1 - p0) / 1.5), 1)
        for i in range(pieces):
            a, b = p0 + (p1 - p0) * i / pieces, p0 + (p1 - p0) * (i + 1) / pieces
            self.mesh(kit.rod(a, b, width, width, seg=6), self.glow_material(color, power, 0.55))
            if core:
                self.mesh(kit.rod(a, b, width * 0.4, width * 0.4, seg=5), self.glow_material(mix(color, (1, 1, 1), 0.8), power * 1.6))
        return self

    def volley(self, origin, direction, count=5, length=6.0, spread=0.35, width=0.022, color=None, gap=0.6):
        """Залп: короткие светящиеся штрихи, летящие от точки в сторону `direction`."""
        direction = render.normalize(direction)
        side = render.normalize(np.cross(direction, (0, 1, 0)))
        up = np.cross(side, direction)
        color = mix(lin(FACE_COLORS["offence"]), (1, 0.9, 0.6), 0.5) if color is None else color
        for _ in range(count):
            start = np.asarray(origin) + side * self.rng.normal(0, spread) + up * self.rng.normal(0, spread * 0.6) \
                + direction * self.rng.uniform(gap, length)
            self.beam(start, start + direction * self.rng.uniform(0.5, 1.4), width, color, 3.0)
        return self

    def ring(self, centre, radius, axis="y", thickness=0.03, color=None, power=2.0, arc=360.0, start=0.0, tilt=(0, 0, 0),
             alpha=1.0):
        """Светящееся кольцо: `axis` — ось кольца (y — лежит на земле, z — стоит лицом к −Z)."""
        color = self.color if color is None else np.asarray(color)
        plane = {"y": "xz", "z": "xy", "x": "zy"}[axis]
        tris = kit.torus(radius, thickness, seg=40, tseg=5, arc=arc, start=start, plane=plane)
        self.mesh(kit.xf(tris, rot=tilt, at=centre), self.glow_material(color, power, alpha))
        return self

    def rings(self, centre, direction, count=4, first=0.4, step=0.45, grow=0.35, color=None, thickness=0.03, power=1.8):
        """Кольца звука: расходятся от точки вдоль направления, каждое шире и тусклее."""
        color = mix(self.color, (1, 0.8, 0.6), 0.3) if color is None else np.asarray(color)
        direction = render.normalize(direction)
        pitch = math.degrees(math.asin(np.clip(direction[1], -1, 1)))
        yaw = math.degrees(math.atan2(-direction[0], -direction[2]))
        for i in range(count):
            tris = kit.torus(first + grow * i, thickness * (1 + 0.15 * i), seg=36, tseg=5, plane="xy")
            at = np.asarray(centre) + direction * (step * (i + 1))
            self.mesh(kit.xf(tris, rot=(pitch, yaw, 0), at=at), self.glow_material(color, power * (1 - 0.16 * i), 0.9))
        return self

    def dome(self, centre, radius, color=None, alpha=0.03, half=True, power=0.22):
        """Купол защиты: полупрозрачная гранёная оболочка с ярким краем и ободом у земли."""
        color = mix(lin(FACE_COLORS["defence"]), self.color, 0.45) if color is None else np.asarray(color)
        shell = kit.dome(radius, seg=14, rings=5) if half else kit.sphere(radius, 14, 8)
        material = self.scene.material(color, 0.0, 0.2, color * power, alpha, shadow=False, rim=0.6)
        self.mesh(kit.xf(shell, at=centre), material)
        if half:
            self.ring(centre, radius, "y", 0.025, mix(color, (1, 1, 1), 0.4), 2.2)
        return self

    def wall(self, centre, width, height, yaw=0.0, color=None, alpha=0.2, cells=5):
        """Стена защиты: ряд полупрозрачных плит со светящимися стыками."""
        color = mix(lin(FACE_COLORS["defence"]), self.color, 0.45) if color is None else np.asarray(color)
        material = self.scene.material(color, 0.0, 0.2, color * 1.6, alpha, shadow=False, rim=0.5)
        step = width / cells
        for i in range(cells):
            x = -width / 2 + step * (i + 0.5)
            lift = 0.12 * math.sin(i * 1.7)
            panel = kit.xf(kit.box(step * 0.94, height + lift, 0.03), at=(x, 0, 0))
            self.mesh(kit.xf(panel, rot=(0, yaw, 0), at=centre), material)
            top = kit.xf(kit.box(step * 0.94, 0.025, 0.04), at=(x, height + lift, 0))
            self.mesh(kit.xf(top, rot=(0, yaw, 0), at=centre), self.glow_material(mix(color, (1, 1, 1), 0.4), 1.2))
        return self

    def shards(self, centre, count=10, spread=2.0, size=0.3, color=None, glass=True, flat=1.0):
        """Парящие осколки вокруг точки."""
        color = self.color if color is None else color
        solid = self.scene.material(mix(color, (1, 1, 1), 0.5), 0.3, 0.15, color * 0.35)
        clear = self.scene.material(mix(color, (1, 1, 1), 0.6), 0.2, 0.05, color * 0.25, 0.4, shadow=False, rim=0.5)
        for i in range(count):
            at = np.asarray(centre) + self.rng.normal(0, 1, 3) * spread * np.array([1, flat, 1])
            s = size * self.rng.uniform(0.4, 1.3)
            tris = kit.xf(kit.shard(s * 0.28, s * 2.2, 3 + i % 2, 0.35), at=(0, -s, 0))
            tris = kit.xf(tris, rot=tuple(self.rng.uniform(-70, 70, 3)), at=at)
            self.mesh(tris, clear if glass and i % 3 == 0 else solid)
        return self

    def planet(self, centre, radius, color=(0.4, 0.45, 0.6), bands=5, ring=False, glow_edge=True):
        """Мир в пустоте: гранёный шар с полосами оттенков и тонкой атмосферой."""
        color = lin(color)
        ball = kit.xf(kit.sphere(radius, 40, 24), rot=tuple(self.rng.uniform(-30, 30, 3)), at=centre)
        lat = (ball[:, :, 1].mean(axis=1) - centre[1]) / radius
        swirl = np.sin(lat * bands * 2.2 + self.rng.uniform(0, 6)) * 0.5 + self.rng.random(len(ball)) * 0.5
        picks = np.clip((swirl * 1.6 + 1.6).astype(np.int64), 0, 3)
        normals = (ball - np.asarray(centre)) / radius
        for band in range(4):
            shade = mix(color * (0.55 + 0.25 * band), self.color, 0.08 * band)
            self.scene.add(ball[picks == band], normals[picks == band], self.scene.material(shade, 0.0, 0.8, shadow=False))
        if glow_edge:
            air = self.scene.material(mix(color, self.color, 0.5), 0.0, 0.3, mix(color, self.color, 0.5) * 0.25, 0.0,
                                      shadow=False, rim=0.55)
            shell = kit.xf(kit.sphere(radius * 1.035, 40, 20), at=centre)
            self.scene.add(shell, (shell - np.asarray(centre)) / (radius * 1.035), air)
        if ring:
            band = kit.xf(kit.ring(radius * 1.45, radius * 2.0, radius * 0.01, 56), rot=(18, 0, 12), at=centre)
            self.mesh(band, self.scene.material(mix(color, (1, 1, 1), 0.4), 0.0, 0.6, color * 0.15, 0.55, shadow=False))
        return self

    # --- плоские эффекты ---------------------------------------------------------------------

    def _add(self, op, behind=False):
        (self.back if behind else self.front).append(op)
        return self

    def flash(self, point, size=40.0, color=(1.0, 0.85, 0.55), spikes=6, behind=False, power=1.0):
        """Вспышка: ядро, ореол и лучи-спицы. `size` — в точках картинки."""
        color = np.asarray(color, dtype=np.float64)
        angle0 = self.rng.uniform(0, math.pi)
        lengths = self.rng.uniform(0.7, 1.5, max(spikes, 1))

        def op(canvas, xs, ys, stage):
            x, y, depth = stage.screen(point)
            if depth <= 0:
                return
            r = np.hypot(xs - x, ys - y)
            canvas += (np.exp(-(r / (size * 0.22)) ** 2) * 3.0 + np.exp(-r / (size * 0.5)) * 0.7)[..., None] * color * power
            for i in range(spikes):
                a = angle0 + math.pi * i / spikes
                reach = size * 1.6 * lengths[i]
                d, _ = render.segment_distance(xs, ys, (x - math.cos(a) * reach, y - math.sin(a) * reach),
                                               (x + math.cos(a) * reach, y + math.sin(a) * reach))
                canvas += (np.exp(-(d / 1.3) ** 2) * np.exp(-r / (reach * 0.45)) * 1.6)[..., None] * color * power
        return self._add(op, behind)

    def glow(self, point, size=60.0, color=None, power=0.8, behind=False):
        """Мягкое пятно света."""
        color = self.color if color is None else np.asarray(color, dtype=np.float64)

        def op(canvas, xs, ys, stage):
            x, y, depth = stage.screen(point)
            if depth > 0:
                canvas += np.exp(-(np.hypot(xs - x, ys - y) / size) ** 2)[..., None] * color * power
        return self._add(op, behind)

    def sparks(self, point, count=40, spread=40.0, color=(1.0, 0.7, 0.3), drift=(0.0, -1.0), length=7.0, behind=False):
        """Искры: короткие светящиеся штрихи вокруг точки, вытянутые вдоль `drift` (экран)."""
        color = np.asarray(color, dtype=np.float64)
        offsets = self.rng.normal(0, 1, (count, 2))
        sizes = self.rng.uniform(0.3, 1.0, count)
        wobble = self.rng.normal(0, 0.35, (count, 2))

        def op(canvas, xs, ys, stage):
            x, y, depth = stage.screen(point)
            if depth <= 0:
                return
            total = np.zeros(xs.shape)
            for i in range(count):
                ox, oy = x + offsets[i, 0] * spread, y + offsets[i, 1] * spread * 0.8
                dx, dy = (drift[0] + wobble[i, 0]) * length * sizes[i], (drift[1] + wobble[i, 1]) * length * sizes[i]
                x0, x1 = int(max(min(ox, ox + dx) - 4, 0)), int(min(max(ox, ox + dx) + 5, WIDTH))
                y0, y1 = int(max(min(oy, oy + dy) - 4, 0)), int(min(max(oy, oy + dy) + 5, HEIGHT))
                if x1 <= x0 or y1 <= y0:
                    continue
                d, t = render.segment_distance(xs[y0:y1, x0:x1], ys[y0:y1, x0:x1], (ox, oy), (ox + dx, oy + dy))
                total[y0:y1, x0:x1] += np.exp(-(d / (0.5 + 0.5 * sizes[i])) ** 2) * (0.4 + t) * sizes[i]
            canvas += total[..., None] * color * 1.6
        return self._add(op, behind)

    def smoke(self, point, count=9, size=26.0, rise=90.0, lean=20.0, color=(0.05, 0.045, 0.05), density=0.55,
              behind=False, hot=None):
        """Столб дыма: тёмные клубы, растущие и редеющие кверху; `hot` — цвет жара у основания."""
        color = np.asarray(color, dtype=np.float64)
        jitter = self.rng.normal(0, 1, (count, 2))

        def op(canvas, xs, ys, stage):
            x, y, depth = stage.screen(point)
            if depth <= 0:
                return
            for i in range(count):
                f = i / max(count - 1, 1)
                cx = x + lean * f * f + jitter[i, 0] * size * 0.3
                cy = y - rise * f + jitter[i, 1] * size * 0.2
                r = size * (0.5 + 0.9 * f)
                a = np.exp(-(np.hypot(xs - cx, (ys - cy) * 1.15) / r) ** 2.4) * density * (1 - 0.6 * f)
                canvas *= (1 - a)[..., None]
                canvas += a[..., None] * color * (1 + 2.0 * (1 - f))
            if hot is not None:
                r = np.hypot(xs - x, (ys - y) * 1.3)
                canvas += np.exp(-(r / (size * 0.9)) ** 2)[..., None] * np.asarray(hot) * 1.4
        return self._add(op, behind)

    def streaks(self, angle=0.0, count=26, color=(1.0, 1.0, 1.0), power=0.35, length=120.0, region=(0, 0, 1, 1),
                behind=False, width=0.8):
        """Штрихи движения по всему кадру под углом (градусы, 0 — горизонтально)."""
        color = np.asarray(color, dtype=np.float64)
        spots = self.rng.random((count, 2))
        sizes = self.rng.uniform(0.4, 1.0, count)
        c, s = math.cos(math.radians(angle)), -math.sin(math.radians(angle))

        def op(canvas, xs, ys, stage):
            total = np.zeros(xs.shape)
            for i in range(count):
                ox = (region[0] + spots[i, 0] * (region[2] - region[0])) * WIDTH
                oy = (region[1] + spots[i, 1] * (region[3] - region[1])) * HEIGHT
                reach = length * sizes[i]
                d, t = render.segment_distance(xs, ys, (ox, oy), (ox + c * reach, oy + s * reach))
                total += np.exp(-(d / width) ** 2) * np.sin(t * math.pi) * sizes[i]
            canvas += total[..., None] * color * power
        return self._add(op, behind)

    def motes(self, count=70, color=None, power=0.9, region=(0, 0, 1, 1), size=1.1, behind=False, fall=0.0):
        """Парящие огоньки (пыль, пепел, свет): `fall` вытягивает их вниз, как пепел."""
        color = self.color if color is None else np.asarray(color, dtype=np.float64)
        spots = self.rng.random((count, 2))
        sizes = self.rng.uniform(0.5, 1.6, count) * size
        levels = self.rng.uniform(0.3, 1.0, count)

        def op(canvas, xs, ys, stage):
            total = np.zeros(xs.shape)
            for i in range(count):
                ox = (region[0] + spots[i, 0] * (region[2] - region[0])) * WIDTH
                oy = (region[1] + spots[i, 1] * (region[3] - region[1])) * HEIGHT
                x0, x1 = int(max(ox - 8, 0)), int(min(ox + 9, WIDTH))
                y0, y1 = int(max(oy - 8 - fall, 0)), int(min(oy + 9 + fall, HEIGHT))
                if x1 <= x0 or y1 <= y0:
                    continue
                d, _ = render.segment_distance(xs[y0:y1, x0:x1], ys[y0:y1, x0:x1], (ox, oy - fall), (ox + fall * 0.3, oy))
                total[y0:y1, x0:x1] += np.exp(-(d / sizes[i]) ** 2) * levels[i]
            canvas += total[..., None] * color * power
        return self._add(op, behind)

    def rays(self, point, count=9, length=260.0, color=None, power=0.22, spread=360.0, start=0.0, behind=True,
             width=0.09):
        """Лучи света веером от точки (фонарь, солнце за силуэтом)."""
        color = mix(self.color, (1, 1, 1), 0.5) if color is None else np.asarray(color, dtype=np.float64)
        angles = np.radians(start + (np.arange(count) + self.rng.uniform(-0.3, 0.3, count)) * spread / count)
        widths = self.rng.uniform(0.5, 1.4, count) * width

        def op(canvas, xs, ys, stage):
            x, y, depth = stage.screen(point)
            if depth <= 0:
                return
            dx, dy = xs - x, ys - y
            r = np.hypot(dx, dy) + 1e-6
            theta = np.arctan2(dy, dx)
            total = np.zeros(xs.shape)
            for a, w in zip(angles, widths):
                delta = np.abs((theta - a + math.pi) % (2 * math.pi) - math.pi)
                total += np.exp(-(delta / w) ** 2)
            canvas += (total * np.exp(-r / length))[..., None] * color * power
        return self._add(op, behind)

    def sigil(self, polygons, at=(0.5, 0.3), size=120.0, color=None, power=0.5, behind=True, angle=0.0, soft=3,
              anchor=None):
        """Знак из `symbols.py` светом в небе. `at` — доли кадра, либо `anchor` — точка мира."""
        color = self.color if color is None else np.asarray(color, dtype=np.float64)

        def op(canvas, xs, ys, stage):
            if anchor is not None:
                cx, cy, depth = stage.screen(anchor)
                if depth <= 0:
                    return
            else:
                cx, cy = at[0] * WIDTH, at[1] * HEIGHT
            mask = np.zeros(xs.shape)
            for poly in polygons:
                moved = symbols.move(poly, angle=angle)
                points = [(cx + px * size, cy - py * size) for px, py in moved]
                mask += render.polygon_mask(xs, ys, points)
            mask = np.clip(mask, 0, 1)
            halo = render.blur(mask, max(int(size / 9), 2))
            canvas += (render.blur(mask, 1, 1) * 1.3 + halo * 0.6)[..., None] * color * power
        return self._add(op, behind)

    def stars(self, count=260, power=1.0):
        spots = self.rng.random((count, 2))
        levels = self.rng.random(count) ** 3
        tints = self.rng.uniform(0.75, 1.0, (count, 3))

        def op(canvas, xs, ys, stage):
            limit = stage.horizon if stage.horizon is not None else HEIGHT
            for (u, v), level, tint in zip(spots, levels, tints):
                x, y = int(u * WIDTH), int(v * HEIGHT)
                if y >= limit - 2:
                    continue
                canvas[y, x] += tint * (0.25 + 2.2 * level) * power
                if level > 0.55 and 0 < x < WIDTH - 1 and 0 < y < HEIGHT - 1:
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        canvas[y + dy, x + dx] += tint * 0.5 * level * power
        return self._add(op, True)

    def nebula(self, color=None, power=0.35, cell=110.0, at=(0.5, 0.4), reach=0.7):
        color = self.color if color is None else np.asarray(color, dtype=np.float64)
        cloud = render.value_noise(self.rng, WIDTH, HEIGHT, cell, 5)
        wisp = render.value_noise(self.rng, WIDTH, HEIGHT, cell * 0.45, 4)

        def op(canvas, xs, ys, stage):
            fall = np.exp(-(np.hypot((xs / WIDTH - at[0]) * 1.2, (ys / HEIGHT - at[1])) / reach) ** 2)
            body = np.clip(cloud * 1.9 - 0.75, 0, 1) ** 1.5 * fall
            canvas += body[..., None] * color * power * 2.0
            canvas += (body * np.clip(wisp * 2 - 0.9, 0, 1))[..., None] * mix(color, (1, 1, 1), 0.6) * power * 1.5
        return self._add(op, True)

    def disc(self, at=(0.7, 0.25), radius=60.0, color=(0.5, 0.55, 0.7), lit=(-0.6, -0.5), ring=False, halo=0.25):
        """Светило или далёкий мир в небе: диск с тенью-серпом и ореолом."""
        color = lin(color)
        bands = render.value_noise(self.rng, WIDTH, HEIGHT, radius * 0.8, 3, ratio=(3.0, 0.35))

        def op(canvas, xs, ys, stage):
            cx, cy = at[0] * WIDTH, at[1] * HEIGHT
            dx, dy = (xs - cx) / radius, (ys - cy) / radius
            r = np.hypot(dx, dy)
            inside = np.clip((1 - r) * radius * 0.7, 0, 1)
            z = np.sqrt(np.clip(1 - r * r, 0, 1))
            light = np.clip(dx * lit[0] + dy * lit[1] + z * 0.45, 0, 1) ** 0.8
            body = (color * (0.6 + 0.8 * bands[..., None])) * (0.04 + light[..., None] * 1.1)
            canvas *= (1 - inside)[..., None]
            canvas += body * inside[..., None]
            canvas += (np.exp(-np.clip(r - 1, 0, None) * 5.0) * (r >= 1) * halo)[..., None] * mix(color, stage.sky_low, 0.5)
            if ring:
                rr = np.hypot(dx * 0.42 + dy * 0.12, dy - dx * 0.25) * 2.4
                band = ((rr > 0.62) & (rr < 1.0) & ((r > 1) | (dy - dx * 0.25 > 0))) * (0.5 + 0.5 * np.sin(rr * 40))
                canvas += band[..., None] * color * 0.5
        return self._add(op, True)

    def ridges(self, layers=3, height=0.16, roughness=1.0):
        """Гряды у горизонта: силуэты холмов и скал, дальние светлее."""
        lines = [render.value_noise(self.rng, WIDTH, 1, 70.0 / (1 + i * 0.6), 4)[0] for i in range(layers)]
        spikes = [render.value_noise(self.rng, WIDTH, 1, 9.0, 2)[0] for _ in range(layers)]

        def op(canvas, xs, ys, stage):
            if stage.horizon is None:
                return
            for i in range(layers):
                f = i / max(layers - 1, 1)
                crest = stage.horizon + 3 - (lines[i] * (1.0 - 0.45 * f) + spikes[i] * 0.12 * roughness) * height * HEIGHT * (1 - 0.3 * f)
                inside = np.clip(ys - crest[None, :], 0, 1)
                tone = mix(stage.sky_low * 0.55, stage.sky_low * 0.12, f)
                canvas *= (1 - inside)[..., None]
                canvas += inside[..., None] * tone
        return self._add(op, True)

    def aurora(self, color=None, power=0.5, y=0.22, height=0.2):
        color = self.color if color is None else np.asarray(color, dtype=np.float64)
        wave = render.value_noise(self.rng, WIDTH, 1, 80.0, 3)[0]
        fine = render.value_noise(self.rng, WIDTH, 1, 6.0, 2)[0]

        def op(canvas, xs, ys, stage):
            base = (y + (wave - 0.5) * 0.25) * HEIGHT
            d = (base[None, :] - ys) / (height * HEIGHT)
            curtain = np.clip(d, 0, 1) * np.exp(-np.clip(d, 0, None) * 2.5) * (ys < base[None, :]) * (0.4 + fine[None, :])
            canvas += curtain[..., None] * color * power * 3
        return self._add(op, True)

    # --- сборка картинки -------------------------------------------------------------------

    def _backdrop(self, xs, ys):
        self.horizon = None
        if not self.is_space and self.ground_y is not None:
            forward = self.camera.forward.copy()
            forward[1] = 0
            far = self.camera.eye * np.array([1, 0, 1]) + render.normalize(forward) * 4000.0
            self.horizon = float(self.screen(far)[1])
        if self.is_space:
            v = ys / HEIGHT
            canvas = self.sky_top[None, None, :] * (1 - v[..., None]) + self.sky_low[None, None, :] * v[..., None]
            return canvas.copy()
        horizon = self.horizon if self.horizon is not None else HEIGHT * 0.6
        v = np.clip((horizon - ys) / max(horizon, HEIGHT * 0.5), 0, 1)
        blend = np.exp(-v * 3.2)[..., None]
        canvas = self.sky_top * (1 - blend) + self.sky_low * blend
        # Ниже горизонта — цвет дымки: край земли растворяется в нём.
        below = (ys > horizon)[..., None]
        return np.where(below, self.light.fog, canvas)

    def render(self) -> np.ndarray:
        """Готовая картинка uint8 H×W×3."""
        if self.camera is None:
            self.cam()
        self._setup_light()
        xs, ys = render.grid(WIDTH, HEIGHT)
        canvas = self._backdrop(xs, ys)
        for op in self.back:
            op(canvas, xs, ys, self)
        big = SUPERSAMPLE
        color, glow, cover, _ = render.render(self.scene, self.camera, self.light, WIDTH * big, HEIGHT * big)
        color, glow, cover = render.downsample(color, big), render.downsample(glow, big), render.downsample(cover, big)
        canvas = canvas * (1 - cover[..., None]) + color
        canvas += glow + render.blur(glow, 3) * 0.7 + render.blur(glow, 11) * 0.55 + render.blur(glow, 28) * 0.3
        for op in self.front:
            op(canvas, xs, ys, self)
        # Виньетка и лёгкая общая подкраска цветом фракции в тенях.
        u, v = xs / WIDTH - 0.5, ys / HEIGHT - 0.5
        canvas *= (1 - 0.55 * np.clip(u * u * 1.6 + v * v * 2.2, 0, 1))[..., None]
        canvas += self.color * 0.006
        image = render.tone_map(canvas, self.exposure * 1.15)
        # Немного контраста и насыщенности.
        image = np.clip((image - 0.5) * 1.08 + 0.5, 0, 1)
        grey = image.mean(axis=2, keepdims=True)
        image = np.clip(grey + (image - grey) * 1.12, 0, 1)
        return quantize(image)


def quantize(image: np.ndarray, levels=64) -> np.ndarray:
    """Перевести 0…1 в байты с упорядоченным размытием по ступеням: без полос на небе, а
    младшие биты не шумят и файл остаётся небольшим."""
    h, w = image.shape[:2]
    bayer = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16.0 - 0.47
    tile = np.tile(bayer, (h // 4 + 1, w // 4 + 1))[:h, :w]
    stepped = np.clip(np.floor(image * (levels - 1) + 0.5 + tile[..., None] * 0.9), 0, levels - 1)
    return np.round(stepped * 255.0 / (levels - 1)).astype(np.uint8)
