#!/usr/bin/env bash
# Проверка первого запуска на свежем клоне: так проект видит человек, который только что
# сделал `git clone`. Долго (холодная сборка Rust), поэтому не входит в `tools/check.sh`;
# запускается перед выпуском (docs/release-checklist.md).
#
#   tools/clean-clone-test.sh [каталог]
#
# Клонирует текущий коммит (`HEAD`, незакоммиченные правки не попадают) во временный
# каталог и проверяет:
# 1. голый `godot --path game` без сборки и импорта не сыплет ошибками разбора, а пишет,
#    что запустить, и выходит с ненулевым кодом;
# 2. `tools/run.sh` с нуля собирает библиотеку, импортирует проект и доходит до меню
#    без `SCRIPT ERROR`;
# 3. после этого голый `godot --path game` тоже открывает меню, а тест `smoke.gd` проходит.
# Путь к Godot берётся из переменной GODOT, по умолчанию `godot` из PATH.
set -euo pipefail

cd "$(dirname "$0")/.."
GODOT="${GODOT:-godot}"
export GODOT
repo=$(pwd)
commit=$(git rev-parse HEAD)
dir="${1:-$(mktemp -d)/forgotten-stars}"

step() { echo; echo "== $*"; }
fail() { echo "FAILED: $*" >&2; exit 1; }

step "Клон $commit в $dir"
git clone -q "$repo" "$dir"
git -C "$dir" checkout -q "$commit"
cd "$dir"

step "Голый запуск без сборки и импорта"
status=0
output=$(timeout 120 "$GODOT" --headless --path game --quit-after 300 2>&1) || status=$?
echo "$output"
grep -q 'SCRIPT ERROR' <<<"$output" && fail "bare run shows script errors"
grep -q 'tools/run.sh' <<<"$output" || fail "bare run does not point to tools/run.sh"
[[ $status -ne 0 ]] || fail "bare run exited with code 0"

step "tools/run.sh с нуля"
status=0
output=$(timeout 3600 tools/run.sh --headless --quit-after 300 2>&1) || status=$?
grep -v '^\[\|^$' <<<"$output" | tail -n 40
[[ $status -eq 0 ]] || fail "tools/run.sh exited with code $status"
grep -q 'SCRIPT ERROR' <<<"$output" && fail "tools/run.sh: script errors"
grep -q 'not built yet' <<<"$output" && fail "tools/run.sh: the game reports it is not built"

step "Повторный tools/run.sh: импорт не повторяется"
output=$(timeout 600 tools/run.sh --headless --quit-after 60 2>&1)
grep -q 'Importing' <<<"$output" && fail "second run imported the project again"
grep -q 'SCRIPT ERROR' <<<"$output" && fail "second run: script errors"

step "Голый запуск после сборки и импорта, smoke.gd"
output=$(timeout 120 "$GODOT" --headless --path game --quit-after 300 2>&1)
grep -q '^ERROR\|SCRIPT ERROR\|not built yet' <<<"$output" && { echo "$output"; fail "bare run after import"; }
status=0
output=$(timeout 300 "$GODOT" --headless --path game --script res://tests/smoke.gd 2>&1) || status=$?
if [[ $status -ne 0 ]] || grep -q 'SCRIPT ERROR' <<<"$output"; then
    echo "$output"
    fail "smoke.gd"
fi

step "Свежий клон запускается"
