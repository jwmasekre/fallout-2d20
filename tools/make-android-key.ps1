<#
.SYNOPSIS
    Makes the key the Android app is signed with. Needed once.

.DESCRIPTION
    Android only installs a new version over an old one when both are signed
    with the same key; otherwise the app has to be removed first, and its
    characters go with it. This makes such a key and hands it to GitHub as two
    secrets, so the APKs built there are signed with it.

    The key is written to a folder outside the repository. Keep a copy of that
    folder somewhere safe: GitHub never shows a secret again, and without the
    key no later version can replace an installed one.

    Uses the openssl that comes with Git for Windows. If the GitHub command
    line (gh) is installed and signed in, it sets the secrets; if not, this
    says what to paste where.

.PARAMETER Folder
    Where the key goes. Defaults to ..\fallout_2d20_android_key (next to the
    repository).

.EXAMPLE
    .\tools\make-android-key.ps1
#>
[CmdletBinding()]
param(
    [string]$Folder
)
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Folder) { $Folder = Join-Path (Split-Path -Parent $repo) "fallout_2d20_android_key" }
$Folder = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Folder)
if (($Folder.TrimEnd('\', '/') + '\').StartsWith($repo.TrimEnd('\', '/') + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw "$Folder is inside the repository, which is public. Choose a folder outside it."
}
$store = Join-Path $Folder "fallout_2d20.p12"
$passwordFile = Join-Path $Folder "password.txt"

if (Test-Path $store) {
    Write-Host "Using the key that's already in $Folder"
    $password = (Get-Content $passwordFile -Raw).Trim()
} else {
    $openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
    if (-not $openssl) {
        $git = (Get-Command git -ErrorAction SilentlyContinue).Source
        if ($git) {
            $root = Split-Path -Parent (Split-Path -Parent $git)
            $openssl = @("usr\bin\openssl.exe", "mingw64\bin\openssl.exe") |
                ForEach-Object { Join-Path $root $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
        }
    }
    if (-not $openssl) { throw "openssl wasn't found. It comes with Git for Windows (usr\bin\openssl.exe)." }

    New-Item -ItemType Directory -Force $Folder | Out-Null
    $bytes = New-Object byte[] 24
    $random = [Security.Cryptography.RandomNumberGenerator]::Create()
    $random.GetBytes($bytes)
    $password = -join ($bytes | ForEach-Object { $_.ToString("x2") })
    # no line ending: openssl would take a carriage return for a part of it
    Set-Content -Path $passwordFile -Value $password -Encoding ascii -NoNewline

    $key = Join-Path $Folder "key.tmp"
    $cert = Join-Path $Folder "cert.tmp"
    try {
        # openssl reports its progress as if it were an error
        $ErrorActionPreference = "Continue"
        & $openssl req -x509 -newkey rsa:4096 -nodes -sha256 -days 18250 -subj "/CN=fallout_2d20" -keyout $key -out $cert 2>$null
        if ($LASTEXITCODE -ne 0) { throw "openssl could not make the key" }
        & $openssl pkcs12 -export -name app -inkey $key -in $cert -out $store -passout "file:$passwordFile" 2>$null
        if ($LASTEXITCODE -ne 0) { throw "openssl could not write $store" }
    } finally {
        $ErrorActionPreference = "Stop"
        Remove-Item $key, $cert -ErrorAction SilentlyContinue
    }
    Write-Host "Made a key in $Folder"
}
Write-Host "Keep a copy of that folder somewhere safe, and never put it in the repository." -ForegroundColor Yellow

$text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($store))
if (Get-Command gh -ErrorAction SilentlyContinue) {
    Push-Location $repo
    try {
        Write-Host "> gh secret set ANDROID_KEYSTORE_BASE64"
        $text | gh secret set ANDROID_KEYSTORE_BASE64
        $first = $LASTEXITCODE
        Write-Host "> gh secret set ANDROID_KEYSTORE_PASSWORD"
        $password | gh secret set ANDROID_KEYSTORE_PASSWORD
        if ($first -eq 0 -and $LASTEXITCODE -eq 0) {
            Write-Host "GitHub has the key: the next Android build is signed with it." -ForegroundColor Green
            return
        }
    } finally {
        Pop-Location
    }
    Write-Host "gh couldn't set them, so by hand:"
}
Write-Host ""
Write-Host "On GitHub, open the repository's Settings > Secrets and variables > Actions, and add two repository secrets:"
Set-Clipboard $text
Write-Host "  1. ANDROID_KEYSTORE_BASE64: it's on the clipboard now, so paste it."
Read-Host "     Press Enter here once it's saved" | Out-Null
Set-Clipboard $password
Write-Host "  2. ANDROID_KEYSTORE_PASSWORD: now this one is on the clipboard."
Read-Host "     Press Enter here once it's saved" | Out-Null
Set-Clipboard " "
Write-Host "Done: the next Android build is signed with your key." -ForegroundColor Green
