#!/usr/bin/env python3
"""Проверка звуков по свойствам (послушать их здесь нечем): длительность, пик, RMS,
отсечение, а у петель музыки — шов: скачок между последним и первым отсчётом против
медианного и наибольшего шага внутри петли. Нужны numpy и ffmpeg (для OGG). Запуск из корня репозитория:

    python3 tools/audio/measure.py
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
AUDIO = ROOT / "game" / "assets" / "audio"


def decode(path: Path) -> tuple[np.ndarray, int]:
    if path.suffix == ".wav":
        with wave.open(str(path)) as handle:
            rate = handle.getframerate()
            channels = handle.getnchannels()
            data = np.frombuffer(handle.readframes(handle.getnframes()), "<i2").astype(float) / 32768
        return data.reshape(-1, channels), rate
    ffmpeg = shutil.which("ffmpeg")
    probe = subprocess.run([ffmpeg, "-hide_banner", "-i", str(path)], capture_output=True, text=True).stderr
    channels = 2 if "stereo" in probe else 1
    rate = int(probe.split(" Hz")[0].split(",")[-1].strip())
    raw = subprocess.run([ffmpeg, "-hide_banner", "-loglevel", "error", "-i", str(path), "-f", "s16le",
                          "-acodec", "pcm_s16le", "-"], capture_output=True, check=True).stdout
    data = np.frombuffer(raw, "<i2").astype(float) / 32768
    return data.reshape(-1, channels), rate


def main() -> int:
    problems = 0
    total = 0
    for path in sorted(AUDIO.rglob("*")):
        if path.suffix not in (".ogg", ".wav"):
            continue
        total += path.stat().st_size
        data, rate = decode(path)
        peak = np.max(np.abs(data))
        rms = np.sqrt(np.mean(data ** 2))
        clipped = int(np.sum(np.abs(data) >= 0.999))
        line = (f"{path.relative_to(AUDIO)!s:28} {data.shape[0] / rate:6.2f} s  "
                f"peak {20 * np.log10(peak + 1e-9):6.1f} dB  rms {20 * np.log10(rms + 1e-9):6.1f} dB  "
                f"clipped {clipped}")
        if path.parent.name == "music":
            steps = np.abs(np.diff(data, axis=0))
            step = np.median(steps) + 1e-9
            biggest = np.max(steps) + 1e-9
            seam = np.max(np.abs(data[0] - data[-1]))
            line += f"  seam {seam / step:5.1f}x median step, {seam / biggest:4.2f}x largest step"
            if seam > biggest * 1.5:
                line += "  <-- SEAM"
                problems += 1
        if clipped > 0 or peak < 0.05:
            line += "  <-- LEVEL"
            problems += 1
        print(line)
    print(f"total {total / 1024 / 1024:.2f} MiB, problems: {problems}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
