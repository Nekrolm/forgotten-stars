#!/usr/bin/env bash
# Запуск игры из исходников одной командой (Linux и macOS):
#
#   tools/run.sh [--release] [аргументы Godot...]
#
# 1. Собирает библиотеку расширения (`cargo build -p stars-godot`). Cargo сам решает,
#    что пересобирать: если ничего не менялось, шаг занимает секунду.
# 2. Импортирует проект Godot, если `game/.godot/` ещё нет или в `game/` что-то менялось
#    после прошлого импорта (как `tools/godot-import.sh`).
# 3. Запускает игру: `godot --path game` с остальными аргументами, например
#    `tools/run.sh --rendering-driver opengl3` или `tools/run.sh -- --self-test`.
#
# `--release` собирает библиотеку с полной оптимизацией (боты думают быстрее, сборка
# дольше). Файл остаётся в `target/debug/`: Godot из редактора берёт отладочную запись
# `game/stars.gdextension`. Следующий запуск без флага пересоберёт обычную сборку.
#
# Путь к Godot 4.8 берётся из переменной GODOT, иначе ищется `godot` в PATH.
set -euo pipefail

cd "$(dirname "$0")/.."

release=0
if [[ "${1:-}" == "--release" ]]; then
    release=1
    shift
fi
if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
    sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
    exit 0
fi

fail() {
    echo "tools/run.sh: $*" >&2
    exit 1
}

# Godot: переменная GODOT, затем PATH, затем обычное место на macOS.
if [[ -z "${GODOT:-}" ]]; then
    for candidate in godot godot4 /Applications/Godot.app/Contents/MacOS/Godot; do
        if command -v "$candidate" >/dev/null 2>&1; then
            GODOT="$candidate"
            break
        fi
    done
fi
[[ -n "${GODOT:-}" ]] && command -v "$GODOT" >/dev/null 2>&1 || fail "Godot 4.8 not found.
Install it from https://godotengine.org/download and put it in PATH as 'godot',
or point the GODOT variable at the executable: GODOT=/path/to/godot tools/run.sh"
export GODOT
version=$("$GODOT" --version 2>/dev/null | head -n 1 || true)
[[ "$version" == 4.8.* ]] || echo "tools/run.sh: warning: expected Godot 4.8, found '${version:-unknown}' ($GODOT)" >&2

command -v cargo >/dev/null 2>&1 || fail "cargo not found.
Install Rust with rustup (https://rustup.rs); the toolchain version is pinned by
rust-toolchain.toml and rustup installs it on the first build."

echo "== Building the game library (cargo build -p stars-godot)"
if [[ $release -eq 1 ]]; then
    cargo build -p stars-godot \
        --config 'profile.dev.opt-level=3' \
        --config 'profile.dev.package."*".opt-level=3' \
        --config 'profile.dev.package.stars-core.opt-level=3' \
        --config 'profile.dev.package.stars-ai.opt-level=3' \
        --config 'profile.dev.debug-assertions=false' \
        --config 'profile.dev.overflow-checks=false' \
        --config 'profile.dev.debug=false'
else
    cargo build -p stars-godot
fi

# Импорт нужен, если его не было или файлы проекта новее отметки прошлого импорта
# (новый скрипт с `class_name`, новый ресурс, смена ветки).
stamp=game/.godot/run-import.stamp
needs_import=0
if [[ ! -f $stamp || ! -f game/.godot/global_script_class_cache.cfg || ! -f game/.godot/extension_list.cfg ]]; then
    needs_import=1
elif [[ -n "$(find game -path game/.godot -prune -o -newer "$stamp" -print -quit)" ]]; then
    needs_import=1
fi
if [[ $needs_import -eq 1 ]]; then
    echo "== Importing the Godot project (first run takes a minute)"
    log=$(mktemp)
    if ! tools/godot-import.sh >"$log" 2>&1; then
        tail -n 30 "$log" >&2
        rm -f "$log"
        fail "Godot import failed (see the output above)"
    fi
    rm -f "$log"
    touch "$stamp"
fi

echo "== Starting the game"
exec "$GODOT" --path game "$@"
