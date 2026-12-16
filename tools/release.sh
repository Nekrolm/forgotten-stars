#!/usr/bin/env bash
# Выпускная сборка: `tools/release.sh <версия>`.
#
# Собирает расширение и выделенный сервер `stars` в выпускном профиле для Linux x86_64
# и Windows x86_64 (кросс-компиляция с Linux: цель x86_64-pc-windows-gnu и mingw-w64),
# экспортирует игру из Godot по `game/export_presets.cfg`, проверяет библиотеки (точка
# входа расширения, зависимости только системные), запускает самопроверку выпущенной
# Linux-сборки (партия до конца из экспортированного пакета, без графики) и кладёт в
# `dist/`:
#   forgotten-stars-<версия>-linux-x86_64.tar.gz
#   forgotten-stars-<версия>-windows-x86_64.zip
#   SHA256SUMS
# Версия одна на весь проект — `[workspace.package] version` в Cargo.toml; аргумент
# и `application/config/version` в `game/project.godot` должны с ней совпадать.
#
# Что нужно: Rust по `rust-toolchain.toml` (цель Windows скрипт ставит сам через rustup),
# mingw-w64 (`apt-get install mingw-w64`), Godot 4.8 в PATH или в переменной GODOT,
# шаблоны экспорта (`tools/fetch-export-templates.sh`), zip, python3.
# Выпуск не входит в `tools/check.sh` и в CI. macOS здесь не собирается: см. docs/release.md.
set -euo pipefail

cd "$(dirname "$0")/.."
GODOT="${GODOT:-godot}"
WINDOWS_TARGET=x86_64-pc-windows-gnu

version="${1:-}"
if [[ -z "$version" ]]; then
    echo "usage: tools/release.sh <version>" >&2
    exit 2
fi
workspace=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
project=$(sed -n 's/^config\/version="\(.*\)"/\1/p' game/project.godot)
if [[ "$version" != "$workspace" || "$version" != "$project" ]]; then
    echo "version mismatch: argument $version, Cargo.toml $workspace, project.godot $project" >&2
    exit 1
fi

step() { echo; echo "== $*"; }

step "Rust: выпускные сборки"
if ! rustup target list --installed | grep -qx "$WINDOWS_TARGET"; then
    rustup target add "$WINDOWS_TARGET"
fi
command -v x86_64-w64-mingw32-gcc >/dev/null || { echo "mingw-w64 is missing (apt-get install mingw-w64)" >&2; exit 1; }
cargo build --release -p stars-godot -p stars-cli
cargo build --release --target "$WINDOWS_TARGET" -p stars-godot -p stars-cli
linux_lib=target/release/libstars_godot.so
windows_lib=target/$WINDOWS_TARGET/release/stars_godot.dll
linux_server=target/release/stars
windows_server=target/$WINDOWS_TARGET/release/stars.exe

step "Проверка библиотек"
# Вывод сначала в переменную: `grep -q` с `pipefail` иначе ловит SIGPIPE.
symbols=$(nm -D --defined-only "$linux_lib")
grep -q ' gdext_rust_init$' <<<"$symbols" || { echo "no entry symbol in $linux_lib" >&2; exit 1; }
for file in "$windows_lib" "$windows_server"; do
    header=$(x86_64-w64-mingw32-objdump -f "$file")
    grep -q 'file format pei-x86-64' <<<"$header" || { echo "$file is not a PE32+ x86-64 file" >&2; exit 1; }
    # Только системные DLL Windows: без libgcc, libstdc++ и winpthread рядом с игрой.
    extra=$(x86_64-w64-mingw32-objdump -p "$file" | sed -n 's/^\s*DLL Name: //p' \
        | grep -viE '^(kernel32|ntdll|msvcrt|ws2_32|userenv|advapi32|bcrypt|bcryptprimitives|api-ms-win-.*)\.dll$' || true)
    if [[ -n "$extra" ]]; then
        echo "$file needs non-system DLLs: $extra" >&2
        exit 1
    fi
done
exports=$(x86_64-w64-mingw32-objdump -p "$windows_lib")
grep -q '\] gdext_rust_init$' <<<"$exports" || { echo "no exported entry symbol in $windows_lib" >&2; exit 1; }
[[ "$("$linux_server" --version)" == "$version" ]] || { echo "stars --version is not $version" >&2; exit 1; }

step "Godot: шаблоны, импорт, экспорт"
GODOT="$GODOT" tools/fetch-export-templates.sh
tools/godot-import.sh >/dev/null 2>&1 || "$GODOT" --headless --path game --import >/dev/null 2>&1
rm -rf build/linux build/windows
mkdir -p build/linux build/windows
export_preset() {
    local preset="$1" path="$2" log="build/export-$3.log"
    "$GODOT" --headless --path game --export-release "$preset" "$path" >"$log" 2>&1 || {
        tail -n 30 "$log" >&2
        echo "export $preset failed, see $log" >&2
        exit 1
    }
    if grep -E '^(ERROR|SCRIPT ERROR)' "$log"; then
        echo "export $preset reported errors, see $log" >&2
        exit 1
    fi
}
export_preset Linux ../build/linux/forgotten-stars.x86_64 linux
export_preset Windows ../build/windows/forgotten-stars.exe windows
# Пакет не должен нести тесты и служебные файлы.
for pck in build/linux/forgotten-stars.pck build/windows/forgotten-stars.pck; do
    if grep -a -q 'tests/game_scene' "$pck"; then
        echo "$pck contains test files" >&2
        exit 1
    fi
done

step "Самопроверка выпущенной Linux-сборки"
check_dir=$(mktemp -d)
trap 'rm -rf "$check_dir"' EXIT
cp -r build/linux "$check_dir/game"
# Свой HOME: самопроверка не трогает сохранения и настройки на этой машине.
if ! (cd "$check_dir/game" && HOME="$check_dir/home" XDG_DATA_HOME="$check_dir/home/data" \
        timeout 900 ./forgotten-stars.x86_64 --headless -- --self-test >"$check_dir/self-test.log" 2>&1); then
    tail -n 30 "$check_dir/self-test.log" >&2
    echo "self-test of the exported Linux build failed" >&2
    exit 1
fi
grep -E '^self-test:' "$check_dir/self-test.log"
if grep -q 'SCRIPT ERROR' "$check_dir/self-test.log"; then
    echo "self-test reported script errors" >&2
    exit 1
fi

step "Архивы"
notices=$(mktemp -d)
"$GODOT" --headless --script tools/godot-notices.gd 2>/dev/null | sed '1{/^Godot Engine/d}' >"$notices/GODOT_LICENSES.txt"
python3 - "$notices/CREDITS.txt" <<'PY'
# Титры из game/data/credits.cfg (формат ConfigFile Godot: значения — строки и массивы
# строк, совместимые с JSON).
import json, sys
sections, current = {}, None
for line in open("game/data/credits.cfg", encoding="utf-8"):
    line = line.strip()
    if not line or line.startswith(";"):
        continue
    if line.startswith("["):
        current = line[1:-1]
        sections[current] = {}
    else:
        key, value = line.split("=", 1)
        sections[current][key] = json.loads(value)
out = []
for lang in ("en", "ru"):
    for name in sections["credits"]["sections"]:
        section = sections[name]
        out.append(section["title_" + lang])
        out.extend("  " + text for text in section["lines_" + lang])
        out.append("")
    out.append("")
open(sys.argv[1], "w", encoding="utf-8").write("\n".join(out))
PY
mkdir -p dist
package() {
    local platform="$1" dir="$2" run="$3" server="$4" userdir="$5" selftest="$6"
    sed -e "s|{version}|$version|g" -e "s|{platform}|$platform|g" -e "s|{run}|$run|" \
        -e "s|{server}|$server|g" -e "s|{userdir}|$userdir|" -e "s|{selftest}|$selftest|" \
        tools/release/README.txt >"$dir/README.txt"
    cp tools/release/LICENSE-NOTE.txt "$notices/CREDITS.txt" "$notices/GODOT_LICENSES.txt" \
        THIRD_PARTY_NOTICES.md "$dir/"
}
name="forgotten-stars-$version"
stage=$(mktemp -d)
linux_dir="$stage/$name-linux-x86_64"
mkdir -p "$linux_dir"
cp build/linux/forgotten-stars.x86_64 build/linux/forgotten-stars.pck build/linux/libstars_godot.so "$linux_dir/"
cp "$linux_server" "$linux_dir/stars"
package "Linux x86_64" "$linux_dir" \
    "Run ./forgotten-stars.x86_64 (keep the .pck and libstars_godot.so next to it). Needs a GPU with Vulkan, or start with --rendering-driver opengl3." \
    "./stars" "Saves and settings: ~/.local/share/ForgottenStars/" \
    "./forgotten-stars.x86_64 --headless -- --self-test"
windows_dir="$stage/$name-windows-x86_64"
mkdir -p "$windows_dir"
cp build/windows/forgotten-stars.exe build/windows/forgotten-stars.pck build/windows/stars_godot.dll "$windows_dir/"
[[ -f build/windows/forgotten-stars.console.exe ]] && cp build/windows/forgotten-stars.console.exe "$windows_dir/"
cp "$windows_server" "$windows_dir/stars.exe"
package "Windows x86_64" "$windows_dir" \
    "Run forgotten-stars.exe (keep the .pck and stars_godot.dll next to it)." \
    "stars.exe" "Saves and settings: %APPDATA%\\\\ForgottenStars\\\\" \
    "forgotten-stars.console.exe --headless -- --self-test"
# Текстовые файлы для Windows — с концами строк CRLF.
for file in "$windows_dir"/*.txt "$windows_dir"/*.md; do
    sed -i 's/\r\?$/\r/' "$file"
done
rm -f "dist/$name-linux-x86_64.tar.gz" "dist/$name-windows-x86_64.zip"
tar -C "$stage" -czf "dist/$name-linux-x86_64.tar.gz" "$name-linux-x86_64"
(cd "$stage" && zip -q -r -9 "$OLDPWD/dist/$name-windows-x86_64.zip" "$name-windows-x86_64")
rm -rf "$stage" "$notices"
(cd dist && sha256sum "$name-linux-x86_64.tar.gz" "$name-windows-x86_64.zip" >SHA256SUMS)

step "Готово"
ls -l dist/"$name"-*
cat dist/SHA256SUMS
