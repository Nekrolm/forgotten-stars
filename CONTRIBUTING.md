# Участие в проекте / Contributing

Проект ведётся на русском: документация и комментарии по-русски, идентификаторы в коде
по-английски. Issues and pull requests in English are welcome too.

## Перед началом

Прочитайте `CLAUDE.md` (правила проекта, обязательны для людей и агентов),
[docs/architecture.md](docs/architecture.md), [docs/rules-model.md](docs/rules-model.md)
и [docs/ip-guidelines.md](docs/ip-guidelines.md). Для карт и способностей — ещё
[docs/effect-hooks.md](docs/effect-hooks.md).

## Сборка

- Rust через [rustup](https://rustup.rs): версия закреплена в `rust-toolchain.toml`,
  `rustup` ставит её сам.
- Godot 4.8 (обычная сборка, не .NET) в `PATH` или в переменной `GODOT`.

```sh
tools/run.sh                   # всё сразу: сборка, импорт, запуск (Windows: tools\run.ps1)
```

То же по шагам:

```sh
cargo build -p stars-godot     # расширение для Godot
tools/godot-import.sh          # импорт проекта без графики (свежий клон)
godot --path game              # запустить игру
godot --path game --editor     # редактор: расширение должно быть собрано заранее
```

Без собранного расширения и импорта главная сцена (`scenes/boot.tscn`) не открывает меню,
а пишет, что запустить. Первый запуск свежего клона целиком проверяет
`tools/clean-clone-test.sh` (долго, перед выпуском).

## Проверки

```sh
tools/check.sh                 # всё: формат, линтер, тесты Rust, тесты Godot без графики
cargo test -p stars-core имя   # один тест, пока чините упавшее
```

- CI запускает `tools/check.sh` только на pull request, готовом к ревью. Минуты CI платные:
  сначала проверки проходят локально, незаконченная работа живёт в черновике pull request.
  Подробно — раздел «GitHub Actions» в `CLAUDE.md`.
- Новая проверка добавляется в `tools/check.sh`, а не новой задачей CI.
- Снимки экрана для ручной проверки (нужна графика или xvfb) — `game/tests/*_shots.gd`,
  см. [docs/client.md](docs/client.md#проверки).

## Правила кода

- Правила игры живут только в `crates/core`. Мост (`crates/godot`) и GDScript ничего
  не решают: клиент показывает события ядра и отправляет выбранный вариант.
- Ядро детерминировано: случайность только через `stars_core::rng::Rng`, без времени,
  потоков и чисел с плавающей точкой. Тест `sequence_is_pinned` не меняется.
- На каждое правило и каждую карту — тест. Расхождение кода и `docs/rules-model.md`
  сначала выясняется, потом исправляется в обоих местах.
- `unsafe` запрещён везде, кроме точки входа расширения.

## Чужая интеллектуальная собственность

Коротко: никаких названий, текстов, изображений и файлов оригинальной настольной игры и её
вселенной — ни в коде, ни в данных, ни в комментариях, ни в сообщениях коммитов. Свои
названия — из [docs/setting.md](docs/setting.md), тексты — своими словами. Переименование
делается в `content/text/*.toml` и в `docs/setting.md` одновременно (их сверяет тест),
идентификаторы в данных не меняются, чтобы сохранения и повторы оставались верными.
Перед выпуском — проверка по [docs/release-checklist.md](docs/release-checklist.md).

## Ассеты

Всё собирается кодом, чужих файлов нет:

- модели, эмблемы, значки — `python3 tools/assets/build.py` ([tools/assets/README.md](tools/assets/README.md),
  [docs/art.md](docs/art.md)); после сборки — `godot --headless --path game --import`;
- звуки и музыка — `python3 tools/audio/generate.py` ([docs/audio.md](docs/audio.md));
- значок приложения — `python3 tools/assets/app_icon.py`.

Сторонний файл можно добавить, только если лицензия разрешает, с записью в
`game/assets/CREDITS.md`.

## Лицензии вклада

Присылая изменения, вы соглашаетесь, что они распространяются под лицензиями проекта:
код — [MIT](LICENSE), ассеты и тексты (модели, значки, звуки, музыка, тексты игры,
документация, сеттинг) — [CC BY-NC-SA 4.0](LICENSE-ASSETS.md). Какие пути к чему
относятся — таблица в `LICENSE-ASSETS.md`. Генераторы в `tools/assets/` и `tools/audio/` —
код (MIT), файлы, которые они создают, — ассеты.

By contributing you agree that your code is licensed under MIT and your assets and texts
under CC BY-NC-SA 4.0, as described in `LICENSE` and `LICENSE-ASSETS.md`.

## Выпуск

`tools/release.sh <версия>` — см. [docs/release.md](docs/release.md). Версия меняется
в `Cargo.toml` (`[workspace.package]`) и `game/project.godot` вместе; запись — в
`CHANGELOG.md`. Публикуют выпуск только владельцы проекта.

## Коммиты и pull request

Изменения идут через pull request в `master`. Сообщения коммитов по-английски, короткая
первая строка в повелительном наклонении. Правки только в документации CI не запускают —
не смешивайте их с кодом без необходимости.
