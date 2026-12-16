# Выпуск

Как собрать выпускные архивы, что в них лежит и что проверено. Список проверок перед
публикацией (названия, облик, лицензии) — в [release-checklist.md](release-checklist.md).

Играть из исходников без выпуска: `tools/run.sh` (Windows — `tools\run.ps1`) собирает
расширение, импортирует проект и запускает игру, см. [client.md](client.md#запуск-из-исходников).

## Одной командой

```sh
tools/fetch-export-templates.sh   # один раз: шаблоны экспорта Godot 4.8 (≈1,3 ГБ скачать)
tools/release.sh 0.1.0
```

Выпуск собирается локально на Linux x86_64 и в `tools/check.sh` и CI не входит.
Результат — в `dist/` (папка не попадает в git):

| Файл | Что внутри |
|---|---|
| `forgotten-stars-<версия>-linux-x86_64.tar.gz` | `forgotten-stars.x86_64`, `forgotten-stars.pck`, `libstars_godot.so`, сервер `stars`, `README.txt`, `LICENSE`, `LICENSE-ASSETS.md`, `CREDITS.txt`, `GODOT_LICENSES.txt`, `THIRD_PARTY_NOTICES.md` |
| `forgotten-stars-<версия>-windows-x86_64.zip` | `forgotten-stars.exe`, `forgotten-stars.console.exe`, `forgotten-stars.pck`, `stars_godot.dll`, сервер `stars.exe` и те же текстовые файлы (концы строк CRLF) |
| `SHA256SUMS` | суммы обоих архивов |

## Что делает `tools/release.sh`

1. Сверяет версию: аргумент, `[workspace.package] version` в `Cargo.toml` и
   `application/config/version` в `game/project.godot` должны совпадать. Версия одна на весь
   проект: её показывают главное меню и «Об игре», печатает `stars --version`, она уходит
   в рукопожатие сетевой игры (`core_version`) и в сохранения, из неё же имена архивов.
   Совпадение `Cargo.toml` и `project.godot` проверяет и `tools/check.sh`.
2. Собирает расширение `stars-godot` и консоль `stars` в профиле `release` для Linux
   и для Windows. Windows собирается кросс-компиляцией: цель `x86_64-pc-windows-gnu`
   (скрипт ставит её через `rustup target add`, файл `rust-toolchain.toml` не меняется)
   и компоновщик mingw-w64 (`apt-get install mingw-w64`).
3. Проверяет библиотеки: в `libstars_godot.so` и `stars_godot.dll` есть точка входа
   `gdext_rust_init`, DLL и `stars.exe` — файлы PE32+ x86-64, которым нужны только системные
   DLL Windows (никаких `libgcc_s`, `libwinpthread` рядом); `stars --version` печатает версию.
4. Ставит шаблоны экспорта, если их нет (`tools/fetch-export-templates.sh`: релиз Godot
   на GitHub, сверка SHA-512 по файлу сумм релиза, стандартная папка
   `~/.local/share/godot/export_templates/4.8.stable/`, в репозиторий ничего не попадает).
5. Экспортирует игру по `game/export_presets.cfg` (пресеты `Linux` и `Windows`); журнал
   экспорта — `build/export-<платформа>.log`, строка `ERROR` в нём останавливает выпуск.
   В пакет не попадают тесты (`tests/*`) и сам файл пресетов; `data/*` (титры) добавлен
   явно, потому что это не ресурс Godot. Пакет проверяется на отсутствие файлов `tests/`.
6. Запускает выпущенную Linux-сборку без графики из временной папки со своим `HOME`:
   `./forgotten-stars.x86_64 --headless -- --self-test`. Игра поднимает расширение рядом
   с собой, играет партию против лёгкого бота, отвечая за человека советом ядра
   (`StarsSession.suggest`), и выходит с кодом 0, дойдя до итога. Любая ошибка скрипта или
   ненулевой код останавливает выпуск.
7. Собирает архивы: титры `CREDITS.txt` из `game/data/credits.cfg`, лицензии движка
   `GODOT_LICENSES.txt` из самого Godot (`tools/godot-notices.gd`), уведомления о библиотеках
   Rust (`THIRD_PARTY_NOTICES.md`), лицензии проекта (`LICENSE` — MIT для кода,
   `LICENSE-ASSETS.md` — CC BY-NC-SA 4.0 для ассетов и текстов) и `README.txt` по шаблону
   `tools/release/README.txt`.

## Профиль `release`

`Cargo.toml`: `lto = "thin"`, `codegen-units = 4`, `strip = "symbols"`, проверки
`debug_assert!` и переполнения выключены. Паника остаётся `unwind`: godot-rust ловит её
на границе с движком, а мост сам ловит панику ядра и отдаёт клиенту ошибку `internal`
(игрок видит понятное сообщение, подробности уходят в журнал). С `panic = "abort"` любая
паника закрыла бы игру. Детерминизм в выпускном профиле проверен:
`cargo test --release -p stars-core` (в том числе `sequence_is_pinned` и эталонные повторы).

## Расширение в выпущенной игре

`game/stars.gdextension` перечисляет библиотеки по платформам: отладочные (`target/debug/`)
для редактора и `godot --path game`, выпускные (`target/release/` и
`target/x86_64-pc-windows-gnu/release/`) для экспорта. Экспорт кладёт библиотеку рядом
с исполняемым файлом, и выпущенная игра находит её там (проверено на Linux: загружается
именно файл из папки игры).

## Самопроверка и журналы

- `forgotten-stars --headless -- --self-test` — партия до конца без графики, код 0 при успехе
  (на Windows — через `forgotten-stars.console.exe`).
- Данные игрока лежат в своей папке (`application/config/use_custom_user_dir`):
  Linux — `~/.local/share/ForgottenStars/`, Windows — `%APPDATA%\ForgottenStars\`,
  macOS — `~/Library/Application Support/ForgottenStars/`. Там настройки (`settings.cfg`),
  обучение (`tutorial.cfg`), автосохранения и папка `logs/` с журналом `godot.log`.
- Сбой ядра или непонятный ответ моста игрок видит окном «Что-то пошло не так» с короткой
  причиной, путём к журналам и кнопкой в главное меню, без трассировки стека.
- Сохранение, которое не открывается (испорчено или из версии с другими правилами), меню
  не запускает: под пунктами появляется строка, из какой версии сохранение и что делать.

## Что проверено, а что нет

| Что | Проверено |
|---|---|
| Linux x86_64: экспорт, запуск выпущенной сборки без графики, партия до конца из пакета | да, при каждом `tools/release.sh` |
| Linux: окно с графикой | под xvfb с OpenGL 3 (llvmpipe) и в Forward+ на программном Vulkan (lavapipe), см. [client.md](client.md#запуск-из-исходников); на настоящей видеокарте — нет |
| Запуск из исходников на свежем клоне (`tools/run.sh`) | да, `tools/clean-clone-test.sh` на Linux; `tools/run.ps1` на Windows не запускался |
| Windows x86_64: сборка DLL и сервера, заголовки PE, экспорт без ошибок, состав архива | да |
| Windows: запуск | нет: wine в этом окружении не проверялся; нужна проверка на Windows 10/11 |
| macOS | нет: пресет `macOS (untested)` подготовлен, но библиотеку `.dylib` нужно собирать на macOS (`cargo build --release -p stars-godot` для `aarch64-apple-darwin` и `x86_64-apple-darwin`, затем `lipo`), подпись и нотаризация не настроены |
| Звук на настоящих колонках | нет |

## Чего нет и что решает владелец

- Публикация выпуска (страница релиза на GitHub, теги) — только по решению владельца.
- Задачи выпуска в CI нет и не будет: выпуск собирается только локальным скриптом
  `tools/release.sh` (решение владельца от 2026-12-16, [decisions.md](decisions.md)).
- Лицензии проекта выбраны: MIT для кода, CC BY-NC-SA 4.0 для ассетов и текстов, см.
  [licensing.md](licensing.md).
- Подпись исполняемых файлов Windows и macOS не делается: Windows SmartScreen предупредит
  о неизвестном издателе.
