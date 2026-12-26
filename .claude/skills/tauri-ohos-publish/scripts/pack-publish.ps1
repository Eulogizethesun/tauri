# pack-publish.ps1 — build the OHPM-publishable HAR from an openharmony-ability checkout.
#
# Lives in the tauri-ohos-publish skill: it is publish-process tooling around
# the repo's own aggregate packer. It runs against an openharmony-ability
# checkout passed as the target dir and does not depend on its own location:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File pack-publish.ps1 `
#     <path-to-openharmony-ability>
#
# The repo's `pack.bat` / `scripts/pack-aggregate.mjs` already produce the
# single aggregate `@ylong-rs/ohrs-ability` package:
#   - package/ mirrors native_ability/ metadata + ets + resources + module.json5
#   - all 20 plugins/* are inlined under package/src/main/ets/plugins/<name>/
#     with imports rewritten to the internal ability_exports barrel and to
#     sibling plugin index barrels
#   - package/oh-package.json5 is stamped with the publish identity
#     (@ylong-rs/ohrs-ability + Eulogizethesun repository), README package-name
#     references are rewritten (leaving `@ohos-rs/ability-plugin-*` alone)
#   - LICENSE / LICENSE-APACHE / LICENSE-MIT are copied from the repo root
#     (`native_ability/LICENSE*` are `../` symlinks, broken on Windows)
#   - package/src/main/ets/plugins/all.ets exports `allBridgePlugins`
#   - a guard rejects residual `@ohos-rs/*` specifiers or unresolved relative
#     imports before tarring `ability.har`
#
# This script re-runs that packer, validates the generated tree, and writes the
# versioned publish artifact `ohrs-ability-<version>.har` (a copy of
# `ability.har`). No source file is modified.

param([string]$ScriptDir)

$ErrorActionPreference = 'Stop'

if (-not $ScriptDir) {
  throw "usage: pack-publish.ps1 <path-to-openharmony-ability>"
}
$ScriptDir = $ScriptDir.Trim(' "\').Replace('/', '\')
if (-not (Test-Path (Join-Path $ScriptDir 'pack.bat'))) {
  throw "$ScriptDir does not look like an openharmony-ability checkout (pack.bat not found)"
}

$pubName = '@ylong-rs/ohrs-ability'
$pubRepo = 'https://github.com/Eulogizethesun/openharmony-ability.git'

# 1) Run the aggregate packer (rebuilds package/ + ability.har). It is
#    cwd-independent, but pin the cwd for consistency with manual runs.
Push-Location $ScriptDir
try {
  & cmd.exe /c (Join-Path $ScriptDir 'pack.bat')
  if ($LASTEXITCODE -ne 0) { throw "pack.bat failed (exit $LASTEXITCODE)" }
} finally {
  Pop-Location
}

$pkgDir   = Join-Path $ScriptDir 'package'
$manifest = Join-Path $pkgDir   'oh-package.json5'
$readme   = Join-Path $pkgDir   'README.md'
$har      = Join-Path $ScriptDir 'ability.har'

# 2) Validate the generated tree.
$manifestText = [System.IO.File]::ReadAllText($manifest)
if ($manifestText -notmatch ('"name"\s*:\s*"' + [regex]::Escape($pubName) + '"')) {
  throw "generated manifest does not carry name `"$pubName`""
}
if ($manifestText -notmatch ('"repository"\s*:\s*"' + [regex]::Escape($pubRepo) + '"')) {
  throw "generated manifest does not carry repository `"$pubRepo`""
}
if ($manifestText -notmatch '"version"\s*:\s*"([^"]+)"') {
  throw "no version field in $manifest"
}
$version = $Matches[1]

foreach ($f in @('README.md', 'CHANGELOG.md', 'LICENSE', 'LICENSE-APACHE', 'LICENSE-MIT',
                 'src\main\module.json5', 'src\main\ets\plugins\all.ets')) {
  $path = Join-Path $pkgDir $f
  if (-not (Test-Path $path)) { throw "generated package is missing required file: $f" }
}
foreach ($f in @('LICENSE', 'LICENSE-APACHE', 'LICENSE-MIT')) {
  $path = Join-Path $pkgDir $f
  if ((Get-Item $path).Length -lt 100) {
    throw "generated $f is suspiciously small - real license text was not staged"
  }
}

$readmeText = [System.IO.File]::ReadAllText($readme)
if ($readmeText -notmatch [regex]::Escape($pubName)) {
  throw "generated README does not reference `"$pubName`""
}
if ($readmeText -match '@ohos-rs/ability(?!-)') {
  throw "generated README still contains a bare @ohos-rs/ability reference"
}

if (-not (Test-Path $har)) {
  throw "pack.bat did not produce ability.har"
}

# 3) Versioned publish artifact next to ability.har.
$harPath = Join-Path $ScriptDir ("ohrs-ability-{0}.har" -f $version)
Copy-Item $har $harPath -Force

Write-Host ''
Write-Host "[pack-publish] publish HAR : $harPath"
Write-Host "[pack-publish] identity    : $pubName @ $version (repository: $pubRepo)"
Write-Host "[pack-publish] dev HAR     : ability.har (same aggregate tree)"
Write-Host "[pack-publish] source tree : untouched (package/ is generated output)"
