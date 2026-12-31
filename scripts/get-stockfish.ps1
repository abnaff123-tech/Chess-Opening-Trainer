# Downloads the official Stockfish 19 build for Windows into bin\.
# Run from the project folder:
#   powershell -ExecutionPolicy Bypass -File scripts\get-stockfish.ps1

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"   # the progress bar makes downloads very slow
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$root = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $root "bin"
$url = "https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-windows-x86-64-universal.zip"
$hash = "3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7"

$work = Join-Path ([IO.Path]::GetTempPath()) "stockfish-download-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
try {
    $zip = Join-Path $work "stockfish.zip"
    Write-Host "Downloading Stockfish (about 80 MB)..."
    Invoke-WebRequest -UseBasicParsing $url -OutFile $zip
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $hash) {
        throw "The Stockfish download is damaged or has changed. Run this script again."
    }
    Expand-Archive $zip $work
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item (Join-Path $work "stockfish/stockfish-windows-x86-64-universal.exe") (Join-Path $bin "stockfish.exe")
    Copy-Item (Join-Path $work "stockfish/Copying.txt") (Join-Path $bin "Stockfish-licence.txt")
} finally {
    Remove-Item -Recurse -Force $work
}
Write-Host "Stockfish saved in $bin"
