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

echo "== Godot: импорт и дымовой тест"
tools/godot-import.sh
"$GODOT" --headless --path game --script res://tests/smoke.gd

echo "== Всё прошло"
