param([switch]$NoWatch)

$ErrorActionPreference = 'Stop'

$repo        = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$configPath  = Join-Path $repo '.env.local'
$required    = @(

    'A7MC_SCRIPT_ID'
    'A7MC_BUILD_ID'
    'A7MC_CORE_CIPHER_SHA256_B64'
    'A7MC_SERVER_SPKI_CURRENT_B64'
    'A7MC_SERVER_SPKI_NEXT_B64'

)

function new_dev_uuid {

    param(
        [string]$scope,
        [string]$scriptId
    )

    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $bytes = $sha256.ComputeHash([Text.Encoding]::UTF8.GetBytes("a7omic-dev-$scope-$scriptId"))
    } finally {
        $sha256.Dispose()
    }
    $bytes[6] = ($bytes[6] -band 0x0f) -bor 0x40
    $bytes[8] = ($bytes[8] -band 0x3f) -bor 0x80
    $hex = -join $bytes[0..15].ForEach({ $_.ToString('x2') })

    return "$($hex.Substring(0, 8))-$($hex.Substring(8, 4))-$($hex.Substring(12, 4))-$($hex.Substring(16, 4))-$($hex.Substring(20, 12))"
}

if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
    throw 'A7MC development config is missing. Create .env.local before starting the app.'
}

$values = @{}
foreach ($line in Get-Content -LiteralPath $configPath) {
    $trimmed = $line.Trim()
    if (-not $trimmed -or $trimmed.StartsWith('#')) {
        continue
    }

    $parts = $trimmed.Split('=', 2)
    if ($parts.Count -ne 2) {
        throw 'A7MC development config contains an invalid line.'
    }

    $name = $parts[0].Trim()
    if ($required -notcontains $name) {
        continue
    }
    if ($values.ContainsKey($name)) {
        throw "A7MC development config contains duplicate $name entries."
    }

    $value = $parts[1].Trim()
    if (-not $value) {
        throw "A7MC development config contains an empty $name value."
    }
    $values[$name] = $value
}

$missing = @($required | Where-Object { -not $values.ContainsKey($_) })
if ($missing.Count -gt 0) {
    throw "A7MC development config is missing: $($missing -join ', ')."
}

foreach ($name in $required) {
    [Environment]::SetEnvironmentVariable($name, $values[$name], 'Process')
}

$authReleaseId   = new_dev_uuid -scope 'auth-release' -scriptId $values['A7MC_SCRIPT_ID']
$clientReleaseId = new_dev_uuid -scope 'client-release' -scriptId $values['A7MC_SCRIPT_ID']
$runtime = @{

    A7MC_APP_RELEASE_ID          = $clientReleaseId
    A7MC_AUTH_BINDING_HASH_B64   = $values['A7MC_CORE_CIPHER_SHA256_B64']
    A7MC_AUTH_BODY_VERSION       = '1'
    A7MC_AUTH_BUILD_ID           = $values['A7MC_BUILD_ID']
    A7MC_AUTH_PURPOSE            = 'runtime'
    A7MC_AUTH_RELEASE_ID         = $authReleaseId
    A7MC_CLIENT_BUILD_ID         = $values['A7MC_BUILD_ID']
    A7MC_CLIENT_RELEASE_ID       = $clientReleaseId

}
foreach ($name in $runtime.Keys) {
    [Environment]::SetEnvironmentVariable($name, $runtime[$name], 'Process')
}
[Environment]::SetEnvironmentVariable('A7MC_DEV_NO_AUTH', '1', 'Process')

$tauri = Join-Path $repo 'node_modules\.bin\tauri.exe'
if (-not (Test-Path -LiteralPath $tauri -PathType Leaf)) {
    throw 'Tauri CLI is missing. Run bun install before starting the app.'
}

Push-Location $repo
try {
    $env:TAURI_APP_PATH = 'apps/desktop'
    $env:TAURI_FRONTEND_PATH = '.'
    $tauriArgs = @('dev')
    if ($NoWatch) { $tauriArgs += '--no-watch' }
    & $tauri @tauriArgs
    $exitCode = $LASTEXITCODE
} finally {
    Pop-Location
}

exit $exitCode
