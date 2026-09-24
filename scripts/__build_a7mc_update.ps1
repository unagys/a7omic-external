param(
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
  [string]$ReleaseId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
  [string]$RuntimeAuthReleaseId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
  [string]$ScriptId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{8,96}$')]
  [string]$AppBuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{8,96}$')]
  [string]$RuntimeAuthBuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{8,96}$')]
  [string]$CoreBuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{8,96}$')]
  [string]$BootstrapperBuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{40}$')]
  [string]$SourceSha,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[1-9][0-9]{0,19}$')]
  [string]$RunId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9_-]+$')]
  [string]$CurrentServerSpkiB64,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9_-]+$')]
  [string]$NextServerSpkiB64,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9_-]+$')]
  [string]$UpdateRootCurrentSpkiB64,

  [AllowEmptyString()]
  [string]$UpdateRootNextSpkiB64 = '',

  [Parameter(Mandatory = $true)]
  [string]$PayloadRoot,

  [ValidateSet('free', 'trusted_publisher')]
  [string]$AuthenticodePolicy = 'free',

  [string]$CertificateThumbprint,

  [string]$TimestampUrl,

  [AllowEmptyString()]
  [string]$BootstrapperReleaseId = '',

  [AllowEmptyString()]
  [string]$BootstrapperAuthReleaseId = '',

  [switch]$IncludeBootstrapper
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function assert_publisher_options {

  param(
    [ValidateSet('free', 'trusted_publisher')]
    [string]$Policy,
    [string]$Thumbprint,
    [string]$Timestamp
  )

  if ($Policy -ceq 'free') {
    if (-not [string]::IsNullOrWhiteSpace($Thumbprint) -or -not [string]::IsNullOrWhiteSpace($Timestamp)) {
      throw 'unsigned publisher mode cannot accept a certificate or timestamp URL'
    }
    return
  }
  if ($Thumbprint -cnotmatch '^[0-9A-F]{40}$') {
    throw 'trusted publisher mode requires a 40-character signer thumbprint'
  }
  if ($Timestamp -cnotmatch '^https://\S+$') {
    throw 'trusted publisher mode requires an HTTPS timestamp URL'
  }

}

function get_sha256 {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function get_sha256_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  $stream = [System.IO.File]::Open(
    $Path,
    [System.IO.FileMode]::Open,
    [System.IO.FileAccess]::Read,
    [System.IO.FileShare]::Read
  )

  try {
    $hash = [System.Security.Cryptography.SHA256]::HashData($stream)

    try {
      return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    }
    finally {
      [System.Array]::Clear($hash, 0, $hash.Length)
    }
  }
  finally {
    $stream.Dispose()
  }
}

function decode_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  if ($Value -cnotmatch '^[A-Za-z0-9_-]+$') {
    throw "$Context is not canonical unpadded base64url"
  }

  $padded = $Value.Replace('-', '+').Replace('_', '/')

  switch ($padded.Length % 4) {
    0 { }
    2 { $padded += '==' }
    3 { $padded += '=' }
    default { throw "$Context has an invalid base64url length" }
  }

  try {
    $decoded = [Convert]::FromBase64String($padded)
  }
  catch {
    throw "$Context is not valid base64url"
  }

  $canonical = [Convert]::ToBase64String($decoded).TrimEnd('=').Replace('+', '-').Replace('/', '_')

  if ($canonical -cne $Value) {
    [System.Array]::Clear($decoded, 0, $decoded.Length)
    throw "$Context is not canonical unpadded base64url"
  }

  return $decoded
}

function get_spki_kid {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $spki = decode_b64url -Value $Value -Context $Context

  try {
    if (
      $spki.Length -ne 44 -or
      [Convert]::ToHexString([byte[]]$spki[0..11]) -cne '302A300506032B6570032100'
    ) {
      throw "$Context must be an Ed25519 SPKI"
    }

    $hash = [System.Security.Cryptography.SHA256]::HashData($spki)

    try {
      return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    }
    finally {
      [System.Array]::Clear($hash, 0, $hash.Length)
    }
  }
  finally {
    [System.Array]::Clear($spki, 0, $spki.Length)
  }
}

function get_certificate_spki_hash {
  param(
    [Parameter(Mandatory = $true)]
    [System.Security.Cryptography.X509Certificates.X509Certificate2]$Certificate
  )

  $key = [System.Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPublicKey(
    $Certificate
  )

  if ($null -eq $key) {
    $key = [System.Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPublicKey(
      $Certificate
    )
  }

  if ($null -eq $key) {
    throw 'trusted publisher certificate key type is unsupported'
  }

  try {
    $spki = $key.ExportSubjectPublicKeyInfo()
    $hash = [System.Security.Cryptography.SHA256]::HashData($spki)

    try {
      return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    }
    finally {
      [System.Array]::Clear($spki, 0, $spki.Length)
      [System.Array]::Clear($hash, 0, $hash.Length)
    }
  }
  finally {
    $key.Dispose()
  }
}

function get_bootstrap_auth_binding {
  param(
    [Parameter(Mandatory = $true)]
    [string]$AuthReleaseId,

    [Parameter(Mandatory = $true)]
    [string]$BuildId,

    [Parameter(Mandatory = $true)]
    [string]$CommitSha
  )

  $domain       = [System.Text.Encoding]::ASCII.GetBytes("A7MC-BOOTSTRAPPER-AUTH-BINDING-V1`0")
  $release      = [Convert]::FromHexString($AuthReleaseId.Replace('-', ''))
  $build        = [System.Text.Encoding]::ASCII.GetBytes($BuildId)
  $source       = [Convert]::FromHexString($CommitSha)
  $build_length = [byte[]]@(
    (($build.Length -shr 24) -band 0xff),
    (($build.Length -shr 16) -band 0xff),
    (($build.Length -shr 8) -band 0xff),
    ($build.Length -band 0xff)
  )
  $binding = [byte[]]::new($domain.Length + $release.Length + 4 + $build.Length + $source.Length)
  $offset  = 0

  try {
    foreach ($part in @($domain, $release, $build_length, $build, $source)) {
      [System.Buffer]::BlockCopy($part, 0, $binding, $offset, $part.Length)
      $offset += $part.Length
    }

    $hash = [System.Security.Cryptography.SHA256]::HashData($binding)

    try {
      return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    }
    finally {
      [System.Array]::Clear($hash, 0, $hash.Length)
    }
  }
  finally {
    foreach ($bytes in @($domain, $release, $build_length, $build, $source, $binding)) {
      [System.Array]::Clear($bytes, 0, $bytes.Length)
    }
  }
}

function restore_environment_value {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Name,

    [AllowNull()]
    [string]$Value
  )

  if ($null -eq $Value) {
    Remove-Item -LiteralPath "Env:$Name" -ErrorAction SilentlyContinue
  }
  else {
    Set-Item -LiteralPath "Env:$Name" -Value $Value
  }
}

function assert_embedded_value {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [Parameter(Mandatory = $true)]
    [string]$Expected,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $bytes = [System.IO.File]::ReadAllBytes($Path)

  try {
    $latin_text = [System.Text.Encoding]::Latin1.GetString($bytes)
    $utf16_text = [System.Text.Encoding]::Unicode.GetString($bytes)

    if (
      $latin_text.IndexOf($Expected, [System.StringComparison]::Ordinal) -lt 0 -and
      $utf16_text.IndexOf($Expected, [System.StringComparison]::Ordinal) -lt 0
    ) {
      throw "$Context is not embedded in the compiled executable"
    }
  }
  finally {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
  }
}

function find_signtool {

  $command = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -First 1

  if ($null -ne $command) {
    return $command.Source
  }

  $kits_root = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'

  if (-not (Test-Path -LiteralPath $kits_root -PathType Container)) {
    throw 'signtool.exe is unavailable for trusted publisher mode'
  }

  $candidate = Get-ChildItem -LiteralPath $kits_root -Directory |
    Sort-Object -Property Name -Descending |
    ForEach-Object { Join-Path $_.FullName 'x64/signtool.exe' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Select-Object -First 1

  if ($null -eq $candidate) {
    throw 'signtool.exe is unavailable for trusted publisher mode'
  }

  return $candidate
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

if ($RuntimeAuthBuildId -cne $CoreBuildId) {
  throw 'current runtime auth and encrypted core build ids must match'
}

if ($AppBuildId -cne "a7mc-app-$SourceSha-$RunId") {
  throw 'app build id must bind the full source sha and GitHub run id'
}

if ($BootstrapperBuildId -cne "a7mc-bootstrapper-$SourceSha-$RunId") {
  throw 'bootstrapper build id must bind the full source sha and GitHub run id'
}

if ($ReleaseId -ceq $RuntimeAuthReleaseId) {
  throw 'app and runtime auth release UUIDs must be distinct'
}

$uuid_pattern = '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'

if ($IncludeBootstrapper) {
  if (
    $BootstrapperReleaseId -cnotmatch $uuid_pattern -or
    $BootstrapperAuthReleaseId -cnotmatch $uuid_pattern -or
    @(
      $ReleaseId,
      $RuntimeAuthReleaseId,
      $BootstrapperReleaseId,
      $BootstrapperAuthReleaseId |
        Sort-Object -Unique
    ).Count -ne 4
  ) {
    throw 'bootstrapper build requires distinct canonical app, runtime, self-update, and auth UUIDs'
  }
}
elseif (
  -not [string]::IsNullOrEmpty($BootstrapperReleaseId) -or
  -not [string]::IsNullOrEmpty($BootstrapperAuthReleaseId)
) {
  throw 'bootstrapper UUIDs are forbidden when no bootstrapper is being built'
}

if ([string]::IsNullOrWhiteSpace($env:RUNNER_TEMP)) {
  throw 'RUNNER_TEMP is unavailable on the isolated release runner'
}

$repo_root      = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$repo_prefix    = $repo_root.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
$payload_full   = [System.IO.Path]::GetFullPath($PayloadRoot)
$payload_parent = Split-Path -Parent $payload_full
$payload_leaf   = Split-Path -Leaf $payload_full
$core_root      = Join-Path $repo_root "src-tauri/assets/a7mc/releases/$CoreBuildId"
$manifest_path  = Join-Path $core_root 'release_manifest.json'
$core_path      = Join-Path $core_root 'core.bin'
$runner_temp    = [System.IO.Path]::GetFullPath($env:RUNNER_TEMP)
$runner_prefix  = $runner_temp.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
$target_root    = Join-Path $runner_temp "a7mc-app-target-$AppBuildId"
$bootstrap_target_root = Join-Path $runner_temp "a7mc-bootstrap-target-$BootstrapperBuildId"
$app_path       = Join-Path $target_root 'release/fatomic.exe'
$bootstrapper_path = Join-Path $bootstrap_target_root 'release/A7omicBootstrapper.exe'
$tauri_config   = Join-Path $repo_root 'src-tauri/tauri_v2.conf.json'

if (-not (Test-Path -LiteralPath $tauri_config -PathType Leaf)) {
  throw 'production V2 Tauri configuration is missing'
}

if ($payload_leaf -cne $AppBuildId) {
  throw 'payload directory name must exactly match the app build id'
}

if ($payload_full.StartsWith($repo_prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
  throw 'publish payload must stay outside the source checkout'
}

if (-not $payload_full.StartsWith($runner_prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
  throw 'publish payload must stay under RUNNER_TEMP on the isolated runner'
}

if (-not (Test-Path -LiteralPath $payload_parent -PathType Container)) {
  throw 'configured payload parent directory does not exist'
}

$payload_parent_info = Get-Item -LiteralPath $payload_parent -Force

if (($payload_parent_info.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
  throw 'configured payload parent cannot be a reparse point'
}

if (Test-Path -LiteralPath $payload_full) {
  throw 'immutable update payload already exists for this app build id'
}

foreach ($required_path in @($manifest_path, $core_path)) {
  if (-not (Test-Path -LiteralPath $required_path -PathType Leaf)) {
    throw "approved tracked core input is missing: $(Split-Path -Leaf $required_path)"
  }

  $relative_path = [System.IO.Path]::GetRelativePath($repo_root, $required_path).Replace('\', '/')
  & git -C $repo_root ls-files --error-unmatch -- $relative_path *> $null

  if ($LASTEXITCODE -ne 0) {
    throw "approved core input is not tracked: $relative_path"
  }
}

$core_manifest = Get-Content -LiteralPath $manifest_path -Raw | ConvertFrom-Json
$core_hash_b64 = get_sha256_b64url -Path $core_path
$current_root_kid = get_spki_kid -Value $UpdateRootCurrentSpkiB64 -Context 'current update root'
$next_root_kid    = ''

if (-not [string]::IsNullOrWhiteSpace($UpdateRootNextSpkiB64)) {
  if ($UpdateRootNextSpkiB64 -cnotmatch '^[A-Za-z0-9_-]+$') {
    throw 'next update root is not canonical unpadded base64url'
  }

  $next_root_kid = get_spki_kid -Value $UpdateRootNextSpkiB64 -Context 'next update root'

  if ($current_root_kid -ceq $next_root_kid) {
    throw 'current and next update roots must differ'
  }
}

if (
  [string]$core_manifest.build_id -cne $CoreBuildId -or
  [string]$core_manifest.core_cipher_sha256_b64url -cne $core_hash_b64
) {
  throw 'tracked core does not match its immutable release manifest'
}

$thumbprint = if ([string]::IsNullOrWhiteSpace($CertificateThumbprint)) {
  ''
}
else {
  $CertificateThumbprint.Replace(' ', '').ToUpperInvariant()
}

assert_publisher_options -Policy $AuthenticodePolicy -Thumbprint $thumbprint -Timestamp $TimestampUrl

if ($AuthenticodePolicy -ceq 'trusted_publisher') {
  $certificate = Get-Item -LiteralPath "Cert:/CurrentUser/My/$thumbprint" -ErrorAction Stop

  if (-not $certificate.HasPrivateKey) {
    throw 'trusted publisher certificate has no accessible private key'
  }

  if ($certificate.Subject -eq $certificate.Issuer) {
    throw 'self-signed trusted publisher certificates are forbidden'
  }

  $bootstrap_signer_spki = get_certificate_spki_hash -Certificate $certificate
}
else {
  $certificate = $null
  $bootstrap_signer_spki = ''
}

$tracked_changes = @(& git -C $repo_root status --porcelain=v1 --untracked-files=no)

if ($LASTEXITCODE -ne 0 -or $tracked_changes.Count -ne 0) {
  throw 'update build requires a clean tracked checkout'
}

$environment_names = @(
  'A7MC_APP_RELEASE_ID',
  'A7MC_BOOTSTRAPPER_PUBLISHER_POLICY',
  'A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64',
  'A7MC_AUTH_BODY_VERSION',
  'A7MC_AUTH_BINDING_HASH_B64',
  'A7MC_AUTH_BUILD_ID',
  'A7MC_AUTH_PURPOSE',
  'A7MC_AUTH_RELEASE_ID',
  'A7MC_AUTH_SOURCE_SHA',
  'A7MC_CLIENT_BUILD_ID',
  'A7MC_CLIENT_RELEASE_ID',
  'A7MC_SCRIPT_ID',
  'A7MC_SERVER_SPKI_CURRENT_B64',
  'A7MC_SERVER_SPKI_NEXT_B64',
  'A7MC_WINDOWS_PUBLISHER_POLICY',
  'A7MC_WINDOWS_SIGNING_THUMBPRINT',
  'A7MC_WINDOWS_TIMESTAMP_URL',
  'A7MC_UPDATE_ROOT_CURRENT_KID',
  'A7MC_UPDATE_ROOT_CURRENT_SPKI_B64',
  'A7MC_UPDATE_ROOT_NEXT_KID',
  'A7MC_UPDATE_ROOT_NEXT_SPKI_B64',
  'CARGO_INCREMENTAL',
  'CARGO_PROFILE_RELEASE_DEBUG',
  'CARGO_PROFILE_RELEASE_STRIP',
  'CARGO_TARGET_DIR',
  'CORE_RELEASE_REQUIRED'
)
$previous_environment = @{}

foreach ($name in $environment_names) {
  $previous_environment[$name] = [Environment]::GetEnvironmentVariable($name)
}

Remove-Item Env:A7MC_BOOTSTRAPPER_PUBLISHER_POLICY -ErrorAction SilentlyContinue
Remove-Item Env:A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64 -ErrorAction SilentlyContinue
$env:A7MC_APP_RELEASE_ID            = $ReleaseId
$env:A7MC_AUTH_BODY_VERSION         = '3'
$env:A7MC_AUTH_BINDING_HASH_B64     = $core_hash_b64
$env:A7MC_AUTH_BUILD_ID             = $RuntimeAuthBuildId
$env:A7MC_AUTH_PURPOSE              = 'runtime'
$env:A7MC_AUTH_RELEASE_ID           = $RuntimeAuthReleaseId
$env:A7MC_AUTH_SOURCE_SHA           = $SourceSha
$env:A7MC_CLIENT_BUILD_ID           = $AppBuildId
$env:A7MC_CLIENT_RELEASE_ID         = $ReleaseId
$env:A7MC_SCRIPT_ID                 = $ScriptId
$env:A7MC_SERVER_SPKI_CURRENT_B64   = $CurrentServerSpkiB64
$env:A7MC_SERVER_SPKI_NEXT_B64      = $NextServerSpkiB64
$env:A7MC_WINDOWS_PUBLISHER_POLICY  = $AuthenticodePolicy
$env:A7MC_UPDATE_ROOT_CURRENT_KID   = $current_root_kid
$env:A7MC_UPDATE_ROOT_CURRENT_SPKI_B64 = $UpdateRootCurrentSpkiB64

if ([string]::IsNullOrWhiteSpace($UpdateRootNextSpkiB64)) {
  Remove-Item Env:A7MC_UPDATE_ROOT_NEXT_KID -ErrorAction SilentlyContinue
  Remove-Item Env:A7MC_UPDATE_ROOT_NEXT_SPKI_B64 -ErrorAction SilentlyContinue
}
else {
  $env:A7MC_UPDATE_ROOT_NEXT_KID      = $next_root_kid
  $env:A7MC_UPDATE_ROOT_NEXT_SPKI_B64 = $UpdateRootNextSpkiB64
}

$env:CARGO_TARGET_DIR               = $target_root
$env:CARGO_INCREMENTAL              = '0'
$env:CARGO_PROFILE_RELEASE_DEBUG    = '0'
$env:CARGO_PROFILE_RELEASE_STRIP    = 'symbols'
$env:CORE_RELEASE_REQUIRED          = '1'

if ($AuthenticodePolicy -ceq 'trusted_publisher') {
  $env:A7MC_WINDOWS_SIGNING_THUMBPRINT = $thumbprint
  $env:A7MC_WINDOWS_TIMESTAMP_URL      = $TimestampUrl
}
else {
  Remove-Item Env:A7MC_WINDOWS_SIGNING_THUMBPRINT -ErrorAction SilentlyContinue
  Remove-Item Env:A7MC_WINDOWS_TIMESTAMP_URL -ErrorAction SilentlyContinue
}

Push-Location $repo_root

try {
  & bun install --frozen-lockfile --ignore-scripts

  if ($LASTEXITCODE -ne 0) {
    throw 'frozen root Bun install failed on the isolated release runner'
  }

  Push-Location (Join-Path $repo_root 'v2_ui_beta')

  try {
    & bun install --frozen-lockfile --ignore-scripts

    if ($LASTEXITCODE -ne 0) {
      throw 'frozen V2 Bun install failed on the isolated release runner'
    }
  }
  finally {
    Pop-Location
  }

  & bun run app:build -- --config $tauri_config --no-bundle --ci -- --locked

  if ($LASTEXITCODE -ne 0) {
    throw 'Fatomic update build failed'
  }

  if ($IncludeBootstrapper) {
    $binding_params = @{
      AuthReleaseId = $BootstrapperAuthReleaseId
      BuildId        = $BootstrapperBuildId
      CommitSha      = $SourceSha
    }
    $bootstrap_auth_binding = get_bootstrap_auth_binding @binding_params
    $env:A7MC_AUTH_BODY_VERSION     = '3'
    $env:A7MC_AUTH_PURPOSE          = 'bootstrapper'
    $env:A7MC_AUTH_RELEASE_ID       = $BootstrapperAuthReleaseId
    $env:A7MC_AUTH_BUILD_ID         = $BootstrapperBuildId
    $env:A7MC_AUTH_BINDING_HASH_B64 = $bootstrap_auth_binding
    $env:A7MC_AUTH_SOURCE_SHA       = $SourceSha
    Remove-Item Env:A7MC_APP_RELEASE_ID -ErrorAction SilentlyContinue
    $env:A7MC_BOOTSTRAPPER_PUBLISHER_POLICY = $AuthenticodePolicy
    $env:A7MC_CLIENT_BUILD_ID       = $BootstrapperBuildId
    $env:A7MC_CLIENT_RELEASE_ID     = $BootstrapperReleaseId
    $env:CARGO_TARGET_DIR = $bootstrap_target_root

    if ($AuthenticodePolicy -ceq 'trusted_publisher') {
      $env:A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64 = $bootstrap_signer_spki
    }
    else {
      Remove-Item Env:A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64 -ErrorAction SilentlyContinue
    }

    $bootstrap_contract = [ordered]@{
      A7MC_AUTH_BODY_VERSION     = '3'
      A7MC_AUTH_PURPOSE          = 'bootstrapper'
      A7MC_AUTH_RELEASE_ID       = $BootstrapperAuthReleaseId
      A7MC_AUTH_BUILD_ID         = $BootstrapperBuildId
      A7MC_AUTH_BINDING_HASH_B64 = $bootstrap_auth_binding
      A7MC_AUTH_SOURCE_SHA       = $SourceSha
      A7MC_BOOTSTRAPPER_PUBLISHER_POLICY = $AuthenticodePolicy
      A7MC_CLIENT_RELEASE_ID     = $BootstrapperReleaseId
      A7MC_CLIENT_BUILD_ID       = $BootstrapperBuildId
    }

    if ($AuthenticodePolicy -ceq 'trusted_publisher') {
      $bootstrap_contract.A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64 = $bootstrap_signer_spki
    }

    foreach ($entry in $bootstrap_contract.GetEnumerator()) {
      if ([Environment]::GetEnvironmentVariable($entry.Key) -cne $entry.Value) {
        throw "bootstrapper build environment mismatch: $($entry.Key)"
      }
    }

    if (
      $AuthenticodePolicy -ceq 'free' -and
      -not [string]::IsNullOrEmpty($env:A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64)
    ) {
      throw 'free bootstrapper build cannot compile a publisher signer pin'
    }

    $bootstrap_args = @(
      'build',
      '--locked',
      '--release',
      '--manifest-path',
      (Join-Path $repo_root 'bootstrapper/Cargo.toml'),
      '--target-dir',
      $bootstrap_target_root
    )
    & cargo @bootstrap_args

    if ($LASTEXITCODE -ne 0) {
      throw 'A7omic bootstrapper build failed'
    }
  }
}
finally {
  Pop-Location

  foreach ($name in $environment_names) {
    restore_environment_value -Name $name -Value $previous_environment[$name]
  }
}

if (-not (Test-Path -LiteralPath $app_path -PathType Leaf)) {
  throw 'Fatomic update build did not produce fatomic.exe'
}

foreach ($embedded in @(
  [ordered]@{ value = $ReleaseId; context = 'Fatomic canonical client release UUID' },
  [ordered]@{ value = $RuntimeAuthReleaseId; context = 'Fatomic runtime auth release UUID' },
  [ordered]@{ value = $AppBuildId; context = 'Fatomic client build ID' },
  [ordered]@{ value = $RuntimeAuthBuildId; context = 'Fatomic runtime auth build ID' }
)) {
  $embedded_params = @{
    Path     = $app_path
    Expected = $embedded.value
    Context  = $embedded.context
  }
  assert_embedded_value @embedded_params
}

$executables = @($app_path)

if ($IncludeBootstrapper) {
  if (-not (Test-Path -LiteralPath $bootstrapper_path -PathType Leaf)) {
    throw 'bootstrapper build did not produce A7omicBootstrapper.exe'
  }

  $bootstrapper = Get-Item -LiteralPath $bootstrapper_path -Force

  if ($bootstrapper.Length -le 0 -or $bootstrapper.Length -gt 10485760) {
    throw 'A7omicBootstrapper.exe must be no larger than 10 MiB'
  }

  foreach ($embedded in @(
    [ordered]@{ value = $BootstrapperAuthReleaseId; context = 'bootstrapper auth release UUID' },
    [ordered]@{ value = $BootstrapperReleaseId; context = 'bootstrapper self-update release UUID' },
    [ordered]@{ value = $BootstrapperBuildId; context = 'bootstrapper build ID' }
  )) {
    $embedded_params = @{
      Path     = $bootstrapper.FullName
      Expected = $embedded.value
      Context  = $embedded.context
    }
    assert_embedded_value @embedded_params
  }

  $executables += $bootstrapper.FullName
}
else {
  $bootstrapper = $null
}

if ($AuthenticodePolicy -ceq 'trusted_publisher') {
  $signtool = find_signtool

  foreach ($executable in $executables) {
    & $signtool sign /sha1 $thumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 $executable

    if ($LASTEXITCODE -ne 0) {
      throw "trusted publisher Authenticode signing failed: $(Split-Path -Leaf $executable)"
    }

    $signature = Get-AuthenticodeSignature -LiteralPath $executable

    if (
      $signature.Status -ne [System.Management.Automation.SignatureStatus]::Valid -or
      $null -eq $signature.SignerCertificate -or
      $null -eq $signature.TimeStamperCertificate -or
      $signature.SignerCertificate.Thumbprint.Replace(' ', '').ToUpperInvariant() -cne $thumbprint
    ) {
      throw "trusted publisher Authenticode verification failed: $(Split-Path -Leaf $executable)"
    }
  }
}
else {
  foreach ($executable in $executables) {
    if ((Get-AuthenticodeSignature -LiteralPath $executable).Status -ne [System.Management.Automation.SignatureStatus]::NotSigned) {
      throw "free publisher mode requires an unsigned executable: $(Split-Path -Leaf $executable)"
    }
  }
}

$staging_path = Join-Path $payload_parent ".staging-$AppBuildId-$([Guid]::NewGuid().ToString('N'))"

if (Test-Path -LiteralPath $staging_path) {
  throw 'payload staging path unexpectedly exists'
}

try {
  [void][System.IO.Directory]::CreateDirectory($staging_path)
  $copy_plan = @(
    [ordered]@{
      source      = $app_path
      destination = Join-Path $staging_path 'Fatomic.exe'
    },
    [ordered]@{
      source      = $core_path
      destination = Join-Path $staging_path 'core.bin'
    }
  )

  if ($null -ne $bootstrapper) {
    $copy_plan += [ordered]@{
      source      = $bootstrapper.FullName
      destination = Join-Path $staging_path 'A7omicBootstrapper.exe'
    }
  }

  foreach ($copy in $copy_plan) {
    Copy-Item -LiteralPath $copy.source -Destination $copy.destination

    if ((get_sha256 -Path $copy.source) -cne (get_sha256 -Path $copy.destination)) {
      throw "payload staging hash mismatch: $(Split-Path -Leaf $copy.destination)"
    }
  }

  if ((get_sha256_b64url -Path (Join-Path $staging_path 'core.bin')) -cne $core_hash_b64) {
    throw 'approved encrypted core changed during the isolated app build'
  }

  if (@(Get-ChildItem -LiteralPath $staging_path -Force).Count -ne $copy_plan.Count) {
    throw 'payload staging contains an unexpected entry'
  }

  Move-Item -LiteralPath $staging_path -Destination $payload_full
  $staging_path = $null
}
finally {
  if ($null -ne $staging_path -and (Test-Path -LiteralPath $staging_path)) {
    $resolved_staging = [System.IO.Path]::GetFullPath($staging_path)
    $parent_prefix    = [System.IO.Path]::GetFullPath($payload_parent).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar

    if (
      $resolved_staging.StartsWith($parent_prefix, [System.StringComparison]::OrdinalIgnoreCase) -and
      (Split-Path -Leaf $resolved_staging).StartsWith(".staging-$AppBuildId-", [System.StringComparison]::Ordinal)
    ) {
      Remove-Item -LiteralPath $resolved_staging -Recurse -Force
    }
  }
}

[ordered]@{
  schema                  = 'a7mc-update-build/1'
  release_id              = $ReleaseId
  runtime_auth_release_id = $RuntimeAuthReleaseId
  app_build_id            = $AppBuildId
  bootstrapper_release_id = $BootstrapperReleaseId
  bootstrapper_auth_release_id = $BootstrapperAuthReleaseId
  bootstrapper_build_id   = $BootstrapperBuildId
  runtime_auth_build_id   = $RuntimeAuthBuildId
  core_build_id           = $CoreBuildId
  authenticode_policy     = $AuthenticodePolicy
  payload_files           = $copy_plan.Count
} | ConvertTo-Json -Compress
