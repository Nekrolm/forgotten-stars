#!/usr/bin/env bash
# Все проверки проекта одной командой. То же самое выполняет CI.
# Путь к Godot берётся из переменной GODOT, по умолчанию `godot` из PATH.
set -euo pipefail

cd "$(dirname "$0")/.."
GODOT="${GODOT:-godot}"

echo "== Rust: формат, линтер, тесты"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

echo "== Сборка расширения для Godot"
cargo build -p stars-godot

# Тест Godot без графики. Ошибка в скрипте GDScript не всегда меняет код выхода,
# поэтому вывод проверяется на `SCRIPT ERROR`; зависший тест обрывается по времени.
godot_test() {
    local output status=0
    output=$(timeout 180 "$GODOT" --headless --path game --script "$1" 2>&1) || status=$?
    grep -v '^$' <<<"$output" | grep -v '^Godot Engine\|^Initialize godot-rust' || true
    if [[ $status -ne 0 ]] || grep -q 'SCRIPT ERROR' <<<"$output"; then
        echo "FAILED: $1"
        return 1
    fi
}

echo "== Godot: импорт и тесты без графики"
tools/godot-import.sh
godot_test res://tests/smoke.gd
godot_test res://tests/asset_conventions.gd
godot_test res://tests/cards.gd
godot_test res://tests/full_game.gd
godot_test res://tests/game_scene.gd
godot_test res://tests/presentation.gd
godot_test res://tests/animations.gd
godot_test res://tests/network.gd

echo "== Всё прошло"
