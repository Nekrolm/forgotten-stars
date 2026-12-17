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

import motion  # noqa: E402
from kit import BAKED, write_glb  # noqa: E402
from materials import MATERIALS  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
ASSET_ROOT = os.path.join(ROOT, "game", "assets")
# Модуль фракции → папка; каждый модуль объявляет словарь UNITS или STRUCTURES.
MODULES = ["wardens", "choir", "remnant", "clans", "structures", "faction_structures", "tabletop", "emblems", "arena"]


def catalogue() -> dict:
    """Ключ — путь файла относительно `game/assets` без расширения."""
    result = {}
    for name in MODULES:
        try:
            module = importlib.import_module(name)
        except ModuleNotFoundError as error:
            if error.name != name:
                raise
            continue
        for key, builder in getattr(module, "UNITS", {}).items():
            result["models/units/" + key] = (name, builder)
        for key, builder in getattr(module, "STRUCTURES", {}).items():
            result["models/structures/" + key] = (name, builder)
        for key, builder in getattr(module, "ASSETS", {}).items():
            result[key] = (name, builder)
    return result


def selected(items: dict, args: list) -> list:
    """Имена из командной строки: полный ключ, его хвост или имя папки (`arena`, `tokens`)."""
    if not args:
        return list(items)
    chosen = []
    for arg in args:
        found = [k for k in items if k == arg or k.endswith("/" + arg) or ("/" + arg + "/") in ("/" + k)]
        if not found:
            print("нет такой модели:", arg)
            return []
        chosen += [k for k in found if k not in chosen]
    return chosen


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    items = catalogue()
    keys = selected(items, args) if args or "--icons" not in sys.argv else []
    if not keys and "--icons" not in sys.argv:
        return 1
    total_bytes = 0
    print(f"{'модель':<34}{'треуг.':>8}{'байт':>9}  габариты (x, y, z)")
    for key in keys:
        group, builder = items[key]
        model = builder()
        if key.startswith("models/units/"):
            model.scale_anchor()
            motion.standard(model)
        if key.startswith(BAKED):
            model.bake(MATERIALS)
        path = os.path.join(ASSET_ROOT, key + ".glb")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        info = write_glb(model, path, MATERIALS)
        total_bytes += info["bytes"]
        unit = key.startswith("models/units/")
        # Бюджет считается по сетке до запекания затенения: оно дробит крупные грани.
        source = getattr(model, "source_triangles", info["triangles"])
        flag = "  (!) вне 500–8000 до запекания" if unit and not 500 <= source <= 8000 else ""
        extra = f"  узлов {info['nodes']}, {'/'.join(info['animations'])}" if info["animations"] else ""
        print(f"{key.removeprefix('models/'):<34}{info['triangles']:>8}{info['bytes']:>9}  {info['size']}{flag}{extra}")
    print(f"всего {total_bytes / 1024:.0f} КБ")
    if "--icons" in sys.argv or not args:
        import icons
        icons.build_all(ASSET_ROOT, {k: v[1] for k, v in items.items()})
    return 0


if __name__ == "__main__":
    sys.exit(main())
