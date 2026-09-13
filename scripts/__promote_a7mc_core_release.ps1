param(
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
  [string]$BuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
  [string]$ScriptId
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

$repo_root   = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$receipt_path = Join-Path $repo_root "artifacts/a7mc/$BuildId.backend_registration.json"

if (-not (Test-Path -LiteralPath $receipt_path -PathType Leaf)) {
  throw 'staged core receipt is missing'
}

$receipt = Get-Content -LiteralPath $receipt_path -Raw | ConvertFrom-Json

if (
  [long]$receipt.version -ne 1 -or
  [string]$receipt.status -cne 'staged' -or
  [string]$receipt.script_id -cne $ScriptId -or
  [string]$receipt.build_id -cne $BuildId -or
  [string]$receipt.release_id -cnotmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'
) {
  throw 'staged core receipt identity is invalid'
}

throw 'CORE_PROMOTION_CONTRACT_REQUIRED: no frozen core activation endpoint or signed promotion receipt exists; the backend release must remain staged, and the updater deployment promote endpoint must not be used for runtime core activation'
