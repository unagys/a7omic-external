param(
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
  [string]$BuildId
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

Add-Type -AssemblyName System.Security

function get_sha256_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [byte[]]$Bytes
  )

  $hash = [System.Security.Cryptography.SHA256]::HashData($Bytes)

  try {
    return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
  }
  finally {
    [System.Array]::Clear($hash, 0, $hash.Length)
  }
}

function assert_exact_properties {
  param(
    [Parameter(Mandatory = $true)]
    [object]$Object,

    [Parameter(Mandatory = $true)]
    [string[]]$Expected
  )

  $actual_set = [System.Collections.Generic.HashSet[string]]::new(
    [System.StringComparer]::Ordinal
  )

  foreach ($property in @($Object.PSObject.Properties.Name)) {
    [void]$actual_set.Add([string]$property)
  }

  if ($actual_set.Count -ne $Expected.Count) {
    throw 'core manifest has an unexpected property set'
  }

  foreach ($property in $Expected) {
    if (-not $actual_set.Contains($property)) {
      throw 'core manifest has an unexpected property set'
    }
  }
}

function invoke_verifier {
  param(
    [Parameter(Mandatory = $true)]
    [string]$FilePath,

    [Parameter(Mandatory = $true)]
    [string]$CorePath,

    [Parameter(Mandatory = $true)]
    [string]$ManifestPath,

    [Parameter(Mandatory = $true)]
    [byte[]]$Dek
  )

  $start = [System.Diagnostics.ProcessStartInfo]::new()
  $start.FileName = $FilePath
  $start.UseShellExecute = $false
  $start.RedirectStandardInput = $true
  $start.RedirectStandardOutput = $true
  $start.RedirectStandardError = $true

  foreach ($argument in @('verify', $CorePath, $ManifestPath)) {
    $start.ArgumentList.Add($argument)
  }

  $process = [System.Diagnostics.Process]::Start($start)

  try {
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    $process.StandardInput.BaseStream.Write($Dek, 0, $Dek.Length)
    $process.StandardInput.Close()

    if (-not $process.WaitForExit(120000)) {
      $process.Kill($true)
      $process.WaitForExit()
      throw 'local core verifier timed out'
    }

    [void]$stdout.GetAwaiter().GetResult()
    [void]$stderr.GetAwaiter().GetResult()

    if ($process.ExitCode -ne 0) {
      throw 'local core verifier rejected the candidate'
    }
  }
  finally {
    $process.Dispose()
  }
}

$repo_root      = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$release_root   = Join-Path $repo_root "apps/desktop/assets/a7mc/releases/$BuildId"
$manifest_path  = Join-Path $release_root 'release_manifest.json'
$core_path      = Join-Path $release_root 'core.bin'
$secret_path    = Join-Path $env:LOCALAPPDATA "A7OMIC/release-secrets/$BuildId.dek.dpapi"
$packer_manifest = Join-Path $repo_root 'tools/a7mc_pack/Cargo.toml'
$packer_path    = Join-Path $repo_root 'tools/a7mc_pack/target/release/a7mc_pack.exe'
$entropy        = [System.Text.Encoding]::UTF8.GetBytes('lua-aegis/a7mc-release-dek/v1')
$protected      = $null
$dek            = $null
$core           = $null
$manifest_bytes = $null

foreach ($path in @($manifest_path, $core_path, $secret_path)) {
  if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
    throw "core verification input is missing: $(Split-Path -Leaf $path)"
  }
}

try {
  $manifest_bytes = [System.IO.File]::ReadAllBytes($manifest_path)

if (
  $manifest_bytes.Length -lt 2 -or
  $manifest_bytes.Length -gt 16384 -or
  $manifest_bytes[$manifest_bytes.Length - 1] -ne 0x7d
) {
  throw 'core manifest contains trailing bytes or is not packer-canonical'
}

$manifest_text = [System.Text.UTF8Encoding]::new($false, $true).GetString($manifest_bytes)
$manifest = $manifest_text | ConvertFrom-Json
assert_exact_properties -Object $manifest -Expected @(
  'version',
  'build_id',
  'client_version',
  'min_client_version',
  'core_alg',
  'core_nonce_b64url',
  'core_tag_b64url',
  'core_cipher_sha256_b64url',
  'core_plain_sha256_b64url'
)

if (
  [long]$manifest.version -ne 1 -or
  [string]$manifest.build_id -cne $BuildId -or
  [string]$manifest.core_alg -cne 'aes-256-gcm'
) {
  throw 'core manifest identity is invalid'
}

$toolchain = Get-Content -LiteralPath (Join-Path $repo_root 'rust-toolchain.toml') -Raw

if ($toolchain -cnotmatch '(?m)^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
  throw 'rust-toolchain.toml must pin an exact Rust version'
}

$cargo = Join-Path $env:USERPROFILE ".rustup/toolchains/$($Matches[1])-x86_64-pc-windows-msvc/bin/cargo.exe"

if (-not (Test-Path -LiteralPath $cargo -PathType Leaf)) {
  throw 'the exact pinned Rust x64 toolchain is required'
}

  $core = [System.IO.File]::ReadAllBytes($core_path)

  if ($core.Length -lt 32 -or $core.Length -gt 1048576 -or [System.Text.Encoding]::ASCII.GetString($core, 0, 4) -ceq "`0asm") {
    throw 'core candidate is empty, oversized, or plaintext WebAssembly'
  }

  if ((get_sha256_b64url -Bytes $core) -cne [string]$manifest.core_cipher_sha256_b64url) {
    throw 'core ciphertext hash does not match its manifest'
  }

  & $cargo build --quiet --locked --release --manifest-path $packer_manifest --bin a7mc_pack --target-dir (Join-Path $repo_root 'tools/a7mc_pack/target')

  if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $packer_path -PathType Leaf)) {
    throw 'local core verifier build failed'
  }

  $protected = [System.IO.File]::ReadAllBytes($secret_path)

  if ($protected.Length -lt 32 -or $protected.Length -gt 4096) {
    throw 'DPAPI release key record has an invalid size'
  }

  $dek = [System.Security.Cryptography.ProtectedData]::Unprotect(
    $protected,
    $entropy,
    [System.Security.Cryptography.DataProtectionScope]::CurrentUser
  )

  if ($dek.Length -ne 32) {
    throw 'DPAPI release key has an invalid size'
  }

  invoke_verifier -FilePath $packer_path -CorePath $core_path -ManifestPath $manifest_path -Dek $dek

  [ordered]@{
    schema                     = 'a7mc-core-verify/1'
    status                     = 'verified'
    build_id                   = $BuildId
    core_cipher_sha256_b64url  = [string]$manifest.core_cipher_sha256_b64url
    core_plain_sha256_b64url   = [string]$manifest.core_plain_sha256_b64url
  } | ConvertTo-Json -Compress
}
finally {
  foreach ($bytes in @($dek, $protected, $core, $manifest_bytes, $entropy)) {
    if ($null -ne $bytes) {
      [System.Array]::Clear($bytes, 0, $bytes.Length)
    }
  }
}
