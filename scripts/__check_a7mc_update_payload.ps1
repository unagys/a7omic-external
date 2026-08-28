param(
  [Parameter(Mandatory = $true)]
  [string]$PayloadRoot,

  [Parameter(Mandatory = $true)]
  [string]$ManifestPath,

  [Parameter(Mandatory = $true)]
  [string]$ReleaseId,

  [Parameter(Mandatory = $true)]
  [string]$AppBuildId,

  [Parameter(Mandatory = $true)]
  [string]$BootstrapperBuildId,

  [Parameter(Mandatory = $true)]
  [string]$BootstrapperVersion,

  [Parameter(Mandatory = $true)]
  [string]$RuntimeAuthReleaseId,

  [Parameter(Mandatory = $true)]
  [string]$RuntimeAuthBuildId,

  [Parameter(Mandatory = $true)]
  [string]$CoreBuildId,

  [Parameter(Mandatory = $true)]
  [string]$Version,

  [Parameter(Mandatory = $true)]
  [string]$VersionLabel,

  [Parameter(Mandatory = $true)]
  [string]$SourceSha,

  [Parameter(Mandatory = $true)]
  [string]$Repository,

  [Parameter(Mandatory = $true)]
  [string]$WorkflowRef,

  [Parameter(Mandatory = $true)]
  [string]$RunId,

  [Parameter(Mandatory = $true)]
  [string]$RunAttempt,

  [Parameter(Mandatory = $true)]
  [string]$MinBootstrapVersion,

  [ValidateSet('free', 'trusted_publisher')]
  [string]$AuthenticodePolicy = 'free',

  [string]$SignerThumbprint
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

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

function get_signer_spki_hash {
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

function assert_pe_file {
  param(
    [Parameter(Mandatory = $true)]
    [System.IO.FileInfo]$File
  )

  $stream = [System.IO.File]::Open(
    $File.FullName,
    [System.IO.FileMode]::Open,
    [System.IO.FileAccess]::Read,
    [System.IO.FileShare]::Read
  )

  try {
    if ($stream.Length -lt 2 -or $stream.ReadByte() -ne 0x4d -or $stream.ReadByte() -ne 0x5a) {
      throw "$($File.Name) is not a PE executable"
    }
  }
  finally {
    $stream.Dispose()
  }
}

function assert_no_leak_marker {
  param(
    [Parameter(Mandatory = $true)]
    [System.IO.FileInfo]$File
  )

  $markers = @(
    'sourceMappingURL=',
    ('-----BEGIN ' + 'PRIVATE KEY-----'),
    ('-----BEGIN PGP ' + 'PRIVATE KEY BLOCK-----'),
    'AWS_SECRET_ACCESS_KEY',
    'R2_SECRET_ACCESS_KEY',
    'github_pat_',
    'ghp_',
    'sk_live_',
    'xoxb-'
  )
  $bytes = [System.IO.File]::ReadAllBytes($File.FullName)

  try {
    $latin_text = [System.Text.Encoding]::Latin1.GetString($bytes)
    $utf16_text = [System.Text.Encoding]::Unicode.GetString($bytes)

    foreach ($marker in $markers) {
      if (
        $latin_text.IndexOf($marker, [System.StringComparison]::OrdinalIgnoreCase) -ge 0 -or
        $utf16_text.IndexOf($marker, [System.StringComparison]::OrdinalIgnoreCase) -ge 0
      ) {
        throw "$($File.Name) contains forbidden source or credential marker: $marker"
      }
    }
  }
  finally {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
  }
}

function get_signature_record {
  param(
    [Parameter(Mandatory = $true)]
    [System.IO.FileInfo]$File,

    [Parameter(Mandatory = $true)]
    [string]$Policy,

    [string]$ExpectedThumbprint
  )

  if ($Policy -ceq 'free') {
    $unsigned = Get-AuthenticodeSignature -LiteralPath $File.FullName

    if ($unsigned.Status -ne [System.Management.Automation.SignatureStatus]::NotSigned) {
      throw "$($File.Name) must be unsigned in free publisher mode"
    }

    return ''
  }

  $signature = Get-AuthenticodeSignature -LiteralPath $File.FullName

  if ($signature.Status -ne [System.Management.Automation.SignatureStatus]::Valid) {
    throw "$($File.Name) has invalid Authenticode status: $($signature.Status)"
  }

  if ($null -eq $signature.SignerCertificate) {
    throw "$($File.Name) has no Authenticode signer certificate"
  }

  $actual_thumbprint = $signature.SignerCertificate.Thumbprint.Replace(' ', '').ToUpperInvariant()

  if ($actual_thumbprint -cne $ExpectedThumbprint) {
    throw "$($File.Name) signer thumbprint does not match the release policy"
  }

  if ($null -eq $signature.TimeStamperCertificate) {
    throw "$($File.Name) has no trusted Authenticode timestamp"
  }

  return get_signer_spki_hash -Certificate $signature.SignerCertificate
}

function assert_encrypted_core {
  param(
    [Parameter(Mandatory = $true)]
    [System.IO.FileInfo]$File
  )

  $stream = [System.IO.File]::Open(
    $File.FullName,
    [System.IO.FileMode]::Open,
    [System.IO.FileAccess]::Read,
    [System.IO.FileShare]::Read
  )

  try {
    if ($stream.Length -lt 32) {
      throw 'core.bin is too small to be a release ciphertext'
    }

    $header = [byte[]]::new(4)
    [void]$stream.Read($header, 0, $header.Length)

    if (
      $header[0] -eq 0x00 -and
      $header[1] -eq 0x61 -and
      $header[2] -eq 0x73 -and
      $header[3] -eq 0x6d
    ) {
      throw 'core.bin contains plaintext WebAssembly'
    }
  }
  finally {
    $stream.Dispose()
  }
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

if ($ReleaseId -cnotmatch '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$') {
  throw 'release id must be a canonical lowercase version 4 UUID'
}

if ($RuntimeAuthReleaseId -cnotmatch '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$') {
  throw 'runtime auth release id must be a canonical lowercase version 4 UUID'
}

if ($AppBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'app build id is invalid'
}

if ($BootstrapperBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'bootstrapper build id is invalid'
}

if ($RuntimeAuthBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$' -or $CoreBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'runtime auth or core build id is invalid'
}

if ($RuntimeAuthBuildId -cne $CoreBuildId) {
  throw 'current runtime auth and encrypted core build ids must match'
}

if ($Version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
  throw 'version must be a release semver'
}

if ($BootstrapperVersion -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
  throw 'bootstrapper version must be a release semver'
}

if ($MinBootstrapVersion -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
  throw 'minimum bootstrapper version must be a release semver'
}

if ($VersionLabel -cnotmatch '^[0-9A-Za-z.+-]{5,128}$') {
  throw 'version label is invalid'
}

if ($SourceSha -cnotmatch '^[0-9a-f]{40}$') {
  throw 'source sha must be 40 lowercase hexadecimal characters'
}

if ($RunId -cnotmatch '^[1-9][0-9]{0,19}$' -or $RunAttempt -cnotmatch '^[1-9][0-9]{0,9}$') {
  throw 'workflow run identity is invalid'
}

if ($AppBuildId -cne "a7mc-app-$SourceSha-$RunId") {
  throw 'app build id must bind the full source sha and GitHub run id'
}

if ($BootstrapperBuildId -cne "a7mc-bootstrapper-$SourceSha-$RunId") {
  throw 'bootstrapper build id must bind the full source sha and GitHub run id'
}

if ($VersionLabel -cne "version-$($SourceSha.Substring(0, 16))") {
  throw 'version label must bind the first 16 source sha characters'
}

if ($Repository -cne 'bimoraa/a7omic-external') {
  throw 'repository identity is not the canonical private repository'
}

if ($WorkflowRef -cne "$Repository/.github/workflows/a7mc_update_release.yml@refs/heads/main") {
  throw 'workflow ref must identify the protected update workflow on main'
}

$expected_thumbprint = if ([string]::IsNullOrWhiteSpace($SignerThumbprint)) {
  ''
}
else {
  $SignerThumbprint.Replace(' ', '').ToUpperInvariant()
}

if ($AuthenticodePolicy -ceq 'trusted_publisher' -and $expected_thumbprint -cnotmatch '^[0-9A-F]{40}$') {
  throw 'trusted publisher policy requires a 40-character signer thumbprint'
}

$payload_root = (Resolve-Path -LiteralPath $PayloadRoot).Path
$root_info    = Get-Item -LiteralPath $payload_root -Force

if (-not $root_info.PSIsContainer) {
  throw 'payload root must be a directory'
}

if (($root_info.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
  throw 'payload root cannot be a reparse point'
}

$manifest_full = [System.IO.Path]::GetFullPath($ManifestPath)
$root_prefix   = $payload_root.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar

if (
  $manifest_full.Equals($payload_root, [System.StringComparison]::OrdinalIgnoreCase) -or
  $manifest_full.StartsWith($root_prefix, [System.StringComparison]::OrdinalIgnoreCase)
) {
  throw 'manifest must stay outside the publish payload'
}

$allowed_names = @(
  'Fatomic.exe',
  'core.bin',
  'A7omicBootstrapper.exe'
)
$required_names = @(
  'Fatomic.exe',
  'core.bin'
)
$forbidden_name_pattern = '(?i)(\.map$|\.pdb$|\.rs$|\.wat$|\.tsx?$|\.jsx?$|\.ps1$|\.zip$|\.7z$|\.tar$|\.gz$|dek|receipt|provenance|evidence|archive|source)'
$entries = @(Get-ChildItem -LiteralPath $payload_root -Force)

if ($entries.Count -lt 2 -or $entries.Count -gt 3) {
  throw 'payload must contain exactly Fatomic.exe, core.bin, and optionally A7omicBootstrapper.exe'
}

$files_by_name = [System.Collections.Generic.Dictionary[string, System.IO.FileInfo]]::new(
  [System.StringComparer]::OrdinalIgnoreCase
)

foreach ($entry in $entries) {
  if ($entry.PSIsContainer) {
    throw "payload contains a directory: $($entry.Name)"
  }

  if (($entry.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
    throw "payload contains a reparse point: $($entry.Name)"
  }

  if ($entry.Name -match $forbidden_name_pattern) {
    throw "payload contains a forbidden source, secret, or archive name: $($entry.Name)"
  }

  $canonical_name = $allowed_names | Where-Object { $_ -ieq $entry.Name } | Select-Object -First 1

  if ($null -eq $canonical_name) {
    throw "payload file is not allowlisted: $($entry.Name)"
  }

  if ($entry.Name -cne $canonical_name) {
    throw "payload filename must use canonical casing: $canonical_name"
  }

  $files_by_name.Add($canonical_name, [System.IO.FileInfo]$entry)
}

foreach ($required_name in $required_names) {
  if (-not $files_by_name.ContainsKey($required_name)) {
    throw "payload is missing required file: $required_name"
  }
}

$app_file  = $files_by_name['Fatomic.exe']
$core_file = $files_by_name['core.bin']

if ($app_file.Length -le 0 -or $app_file.Length -gt 268435456) {
  throw 'Fatomic.exe must be between 1 byte and 256 MiB'
}

if ($core_file.Length -lt 32 -or $core_file.Length -gt 1048576) {
  throw 'core.bin must be between 32 bytes and 1 MiB'
}

if ($files_by_name.ContainsKey('A7omicBootstrapper.exe')) {
  $bootstrapper_file = $files_by_name['A7omicBootstrapper.exe']

  if ($bootstrapper_file.Length -le 0 -or $bootstrapper_file.Length -gt 10485760) {
    throw 'A7omicBootstrapper.exe must be between 1 byte and 10 MiB'
  }
}

$manifest_files = @()

foreach ($name in $allowed_names) {
  if (-not $files_by_name.ContainsKey($name)) {
    continue
  }

  $file      = $files_by_name[$name]
  $signature = ''

  if ($file.Extension -ieq '.exe') {
    assert_pe_file -File $file
    $signature_params = @{
      File               = $file
      Policy             = $AuthenticodePolicy
      ExpectedThumbprint = $expected_thumbprint
    }
    $signature = get_signature_record @signature_params
  }
  else {
    assert_encrypted_core -File $file
  }

  assert_no_leak_marker -File $file

  $role = switch ($name) {
    'Fatomic.exe' { 'app' }
    'core.bin' { 'encrypted_core' }
    'A7omicBootstrapper.exe' { 'bootstrapper' }
    default { throw "unknown payload role: $name" }
  }

  $manifest_files += [ordered]@{
    name          = $name
    role          = $role
    size          = $file.Length
    sha256_b64url             = get_sha256_b64url -Path $file.FullName
    signer_spki_sha256_b64url = $signature
  }
}

$manifest = [ordered]@{
  schema         = 'a7mc-update-upload-manifest/1'
  release_id     = $ReleaseId
  app_build_id   = $AppBuildId
  bootstrapper_build_id = $BootstrapperBuildId
  bootstrapper_version = $BootstrapperVersion
  runtime_auth_release_id = $RuntimeAuthReleaseId
  runtime_auth_build_id = $RuntimeAuthBuildId
  core_build_id  = $CoreBuildId
  version        = $Version
  version_label  = $VersionLabel
  min_bootstrap_version = $MinBootstrapVersion
  authenticode_policy = $AuthenticodePolicy
  created_at_utc = [DateTimeOffset]::UtcNow.ToString('o')
  source         = [ordered]@{
    repository   = $Repository
    sha          = $SourceSha
    ref          = 'refs/heads/main'
    workflow_ref = $WorkflowRef
    run_id       = $RunId
    run_attempt  = $RunAttempt
  }
  files          = $manifest_files
}
$manifest_parent = Split-Path -Parent $manifest_full

if ([string]::IsNullOrWhiteSpace($manifest_parent) -or -not (Test-Path -LiteralPath $manifest_parent -PathType Container)) {
  throw 'manifest parent directory does not exist'
}

$manifest_json = $manifest | ConvertTo-Json -Depth 8
[System.IO.File]::WriteAllText(
  $manifest_full,
  $manifest_json + [Environment]::NewLine,
  [System.Text.UTF8Encoding]::new($false)
)

Write-Output "validated $($manifest_files.Count) allowlisted payload files for $AppBuildId"
