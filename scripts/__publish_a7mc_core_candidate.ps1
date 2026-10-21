param(
  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
  [string]$BuildId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
  [string]$ScriptId,

  [Parameter(Mandatory = $true)]
  [ValidatePattern('^(?:[0-9A-Fa-f]{40}|[0-9A-Fa-f]{64}|SHA256:[A-Za-z0-9+/]{43})$')]
  [string]$ReleaseTagSignerFingerprint
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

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

function assert_b64url_size {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value,

    [Parameter(Mandatory = $true)]
    [int]$Size
  )

  if ($Value -cnotmatch '^[A-Za-z0-9_-]+$') {
    throw 'core manifest contains non-canonical base64url'
  }

  $padded = $Value.Replace('-', '+').Replace('_', '/')

  switch ($padded.Length % 4) {
    0 { }
    2 { $padded += '==' }
    3 { $padded += '=' }
    default { throw 'core manifest contains invalid base64url' }
  }

  try {
    $bytes = [Convert]::FromBase64String($padded)
  }
  catch {
    throw 'core manifest contains invalid base64url'
  }

  try {
    $encoded = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')

    if ($bytes.Length -ne $Size -or $encoded -cne $Value) {
      throw 'core manifest contains invalid base64url length'
    }
  }
  finally {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
  }
}

function assert_exact_properties {
  param(
    [Parameter(Mandatory = $true)]
    [object]$Object,

    [Parameter(Mandatory = $true)]
    [string[]]$Expected
  )

  $actual = @($Object.PSObject.Properties.Name)

  if (
    $actual.Count -ne $Expected.Count -or
    @($Expected | Where-Object { $_ -cnotin $actual }).Count -ne 0
  ) {
    throw 'core manifest has an unexpected property set'
  }
}

$repo_root = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$tag       = "a7mc/$BuildId"
$git       = Get-Command git.exe -ErrorAction Stop | Select-Object -First 1
$head      = (& $git.Source -C $repo_root rev-parse HEAD).Trim()

if ($LASTEXITCODE -ne 0 -or $head -cnotmatch '^[0-9a-f]{40}$') {
  throw 'core publish commit could not be resolved'
}

$changes = @(& $git.Source -C $repo_root status --porcelain=v1 --untracked-files=all)

if ($LASTEXITCODE -ne 0 -or $changes.Count -ne 0) {
  throw 'core publish requires a clean signed-tag checkout'
}

foreach ($relative in @(
  "apps/desktop/assets/a7mc/releases/$BuildId/core.bin",
  "apps/desktop/assets/a7mc/releases/$BuildId/release_manifest.json"
)) {
  & $git.Source -C $repo_root ls-files --error-unmatch -- $relative *> $null

  if ($LASTEXITCODE -ne 0) {
    throw "core publish input is not tracked: $relative"
  }
}

$release_prefix = "apps/desktop/assets/a7mc/releases/$BuildId/"
$release_files  = @(& $git.Source -C $repo_root ls-tree -r --name-only HEAD -- $release_prefix)

if (
  $LASTEXITCODE -ne 0 -or
  $release_files.Count -ne 2 -or
  $release_files -cnotcontains "${release_prefix}core.bin" -or
  $release_files -cnotcontains "${release_prefix}release_manifest.json"
) {
  throw 'core publish release directory is not the exact compiled allowlist'
}

foreach ($relative in $release_files) {
  $stage = @(& $git.Source -C $repo_root ls-files --stage -- $relative)

  if ($LASTEXITCODE -ne 0 -or $stage.Count -ne 1 -or $stage[0] -cnotmatch '^100644 [0-9a-f]{40,64} 0\t') {
    throw 'core publish inputs must be regular tracked files'
  }
}

$tag_commit = (& $git.Source -C $repo_root rev-list -n 1 $tag --).Trim()

if ($LASTEXITCODE -ne 0 -or $tag_commit -cne $head) {
  throw "core publish requires exact tag $tag on HEAD"
}

$verification = @(& $git.Source -C $repo_root verify-tag --raw -- $tag 2>&1)

if ($LASTEXITCODE -ne 0) {
  throw 'core release tag signature could not be verified'
}

$verification_text = $verification -join [Environment]::NewLine
$gpg = [regex]::Matches(
  $verification_text,
  '(?m)^\[GNUPG:\] VALIDSIG ([0-9A-Fa-f]{40}|[0-9A-Fa-f]{64}) '
)
$ssh = [regex]::Match(
  $verification_text,
  'Good "git" signature for .+ with [A-Za-z0-9-]+ key (SHA256:[A-Za-z0-9+/]{43})'
)
$observed = if ($gpg.Count -eq 1) {
  $gpg[0].Groups[1].Value.ToUpperInvariant()
} elseif ($ssh.Success) {
  $ssh.Groups[1].Value
} else {
  ''
}
$expected = if ($ReleaseTagSignerFingerprint.StartsWith('SHA256:', [System.StringComparison]::Ordinal)) {
  $ReleaseTagSignerFingerprint
} else {
  $ReleaseTagSignerFingerprint.ToUpperInvariant()
}

if ($observed -cne $expected) {
  throw 'core release tag is not signed by the approved key'
}

$manifest_path  = Join-Path $repo_root "${release_prefix}release_manifest.json"
$core_path      = Join-Path $repo_root "${release_prefix}core.bin"
$manifest_bytes = [System.IO.File]::ReadAllBytes($manifest_path)
$core_bytes     = [System.IO.File]::ReadAllBytes($core_path)

try {
  if ($manifest_bytes.Length -lt 2 -or $manifest_bytes.Length -gt 16384) {
    throw 'core publish manifest size is invalid'
  }

  if (
    $core_bytes.Length -lt 32 -or
    $core_bytes.Length -gt 1048576 -or
    [System.Text.Encoding]::ASCII.GetString($core_bytes, 0, 4) -ceq "`0asm"
  ) {
    throw 'core publish ciphertext is empty, oversized, or plaintext WebAssembly'
  }

  $manifest_text = [System.Text.UTF8Encoding]::new($false, $true).GetString($manifest_bytes)
  $manifest      = $manifest_text | ConvertFrom-Json
  $fields        = @(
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
  assert_exact_properties -Object $manifest -Expected $fields

  if (
    [long]$manifest.version -ne 1 -or
    [string]$manifest.build_id -cne $BuildId -or
    [string]$manifest.core_alg -cne 'aes-256-gcm' -or
    [string]$manifest.client_version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
    [string]$manifest.min_client_version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
    [version]$manifest.min_client_version -gt [version]$manifest.client_version
  ) {
    throw 'core publish manifest identity or versions are invalid'
  }

  assert_b64url_size -Value ([string]$manifest.core_nonce_b64url) -Size 12
  assert_b64url_size -Value ([string]$manifest.core_tag_b64url) -Size 16
  assert_b64url_size -Value ([string]$manifest.core_cipher_sha256_b64url) -Size 32
  assert_b64url_size -Value ([string]$manifest.core_plain_sha256_b64url) -Size 32

  if ((get_sha256_b64url -Bytes $core_bytes) -cne [string]$manifest.core_cipher_sha256_b64url) {
    throw 'core publish ciphertext hash does not match its manifest'
  }

  throw "CORE_PUBLISH_CONTRACT_REQUIRED: no reviewed DEK-free staged runtime publication endpoint exists for script $ScriptId; the legacy importer is forbidden in the publish trust domain"
}
finally {
  [System.Array]::Clear($manifest_bytes, 0, $manifest_bytes.Length)
  [System.Array]::Clear($core_bytes, 0, $core_bytes.Length)
}
