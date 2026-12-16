#!/usr/bin/env python3
"""Процедурные звуки и музыка игры: короткие синтезированные эффекты и петли фона.

Чужих записей нет: всё собирается из синусов, частотной модуляции и отфильтрованного шума.
Результат детерминирован (фиксированные зёрна шума). Запуск из корня репозитория:

    python3 tools/audio/generate.py            # всё в game/assets/audio/
    python3 tools/audio/generate.py --wav      # без сжатия, только WAV

Нужен numpy. Если есть ffmpeg с libvorbis, файлы сжимаются в OGG Vorbis, иначе остаются
моно-WAV. Пути и как заменить звук своим — в docs/audio.md.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 32000
ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "game" / "assets" / "audio"
TAU = 2.0 * np.pi


# --- Строительные блоки ---------------------------------------------------------------------

def t_axis(seconds: float) -> np.ndarray:
    return np.arange(int(seconds * RATE)) / RATE


def env_ad(n: int, attack: float, decay: float) -> np.ndarray:
    """Быстрая атака и экспоненциальный спад; `decay` — время спада до -60 дБ."""
    t = np.arange(n) / RATE
    a = np.clip(t / max(attack, 1e-4), 0.0, 1.0)
    d = np.exp(-6.9 * np.maximum(t - attack, 0.0) / max(decay, 1e-4))
    return a * d


def env_swell(n: int, rise: float, fall: float) -> np.ndarray:
    t = np.arange(n) / RATE
    total = n / RATE
    up = np.clip(t / rise, 0, 1) ** 2
    down = np.clip((total - t) / fall, 0, 1) ** 1.5
    return up * down


def noise(n: int, seed: int) -> np.ndarray:
    return np.random.default_rng(seed).uniform(-1.0, 1.0, n)


def band(signal: np.ndarray, low: float, high: float, soft: float = 0.3) -> np.ndarray:
    """Полосовой фильтр в частотной области с мягкими краями."""
    spectrum = np.fft.rfft(signal)
    freqs = np.fft.rfftfreq(signal.size, 1.0 / RATE)
    lo = 1.0 / (1.0 + (np.maximum(low, 1.0) / np.maximum(freqs, 1.0)) ** (2.0 / soft))
    hi = 1.0 / (1.0 + (freqs / high) ** (2.0 / soft))
    return np.fft.irfft(spectrum * lo * hi, signal.size)


def sweep_noise(n: int, seed: int, f0: float, f1: float, width: float = 0.6) -> np.ndarray:
    """Шум, чья полоса скользит от f0 к f1: смесь нескольких полос с перекрёстными весами."""
    raw = noise(n, seed)
    steps = 8
    out = np.zeros(n)
    pos = np.linspace(0.0, 1.0, n)
    for i in range(steps):
        k = i / (steps - 1)
        centre = f0 * (f1 / f0) ** k
        part = band(raw, centre * (1 - width / 2), centre * (1 + width / 2))
        weight = np.clip(1.0 - np.abs(pos - k) * (steps - 1), 0.0, 1.0)
        out += part * weight
    return out


def sine(freq, t: np.ndarray, phase: float = 0.0) -> np.ndarray:
    if np.ndim(freq) == 0:
        return np.sin(TAU * freq * t + phase)
    return np.sin(TAU * np.cumsum(freq) / RATE + phase)


def fm(carrier: float, ratio: float, index, t: np.ndarray) -> np.ndarray:
    return np.sin(TAU * carrier * t + index * np.sin(TAU * carrier * ratio * t))


def glide(f0: float, f1: float, n: int, curve: float = 1.0) -> np.ndarray:
    k = np.linspace(0.0, 1.0, n) ** curve
    return f0 * (f1 / f0) ** k


def pad(sig: np.ndarray, before: float = 0.0, after: float = 0.0) -> np.ndarray:
    return np.concatenate([np.zeros(int(before * RATE)), sig, np.zeros(int(after * RATE))])


def mix(*parts: np.ndarray) -> np.ndarray:
    n = max(p.size for p in parts)
    out = np.zeros(n)
    for p in parts:
        out[: p.size] += p
    return out


def at(sig: np.ndarray, seconds: float) -> np.ndarray:
    return pad(sig, before=seconds)


def echo(sig: np.ndarray, delay: float, feedback: float, taps: int = 4) -> np.ndarray:
    out = pad(sig, after=delay * taps)
    step = int(delay * RATE)
    for i in range(1, taps + 1):
        out[i * step: i * step + sig.size] += sig * feedback ** i
    return out


def normalise(sig: np.ndarray, peak_db: float) -> np.ndarray:
    peak = np.max(np.abs(sig))
    if peak <= 0:
        return sig
    # Края плавно гасятся, чтобы не было щелчков.
    fade = min(int(0.004 * RATE), sig.size // 4)
    sig = sig.copy()
    sig[:fade] *= np.linspace(0, 1, fade)
    sig[-fade:] *= np.linspace(1, 0, fade)
    return sig / peak * 10 ** (peak_db / 20)


# --- Эффекты --------------------------------------------------------------------------------

def tick(freq: float, seconds: float = 0.05, seed: int = 1) -> np.ndarray:
    t = t_axis(seconds)
    body = sine(freq, t) * env_ad(t.size, 0.001, seconds * 0.8)
    click = band(noise(t.size, seed), freq * 1.5, freq * 6) * env_ad(t.size, 0.0005, 0.012)
    return body * 0.7 + click * 0.5


def ui_click() -> np.ndarray:
    return tick(1450, 0.06, 3)


def ui_hover() -> np.ndarray:
    t = t_axis(0.05)
    return sine(2600, t) * env_ad(t.size, 0.002, 0.04) * 0.4


def whoosh(seconds: float, f0: float, f1: float, seed: int) -> np.ndarray:
    n = int(seconds * RATE)
    return sweep_noise(n, seed, f0, f1) * env_swell(n, seconds * 0.45, seconds * 0.5)


def order_place() -> np.ndarray:
    air = whoosh(0.22, 900, 2400, 11) * 0.5
    knock = at(mix(tick(420, 0.12, 12), tick(210, 0.14, 13) * 0.6), 0.19)
    return mix(air, knock)


def order_reveal() -> np.ndarray:
    flip = whoosh(0.16, 2000, 5000, 21) * 0.45
    t = t_axis(0.9)
    chime = (fm(880, 2.0, 1.2 * env_ad(t.size, 0.002, 0.5), t) * env_ad(t.size, 0.004, 0.8)
             + sine(1320, t) * env_ad(t.size, 0.004, 0.5) * 0.3)
    return mix(flip, at(chime * 0.55, 0.1))


def order_defer() -> np.ndarray:
    n = int(0.45 * RATE)
    tone = sine(glide(700, 260, n), None) * env_ad(n, 0.01, 0.4) * 0.35
    return mix(whoosh(0.4, 3000, 600, 31) * 0.5, tone)


def move_ship() -> np.ndarray:
    n = int(0.9 * RATE)
    engine = band(noise(n, 41), 80, 900) * env_swell(n, 0.35, 0.45)
    hum = sine(glide(70, 110, n), None) * env_swell(n, 0.3, 0.4) * 0.5
    return engine * 0.8 + hum


def move_ground() -> np.ndarray:
    parts = []
    for i in range(4):
        n = int(0.12 * RATE)
        thump = sine(glide(120, 55, n, 0.5), None) * env_ad(n, 0.002, 0.1)
        grit = band(noise(n, 50 + i), 300, 1800) * env_ad(n, 0.001, 0.05) * 0.4
        parts.append(at((thump + grit) * (0.9 - i * 0.12), 0.13 * i))
    return mix(*parts)


def build() -> np.ndarray:
    parts = []
    for i, f in enumerate([180, 240, 320]):
        parts.append(at(tick(f, 0.18, 60 + i) * 0.8, 0.12 * i))
    n = int(0.8 * RATE)
    rise = sine(glide(220, 660, n, 0.7), None) * env_swell(n, 0.5, 0.25) * 0.25
    return mix(*parts, at(rise, 0.1))


def purchase() -> np.ndarray:
    n = int(0.9 * RATE)
    t = t_axis(0.9)
    shimmer = sum(sine(f * glide(1.0, 1.5, n), None) * 0.2 for f in (660, 990, 1320, 1760))
    shimmer *= env_swell(n, 0.35, 0.5) * (0.6 + 0.4 * sine(18, t))
    sparkle = band(noise(n, 71), 4000, 9000) * env_swell(n, 0.4, 0.4) * 0.25
    return shimmer + sparkle


def dice_throw() -> np.ndarray:
    rng = np.random.default_rng(81)
    parts = []
    for i in range(9):
        when = 0.02 + i * 0.045 + rng.uniform(0, 0.02)
        freq = rng.uniform(1800, 3200)
        parts.append(at(tick(freq, 0.04, 82 + i) * rng.uniform(0.4, 0.9), when))
    return mix(*parts)


def dice_land() -> np.ndarray:
    n = int(0.22 * RATE)
    thud = sine(glide(160, 70, n, 0.4), None) * env_ad(n, 0.001, 0.18)
    clack = tick(2200, 0.05, 91) * 0.6
    return mix(thud * 0.8, clack, at(tick(2600, 0.04, 92) * 0.35, 0.07))


def card_play() -> np.ndarray:
    swish = whoosh(0.25, 3000, 7000, 101) * 0.7
    snap = at(band(noise(int(0.03 * RATE), 102), 1500, 6000) * env_ad(int(0.03 * RATE), 0.0005, 0.02), 0.22)
    return mix(swish, snap)


def card_draw() -> np.ndarray:
    return mix(whoosh(0.18, 4000, 2000, 111) * 0.6, at(whoosh(0.18, 4200, 2200, 112) * 0.4, 0.09))


def hit() -> np.ndarray:
    n = int(0.35 * RATE)
    body = sine(glide(140, 45, n, 0.3), None) * env_ad(n, 0.001, 0.3)
    crack = band(noise(n, 121), 600, 5000) * env_ad(n, 0.0005, 0.12)
    return body * 0.8 + crack * 0.6


def rout() -> np.ndarray:
    n = int(0.6 * RATE)
    t = t_axis(0.6)
    wobble = sine(glide(520, 180, n), None) * (0.7 + 0.3 * sine(9, t)) * env_ad(n, 0.01, 0.55)
    return wobble * 0.45


def destroy() -> np.ndarray:
    n = int(1.6 * RATE)
    boom = sine(glide(90, 32, n, 0.4), None) * env_ad(n, 0.002, 1.2)
    rumble = band(noise(n, 131), 40, 400) * env_ad(n, 0.005, 1.4)
    crack = band(noise(n, 132), 800, 6000) * env_ad(n, 0.001, 0.25)
    return boom * 0.9 + rumble * 1.4 + crack * 0.5


def storm() -> np.ndarray:
    n = int(1.6 * RATE)
    t = t_axis(1.6)
    wind = sweep_noise(n, 141, 300, 1400, 0.4) * env_swell(n, 0.6, 0.8)
    crackle = band(noise(n, 142), 3000, 8000) * (noise(n, 143) > 0.985) * 3.0 * env_swell(n, 0.3, 0.6)
    whine = sine(glide(400, 650, n), None) * 0.08 * env_swell(n, 0.7, 0.6) * (0.5 + 0.5 * sine(3, t))
    return wind * 0.9 + crackle * 0.08 + whine


def blip(freq: float, seconds: float = 0.12, ratio: float = 2.0, index: float = 1.5) -> np.ndarray:
    t = t_axis(seconds)
    return fm(freq, ratio, index * env_ad(t.size, 0.001, seconds * 0.6), t) * env_ad(t.size, 0.002, seconds)


def income() -> np.ndarray:
    return mix(*[at(blip(f, 0.16) * 0.5, i * 0.06) for i, f in enumerate([988, 1175, 1480])])


def asset() -> np.ndarray:
    return mix(blip(784, 0.18, 3.0, 1.0) * 0.5, at(blip(1175, 0.22, 3.0, 1.0) * 0.45, 0.07))


def bell(freq: float, seconds: float, ratio: float = 1.4, index: float = 2.5) -> np.ndarray:
    t = t_axis(seconds)
    e = env_ad(t.size, 0.003, seconds)
    return fm(freq, ratio, index * e, t) * e


def objective() -> np.ndarray:
    notes = [784, 988, 1175, 1568]
    return echo(mix(*[at(bell(f, 0.9, 2.0, 1.4) * 0.35, i * 0.08) for i, f in enumerate(notes)]), 0.18, 0.3, 3)


def round_banner() -> np.ndarray:
    gong = mix(bell(110, 3.0, 1.41, 3.0) * 0.7, bell(220, 2.4, 2.76, 1.5) * 0.25)
    n = gong.size
    swell = band(noise(n, 151), 60, 600) * env_swell(n, 0.4, 2.4) * 0.6
    return gong + swell


def phase() -> np.ndarray:
    return mix(bell(523, 0.9, 2.0, 1.0) * 0.4, at(bell(784, 1.0, 2.0, 1.0) * 0.35, 0.1))


def first_player() -> np.ndarray:
    return mix(bell(659, 0.7, 2.0, 0.8) * 0.4, at(bell(880, 0.9, 2.0, 0.8) * 0.4, 0.12))


def combat_start() -> np.ndarray:
    n = int(2.2 * RATE)
    boom = sine(glide(70, 40, n, 0.5), None) * env_ad(n, 0.003, 1.6)
    t = t_axis(2.2)
    brass = sum(np.sign(sine(f, t)) * 0.08 for f in (110, 164.8, 220)) 
    brass = band(brass, 80, 1600) * env_swell(n, 0.5, 1.2)
    return boom * 0.9 + brass * 0.8


def capture() -> np.ndarray:
    notes = [523, 659, 784]
    return mix(*[at(blip(f, 0.3, 1.0, 2.0) * 0.4, i * 0.1) for i, f in enumerate(notes)])


def scheme() -> np.ndarray:
    n = int(1.3 * RATE)
    t = t_axis(1.3)
    tones = sum(sine(f, t) * 0.15 for f in (370, 554, 831)) * (0.6 + 0.4 * sine(6, t))
    return tones * env_swell(n, 0.4, 0.8) + band(noise(n, 161), 5000, 10000) * env_swell(n, 0.5, 0.6) * 0.15


def victory() -> np.ndarray:
    notes = [523, 659, 784, 1047]
    parts = [at(bell(f, 2.5, 1.0, 1.2) * 0.3, i * 0.18) for i, f in enumerate(notes)]
    n = int(3.2 * RATE)
    t = t_axis(3.2)
    chord = sum(sine(f, t) * 0.08 for f in (261.6, 329.6, 392.0)) * env_swell(n, 0.8, 1.5)
    return mix(*parts, at(chord, 0.6))


def defeat() -> np.ndarray:
    notes = [392, 349, 311, 262]
    parts = [at(bell(f, 1.8, 1.0, 0.8) * 0.3, i * 0.3) for i, f in enumerate(notes)]
    n = int(3.0 * RATE)
    t = t_axis(3.0)
    drone = (sine(130.8, t) + sine(155.6, t) * 0.6) * 0.12 * env_swell(n, 1.0, 1.5)
    return mix(*parts, drone)


SFX = {
    "ui_click": (ui_click, -10),
    "ui_hover": (ui_hover, -20),
    "order_place": (order_place, -8),
    "order_reveal": (order_reveal, -7),
    "order_defer": (order_defer, -8),
    "move_ship": (move_ship, -9),
    "move_ground": (move_ground, -9),
    "build": (build, -8),
    "purchase": (purchase, -9),
    "dice_throw": (dice_throw, -7),
    "dice_land": (dice_land, -7),
    "card_play": (card_play, -8),
    "card_draw": (card_draw, -10),
    "hit": (hit, -6),
    "rout": (rout, -9),
    "destroy": (destroy, -4),
    "storm": (storm, -8),
    "income": (income, -9),
    "asset": (asset, -9),
    "objective": (objective, -6),
    "round_banner": (round_banner, -5),
    "phase": (phase, -10),
    "first_player": (first_player, -9),
    "combat_start": (combat_start, -4),
    "capture": (capture, -7),
    "scheme": (scheme, -8),
    "victory": (victory, -4),
    "defeat": (defeat, -5),
}


# --- Музыка: петли --------------------------------------------------------------------------

MUSIC_RATE = RATE


def voice(freq: float, t: np.ndarray, harmonics: int, bright: np.ndarray, detune: float, seed: int) -> np.ndarray:
    """Мягкий «пилообразный» голос из гармоник; `bright` (0..1) открывает верхние."""
    rng = np.random.default_rng(seed)
    out = np.zeros(t.size)
    for k in range(1, harmonics + 1):
        weight = (1.0 / k) * np.clip(bright * harmonics - k + 1.5, 0.0, 1.0)
        for d in (-detune, detune):
            out += weight * np.sin(TAU * freq * k * (1 + d) * t + rng.uniform(0, TAU))
    return out * 0.5


def chord_track(t: np.ndarray, chords: list[list[float]], length: float, bright_rate: float, seed: int,
                harmonics: int = 6, detune: float = 0.003) -> np.ndarray:
    """Аккорды сменяются плавно; яркость дышит медленным колебанием (целое число периодов)."""
    out = np.zeros(t.size)
    span = length / len(chords)
    bright = 0.35 + 0.25 * np.sin(TAU * bright_rate * t / length)
    for i, chord in enumerate(chords):
        # Окно аккорда — приподнятый косинус шириной в два отрезка, по кругу.
        centre = (i + 0.5) * span
        phase_pos = ((t - centre + length / 2) % length) - length / 2
        window = np.clip(np.cos(np.pi * phase_pos / (2 * span)), 0.0, 1.0) ** 2
        for j, f in enumerate(chord):
            out += voice(f, t, harmonics, bright, detune, seed + i * 10 + j) * window
    return out


def seamless(signal: np.ndarray, length: int, overlap: int) -> np.ndarray:
    """Петля без шва: хвост после конца петли вкладывается в её начало с перекрёстным
    затуханием, поэтому последний отсчёт переходит в первый без скачка."""
    out = signal[:length].copy()
    k = np.linspace(0.0, 1.0, overlap)
    fade_in = np.sin(k * np.pi / 2)
    fade_out = np.cos(k * np.pi / 2)
    out[:overlap] = out[:overlap] * fade_in + signal[length:length + overlap] * fade_out
    return out


def stereo_loop(render, seconds: float, seed: int) -> np.ndarray:
    overlap = 3.0
    t = np.arange(int((seconds + overlap) * MUSIC_RATE)) / MUSIC_RATE
    left = render(t, seconds, seed)
    right = render(t, seconds, seed + 1000)
    length = int(seconds * MUSIC_RATE)
    ov = int(overlap * MUSIC_RATE)
    return np.stack([seamless(left, length, ov), seamless(right, length, ov)], axis=1)


def hz(midi: float) -> float:
    return 440.0 * 2 ** ((midi - 69) / 12)


def menu_music(t: np.ndarray, length: float, seed: int) -> np.ndarray:
    # Медленные аккорды: ре минор, си-бемоль, фа, до — спокойный простор.
    chords = [[hz(n) for n in c] for c in ([50, 57, 62, 65], [46, 53, 58, 62], [53, 60, 65, 69], [48, 55, 60, 64])]
    pad_track = chord_track(t, chords, length, 3, seed)
    shimmer = band(noise(t.size, seed + 5), 3000, 7000) * 0.02 * (0.5 + 0.5 * np.sin(TAU * 2 * t / length))
    sub = np.sin(TAU * hz(38) * t) * 0.15
    return pad_track * 0.22 + shimmer + sub


def map_music(t: np.ndarray, length: float, seed: int) -> np.ndarray:
    # Дрон на ля с медленно меняющимися верхними голосами: фон для раздумий над картой.
    drone = voice(hz(45), t, 5, 0.4 + 0.1 * np.sin(TAU * 2 * t / length), 0.002, seed) * 0.35
    fifth = voice(hz(52), t, 4, 0.3 + 0.1 * np.sin(TAU * 3 * t / length), 0.002, seed + 1) * 0.2
    chords = [[hz(n) for n in c] for c in ([64, 69, 72], [62, 67, 71], [60, 64, 69], [62, 65, 69])]
    upper = chord_track(t, chords, length, 2, seed + 7, harmonics=3, detune=0.004) * 0.09
    air = band(noise(t.size, seed + 9), 1500, 5000) * 0.012
    return drone + fifth + upper + air


def combat_music(t: np.ndarray, length: float, seed: int) -> np.ndarray:
    # Тревожный низкий дрон и мерные удары: 90 ударов в минуту, целое число тактов в петле.
    beat = 60.0 / 90.0
    drone = voice(hz(38), t, 7, 0.45 + 0.2 * np.sin(TAU * 4 * t / length), 0.004, seed) * 0.3
    tension = voice(hz(39), t, 4, 0.3 + 0.0 * t, 0.003, seed + 1) * 0.08
    out = drone + tension
    hits = np.zeros(t.size)
    n = int(0.4 * MUSIC_RATE)
    kick = np.sin(TAU * np.cumsum(glide(110, 42, n, 0.35)) / MUSIC_RATE) * env_ad(n, 0.002, 0.35)
    tom = np.sin(TAU * np.cumsum(glide(180, 90, n, 0.4)) / MUSIC_RATE) * env_ad(n, 0.002, 0.25)
    pattern = [1.0, 0.0, 0.45, 0.0, 0.8, 0.0, 0.45, 0.35]
    step = beat / 2
    count = int(round(length / step))
    for i in range(count + int(3.0 / step) + 1):
        start = int((i * step + step / 2) * MUSIC_RATE)
        weight = pattern[i % len(pattern)]
        if weight <= 0 or start >= t.size:
            continue
        sound = kick if i % 4 == 0 else tom
        end = min(t.size, start + n)
        hits[start:end] += sound[: end - start] * weight
    return out + hits * 0.35


def sequence(t: np.ndarray, length: float, step: float, pattern: list, make) -> np.ndarray:
    """Ритм по кругу: на шаге `i` звучит `make(pattern[i % len])`, если там не `None`.
    Шагов в петле целое число, и рисунок продолжается за её конец (на перекрёстное затухание
    шва), поэтому петля сходится без сбоя ритма."""
    out = np.zeros(t.size)
    count = int(round(length / step))
    for i in range(count + int(3.5 / step) + 1):
        value = pattern[i % len(pattern)]
        start = int(i * step * MUSIC_RATE)
        if value is None or start >= t.size:
            continue
        sound = make(value, i)
        end = min(t.size, start + sound.size)
        out[start:end] += sound[: end - start]
    return out


def drum(f0: float, f1: float, seconds: float, decay: float, seed: int, grit: float) -> np.ndarray:
    """Низкий барабан: тон, скользящий вниз, с хлопком шума в начале."""
    n = int(seconds * MUSIC_RATE)
    body = np.sin(TAU * np.cumsum(glide(f0, f1, n, 0.35)) / MUSIC_RATE) * env_ad(n, 0.002, decay)
    slap = band(noise(n, seed), 200, 1800) * env_ad(n, 0.001, 0.05) * grit
    return body + slap


def snare(seconds: float, seed: int, bright: float = 1.0) -> np.ndarray:
    n = int(seconds * MUSIC_RATE)
    rattle = band(noise(n, seed), 1200, 6500 * bright) * env_ad(n, 0.001, seconds * 0.8)
    tone = np.sin(TAU * 190 * np.arange(n) / MUSIC_RATE) * env_ad(n, 0.001, 0.06)
    return rattle * 0.8 + tone * 0.3


def ground_combat_music(t: np.ndarray, length: float, seed: int) -> np.ndarray:
    # Наземный бой: тяжёлая низкая перкуссия и маршевый шаг, 96 ударов в минуту, ре минор.
    # Низкие «медные» голоса твердят короткий мотив восьмыми, под ними дрон; малый барабан
    # отбивает марш с дробью в конце каждой четвёртой доли такта.
    beat = 60.0 / 96.0
    eighth = beat / 2
    sixteenth = beat / 4
    drone = voice(hz(38), t, 6, 0.4 + 0.15 * np.sin(TAU * 2 * t / length), 0.003, seed) * 0.22
    # Большой барабан и томы: «БУМ . . бум | БУМ . бум .» по восьмым.
    big = drum(70, 34, 0.9, 0.7, seed + 3, 0.6)
    tom = drum(120, 62, 0.5, 0.35, seed + 4, 0.4)
    kicks = [1.0, None, None, 0.55, 0.9, None, 0.5, None]
    low = sequence(t, length, eighth, kicks,
                   lambda w, i: (big if i % 8 in (0, 4) else tom) * w)
    # Марш малого барабана по шестнадцатым: акценты на 2 и 4, тихие удары между ними.
    hits = [None, None, 0.12, None, 1.0, None, 0.15, 0.1, None, 0.12, None, None, 1.0, 0.2, 0.35, 0.55]
    sn = [snare(0.18, seed + 20 + k) for k in range(4)]
    march = sequence(t, length, sixteenth, hits, lambda w, i: sn[i % 4] * w)
    # Мотив низкой меди: ре, ре, фа, ре, до, ре, ля(низ), ре — по восьмым, затем вариант.
    notes = [38, 38, 41, 38, 36, 38, 33, 38, 38, 38, 41, 43, 41, 40, 38, None]
    m = int(eighth * 0.9 * MUSIC_RATE)
    tt = np.arange(m) / MUSIC_RATE
    brass_env = env_ad(m, 0.012, eighth * 1.6)

    def brass(note: int, i: int) -> np.ndarray:
        bright = np.full(m, 0.55 if i % 8 == 0 else 0.4)
        return voice(hz(note), tt, 7, bright, 0.004, seed + 40 + note) * brass_env
    riff = sequence(t, length, eighth, notes, brass)
    # Каждый второй такт мотив звучит и октавой выше, тише: нарастание.
    swell = 0.5 + 0.5 * np.sin(TAU * 4 * t / length - np.pi / 2)
    out = drone + low * 0.5 + march * 0.22 + riff * 0.2 * (0.8 + 0.4 * swell)
    # Мягкое насыщение срезает пики ударов: петля звучит не тише карты.
    return np.tanh(out / 0.4) * 0.4


def void_combat_music(t: np.ndarray, length: float, seed: int) -> np.ndarray:
    # Бой в пустоте: холодные широкие пэды и бегущее арпеджио шестнадцатыми, 122 удара в
    # минуту, ми минор. Пульс баса восьмыми «дышит» под долю, сверху тихий хэт. Левый и
    # правый каналы считаются с разным зерном: эхо арпеджио у них разной длины — шире.
    beat = 60.0 / 122.0
    sixteenth = beat / 4
    right = (seed // 1000) % 2 == 1
    chords = [[hz(n) for n in c] for c in ([52, 59, 64, 67, 71], [48, 55, 60, 64, 71],
                                           [50, 57, 62, 66, 69], [47, 54, 59, 62, 66])]
    pads = chord_track(t, chords, length, 2, seed + 5, harmonics=3, detune=0.007) * 0.075
    # Арпеджио: звуки аккорда текущей четверти петли, вверх и вниз.
    span = length / len(chords)
    shape = [0, 2, 3, 4, 3, 2, 1, 2]
    n = int(0.22 * MUSIC_RATE)
    tt = np.arange(n) / MUSIC_RATE
    pluck_env = env_ad(n, 0.002, 0.18)

    def pluck(index: int, i: int) -> np.ndarray:
        chord = chords[int((i * sixteenth) // span) % len(chords)]
        freq = chord[index] * 2
        accent = 1.0 if i % 4 == 0 else 0.7
        return np.sin(TAU * freq * tt + 1.2 * np.sin(TAU * freq * 2.0 * tt) * pluck_env) * pluck_env * accent
    arp = sequence(t, length, sixteenth, shape, pluck)
    arp = echo(arp, sixteenth * (3 if right else 2), 0.35, 3)[: t.size]
    # Бас восьмыми: корень аккорда, с провалом громкости на каждой доле (как под «качели»).
    m = int(beat / 2 * MUSIC_RATE)
    bt = np.arange(m) / MUSIC_RATE
    bass_env = env_ad(m, 0.03, beat * 0.9)

    def bass(_value: int, i: int) -> np.ndarray:
        root = chords[int((i * beat / 2) // span) % len(chords)][0] / 2
        return (np.sin(TAU * root * bt) + 0.3 * np.sin(TAU * root * 2 * bt)) * bass_env
    pulse = sequence(t, length, beat / 2, [1], bass)
    hat_n = int(0.05 * MUSIC_RATE)
    hats = [band(noise(hat_n, seed + 60 + k), 6000, 12000) * env_ad(hat_n, 0.001, 0.035) for k in range(2)]
    hat = sequence(t, length, sixteenth, [0.5, 0.2, 1.0, 0.2], lambda w, i: hats[i % 2] * w)
    shimmer = band(noise(t.size, seed + 9), 4000, 9000) * 0.008 * (0.5 + 0.5 * np.sin(TAU * 2 * t / length))
    out = pads + arp * 0.09 + pulse * 0.2 + hat * 0.035 + shimmer
    return np.tanh(out / 0.3) * 0.3


MUSIC = {
    "menu": (menu_music, 48.0, 501),
    "map": (map_music, 56.0, 601),
    "combat": (combat_music, 32.0, 701),
    # 16 тактов по 4 доли при 96 и 122 ударах в минуту: целое число тактов в петле.
    "combat_ground": (ground_combat_music, 16 * 4 * 60.0 / 96.0, 801),
    "combat_void": (void_combat_music, 16 * 4 * 60.0 / 122.0, 901),
}


# --- Запись ---------------------------------------------------------------------------------

def write_wav(path: Path, data: np.ndarray) -> None:
    clipped = np.clip(data, -1.0, 1.0)
    pcm = (clipped * 32767).astype("<i2")
    channels = 1 if pcm.ndim == 1 else pcm.shape[1]
    with wave.open(str(path), "wb") as handle:
        handle.setnchannels(channels)
        handle.setsampwidth(2)
        handle.setframerate(RATE)
        handle.writeframes(pcm.tobytes())


def encoder() -> str | None:
    ffmpeg = shutil.which("ffmpeg")
    if ffmpeg is None:
        return None
    listing = subprocess.run([ffmpeg, "-hide_banner", "-encoders"], capture_output=True, text=True).stdout
    return ffmpeg if "libvorbis" in listing else None


def store(path_no_ext: Path, data: np.ndarray, ffmpeg: str | None, quality: int) -> Path:
    path_no_ext.parent.mkdir(parents=True, exist_ok=True)
    for old in path_no_ext.parent.glob(path_no_ext.name + ".*"):
        if old.suffix in (".wav", ".ogg"):
            old.unlink()
    if ffmpeg is None:
        target = path_no_ext.with_suffix(".wav")
        write_wav(target, data)
        return target
    target = path_no_ext.with_suffix(".ogg")
    with tempfile.TemporaryDirectory() as tmp:
        wav = Path(tmp) / "in.wav"
        write_wav(wav, data)
        subprocess.run([ffmpeg, "-hide_banner", "-loglevel", "error", "-y", "-i", str(wav),
                        "-c:a", "libvorbis", "-q:a", str(quality), "-map_metadata", "-1",
                        "-fflags", "+bitexact", "-flags:a", "+bitexact", str(target)], check=True)
    return target


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--wav", action="store_true", help="не сжимать в OGG")
    parser.add_argument("--only", help="только эти звуки через запятую")
    args = parser.parse_args()
    ffmpeg = None if args.wav else encoder()
    only = set(args.only.split(",")) if args.only else None
    total = 0
    for name, (make, peak) in SFX.items():
        if only and name not in only:
            continue
        target = store(OUT / "sfx" / name, normalise(make(), peak), ffmpeg, 4)
        total += target.stat().st_size
        print(f"{target.relative_to(ROOT)}  {target.stat().st_size // 1024} KiB")
    for name, (render, seconds, seed) in MUSIC.items():
        if only and name not in only:
            continue
        data = stereo_loop(render, seconds, seed)
        data = data / np.max(np.abs(data)) * 10 ** (-3 / 20)
        target = store(OUT / "music" / name, data, ffmpeg, 3)
        total += target.stat().st_size
        print(f"{target.relative_to(ROOT)}  {target.stat().st_size // 1024} KiB")
    print(f"total {total / 1024 / 1024:.2f} MiB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
