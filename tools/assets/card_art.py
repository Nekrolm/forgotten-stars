#!/usr/bin/env python3
"""Картинки карт: `game/assets/cards/<идентификатор карты>.png`.

    python3 tools/assets/card_art.py                   # все карты
    python3 tools/assets/card_art.py requiem tithe     # только названные
    python3 tools/assets/card_art.py --sheet /tmp/cards  # ещё и листы для просмотра
    python3 tools/assets/card_art.py --check           # у каждой карты есть картинка, лишних нет

Список карт берётся из `content/combat.toml`, `content/order_upgrades.toml` и
`content/events.toml`; сцена карты — функция с её именем в `card_scenes.py`, а если такой
нет, сцена по умолчанию из данных карты. Картинка 512×320 рисуется программным рендером
(`render.py`) из тех же моделей, что лежат в `game/assets/models`: Godot и видеокарта не
нужны, повторный запуск даёт те же файлы байт в байт. После полной сборки печатается
самая похожая пара картинок: слишком близкие пары — повод развести сцены."""

import os
import re
import sys
import zlib

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np  # noqa: E402

import build  # noqa: E402
import card_scenes  # noqa: E402
import card_stage  # noqa: E402
import render  # noqa: E402

ROOT = build.ROOT
OUT = os.path.join(build.ASSET_ROOT, "cards")
SOURCES = [("combat.toml", "card", "combat"), ("order_upgrades.toml", "upgrade", "order"), ("events.toml", "event", "event")]


def cards() -> list:
    """Карты из данных игры: идентификатор, вид, фракция, отряды, приказ. Файлы читаются
    построчно: в них многострочные таблицы, которые разбирает не всякая библиотека."""
    result = []
    for file_name, header, kind in SOURCES:
        text = open(os.path.join(ROOT, "content", file_name), encoding="utf-8").read()
        text = re.sub(r"#.*", "", text)
        for block in re.split(r"^\[\[" + header + r"\]\]\s*$", text, flags=re.M)[1:]:
            def field(name, block=block):
                found = re.search(r"^" + name + r'\s*=\s*"([^"]*)"', block, re.M)
                return found.group(1) if found else ""
            requires = re.search(r"requires\s*=\s*\[(.*?)\]", block, re.S)
            units = re.findall(r'"(\w+)"', requires.group(1)) if requires else []
            units += [u for u in re.findall(r'\bunit\s*=\s*"(\w+)"', block) if u not in units]
            result.append({"id": field("id"), "kind": kind, "faction": field("faction"), "units": units,
                           "order": field("order")})
    return result


def seed_of(card_id: str) -> int:
    return zlib.crc32(card_id.encode("utf-8"))


def draw(info: dict) -> np.ndarray:
    stage = card_stage.Stage(info["id"], info["faction"], seed_of(info["id"]))
    scene = getattr(card_scenes, info["id"], None)
    if scene is None:
        card_scenes.fallback(stage, info)
    else:
        scene(stage)
    return stage.render()


def sheet(images: list, names: list, columns: int, path: str, scale=1):
    """Лист для просмотра: картинки сеткой. Подписи не рисуются; порядок печатается."""
    h, w = images[0].shape[:2]
    h, w = h // scale, w // scale
    rows = (len(images) + columns - 1) // columns
    canvas = np.full((rows * (h + 6) + 6, columns * (w + 6) + 6, 3), 24, dtype=np.uint8)
    for index, image in enumerate(images):
        small = render.downsample(image.astype(np.float64), scale).astype(np.uint8) if scale > 1 else image
        y, x = 6 + (index // columns) * (h + 6), 6 + (index % columns) * (w + 6)
        canvas[y:y + h, x:x + w] = small
    render.write_png(path, canvas)
    print(os.path.basename(path) + ":", ", ".join(names))


def closest_pairs(images: dict, count=6) -> list:
    """Самые похожие пары по уменьшенным картинкам (среднее отличие в долях полной шкалы)."""
    names = list(images)
    small = np.stack([render.downsample(images[n].astype(np.float64), 16).reshape(-1) / 255.0 for n in names])
    pairs = []
    for i in range(len(names)):
        distance = np.abs(small[i + 1:] - small[i]).mean(axis=1)
        pairs += [(float(d), names[i], names[i + 1 + j]) for j, d in enumerate(distance)]
    return sorted(pairs)[:count]


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    sheet_dir = None
    if "--sheet" in sys.argv:
        sheet_dir = sys.argv[sys.argv.index("--sheet") + 1]
        args.remove(sheet_dir)
    known = cards()
    ids = [c["id"] for c in known]
    present = {name[:-4] for name in os.listdir(OUT) if name.endswith(".png")} if os.path.isdir(OUT) else set()
    if "--check" in sys.argv:
        missing, extra = sorted(set(ids) - present), sorted(present - set(ids))
        orphans = sorted(n for n, f in vars(card_scenes).items() if callable(f) and getattr(f, "__module__", "") == "card_scenes"
                         and n not in ids and n not in ("fallback", "forward", "storm_wall", "order_set"))
        for label, names in (("missing pictures", missing), ("pictures without a card", extra), ("scenes without a card", orphans)):
            if names:
                print(f"{label}: {', '.join(names)}", file=sys.stderr)
        return 1 if missing or extra or orphans else 0
    unknown = [a for a in args if a not in ids]
    if unknown:
        print("нет такой карты:", ", ".join(unknown))
        return 1
    card_stage.set_catalogue({key: value[1] for key, value in build.catalogue().items()})
    os.makedirs(OUT, exist_ok=True)
    total = 0
    images = {}
    for info in known:
        path = os.path.join(OUT, info["id"] + ".png")
        if args and info["id"] not in args:
            if sheet_dir and os.path.exists(path):
                images[info["id"]] = render.read_png(path)
            continue
        image = draw(info)
        render.write_png(path, image)
        images[info["id"]] = image
        total += os.path.getsize(path)
        own = "" if hasattr(card_scenes, info["id"]) else "  (сцена по умолчанию)"
        print(f"{info['id']:<24}{os.path.getsize(path):>8}{own}", flush=True)
    if not args:
        for name in sorted(present - set(ids)):
            os.remove(os.path.join(OUT, name + ".png"))
            print("удалена лишняя картинка:", name)
        print(f"карт {len(known)}, всего {total / 1024:.0f} КБ")
        for distance, a, b in closest_pairs(images):
            print(f"похожи: {a} и {b} ({distance:.3f})")
    if sheet_dir:
        os.makedirs(sheet_dir, exist_ok=True)
        for kind, columns in (("combat", 4), ("order", 4), ("event", 4)):
            for faction in ("wardens", "choir", "remnant", "clans"):
                chosen = [c["id"] for c in known if c["kind"] == kind and c["faction"] == faction and c["id"] in images]
                if chosen:
                    sheet([images[n] for n in chosen], chosen, columns, os.path.join(sheet_dir, f"{kind}_{faction}.png"))
        everything = [n for n in ids if n in images]
        if len(everything) > 16:
            sheet([images[n] for n in everything], everything, 12, os.path.join(sheet_dir, "all.png"), scale=2)
    return 0


if __name__ == "__main__":
    sys.exit(main())
