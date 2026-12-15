#!/usr/bin/env bash
# Первый импорт проекта без графики (для CI и свежего клона).
#
# Список расширений записывается заранее. Без этого Godot находит расширение только
# во время первого сканирования файлов и затем падает при выходе из импорта, хотя сам
# импорт успевает завершиться. Проверено на Godot 4.7.2 и 4.8 с godot-rust 0.5.6.
set -euo pipefail

cd "$(dirname "$0")/.."
GODOT="${GODOT:-godot}"

mkdir -p game/.godot
echo "res://stars.gdextension" > game/.godot/extension_list.cfg
"$GODOT" --headless --path game --import
