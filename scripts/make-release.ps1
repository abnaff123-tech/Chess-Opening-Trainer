# Builds the app and writes one zip that users unzip and run.
# Run from the project folder:
#   powershell -ExecutionPolicy Bypass -File scripts\make-release.ps1

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$root = Split-Path -Parent $PSScriptRoot
& (Join-Path $PSScriptRoot "setup-windows.ps1")

$version = (Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name = "Chess Opening Trainer"
$stage = Join-Path $root "release"
$folder = Join-Path $stage $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $folder | Out-Null

Copy-Item (Join-Path $root "dist\chess_opening_trainer.exe") (Join-Path $folder "$name.exe")
Copy-Item (Join-Path $root "dist\stockfish.exe"), (Join-Path $root "LICENSE") $folder
Set-Content (Join-Path $folder "READ ME.txt") @"
$name $version

Double-click "$name.exe". Keep stockfish.exe in the same folder.

The first time, stay online for a moment so the move sounds can download.

Includes Stockfish 19 (GPLv3). Its source:
https://github.com/official-stockfish/Stockfish/tree/sf_19
"@

$zip = Join-Path $root "chess-opening-trainer-$version-windows.zip"
Compress-Archive $folder $zip -Force
Write-Host "Release ready: $zip"
