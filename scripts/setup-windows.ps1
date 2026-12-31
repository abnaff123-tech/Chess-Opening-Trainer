# Downloads Stockfish, builds the app, and collects everything in dist\.
# Run from the project folder:
#   powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

function Check($what) {
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit code $LASTEXITCODE)" }
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo was not found. See README.md, step 1, then open a new PowerShell window."
}

$engine = Join-Path $root "bin\stockfish.exe"
if (-not (Test-Path $engine)) { & (Join-Path $PSScriptRoot "get-stockfish.ps1") }

# An engine built without its neural network starts but cannot search.
& $engine bench 16 1 4 | Out-Null
if ($LASTEXITCODE -ne 0) {
    Remove-Item $engine
    throw "The engine cannot search. Run this script again."
}

Push-Location $root
try {
    cargo build --release
    Check "Building the app"
} finally {
    Pop-Location
}

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item (Join-Path $root "target\release\chess_opening_trainer.exe") $dist
Copy-Item $engine $dist
Copy-Item (Join-Path $root "LICENSE"), (Join-Path $root "README.md") $dist
Write-Host "Done. Start $dist\chess_opening_trainer.exe"
