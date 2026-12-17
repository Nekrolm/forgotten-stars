#!/usr/bin/env python3
"""Оркестровая музыка игры: партитуры в коде, звучание — банк FluidR3 GM через FluidSynth.

Ноты всех петель записаны здесь же (свои мелодии и гармонии проекта). Скрипт собирает из
них MIDI, отдаёт FluidSynth с банком инструментов FluidR3 GM (Frank Wen, лицензия MIT,
подробнее в `game/assets/CREDITS.md`) и пишет готовые петли в `game/assets/audio/music/`.
Запуск из корня репозитория:

    python3 tools/audio/orchestra.py                 # все петли
    python3 tools/audio/orchestra.py --only map      # одна
    python3 tools/audio/orchestra.py --midi /tmp/m   # ещё и MIDI-файлы для правки

Нужны numpy, ffmpeg с libvorbis и fluidsynth; банк ищется в `/usr/share/sounds/sf2/FluidR3_GM.sf2`
(пакет `fluid-soundfont-gm`) или по пути из переменной `SOUNDFONT`.

Петля без шва: партитура звучит трижды подряд, и в файл идёт второй проход. Его начало уже
слышит хвосты реверберации конца петли, так что последний отсчёт переходит в первый так же,
как переходил бы при повторе.
"""

from __future__ import annotations

import argparse
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import wave
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

sys.dont_write_bytecode = True  # не оставлять __pycache__ рядом с генератором
sys.path.insert(0, str(Path(__file__).resolve().parent))
from generate import OUT, RATE, ROOT, encoder, seamless, store  # noqa: E402

SOUNDFONT = Path(os.environ.get("SOUNDFONT", "/usr/share/sounds/sf2/FluidR3_GM.sf2"))
TICKS = 480

# Инструменты General MIDI (номера программ с нуля).
STRINGS, SLOW_STRINGS, TREMOLO, PIZZICATO, HARP = 48, 49, 44, 45, 46
CHOIR, OOHS, SYNTH_STRINGS = 52, 53, 50
TRUMPET, TROMBONE, TUBA, HORN, BRASS = 56, 57, 58, 60, 61
TIMPANI, TAIKO, BELLS, GLOCKEN = 47, 116, 14, 9
SAW_LEAD, SWEEP_PAD, WARM_PAD, SYNTH_BASS = 81, 95, 89, 38
DRUMS = 9  # канал ударных

# Ударные канала 10.
KICK, SNARE, SNARE2, TOM_LOW, TOM_MID, TOM_HIGH = 36, 38, 40, 41, 45, 48
HAT, OPEN_HAT, CRASH, CRASH2, CHINA, RIDE = 42, 46, 49, 57, 52, 51


# --- Партитура ------------------------------------------------------------------------------

@dataclass
class Part:
    """Один голос оркестра: канал, инструмент, громкость, панорама, посыл в реверберацию."""
    channel: int
    program: int
    volume: int = 100
    pan: int = 64
    reverb: int = 70
    events: list = field(default_factory=list)  # (тик, порядок, байты)

    def note(self, beat: float, length: float, pitch: int, velocity: int) -> None:
        start = int(round(beat * TICKS))
        end = start + max(1, int(round(length * TICKS)))
        velocity = int(max(1, min(127, velocity)))
        self.events.append((start, 1, bytes([0x90 | self.channel, pitch, velocity])))
        self.events.append((end, 0, bytes([0x80 | self.channel, pitch, 0])))

    def chord(self, beat: float, length: float, pitches, velocity: int) -> None:
        for p in pitches:
            self.note(beat, length, p, velocity)

    def control(self, beat: float, number: int, value: int) -> None:
        self.events.append((int(round(beat * TICKS)), 0, bytes([0xB0 | self.channel, number, int(value)])))

    def swell(self, beat: float, length: float, start: int, end: int, steps: int = 16) -> None:
        """Плавное изменение выразительности (CC 11): крещендо и диминуэндо."""
        for i in range(steps + 1):
            k = i / steps
            self.control(beat + length * k, 11, round(start + (end - start) * k))


class Score:
    def __init__(self, bpm: float, bars: int):
        self.bpm = bpm
        self.bars = bars
        self.parts: list[Part] = []

    @property
    def beats(self) -> int:
        return self.bars * 4

    @property
    def seconds(self) -> float:
        return self.beats * 60.0 / self.bpm

    def part(self, program: int, volume=100, pan=64, reverb=70, channel: int | None = None) -> Part:
        if channel is None:
            used = {p.channel for p in self.parts}
            channel = next(c for c in range(16) if c != DRUMS and c not in used)
        part = Part(channel, program, volume, pan, reverb)
        self.parts.append(part)
        return part

    def drums(self, volume=100, reverb=50) -> Part:
        part = Part(DRUMS, 0, volume, 64, reverb)
        self.parts.append(part)
        return part

    def midi(self, repeats: int) -> bytes:
        """Файл MIDI формата 0: партитура `repeats` раз подряд."""
        loop = self.beats * TICKS
        events = [(0, -1, bytes([0xFF, 0x51, 3]) + int(60_000_000 / self.bpm).to_bytes(3, "big"))]
        for part in self.parts:
            setup = [(7, part.volume), (10, part.pan), (91, part.reverb), (93, 0), (11, 127)]
            for number, value in setup:
                events.append((0, -1, bytes([0xB0 | part.channel, number, value])))
            if part.channel != DRUMS:
                events.append((0, -1, bytes([0xC0 | part.channel, part.program])))
            for r in range(repeats):
                for tick, order, data in part.events:
                    events.append((tick + r * loop, order, data))
        end = repeats * loop + 8 * TICKS
        events.sort(key=lambda e: (e[0], e[1]))
        body = bytearray()
        last = 0
        for tick, _order, data in events:
            body += varlen(tick - last) + data
            last = tick
        body += varlen(end - last) + bytes([0xFF, 0x2F, 0])
        header = b"MThd" + struct.pack(">IHHH", 6, 0, 1, TICKS)
        return header + b"MTrk" + struct.pack(">I", len(body)) + bytes(body)


def varlen(value: int) -> bytes:
    out = [value & 0x7F]
    value >>= 7
    while value:
        out.append(0x80 | (value & 0x7F))
        value >>= 7
    return bytes(reversed(out))


class Humanise:
    """Детерминированный разброс силы нажатия: повторы не звучат машинно."""

    def __init__(self, seed: int):
        self.rng = np.random.default_rng(seed)

    def __call__(self, velocity: float, spread: float = 6) -> int:
        return int(round(velocity + self.rng.uniform(-spread, spread)))


# --- Гармония -------------------------------------------------------------------------------

NAMES = {"C": 0, "Db": 1, "D": 2, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6, "G": 7, "Ab": 8,
         "A": 9, "Bb": 10, "B": 11}


def chord_tones(name: str) -> tuple[int, list[int]]:
    """Корень (класс высоты) и классы высот трезвучия: `Dm`, `Bb`, `A`, `Bsus`."""
    minor = name.endswith("m")
    sus = name.endswith("sus")
    root_name = name[:-1] if minor else name[:-3] if sus else name
    root = NAMES[root_name]
    third = 5 if sus else 3 if minor else 4
    return root, [root, (root + third) % 12, (root + 7) % 12]


def in_range(pc: int, low: int, high: int) -> int:
    """Ближайшая к середине диапазона нота класса `pc`."""
    centre = (low + high) / 2
    options = [pc + 12 * k for k in range(11) if low <= pc + 12 * k <= high]
    return min(options, key=lambda n: abs(n - centre))


def bass(name: str, low=31, high=43) -> int:
    root, _ = chord_tones(name)
    return in_range(root, low, high)


def voicing(name: str, previous: list[int] | None, low=55, high=72, size=3) -> list[int]:
    """Голоса аккорда в диапазоне, ближайшие к предыдущему аккорду (плавное ведение)."""
    _, pcs = chord_tones(name)
    candidates = sorted(n for n in range(low, high + 1) if n % 12 in pcs)
    best, best_cost = None, None
    for i in range(len(candidates) - size + 1):
        option = candidates[i:i + size]
        if {n % 12 for n in option} != set(pcs) and size >= 3:
            continue
        cost = 0 if previous is None else sum(abs(a - b) for a, b in zip(option, previous))
        if previous is None:
            cost = abs(sum(option) / size - (low + high) / 2)
        if best_cost is None or cost < best_cost:
            best, best_cost = option, cost
    return best


def voiced(progression: list[str], low=55, high=72) -> list[list[int]]:
    out, prev = [], None
    for name in progression:
        prev = voicing(name, prev, low, high)
        out.append(prev)
    return out


def melody(part: Part, start_beat: float, phrase, velocity: float, h: Humanise, transpose=0,
           legato=0.95) -> None:
    """Мелодия из пар (нота, длительность в долях); `None` — пауза."""
    beat = start_beat
    for pitch, length in phrase:
        if pitch is not None:
            accent = 6 if beat % 4 == 0 else 0
            part.note(beat, length * legato, pitch + transpose, h(velocity + accent, 4))
        beat += length


def timpani_roll(part: Part, beat: float, length: float, pitch: int, v0: int, v1: int) -> None:
    """Дробь литавр: тридцать вторые с крещендо, удар на следующей доле — отдельно."""
    steps = int(length * 8)
    for i in range(steps):
        part.note(beat + i / 8, 0.12, pitch, round(v0 + (v1 - v0) * i / max(1, steps - 1)))


# --- Карта сектора и меню -------------------------------------------------------------------

# Тема сектора: на ней построены карта и меню (пары «нота MIDI, длительность в долях»).
THEME_A = [[(62, 1.5), (64, .5), (65, 1), (69, 1)], [(70, 2), (69, 1), (65, 1)],
           [(69, 1.5), (67, .5), (65, 1), (72, 1)], [(72, 2), (70, 1), (67, 1)],
           [(69, 1.5), (70, .5), (69, 1), (74, 1)], [(74, 2), (72, 1), (70, 1)],
           [(70, 1.5), (69, .5), (67, 1), (70, 1)], [(69, 4)]]
THEME_B = [[(65, 1), (70, 1), (74, 2)], [(72, 1.5), (70, .5), (69, 2)],
           [(67, 1), (70, 1), (74, 1.5), (72, .5)], [(69, 4)],
           [(70, 1), (74, 1), (77, 2)], [(76, 1.5), (74, .5), (72, 2)],
           [(72, 1), (69, 1), (65, 1), (69, 1)], [(73, 2), (76, 2)]]
THEME_END = THEME_A[:4] + [[(70, 1.5), (69, .5), (67, 1), (70, 1)], [(74, 2), (72, 1), (70, 1)],
                           [(69, 2), (73, 2)], [(76, 2), (73, 1), (69, 1)]]
THEME_A_CHORDS = ["Dm", "Bb", "F", "C", "Dm", "Bb", "Gm", "A"]
THEME_END_CHORDS = ["Dm", "Bb", "F", "C", "Gm", "Bb", "A", "A"]


def menu_theme() -> Score:
    """Меню: та же тема сектора, медленнее (60 ударов в минуту) и короче, 16 тактов (64 с).

    Первая половина — струнные и хор без ударных, вторая — тема у валторн и тромбонов
    с литаврами, затихающая к повтору.
    """
    s = Score(60, 16)
    h = Humanise(41)
    progression = THEME_A_CHORDS + THEME_END_CHORDS
    strings = s.part(SLOW_STRINGS, 104, 64, 90)
    low = s.part(STRINGS, 108, 50, 80)
    choir = s.part(OOHS, 88, 76, 110)
    horns = s.part(HORN, 108, 54, 90)
    trombones = s.part(TROMBONE, 84, 74, 80)
    harp = s.part(HARP, 80, 90, 90)
    timp = s.part(TIMPANI, 100, 64, 80)
    voices = voiced(progression, 55, 70)
    for bar, name in enumerate(progression):
        beat = bar * 4
        low.note(beat, 3.95, bass(name, 33, 45), h(70))
        choir.chord(beat, 3.95, voices[bar], h(52 if bar < 8 else 60))
        arp = [voices[bar][0] - 12, voices[bar][0], voices[bar][1], voices[bar][2]]
        for i, pitch in enumerate(arp):
            harp.note(beat + i, 1.5, pitch, h(54 if i == 0 else 44))
        if bar >= 8:
            strings.chord(beat, 3.95, voices[bar][:2], h(56))
            timp.note(beat, 1.5, bass(name, 38, 50), h(80 if bar % 2 == 0 else 64))
    for bar, phrase in enumerate(THEME_A):
        melody(strings, bar * 4, phrase, 72, h, legato=1.0)
    for bar, phrase in enumerate(THEME_END):
        melody(horns, 32 + bar * 4, phrase, 88, h)
        melody(trombones, 32 + bar * 4, phrase, 66, h, transpose=-12)
    timpani_roll(timp, 15 * 4, 3, 45, 40, 80)
    choir.swell(32, 24, 100, 120)
    choir.swell(56, 8, 120, 90)
    return s


def map_theme() -> Score:
    """Карта: торжественная тема в ре миноре, 72 удара в минуту, 32 такта (около 107 с).

    A (1–8): валторны ведут тему над хором и низкими струнными. A' (9–16): струнные
    подхватывают ход восьмыми, вступают литавры и тромбоны. B (17–24): светлая середина в
    си-бемоль мажоре, тему поёт хор, арфа перебирает аккорды. A'' (25–32): вся медь и
    литавры, тема октавой выше; последний такт — доминанта, возвращающая к началу.
    Медь держится в мягкой динамике: тема торжественная, но не трубит без передышки.
    """
    s = Score(72, 32)
    h = Humanise(11)
    a = THEME_A_CHORDS
    b = ["Bb", "F", "Gm", "Dm", "Bb", "C", "F", "A"]
    progression = a + a + b + THEME_END_CHORDS
    low = s.part(STRINGS, 112, 48, 80)
    cellos = s.part(SLOW_STRINGS, 96, 56, 80)
    upper = s.part(STRINGS, 92, 80, 85)
    choir = s.part(CHOIR, 84, 70, 100)
    horns = s.part(HORN, 112, 52, 90)
    trombones = s.part(TROMBONE, 88, 76, 80)
    tuba = s.part(TUBA, 82, 64, 70)
    harp = s.part(HARP, 84, 90, 80)
    timp = s.part(TIMPANI, 110, 64, 80)
    bells = s.part(BELLS, 64, 40, 110)
    kit = s.drums(84, 90)

    voices = voiced(progression, 55, 70)
    high = voiced(progression, 64, 79)
    for bar, name in enumerate(progression):
        beat = bar * 4
        section = bar // 8
        root = bass(name, 33, 45)
        # Низ: контрабасы и виолончели держат корень, в A' и A'' — с октавой.
        low.note(beat, 3.95, root, h(70 + 12 * (section in (1, 3))))
        if section in (1, 3):
            low.note(beat, 3.95, root - 12 if root - 12 >= 28 else root + 12, h(64))
        cellos.chord(beat, 3.95, voices[bar][:2], h(52 if section == 0 else 60))
        # Хор: аккорд на весь такт, дышит крещендо внутри фразы.
        choir.chord(beat, 3.95, voices[bar], h(46 + 8 * (section == 3)))
        if section in (1, 3):
            # Ход струнных восьмыми: торжественная пульсация «та — та-та».
            tones = high[bar]
            figure = [(0, 1, tones[0]), (1, .5, tones[1]), (1.5, .5, tones[2]),
                      (2, 1, tones[1]), (3, .5, tones[2]), (3.5, .5, tones[0] + 12)]
            for offset, length, pitch in figure:
                upper.note(beat + offset, length * 0.8, pitch, h(70 if offset in (0, 2) else 58))
            # Литавры на сильные доли, тромбоны — половинными.
            timp.note(beat, 0.9, bass(name, 38, 50), h(92 if bar % 2 == 0 else 80))
            timp.note(beat + 2, 0.9, bass(name, 38, 50), h(68))
            trombones.chord(beat, 1.9, voices[bar], h(60 + 10 * (section == 3)))
            trombones.chord(beat + 2, 1.9, voices[bar], h(52 + 10 * (section == 3)))
            tuba.note(beat, 3.9, root, h(66 + 8 * (section == 3)))
        if section == 2:
            # Середина: арфа перебирает аккорд восьмыми снизу вверх.
            arp = [voices[bar][0] - 12, voices[bar][0], voices[bar][1], voices[bar][2],
                   voices[bar][0] + 12, voices[bar][2], voices[bar][1], voices[bar][0]]
            for i, pitch in enumerate(arp):
                harp.note(beat + i * 0.5, 0.9, pitch, h(62 if i % 4 == 0 else 50))
            timp.note(beat, 1.5, bass(name, 38, 50), h(52))
        if bar % 8 == 0:
            bells.note(beat, 3.0, in_range(chord_tones(name)[0], 74, 86), h(60))
            if section in (1, 3):
                kit.note(beat, 2, CRASH, h(70 if section == 3 else 56))

    # Тема: A — валторны; A' — валторны и тромбоны вторым голосом; B — хор и струнные;
    # A'' — валторны с медью октавой ниже и струнные октавой выше.
    for bar, phrase in enumerate(THEME_A):
        melody(horns, bar * 4, phrase, 78, h)
        melody(horns, 32 + bar * 4, phrase, 86, h)
    for bar, phrase in enumerate(THEME_B):
        melody(upper, 64 + bar * 4, phrase, 72, h, legato=1.0)
        melody(horns, 64 + bar * 4, phrase, 58, h, transpose=-12)
    for bar, phrase in enumerate(THEME_END):
        melody(horns, 96 + bar * 4, phrase, 96, h)
        melody(trombones, 96 + bar * 4, phrase, 74, h, transpose=-12)
        melody(upper, 96 + bar * 4, phrase, 70, h, transpose=12)

    # Дроби литавр в концах фраз: на доминанте перед новой частью и перед повтором.
    for bar in (7, 15, 23, 31):
        timpani_roll(timp, bar * 4 + 2, 2, 45, 40, 96)
    choir.swell(0, 32, 90, 110)
    choir.swell(32, 32, 100, 120)
    choir.swell(64, 32, 96, 110)
    choir.swell(96, 28, 110, 127)
    choir.swell(124, 4, 127, 92)
    return s


# --- Бой в пустоте --------------------------------------------------------------------------

def void_battle() -> Score:
    """Бой в пустоте: 140 ударов в минуту, ми минор, 32 такта (около 55 с).

    Холодный и быстрый: струнные бегут шестнадцатыми, синтезаторный бас пульсирует
    восьмыми, пилообразное арпеджио блестит сверху, медь бьёт синкопами. A (1–8) — нагнетание
    без мелодии; B (9–16) — вступают медь и тема валторн; C (17–24) — хор и широкая тема на
    до мажоре; D (25–32) — всё вместе и дробь к доминанте си мажор перед повтором.
    """
    s = Score(140, 32)
    h = Humanise(21)
    a = ["Em", "Em", "C", "C", "Am", "Am", "B", "B"]
    c = ["C", "D", "Em", "Em", "C", "D", "B", "B"]
    progression = a + a + c + a
    theme = [[(64, 1.5), (67, 1.5), (71, 1)], [(69, 2), (67, 1), (66, 1)],
             [(64, 1.5), (67, 1.5), (72, 1)], [(71, 4)],
             [(69, 1.5), (72, 1.5), (76, 1)], [(74, 2), (72, 1), (71, 1)],
             [(71, 1.5), (69, 1.5), (66, 1)], [(63, 2), (66, 2)]]
    wide = [[(72, 3), (71, 1)], [(69, 3), (66, 1)], [(67, 2), (71, 2)], [(76, 4)],
            [(76, 3), (74, 1)], [(74, 2), (78, 2)], [(75, 3), (71, 1)], [(78, 2), (75, 2)]]

    strings = s.part(STRINGS, 100, 70, 60)
    low_strings = s.part(STRINGS, 104, 50, 60)
    synth_bass = s.part(SYNTH_BASS, 92, 64, 30)
    saw = s.part(SAW_LEAD, 54, 96, 90)
    pad = s.part(SWEEP_PAD, 70, 40, 110)
    brass = s.part(BRASS, 100, 60, 70)
    horns = s.part(HORN, 112, 50, 85)
    choir = s.part(CHOIR, 84, 76, 110)
    timp = s.part(TIMPANI, 108, 64, 70)
    kit = s.drums(96, 40)

    voices = voiced(progression, 55, 71)
    for bar, name in enumerate(progression):
        beat = bar * 4
        section = bar // 8
        root = bass(name, 28, 40)
        tones = voices[bar]
        # Струнные: шестнадцатые по звукам аккорда (кроме самого начала — там восьмые).
        pattern = [tones[0], tones[1], tones[2], tones[1]] * 4
        step = 0.5 if section == 0 and bar < 4 else 0.25
        for i in range(int(4 / step)):
            accent = 76 if i % (4 if step == .25 else 2) == 0 else 58
            strings.note(beat + i * step, step * 0.7, pattern[i % 16] + 12, h(accent, 5))
        # Бас: восьмые с октавой на слабых, контрабасы держат корень.
        for i in range(8):
            synth_bass.note(beat + i * 0.5, 0.4, root + (12 if i % 2 else 0), h(84 if i % 2 == 0 else 70))
        low_strings.note(beat, 3.9, root, h(72))
        pad.chord(beat, 3.95, tones, h(50))
        # Арпеджио синтезатора — тихие быстрые блики в верхнем регистре.
        if section != 2:
            arp = [tones[0] + 24, tones[2] + 12, tones[1] + 24, tones[2] + 24]
            for i in range(16):
                saw.note(beat + i * 0.25, 0.15, arp[i % 4], h(52 if i % 4 == 0 else 40))
        # Ударные: бочка «качает», малый барабан на 2 и 4, хэт шестнадцатыми.
        for i in range(16):
            pos = beat + i * 0.25
            if i in (0, 6, 8, 11) or (section == 3 and i == 14):
                kit.note(pos, 0.2, KICK, h(100 if i in (0, 8) else 82))
            if i in (4, 12) and bar >= 4:
                kit.note(pos, 0.2, SNARE2, h(96))
            if bar >= 2:
                kit.note(pos, 0.1, HAT, h(58 if i % 2 == 0 else 40))
        if section in (1, 3):
            # Медь — синкопы: «раз», «два-и», «четыре».
            for offset, length in ((0, 0.75), (1.5, 0.75), (3, 0.5)):
                brass.chord(beat + offset, length, tones, h(84 if offset == 0 else 72))
            timp.note(beat, 0.5, bass(name, 40, 52), h(100))
            timp.note(beat + 1.5, 0.5, bass(name, 40, 52), h(80))
        if section == 2:
            choir.chord(beat, 3.95, tones, h(68))
            low_strings.note(beat, 3.9, root + 12, h(60))
            timp.note(beat, 1, bass(name, 40, 52), h(84))
            kit.note(beat + 2, 0.5, TOM_LOW, h(80))
        if bar % 8 == 0:
            kit.note(beat, 2, CRASH, h(96))
        if bar % 4 == 3:
            # Сбивка томов в конце каждых четырёх тактов.
            for i, tom in enumerate([TOM_HIGH, TOM_HIGH, TOM_MID, TOM_MID, TOM_LOW, TOM_LOW]):
                kit.note(beat + 2.5 + i * 0.25, 0.2, tom, h(76 + i * 4))

    for bar, phrase in enumerate(theme):
        melody(horns, 32 + bar * 4, phrase, 92, h)
        melody(horns, 96 + bar * 4, phrase, 100, h)
        melody(brass, 96 + bar * 4, phrase, 70, h, transpose=-12)
    for bar, phrase in enumerate(wide):
        melody(horns, 64 + bar * 4, phrase, 96, h, legato=1.0)
        melody(strings, 64 + bar * 4, phrase, 66, h, transpose=12, legato=1.0)
    timpani_roll(timp, 31 * 4, 4, 47, 50, 110)
    kit.note(31 * 4 + 3.5, 0.5, CHINA, h(84))
    strings.swell(0, 16, 80, 127)
    return s


# --- Бой на мире ----------------------------------------------------------------------------

def ground_battle() -> Score:
    """Бой на мире: 104 удара в минуту, до минор, 32 такта (около 74 с).

    Тяжёлый и земной: военные барабаны (тайко, большой барабан, томы), марш малого барабана,
    низкая медь твердит рубленый мотив, струнные дрожат тремоло, низкий хор выкрикивает
    акценты. A (1–8) — барабаны и мотив меди; B (9–16) — вступает тема валторн; C (17–24) —
    хор поёт протяжно над тремоло; D (25–32) — всё вместе, к доминанте соль мажор.
    """
    s = Score(104, 32)
    h = Humanise(31)
    a = ["Cm", "Cm", "Ab", "Ab", "Bb", "Bb", "G", "G"]
    b = ["Cm", "Cm", "Ab", "Ab", "Fm", "Fm", "G", "G"]
    c = ["Ab", "Ab", "Eb", "Eb", "Bb", "Bb", "Cm", "Cm"]
    d = ["Ab", "Ab", "Bb", "Bb", "G", "G", "G", "G"]
    progression = a + b + c + d
    theme = [[(60, 3), (63, 1)], [(67, 2), (65, 1), (63, 1)], [(68, 3), (67, 1)], [(65, 2), (63, 2)],
             [(65, 3), (67, 1)], [(68, 2), (70, 2)], [(71, 3), (67, 1)], [(62, 2), (67, 2)]]
    hymn = [[(72, 4)], [(70, 2), (68, 2)], [(67, 4)], [(70, 2), (75, 2)],
            [(74, 3), (72, 1)], [(70, 2), (65, 2)], [(67, 4)], [(63, 2), (67, 2)]]

    tremolo = s.part(TREMOLO, 96, 76, 70)
    low = s.part(STRINGS, 108, 52, 60)
    trombones = s.part(TROMBONE, 104, 70, 60)
    tuba = s.part(TUBA, 100, 58, 50)
    horns = s.part(HORN, 116, 48, 85)
    choir = s.part(CHOIR, 92, 64, 100)
    taiko = s.part(TAIKO, 118, 54, 60)
    timp = s.part(TIMPANI, 110, 72, 70)
    kit = s.drums(104, 50)

    voices = voiced(progression, 53, 68)
    # Мотив меди восьмыми: от корня аккорда (смещения в полутонах, `None` — пауза).
    riff = [0, 0, None, 0, 3, None, 0, -2]
    for bar, name in enumerate(progression):
        beat = bar * 4
        section = bar // 8
        root = bass(name, 31, 43)
        tones = voices[bar]
        tremolo.chord(beat, 3.95, tones, h(56 if section != 2 else 64))
        low.note(beat, 3.9, root, h(76))
        tuba.note(beat, 1.9, root, h(80))
        tuba.note(beat + 2, 1.9, root, h(70))
        # Рубленый мотив тромбонов — во всех частях, кроме хоровой середины.
        if section != 2:
            for i, shift in enumerate(riff):
                if shift is not None:
                    pitch = in_range((chord_tones(name)[0] + shift) % 12, 43, 55)
                    trombones.note(beat + i * 0.5, 0.4, pitch, h(90 if i in (0, 4) else 76))
        # Тайко и большой барабан: «БУМ . . бум | БУМ . бум бум».
        for offset, strength in ((0, 112), (1.5, 84), (2, 104), (3, 80), (3.5, 88)):
            taiko.note(beat + offset, 0.5, 48 if offset in (0, 2) else 52, h(strength))
        for offset in (0, 2):
            kit.note(beat + offset, 0.3, KICK, h(104))
        # Марш малого барабана шестнадцатыми, с дробью к концу такта.
        if section != 2 or bar % 2 == 1:
            for i, v in enumerate([0, 0, 30, 0, 100, 0, 34, 30, 0, 30, 0, 0, 100, 44, 60, 76]):
                if v:
                    kit.note(beat + i * 0.25, 0.15, SNARE, h(v))
        timp.note(beat, 0.8, bass(name, 38, 50), h(96 if bar % 2 == 0 else 84))
        if section == 2:
            choir.chord(beat, 3.95, [p + 7 if i == 0 else p for i, p in enumerate(tones)], h(70))
        else:
            # Хор выкрикивает удары: короткие аккорды на «раз» и «три-и».
            for offset in (0, 2.5):
                choir.chord(beat + offset, 0.45, [p - 12 for p in tones], h(84 if offset == 0 else 72))
        if bar % 8 == 0:
            kit.note(beat, 2, CRASH, h(100))
            kit.note(beat, 2, CRASH2, h(84))
        if bar % 4 == 3:
            for i, tom in enumerate([TOM_MID, TOM_MID, TOM_LOW, TOM_LOW]):
                kit.note(beat + 3 + i * 0.25, 0.2, tom, h(88 + i * 4))

    for bar, phrase in enumerate(theme):
        melody(horns, 32 + bar * 4, phrase, 96, h)
        melody(horns, 96 + bar * 4, phrase, 106, h)
        melody(tremolo, 96 + bar * 4, phrase, 76, h, transpose=12)
    for bar, phrase in enumerate(hymn):
        melody(horns, 64 + bar * 4, phrase, 84, h, legato=1.0)
        melody(choir, 64 + bar * 4, phrase, 78, h, legato=1.0)
    for bar in (7, 15, 23, 31):
        timpani_roll(timp, bar * 4 + 2, 2, 43, 50, 112)
    return s


MUSIC = {
    "menu": menu_theme,
    "map": map_theme,
    "combat_void": void_battle,
    "combat_ground": ground_battle,
}


# --- Сборка ---------------------------------------------------------------------------------

def render(score: Score, fluidsynth: str) -> np.ndarray:
    """Стерео-петля: второй из трёх проходов, со швом, сглаженным перекрёстным затуханием."""
    with tempfile.TemporaryDirectory() as tmp:
        mid = Path(tmp) / "score.mid"
        wav = Path(tmp) / "score.wav"
        mid.write_bytes(score.midi(3))
        subprocess.run([fluidsynth, "-ni", "-q", "-g", "0.5", "-r", str(RATE), "-F", str(wav),
                        "-o", "synth.reverb.room-size=0.75", "-o", "synth.reverb.width=1.0",
                        "-o", "synth.reverb.level=0.8", "-o", "synth.chorus.active=0",
                        "-o", "synth.cpu-cores=1",
                        str(SOUNDFONT), str(mid)], check=True)
        with wave.open(str(wav)) as handle:
            channels = handle.getnchannels()
            width = handle.getsampwidth()
            raw = handle.readframes(handle.getnframes())
    data = np.frombuffer(raw, "<i2" if width == 2 else "<i4").astype(float)
    data = data.reshape(-1, channels) / (32768.0 if width == 2 else 2 ** 31)
    length = int(round(score.seconds * RATE))
    overlap = int(0.25 * RATE)
    second = data[length:2 * length + overlap]
    return np.stack([seamless(second[:, c], length, overlap) for c in range(2)], axis=1)


def master(data: np.ndarray, peak_db=-1.0, loudness_db=-17.0) -> np.ndarray:
    """Громкость петель выравнивается по RMS; пики мягко сжимаются, чтобы не клиповать."""
    rms = np.sqrt(np.mean(data ** 2))
    data = data * (10 ** (loudness_db / 20) / max(rms, 1e-9))
    ceiling = 10 ** (peak_db / 20)
    return np.tanh(data / ceiling) * ceiling


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", help="только эти петли через запятую")
    parser.add_argument("--midi", help="папка, куда положить MIDI-файлы партитур")
    args = parser.parse_args()
    fluidsynth = shutil.which("fluidsynth")
    ffmpeg = encoder()
    if fluidsynth is None or ffmpeg is None or not SOUNDFONT.exists():
        print("нужны fluidsynth, ffmpeg с libvorbis и банк FluidR3_GM.sf2 (см. docs/audio.md)")
        return 1
    only = set(args.only.split(",")) if args.only else None
    for name, compose in MUSIC.items():
        if only and name not in only:
            continue
        score = compose()
        if args.midi:
            Path(args.midi).mkdir(parents=True, exist_ok=True)
            (Path(args.midi) / f"{name}.mid").write_bytes(score.midi(1))
        target = store(OUT / "music" / name, master(render(score, fluidsynth)), ffmpeg, 4)
        print(f"{target.relative_to(ROOT)}  {score.seconds:.1f} s  {target.stat().st_size // 1024} KiB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
