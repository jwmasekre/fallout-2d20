<#
.SYNOPSIS
    Builds, tries out, tags and packages a fallout_2d20 release.

.DESCRIPTION
    Checks that the release can be tagged, builds it, copies both programs
    (fallout_2d20.exe and the campaign builder, fallout_campaign.exe) into the
    releases folder and starts the first so you can try it (and so it migrates
    the database there), then, once you've closed it and said yes, creates the
    annotated tag v<Version>, pushes it, and zips the programs, database,
    readme.txt and LICENSE into fallout_2d20-<Version>-windows.zip. A second
    zip, fallout_2d20-<Version>-windows-update.zip, is the same without the
    database, for people who already have the app: unzipping it over the old
    one keeps their characters. Attach both to the release on GitHub; the app
    looks for the update zip by that name. Every git or cargo command is
    printed before it runs.

    Checks, in order:
      - the version looks like 2.2.0
      - the working tree has no uncommitted changes to tracked files
      - the commit exists, and is already on origin/main (pushed)
      - every crate's Cargo.toml at that commit says this version
      - the tag doesn't exist yet, locally or on GitHub
      - (packaging) the commit is the one checked out, the releases folder has
        the database and readme.txt, and the zips don't exist yet

.PARAMETER Version
    The version to release, without the v (for example "2.2.0").

.PARAMETER Commit
    The commit to tag. Defaults to HEAD.

.PARAMETER Build
    Build without packaging (packaging always builds).

.PARAMETER NoPackage
    Only tag: skip the copy, the test run and the zip.

.PARAMETER ReleasesDir
    Where the exe is copied and the zip is made. Defaults to
    ..\fallout_2d20_releases (next to the repository).

.PARAMETER NoPush
    Create the tag locally but don't push it.

.PARAMETER Yes
    Don't ask for confirmation before tagging.

.EXAMPLE
    .\tools\tag-release.ps1 -Version "2.2.0"

.EXAMPLE
    .\tools\tag-release.ps1 -Version "2.2.0" -Commit 323b841 -NoPackage
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Version,
    [string]$Commit = "HEAD",
    [switch]$Build,
    [switch]$NoPackage,
    [string]$ReleasesDir = "..\fallout_2d20_releases",
    [switch]$NoPush,
    [switch]$Yes
)

# Every command is checked by its exit code instead; see Run below.
$ErrorActionPreference = "Continue"

function Fail([string]$message) {
    Write-Host "error: $message" -ForegroundColor Red
    exit 1
}

# Prints a command, runs it, stops if it fails, and returns its output.
function Run([string]$exe, [string[]]$arguments, [switch]$Quiet) {
    Write-Host "> $exe $($arguments -join ' ')" -ForegroundColor DarkGray
    # Windows PowerShell 5.1 turns anything a program writes to stderr into an
    # error, and git writes progress there, so don't stop on those.
    $ErrorActionPreference = "Continue"
    $output = & $exe @arguments 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    if (-not $Quiet -and $output) { $output | ForEach-Object { Write-Host "  $_" } }
    if ($code -ne 0) {
        if ($Quiet -and $output) { $output | ForEach-Object { Write-Host "  $_" } }
        Fail "'$exe $($arguments -join ' ')' failed (exit code $code)"
    }
    return $output
}

# Accept "v2.2.0" too.
$Version = $Version.Trim().TrimStart([char[]]"vV")
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
    Fail "version should look like 2.2.0 (got '$Version')"
}
$tag = "v$Version"

# Work from the repository root, wherever the script is run from.
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Write-Host "repository: $root"

if (-not (Get-Command git -ErrorAction SilentlyContinue)) { Fail "git isn't on the PATH" }

# Uncommitted changes to tracked files.
$dirty = Run git @("status", "--porcelain", "--untracked-files=no") -Quiet
if ($dirty) {
    $dirty | ForEach-Object { Write-Host "  $_" }
    Fail "there are uncommitted changes; commit or stash them first"
}

# Up-to-date view of GitHub.
Run git @("fetch", "--quiet", "origin", "main") | Out-Null

$sha = & git rev-parse --verify --quiet "$Commit^{commit}"
if ($LASTEXITCODE -ne 0 -or -not $sha) { Fail "commit '$Commit' not found" }
$sha = "$sha".Trim()
$short = "$(Run git @('rev-parse', '--short', $sha) -Quiet)".Trim()
$subject = "$(Run git @('log', '-1', '--format=%s', $sha) -Quiet)".Trim()

& git merge-base --is-ancestor $sha origin/main
if ($LASTEXITCODE -ne 0) {
    Fail "$short isn't on origin/main yet; push it first"
}

# Every crate's version at that commit.
$manifests = Run git @("ls-tree", "--name-only", $sha, "crates/") -Quiet |
    ForEach-Object { "$_/Cargo.toml" }
foreach ($manifest in $manifests) {
    $text = (& git show "${sha}:$manifest" 2>$null) -join "`n"
    if ($LASTEXITCODE -ne 0) { continue }
    if ($text -match '(?m)^version\s*=\s*"([^"]+)"') {
        if ($Matches[1] -ne $Version) {
            Fail "$manifest says $($Matches[1]), not $Version (bump the versions and commit first)"
        }
    }
}

# The tag mustn't exist yet.
& git rev-parse --verify --quiet "refs/tags/$tag" | Out-Null
if ($LASTEXITCODE -eq 0) { Fail "tag $tag already exists locally (git tag -d $tag removes it)" }
$remote = Run git @("ls-remote", "--tags", "origin", "refs/tags/$tag") -Quiet
if ($remote) { Fail "tag $tag already exists on GitHub" }

$package = -not $NoPackage
if ($package) {
    # The exe is built from the working tree, so it has to be the tagged commit.
    $head = "$(Run git @('rev-parse', 'HEAD') -Quiet)".Trim()
    if ($head -ne $sha) {
        Fail "packaging builds what's checked out ($((Run git @('rev-parse', '--short', 'HEAD') -Quiet))), not $short; check out $short or use -NoPackage"
    }
    if (-not (Test-Path $ReleasesDir -PathType Container)) {
        Fail "releases folder $ReleasesDir doesn't exist (or use -ReleasesDir / -NoPackage)"
    }
    $ReleasesDir = (Resolve-Path $ReleasesDir).Path
    foreach ($file in @("fallout_2d20.db", "readme.txt")) {
        if (-not (Test-Path (Join-Path $ReleasesDir $file))) { Fail "$ReleasesDir has no $file" }
    }
    $zip = Join-Path $ReleasesDir "fallout_2d20-$Version-windows.zip"
    $updateZip = Join-Path $ReleasesDir "fallout_2d20-$Version-windows-update.zip"
    foreach ($file in @($zip, $updateZip)) {
        if (Test-Path $file) { Fail "$file already exists" }
    }
    $exe = Join-Path $ReleasesDir "fallout_2d20.exe"
    $db = Join-Path $ReleasesDir "fallout_2d20.db"
}

if ($Build -or $package) {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Fail "cargo isn't on the PATH" }
    Write-Host "> cargo build --release -p fallout_app -p fallout_campaign" -ForegroundColor DarkGray
    & cargo build --release -p fallout_app -p fallout_campaign
    if ($LASTEXITCODE -ne 0) { Fail "release build failed" }
}

if ($package) {
    Write-Host "> copy target\release\fallout_2d20.exe, fallout_campaign.exe and LICENSE to $ReleasesDir" -ForegroundColor DarkGray
    Copy-Item .\target\release\fallout_2d20.exe $exe -Force -ErrorAction Stop
    Copy-Item .\target\release\fallout_campaign.exe (Join-Path $ReleasesDir "fallout_campaign.exe") -Force -ErrorAction Stop
    Copy-Item .\LICENSE (Join-Path $ReleasesDir "LICENSE") -Force -ErrorAction Stop

    # Try it out; this also migrates the release database. The app backs the
    # database up first; those backups stay out of the zip.
    $dbBefore = (Get-Item $db).LastWriteTime
    Write-Host ""
    Write-Host "starting the release build; try it, then close it to carry on" -ForegroundColor Yellow
    Write-Host "> $exe" -ForegroundColor DarkGray
    $app = Start-Process $exe -WorkingDirectory $ReleasesDir -Wait -PassThru
    if ($app.ExitCode -ne 0) { Write-Host "warning: the app exited with code $($app.ExitCode)" -ForegroundColor Yellow }
    if ((Get-Item $db).LastWriteTime -ne $dbBefore) { Write-Host "the release database was updated" }
}

Write-Host ""
Write-Host "tag:     $tag"
Write-Host "commit:  $short $subject"
Write-Host "push:    $(if ($NoPush) { 'no' } else { 'yes, to origin' })"
if ($package) { Write-Host "package: $zip"; Write-Host "         $updateZip" }
if (-not $Yes) {
    $answer = Read-Host "create this tag$(if ($package) { ' and the zips' })? [y/N]"
    if ($answer -notmatch '^(y|yes)$') {
        Write-Host "nothing tagged$(if ($package) { '; the exe is still in the releases folder' })"
        exit 0
    }
}

Run git @("tag", "-a", $tag, $sha, "-m", $Version) | Out-Null
if (-not $NoPush) {
    Run git @("push", "origin", $tag) | Out-Null
    Write-Host "tagged $short as $tag and pushed it" -ForegroundColor Green
} else {
    Write-Host "tagged $short as $tag (not pushed; git push origin $tag pushes it)" -ForegroundColor Green
}

if ($package) {
    $update = @("fallout_2d20.exe", "fallout_campaign.exe", "readme.txt", "LICENSE")
    foreach ($made in @(@($zip, ($update + "fallout_2d20.db")), @($updateZip, $update))) {
        $path, $names = $made
        $files = $names | ForEach-Object { Join-Path $ReleasesDir $_ }
        Write-Host "> Compress-Archive -> $path" -ForegroundColor DarkGray
        Compress-Archive -Path $files -DestinationPath $path -ErrorAction Stop
        $hash = (Get-FileHash $path -Algorithm SHA256).Hash.ToLower()
        Write-Host "packaged $path" -ForegroundColor Green
        Write-Host "sha256 $hash"
    }
    Write-Host "attach both zips to the release on GitHub"
}
