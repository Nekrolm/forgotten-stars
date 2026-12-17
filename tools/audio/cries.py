#!/usr/bin/env python3
"""Боевые кличи фракций: звучат, когда в бою раскрывается или выкладывается боевая карта.

Голоса синтезированы: у каждого голоса гармоники основного тона, а их громкость задаёт
огибающая формант гласной (а, о, у, э, и), которая меняется во времени. Толпа — несколько
таких голосов с разной высотой и разбросом вступления; сверху шум дыхания, удары и звон
доспехов и искусственная реверберация. Чужих записей нет. Запуск из корня репозитория:

    python3 tools/audio/cries.py                     # все кличи
    python3 tools/audio/cries.py --only clans        # одной фракции

У каждой фракции три варианта: `cry_<фракция>.ogg`, `_1`, `_2`; игра выбирает случайный.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import numpy as np

sys.dont_write_bytecode = True  # не оставлять __pycache__ рядом с генератором
sys.path.insert(0, str(Path(__file__).resolve().parent))
from generate import (OUT, RATE, ROOT, TAU, at, band, encoder, env_ad, fm, glide, mix,  # noqa: E402
                      noise, normalise, sine, store, t_axis)

# Форманты гласных крика (Гц): первые четыре и их ширина. Крик ярче речи: F1 выше.
VOWELS = {
    "a": ([800, 1250, 2600, 3500], [110, 120, 160, 250]),
    "o": ([560, 900, 2550, 3450], [90, 100, 150, 250]),
    "u": ([380, 760, 2450, 3400], [80, 100, 150, 250]),
    "e": ([560, 1800, 2600, 3550], [90, 120, 160, 250]),
    "i": ([340, 2250, 3000, 3700], [70, 120, 180, 250]),
}
GAINS = [1.0, 0.75, 0.42, 0.26]


def formant_track(path: list[tuple[float, str]], n: int) -> tuple[np.ndarray, np.ndarray]:
    """Частоты и ширины формант во времени: гласные из `path` (время, гласная) плавно
    перетекают друг в друга. Возвращает массивы формы (4, n)."""
    times = np.array([p[0] for p in path])
    t = np.arange(n) / RATE
    freqs = np.stack([np.interp(t, times, [VOWELS[v][0][j] for _, v in path]) for j in range(4)])
    widths = np.stack([np.interp(t, times, [VOWELS[v][1][j] for _, v in path]) for j in range(4)])
    return freqs, widths


def slow_noise(n: int, seed: int, rate: float) -> np.ndarray:
    """Плавный случайный дрейф около нуля (амплитуда около 1)."""
    steps = max(2, int(n / RATE * rate) + 2)
    points = np.random.default_rng(seed).uniform(-1, 1, steps)
    return np.interp(np.linspace(0, steps - 1, n), np.arange(steps), points)


def voice(f0: np.ndarray, path: list[tuple[float, str]], seed: int, tilt=0.55, shift=1.0,
          growl=0.0, breath=0.12) -> np.ndarray:
    """Один голос: высота `f0` по отсчётам, гласные по `path`. `shift` сдвигает форманты
    (выше — моложе и тоньше голос), `growl` — хрип (модуляция на половине основного тона)."""
    n = f0.size
    rng = np.random.default_rng(seed)
    f0 = f0 * (1 + 0.012 * slow_noise(n, seed + 1, 14) + 0.006 * np.sin(TAU * 5.5 * np.arange(n) / RATE))
    freqs, widths = formant_track(path, n)
    freqs = freqs * shift
    phase = TAU * np.cumsum(f0) / RATE
    out = np.zeros(n)
    top = int(5500 / f0.min())
    for k in range(1, top + 1):
        hk = k * f0
        amp = np.zeros(n)
        for j in range(4):
            amp += GAINS[j] / (1 + ((hk - freqs[j]) / (widths[j] / 2)) ** 2)
        amp *= k ** -tilt * (hk < 6000)
        out += amp * np.sin(k * phase + rng.uniform(0, TAU))
    if growl:
        out *= 1 - growl * (0.5 + 0.5 * np.sin(phase / 2))
    # Дыхание: шум в полосе первых формант.
    air = band(noise(n, seed + 7), 400 * shift, 3500 * shift) * breath
    return out + air * np.abs(out).mean() * 8


def envelope(n: int, attack: float, release: float, hold_end: float | None = None) -> np.ndarray:
    t = np.arange(n) / RATE
    total = n / RATE if hold_end is None else hold_end
    up = np.clip(t / attack, 0, 1) ** 0.7
    down = np.clip((total + release - t) / release, 0, 1) ** 1.6
    return up * down


def shout(seconds: float, contour: list[tuple[float, float]], path: list[tuple[float, str]], seed: int,
          attack=0.05, release=0.25, **kw) -> np.ndarray:
    """Голос с контуром высоты `contour` (время, Гц) и гласными `path`."""
    n = int(seconds * RATE)
    t = np.arange(n) / RATE
    f0 = np.interp(t, [c[0] for c in contour], [c[1] for c in contour])
    return voice(f0, path, seed, **kw) * envelope(n, attack, release, seconds - release)


def crowd(count: int, seed: int, make) -> np.ndarray:
    """Толпа: `make(i, rng)` возвращает голос и задержку вступления в секундах."""
    rng = np.random.default_rng(seed)
    parts = []
    for i in range(count):
        sound, delay = make(i, rng)
        parts.append(at(sound * rng.uniform(0.7, 1.0), delay))
    return mix(*parts) / np.sqrt(count)


def reverb(sig: np.ndarray, seconds: float, mix_level: float, seed: int, bright=4000.0) -> np.ndarray:
    """Искусственная реверберация: свёртка с затухающим отфильтрованным шумом."""
    n = int(seconds * RATE)
    tail = band(noise(n, seed), 150, bright) * np.exp(-6.9 * np.arange(n) / n)
    tail[: int(0.012 * RATE)] = 0  # предзадержка
    tail /= np.sqrt(np.sum(tail ** 2))
    size = sig.size + n
    wet = np.fft.irfft(np.fft.rfft(sig, size) * np.fft.rfft(tail, size), size)
    return mix(sig, wet * mix_level * 3)


def clang(freq: float, seconds: float, seed: int) -> np.ndarray:
    """Металлический лязг: негармоническая частотная модуляция и щелчок шума."""
    t = t_axis(seconds)
    ring = fm(freq, 1.41, 3.0 * env_ad(t.size, 0.001, seconds * 0.5), t) * env_ad(t.size, 0.001, seconds)
    hitn = band(noise(t.size, seed), 2000, 9000) * env_ad(t.size, 0.0005, 0.03)
    return ring * 0.5 + hitn * 0.5


def stomp(seed: int, depth=60.0) -> np.ndarray:
    n = int(0.45 * RATE)
    body = sine(glide(depth * 2, depth, n, 0.4), None) * env_ad(n, 0.002, 0.35)
    grit = band(noise(n, seed), 120, 1200) * env_ad(n, 0.001, 0.08)
    return body + grit * 0.4


# --- Фракции --------------------------------------------------------------------------------

def wardens(variant: int) -> np.ndarray:
    """Стражи: орден, слаженный низкий клич в унисон — «хо-РА!», «ХА!», «у-РА-а»;
    перед ним удар латных сапог и звон щитов."""
    shapes = [
        (0.95, [(0.0, 118), (0.16, 122), (0.24, 138), (0.6, 150), (0.95, 128)],
         [(0.0, "o"), (0.16, "o"), (0.26, "a"), (0.95, "a")]),
        (0.75, [(0.0, 135), (0.25, 152), (0.75, 126)], [(0.0, "a"), (0.75, "a")]),
        (1.1, [(0.0, 112), (0.18, 116), (0.28, 140), (0.7, 148), (1.1, 120)],
         [(0.0, "u"), (0.18, "u"), (0.3, "a"), (1.1, "a")]),
    ]
    seconds, contour, path = shapes[variant]

    def man(i, rng):
        scale = rng.uniform(0.92, 1.08)
        c = [(t, f * scale) for t, f in contour]
        return shout(seconds, c, path, 1000 * variant + i, attack=0.04, release=0.3,
                     shift=rng.uniform(0.93, 1.02), growl=0.25, tilt=0.5), rng.uniform(0, 0.02)
    voices = crowd(7, 50 + variant, man)
    armour = mix(stomp(61 + variant, 55) * 0.8, at(clang(640, 0.5, 62 + variant) * 0.25, 0.01),
                 at(clang(910, 0.4, 63 + variant) * 0.18, 0.02))
    return reverb(mix(armour, at(voices, 0.09)), 1.2, 0.22, 64 + variant)


def choir(variant: int) -> np.ndarray:
    """Хор: исступлённый вопль секты — толпа взвывает вверх от «а» к «и», под ней
    низкий гул резонаторов с биением, длинное эхо."""
    seconds = [1.5, 1.3, 1.7][variant]
    rise = [1.5, 1.35, 1.7][variant]

    def zealot(i, rng):
        high = i % 3 == 0
        base = rng.uniform(260, 360) if high else rng.uniform(120, 175)
        contour = [(0.0, base * 0.85), (0.25, base), (seconds * 0.7, base * rise), (seconds, base * rise * 0.9)]
        path = [(0.0, "a"), (seconds * 0.45, "a"), (seconds * 0.8, "e"), (seconds, "i")]
        return shout(seconds, contour, path, 2000 * variant + i, attack=0.12, release=0.4,
                     shift=1.15 if high else 1.0, growl=0.35, tilt=0.45), rng.uniform(0, 0.12)
    voices = crowd(10, 70 + variant, zealot)
    t = t_axis(seconds + 0.3)
    hum = sum(np.sin(TAU * f * t) for f in (73.4, 77.8, 110.0)) * envelope(t.size, 0.3, 0.6)
    hum *= 0.5 + 0.5 * np.sin(TAU * 7 * t) ** 2
    return reverb(mix(voices, hum * 0.06), 2.2, 0.38, 80 + variant, bright=5000)


def remnant(variant: int) -> np.ndarray:
    """Ашар: не крик, а светлый выдох — шёпот множества голосов на «ха-а», над ним
    высокий тихий напев и звон стекла квинтами."""
    seconds = [1.3, 1.1, 1.5][variant]
    root = [659.3, 587.3, 740.0][variant]
    n = int(seconds * RATE)
    whisper = np.zeros(n)
    for j, (low, high) in enumerate([(700, 1400), (1100, 1500), (2300, 3000)]):
        whisper += band(noise(n, 90 + variant * 3 + j), low, high, soft=0.15) * GAINS[j]
    whisper *= envelope(n, 0.08, seconds * 0.6)

    def light(i, rng):
        f = root * [1.0, 1.5, 2.0][i % 3] / 2 * rng.uniform(0.997, 1.003)
        return shout(seconds, [(0, f), (seconds, f * 1.02)], [(0, "u"), (seconds, "o")], 3000 * variant + i,
                     attack=0.2, release=0.6, shift=1.3, tilt=1.4, breath=0.4), rng.uniform(0, 0.1)
    hum = crowd(6, 95 + variant, light)
    chimes = mix(*[at(fm(root * k, 3.5, 1.2, t_axis(1.2)) * env_ad(int(1.2 * RATE), 0.002, 1.1) * 0.3, d)
                   for k, d in ((2.0, 0.0), (3.0, 0.07), (4.0, 0.15))])
    return reverb(mix(whisper * 0.5, hum * 0.8, chimes * 0.35), 2.4, 0.45, 99 + variant, bright=8000)


def clans(variant: int) -> np.ndarray:
    """Кланы: шумная орава орёт вразнобой «о-О-АА!», кто-то улюлюкает, гремит железо,
    рычит мотор."""
    seconds = [1.3, 1.1, 1.5][variant]

    def brawler(i, rng):
        base = rng.uniform(100, 210)
        if i % 5 == 4:  # улюлюканье: быстрый взлёт вверх
            contour = [(0, base * 1.4), (0.35, base * 2.6), (0.5, base * 2.2), (seconds * 0.8, base * 2.8)]
            path = [(0, "u"), (0.35, "u"), (0.45, "i"), (seconds * 0.8, "i")]
            return shout(seconds * 0.8, contour, path, 4000 * variant + i, release=0.15,
                         shift=1.1, tilt=0.5), rng.uniform(0.1, 0.3)
        contour = [(0, base * 0.9), (0.2, base * 1.1), (0.5, base * 1.35), (seconds, base * 1.05)]
        path = [(0, "o"), (0.2, "o"), (0.4, "a"), (seconds, "a")]
        return shout(seconds, contour, path, 4000 * variant + i, attack=0.06, release=0.35,
                     shift=rng.uniform(0.9, 1.1), growl=rng.uniform(0.3, 0.6), tilt=0.45), rng.uniform(0, 0.22)
    voices = crowd(14, 110 + variant, brawler)
    rng = np.random.default_rng(120 + variant)
    junk = mix(*[at(clang(rng.uniform(300, 900), 0.35, 121 + variant * 9 + k) * 0.3, rng.uniform(0, seconds * 0.7))
                 for k in range(5)])
    t = t_axis(seconds)
    rev = glide(38, 62, t.size, 0.6)
    engine = band(np.sign(sine(rev, None)) * (0.6 + 0.4 * np.sin(TAU * 23 * t)), 40, 900)
    engine *= envelope(t.size, 0.15, 0.4)
    return reverb(mix(voices, junk, engine * 0.12), 1.0, 0.2, 130 + variant)


FACTIONS = {"wardens": wardens, "choir": choir, "remnant": remnant, "clans": clans}
VARIANTS = 3
PEAK_DB = -5


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", help="только эти фракции через запятую")
    parser.add_argument("--wav", action="store_true", help="не сжимать в OGG")
    args = parser.parse_args()
    ffmpeg = None if args.wav else encoder()
    only = set(args.only.split(",")) if args.only else None
    for faction, make in FACTIONS.items():
        if only and faction not in only:
            continue
        for variant in range(VARIANTS):
            name = f"cry_{faction}" + (f"_{variant}" if variant else "")
            target = store(OUT / "sfx" / name, normalise(make(variant), PEAK_DB), ffmpeg, 4)
            print(f"{target.relative_to(ROOT)}  {target.stat().st_size // 1024} KiB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
