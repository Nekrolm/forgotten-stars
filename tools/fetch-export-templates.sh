#!/usr/bin/env bash
# Шаблоны экспорта Godot для выпускной сборки (`tools/release.sh`).
#
# Скачивает архив шаблонов той версии Godot, что лежит в GODOT (по умолчанию `godot`
# из PATH), со страницы релизов Godot на GitHub, сверяет SHA-512 с файлом сумм того же
# релиза и раскладывает нужные шаблоны (Linux x86_64, Windows x86_64, macOS) в стандартную
# папку `~/.local/share/godot/export_templates/<версия>/`. В репозиторий ничего не кладётся.
# Архив весит около 1,3 ГБ; распакованные нужные шаблоны — около 470 МБ.
set -euo pipefail

GODOT="${GODOT:-godot}"
# «4.8.stable.official.6b1d9928d» → папка «4.8.stable», релиз «4.8-stable».
full=$("$GODOT" --version | head -n1)
folder=$(sed -nE 's/^([0-9]+(\.[0-9]+)+\.[a-z]+[0-9]*)\..*$/\1/p' <<<"$full")
if [[ -z "$folder" ]]; then
    echo "unexpected Godot version: $full" >&2
    exit 1
fi
release=$(sed 's/\.\([a-z]*[0-9]*\)$/-\1/' <<<"$folder")
target="${XDG_DATA_HOME:-$HOME/.local/share}/godot/export_templates/$folder"
if [[ -f "$target/version.txt" && -f "$target/linux_release.x86_64" && -f "$target/windows_release_x86_64.exe" ]]; then
    echo "export templates $folder: already in $target"
    exit 0
fi

base="https://github.com/godotengine/godot/releases/download/$release"
archive="Godot_v${release}_export_templates.tpz"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
echo "downloading $base/$archive"
curl -fL --retry 3 -o "$work/$archive" "$base/$archive"
curl -fsSL -o "$work/SHA512-SUMS.txt" "$base/SHA512-SUMS.txt"
expected=$(grep " $archive\$" "$work/SHA512-SUMS.txt" | cut -d' ' -f1)
actual=$(sha512sum "$work/$archive" | cut -d' ' -f1)
if [[ -z "$expected" || "$expected" != "$actual" ]]; then
    echo "checksum mismatch for $archive" >&2
    exit 1
fi
mkdir -p "$work/x" "$target"
unzip -q -o "$work/$archive" 'templates/version.txt' 'templates/linux_*.x86_64' \
    'templates/windows_*_x86_64*.exe' 'templates/macos.zip' -d "$work/x"
mv "$work/x/templates/"* "$target/"
echo "export templates $folder: installed into $target"
