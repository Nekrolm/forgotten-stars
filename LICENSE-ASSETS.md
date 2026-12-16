# Licence of assets and texts / Лицензия ассетов и текстов

Copyright (c) 2026 Forgotten Stars contributors

The assets and texts of Forgotten Stars listed below are licensed under the
**Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International License**
(SPDX: `CC-BY-NC-SA-4.0`).

- Summary: <https://creativecommons.org/licenses/by-nc-sa/4.0/>
- Full legal text: <https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode>

The full legal text is not copied into this repository; the link above is the canonical
version. The code of the project is licensed separately under the MIT License, see
[LICENSE](LICENSE).

Ассеты и тексты «Забытых звёзд» из таблицы ниже распространяются по лицензии
**Creative Commons «Атрибуция — Некоммерческое использование — На тех же условиях» 4.0
Международная** (SPDX: `CC-BY-NC-SA-4.0`). Краткое изложение и полный юридический текст —
по ссылкам выше; полный текст в репозиторий не копируется. Код проекта распространяется
отдельно по лицензии MIT ([LICENSE](LICENSE)).

## Attribution / Указание авторства

When you share or adapt these materials, credit them as:

> "Forgotten Stars" by Forgotten Stars contributors, licensed under CC BY-NC-SA 4.0

with a link to the project and to the licence, and indicate if you changed them. Commercial use is not allowed; adaptations must be shared
under the same licence.

При распространении или переработке укажите авторов («Forgotten Stars contributors»),
ссылку на проект и лицензию CC BY-NC-SA 4.0, отметьте, что изменено. Коммерческое
использование запрещено, переработки распространяются под той же лицензией.

## Scope / Что под какой лицензией

| Paths / Пути | What / Что | Licence / Лицензия |
|---|---|---|
| `crates/**` | Rules core, bots, network, console, Godot bridge (Rust) / ядро правил, боты, сеть, консоль, мост | MIT |
| `game/scripts/**`, `game/scenes/**`, `game/shaders/**`, `game/tests/**`, `game/project.godot`, `game/*.gdextension`, `game/*.cfg`, `game/*.tres` | Client code, scenes, shaders, project settings / код клиента, сцены, шейдеры, настройки | MIT |
| `content/*.toml` | Rules data (numbers, identifiers) / данные правил (числа, идентификаторы) | MIT |
| `tools/**`, including `tools/assets/` and `tools/audio/` | Scripts and the procedural asset and sound **generators** / скрипты и процедурные **генераторы** ассетов и звука | MIT |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.github/**` | Build and CI configuration / сборка и CI | MIT |
| `game/assets/**` | Models, emblems, icons, sounds and music: the **outputs** of the generators / модели, эмблемы, значки, звуки и музыка — **результат** генераторов | CC BY-NC-SA 4.0 |
| `game/icon.png`, `game/icon.ico` | Application icon / значок приложения | CC BY-NC-SA 4.0 |
| `content/text/**` | Names and texts of the game: factions, units, cards, events, worlds, rules reference, tutorial / названия и тексты игры | CC BY-NC-SA 4.0 |
| `game/data/credits.cfg` | Credits text / титры | CC BY-NC-SA 4.0 |
| `docs/**`, `README.md`, `README.ru.md`, `CHANGELOG.md`, `CONTRIBUTING.md` | Prose and images of the documentation, including the setting (`docs/setting.md`) / текст и картинки документации, включая сеттинг | CC BY-NC-SA 4.0; code fragments and commands in them: MIT / фрагменты кода и команды в них — MIT |
| The setting wherever it appears / сеттинг, где бы он ни был | Names, factions, worlds, story / названия, фракции, миры, история | CC BY-NC-SA 4.0 |

Generators and their outputs: the code in `tools/assets/` and `tools/audio/` is MIT, so you may
reuse it anywhere; the files it produces for this game (`game/assets/**`, `game/icon.*`) are
assets under CC BY-NC-SA 4.0.

Генераторы и результат: код в `tools/assets/` и `tools/audio/` — MIT, его можно брать куда
угодно; файлы, которые он делает для игры (`game/assets/**`, `game/icon.*`), — ассеты под
CC BY-NC-SA 4.0.

## Third-party parts / Сторонние части

Third-party components keep their own licences and are not covered by this file or by
[LICENSE](LICENSE): Godot Engine (MIT, with its components under their own licences), the
Open Sans font built into Godot (SIL Open Font License 1.1), the Rust libraries listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Third-party files in `game/assets/`, if any
are added, are listed in [game/assets/CREDITS.md](game/assets/CREDITS.md) with their licences.

Сторонние части сохраняют свои лицензии и под этот файл и [LICENSE](LICENSE) не подпадают.

Forgotten Stars is an independent project. It is not affiliated with, endorsed by, or
connected to the owners of any other game. These licences grant no rights to names or
trademarks of others.
