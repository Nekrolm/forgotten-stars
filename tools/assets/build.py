#!/usr/bin/env python3
"""Сборка всех моделей игры из кода.

    python3 tools/assets/build.py            # все модели
    python3 tools/assets/build.py watcher    # только названные
    python3 tools/assets/build.py --list     # таблица: треугольники, размер файла, габариты

Модели пишутся в `game/assets/models/units/<id>.glb` и `game/assets/models/structures/<kind>.glb`.
Сборка детерминирована: повторный запуск даёт те же файлы байт в байт.
"""

import importlib
import os
import sys

# Кэш байт-кода не пишем: каталог сборки остаётся чистым для git.
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kit import write_glb  # noqa: E402
from materials import MATERIALS  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
MODELS = os.path.join(ROOT, "game", "assets", "models")
# Модуль фракции → папка; каждый модуль объявляет словарь UNITS или STRUCTURES.
MODULES = ["wardens", "choir", "remnant", "clans", "structures"]


def catalogue() -> dict:
    result = {}
    for name in MODULES:
        try:
            module = importlib.import_module(name)
        except ModuleNotFoundError as error:
            if error.name != name:
                raise
            continue
        for key, builder in getattr(module, "UNITS", {}).items():
            result[key] = ("units", name, builder)
        for key, builder in getattr(module, "STRUCTURES", {}).items():
            result[key] = ("structures", name, builder)
    return result


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    items = catalogue()
    unknown = [a for a in args if a not in items]
    if unknown:
        print("нет такой модели:", ", ".join(unknown))
        return 1
    total_bytes = 0
    print(f"{'модель':<20}{'набор':<12}{'треуг.':>8}{'байт':>9}  габариты (x, y, z)")
    for key, (folder, group, builder) in items.items():
        if args and key not in args:
            continue
        model = builder()
        path = os.path.join(MODELS, folder, key + ".glb")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        info = write_glb(model, path, MATERIALS)
        total_bytes += info["bytes"]
        flag = "" if 500 <= info["triangles"] <= 5000 else "  (!) вне 500–5000"
        print(f"{key:<20}{group:<12}{info['triangles']:>8}{info['bytes']:>9}  {info['size']}{flag}")
    print(f"всего {total_bytes / 1024:.0f} КБ")
    return 0


if __name__ == "__main__":
    sys.exit(main())
