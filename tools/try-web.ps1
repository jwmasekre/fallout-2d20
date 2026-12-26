# Tries the website on this computer, with a copy of your database: nothing you
# do there touches the real one. Only this computer can reach it.
#
#   .\tools\try-web.ps1                      go on with the copy from last time
#   .\tools\try-web.ps1 -Fresh               start over with a new copy
#   .\tools\try-web.ps1 -Database other.db   which database to copy
#
# The first time, choose any name and password. Ctrl+C stops it.
param(
    [string]$Database = "$HOME\Desktop\fallout_2d20\fallout_2d20.db",
    [switch]$Fresh,
    [switch]$NoBrowser
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$data = Join-Path $root "target\try-web"
$address = "http://localhost:8420"

if ($Fresh -and (Test-Path $data)) { Remove-Item $data -Recurse -Force }
if (-not (Test-Path "$data\game.db")) {
    if (-not (Test-Path $Database)) { throw "There's no database at $Database. Say where it is with -Database." }
    New-Item -ItemType Directory -Force $data | Out-Null
    # (the newest changes are in the -wal file while the app is open)
    if (Test-Path "$Database-wal") { Copy-Item "$Database-wal" "$data\game.db-wal" }
    Copy-Item $Database "$data\game.db"
}

if (-not (Get-Command npm -ErrorAction SilentlyContinue)) { $env:PATH += ";$env:ProgramFiles\nodejs" }
Push-Location "$root\web"
try {
    if (-not (Test-Path node_modules)) { npm ci; if ($LASTEXITCODE) { throw "npm ci failed" } }
    npm run build
    if ($LASTEXITCODE) { throw "the pages couldn't be built" }
} finally { Pop-Location }
Push-Location $root
try {
    $env:CARGO_PROFILE_DEV_DEBUG = "0" # smaller and quicker to build
    cargo build -p fallout_server
    if ($LASTEXITCODE) { throw "the server couldn't be built" }
    $env:FALLOUT_URL = $address
    $env:FALLOUT_DATA = $data
    $env:FALLOUT_WEB = "$root\web\build"
    $env:FALLOUT_LISTEN = "127.0.0.1:8420"
    $open = $address
    & "$root\target\debug\fallout_server.exe" | ForEach-Object {
        $_
        if ($_ -match "^\s*(http\S+)\s*$") { $open = $Matches[1] }
        if ($_ -like "listening on*" -and -not $NoBrowser) { Start-Process $open }
    }
} finally { Pop-Location }
