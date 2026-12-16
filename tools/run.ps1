# Запуск игры из исходников одной командой (Windows, PowerShell):
#
#   powershell -ExecutionPolicy Bypass -File tools\run.ps1 [-Release] [аргументы Godot...]
#
# То же, что tools/run.sh: собирает библиотеку расширения (`cargo build -p stars-godot`),
# импортирует проект Godot, если `game\.godot\` ещё нет или в `game\` что-то менялось
# после прошлого импорта, и запускает `godot --path game` с остальными аргументами.
# `-Release` собирает библиотеку с полной оптимизацией (файл остаётся в `target\debug\`).
#
# Путь к Godot 4.8 берётся из переменной GODOT, иначе ищется `godot` в PATH. Удобнее
# указывать консольный файл (`Godot_v4.8-stable_win64_console.exe`): в нём виден вывод.

param(
    [switch]$Release,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$GodotArgs
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

function Fail($message) {
    Write-Host "tools\run.ps1: $message" -ForegroundColor Red
    exit 1
}

$godot = $env:GODOT
if (-not $godot) {
    foreach ($candidate in @("godot", "godot4", "godot.exe")) {
        if (Get-Command $candidate -ErrorAction SilentlyContinue) { $godot = $candidate; break }
    }
}
if (-not $godot -or -not (Get-Command $godot -ErrorAction SilentlyContinue)) {
    Fail ("Godot 4.8 not found. Download it from https://godotengine.org/download and set " +
        "the GODOT variable: `$env:GODOT = 'C:\path\Godot_v4.8-stable_win64_console.exe'")
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Fail ("cargo not found. Install Rust with rustup (https://rustup.rs); the toolchain " +
        "version is pinned by rust-toolchain.toml and rustup installs it on the first build.")
}

Write-Host "== Building the game library (cargo build -p stars-godot)"
$cargoArgs = @("build", "-p", "stars-godot")
if ($Release) {
    $cargoArgs += @(
        "--config", "profile.dev.opt-level=3",
        "--config", 'profile.dev.package."*".opt-level=3',
        "--config", "profile.dev.package.stars-core.opt-level=3",
        "--config", "profile.dev.package.stars-ai.opt-level=3",
        "--config", "profile.dev.debug-assertions=false",
        "--config", "profile.dev.overflow-checks=false",
        "--config", "profile.dev.debug=false")
}
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { Fail "cargo build failed" }

$stamp = "game\.godot\run-import.stamp"
$needsImport = -not (Test-Path $stamp) -or
    -not (Test-Path "game\.godot\global_script_class_cache.cfg") -or
    -not (Test-Path "game\.godot\extension_list.cfg")
if (-not $needsImport) {
    $since = (Get-Item $stamp).LastWriteTime
    $changed = Get-ChildItem game -Recurse -File |
        Where-Object { $_.FullName -notlike "*\game\.godot\*" -and $_.LastWriteTime -gt $since } |
        Select-Object -First 1
    $needsImport = $null -ne $changed
}
if ($needsImport) {
    Write-Host "== Importing the Godot project (first run takes a minute)"
    # Список расширений записывается заранее, как в tools/godot-import.sh: иначе Godot
    # находит расширение только при первом сканировании и падает при выходе из импорта.
    New-Item -ItemType Directory -Force "game\.godot" | Out-Null
    Set-Content -Path "game\.godot\extension_list.cfg" -Value "res://stars.gdextension" -Encoding ascii
    & $godot --headless --path game --import
    if ($LASTEXITCODE -ne 0) { Fail "Godot import failed (see the output above)" }
    New-Item -ItemType File -Force $stamp | Out-Null
}

Write-Host "== Starting the game"
& $godot --path game @GodotArgs
exit $LASTEXITCODE
