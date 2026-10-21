param(
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
  [string]$BuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
  [string]$ClientVersion,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
  [string]$MinClientVersion
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

$repo_root = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$changes   = @(& git -C $repo_root status --porcelain=v1 --untracked-files=all)

if ($LASTEXITCODE -ne 0 -or $changes.Count -ne 0) {
  throw 'core preparation requires a clean maintainer checkout'
}

$package = Get-Content -LiteralPath (Join-Path $repo_root 'package.json') -Raw | ConvertFrom-Json

if ([string]$package.version -cne $ClientVersion) {
  throw 'core client version must match package.json'
}

if ([version]$MinClientVersion -gt [version]$ClientVersion) {
  throw 'minimum client version cannot exceed the core client version'
}

$pack_params = @{
  BuildId          = $BuildId
  ClientVersion    = $ClientVersion
  MinClientVersion = $MinClientVersion
}
& (Join-Path $PSScriptRoot '__pack_a7mc_core.ps1') @pack_params

if (-not $?) {
  throw 'core preparation failed'
}

$release_root  = Join-Path $repo_root "apps/desktop/assets/a7mc/releases/$BuildId"
$manifest_path = Join-Path $release_root 'release_manifest.json'
$core_path     = Join-Path $release_root 'core.bin'

foreach ($path in @($manifest_path, $core_path)) {
  if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
    throw 'core preparation did not produce the immutable candidate pair'
  }
}

[ordered]@{
  schema         = 'a7mc-core-prepare/1'
  status         = 'prepared'
  build_id       = $BuildId
  client_version = $ClientVersion
  manifest_path  = [System.IO.Path]::GetRelativePath($repo_root, $manifest_path).Replace('\', '/')
  core_path      = [System.IO.Path]::GetRelativePath($repo_root, $core_path).Replace('\', '/')
  next_step      = "pwsh -File scripts/__verify_a7mc_core_candidate.ps1 -BuildId $BuildId"
} | ConvertTo-Json -Compress
