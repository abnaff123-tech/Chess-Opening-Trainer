# Builds Stockfish from C++ source, then the app, and collects both in dist\.
# Run from the project folder:
#   powershell -ExecutionPolicy Bypass -File scripts\windows\setup.ps1
param([string]$Msys = "C:\msys64")

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$bash = Join-Path $Msys "usr\bin\bash.exe"

function Check($what) {
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit code $LASTEXITCODE)" }
}

foreach ($tool in "git", "cargo") {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "$tool was not found. See README.md, step 1, then open a new PowerShell window."
    }
}
if (-not (Test-Path $bash)) { throw "MSYS2 was not found in $Msys. See README.md, step 1." }

$engine = Join-Path $root "bin\stockfish.exe"
if (-not (Test-Path $engine)) {
    $source = Join-Path $root "third_party\Stockfish"
    if (-not (Test-Path $source)) {
        git clone --branch sf_19 --depth 1 https://github.com/official-stockfish/Stockfish $source
        Check "Downloading Stockfish"
    }

    $env:MSYSTEM = "UCRT64"
    $env:CHERE_INVOKING = "1"   # keep the current folder in the login shell
    & $bash -lc "pacman -S --needed --noconfirm make mingw-w64-ucrt-x86_64-gcc util-linux"
    Check "Installing the C++ compiler"

    $jobs = $env:NUMBER_OF_PROCESSORS
    Push-Location (Join-Path $source "src")
    try {
        & $bash -lc "make -j$jobs profile-build ARCH=x86-64-universal COMP=mingw"
        if ($LASTEXITCODE -ne 0) {
            Write-Host "Profile-guided build failed. Trying a plain build."
            & $bash -lc "make clean && make -j$jobs build ARCH=x86-64-universal COMP=mingw"
            Check "Building Stockfish"
        }
        New-Item -ItemType Directory -Force (Join-Path $root "bin") | Out-Null
        Copy-Item stockfish.exe $engine
    } finally {
        Pop-Location
    }
}

# An engine built without its neural network starts but cannot search.
& $engine bench 16 1 4 | Out-Null
if ($LASTEXITCODE -ne 0) {
    Remove-Item $engine
    throw "The engine cannot search. Delete third_party\Stockfish and run this script again."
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
