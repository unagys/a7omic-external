param(
  [ValidateSet('contract', 'full')]
  [string]$Mode = 'full',

  [string]$OutputPath,

  [string]$BackendRoot
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function get_sha256_hex {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function convert_to_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [byte[]]$Value
  )

  return [Convert]::ToBase64String($Value).TrimEnd('=').Replace('+', '-').Replace('/', '_')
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
      return convert_to_b64url -Value $hash
    }
    finally {
      [System.Array]::Clear($hash, 0, $hash.Length)
    }
  }
  finally {
    $stream.Dispose()
  }
}

function get_hex_bytes {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value
  )

  if ($Value.Length % 2 -ne 0 -or $Value -cnotmatch '^[0-9a-f]+$') {
    throw 'hex fixture value is invalid'
  }

  return ,([Convert]::FromHexString($Value))
}

function get_fixture_spki {
  param(
    [Parameter(Mandatory = $true)]
    [ValidateRange(1, 191)]
    [int]$Seed
  )

  $prefix = get_hex_bytes -Value '302a300506032b6570032100'
  $spki   = [byte[]]::new(44)
  [System.Array]::Copy($prefix, 0, $spki, 0, $prefix.Length)

  for ($index = 0; $index -lt 32; $index++) {
    $spki[$prefix.Length + $index] = [byte](($Seed + $index) % 256)
  }

  return ,$spki
}

function get_bootstrap_auth_binding {
  param(
    [Parameter(Mandatory = $true)]
    [string]$AuthReleaseId,

    [Parameter(Mandatory = $true)]
    [string]$BuildId,

    [Parameter(Mandatory = $true)]
    [string]$SourceSha
  )

  $domain       = [System.Text.Encoding]::ASCII.GetBytes("A7MC-BOOTSTRAPPER-AUTH-BINDING-V1`0")
  $release      = get_hex_bytes -Value $AuthReleaseId.Replace('-', '')
  $build        = [System.Text.Encoding]::UTF8.GetBytes($BuildId)
  $build_length = [BitConverter]::GetBytes([uint32]$build.Length)
  $source       = get_hex_bytes -Value $SourceSha

  if ([BitConverter]::IsLittleEndian) {
    [System.Array]::Reverse($build_length)
  }

  $binding = [byte[]]::new($domain.Length + $release.Length + $build_length.Length + $build.Length + $source.Length)
  $offset  = 0

  foreach ($part in @($domain, $release, $build_length, $build, $source)) {
    [System.Array]::Copy($part, 0, $binding, $offset, $part.Length)
    $offset += $part.Length
  }

  try {
    $hash = [System.Security.Cryptography.SHA256]::HashData($binding)

    try {
      return convert_to_b64url -Value $hash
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

function write_pe_fixture {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [Parameter(Mandatory = $true)]
    [string]$Identity
  )

  $type_name = "A7mcFixture$([Guid]::NewGuid().ToString('N'))"
  $literal   = $Identity.Replace('\', '\\').Replace('"', '\"')
  $source    = "public static class $type_name { public const string Identity = `"$literal`"; }"
  Add-Type -TypeDefinition $source -Language CSharp -OutputAssembly $Path -OutputType Library
}

function write_core_fixture {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  $bytes = [byte[]]::new(128)

  for ($index = 0; $index -lt $bytes.Length; $index++) {
    $bytes[$index] = [byte](($index * 17 + 29) % 256)
  }

  [System.IO.File]::WriteAllBytes($Path, $bytes)
  [System.Array]::Clear($bytes, 0, $bytes.Length)
}

function copy_payload {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Source,

    [Parameter(Mandatory = $true)]
    [string]$Destination
  )

  [void][System.IO.Directory]::CreateDirectory($Destination)

  foreach ($name in @('A7OMIC.exe', 'core.bin', 'A7omicBootstrapper.exe')) {
    [System.IO.File]::Copy((Join-Path $Source $name), (Join-Path $Destination $name), $false)
  }
}

function invoke_external {
  param(
    [Parameter(Mandatory = $true)]
    [string]$File,

    [Parameter(Mandatory = $true)]
    [AllowEmptyCollection()]
    [string[]]$Arguments,

    [Parameter(Mandatory = $true)]
    [string]$WorkingDirectory
  )

  Push-Location $WorkingDirectory

  try {
    & $File @Arguments | Out-Host

    if ($LASTEXITCODE -ne 0) {
      throw "$File exited with code $LASTEXITCODE"
    }
  }
  finally {
    Pop-Location
  }
}

function invoke_step {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Name,

    [Parameter(Mandatory = $true)]
    [scriptblock]$Action
  )

  Write-Host "[a7mc e2e] $Name"
  $watch = [System.Diagnostics.Stopwatch]::StartNew()

  try {
    $detail = @(& $Action)
    $watch.Stop()
    $script:checks.Add([ordered]@{
      name        = $Name
      status      = 'passed'
      duration_ms = $watch.ElapsedMilliseconds
      detail      = ($detail -join [Environment]::NewLine)
    })
  }
  catch {
    $watch.Stop()
    $script:checks.Add([ordered]@{
      name        = $Name
      status      = 'failed'
      duration_ms = $watch.ElapsedMilliseconds
      detail      = $_.Exception.Message
    })
    throw
  }
}

function invoke_gate {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Name,

    [Parameter(Mandatory = $true)]
    [scriptblock]$Action
  )

  try {
    invoke_step -Name $Name -Action $Action
    return $true
  }
  catch {
    $script:gate_errors.Add("$Name`: $($_.Exception.Message)")
    return $false
  }
}

function assert_rejected {
  param(
    [Parameter(Mandatory = $true)]
    [scriptblock]$Action,

    [Parameter(Mandatory = $true)]
    [string]$MessagePattern
  )

  try {
    & $Action | Out-Null
  }
  catch {
    if ($_.Exception.Message -cnotmatch $MessagePattern) {
      throw "expected rejection '$MessagePattern', got: $($_.Exception.Message)"
    }

    return
  }

  throw "expected rejection did not happen: $MessagePattern"
}

function restore_environment {
  param(
    [Parameter(Mandatory = $true)]
    [hashtable]$Previous
  )

  foreach ($entry in $Previous.GetEnumerator()) {
    if ($null -eq $entry.Value) {
      Remove-Item -LiteralPath "Env:$($entry.Key)" -ErrorAction SilentlyContinue
    }
    else {
      Set-Item -LiteralPath "Env:$($entry.Key)" -Value $entry.Value
    }
  }
}

function build_bootstrapper_fixture {
  param(
    [Parameter(Mandatory = $true)]
    [string]$RepositoryRoot,

    [Parameter(Mandatory = $true)]
    [string]$TargetRoot,

    [Parameter(Mandatory = $true)]
    [string]$SourceSha,

    [Parameter(Mandatory = $true)]
    [string]$BuildId
  )

  $cargo_path      = (Get-Command cargo.exe -ErrorAction Stop).Source
  $manifest_path   = Join-Path $RepositoryRoot 'bootstrapper/Cargo.toml'
  $auth_release_id = '20000000-0000-4000-8000-000000000004'
  $client_release  = '20000000-0000-4000-8000-000000000003'
  $current_server  = get_fixture_spki -Seed 17
  $next_server     = get_fixture_spki -Seed 67
  $current_root    = get_fixture_spki -Seed 117
  $current_root_kid = [System.Security.Cryptography.SHA256]::HashData($current_root)
  $environment_names = @(
    'A7MC_AUTH_BODY_VERSION',
    'A7MC_AUTH_PURPOSE',
    'A7MC_AUTH_RELEASE_ID',
    'A7MC_AUTH_BUILD_ID',
    'A7MC_AUTH_BINDING_HASH_B64',
    'A7MC_AUTH_SOURCE_SHA',
    'A7MC_SCRIPT_ID',
    'A7MC_CLIENT_RELEASE_ID',
    'A7MC_CLIENT_BUILD_ID',
    'A7MC_BOOTSTRAPPER_PUBLISHER_POLICY',
    'A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64',
    'A7MC_SERVER_SPKI_CURRENT_B64',
    'A7MC_SERVER_SPKI_NEXT_B64',
    'A7MC_UPDATE_ROOT_CURRENT_KID',
    'A7MC_UPDATE_ROOT_CURRENT_SPKI_B64',
    'A7MC_UPDATE_ROOT_NEXT_KID',
    'A7MC_UPDATE_ROOT_NEXT_SPKI_B64',
    'CARGO_INCREMENTAL',
    'CARGO_PROFILE_RELEASE_DEBUG',
    'CARGO_PROFILE_RELEASE_STRIP',
    'CARGO_TARGET_DIR'
  )
  $previous = @{}

  foreach ($name in $environment_names) {
    $previous[$name] = [Environment]::GetEnvironmentVariable($name)
    Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
  }

  try {
    $cargo_arguments = @(
      'build',
      '--locked',
      '--release',
      '--manifest-path',
      $manifest_path,
      '--target-dir',
      $TargetRoot
    )
    $missing_output = @(& $cargo_path @cargo_arguments 2>&1)
    $missing_exit   = $LASTEXITCODE

    if ($missing_exit -eq 0) {
      throw 'bootstrapper release build accepted missing production configuration'
    }

    if (($missing_output -join [Environment]::NewLine) -cnotmatch 'bootstrapper release config') {
      throw 'bootstrapper missing-config failure did not come from the release gate'
    }

    $script:checks.Add([ordered]@{
      name        = 'bootstrapper_missing_config_rejected'
      status      = 'passed'
      duration_ms = 0
      detail      = 'release build failed closed before synthetic public identity was configured'
    })

    $env:A7MC_AUTH_BODY_VERSION     = '3'
    $env:A7MC_AUTH_PURPOSE          = 'bootstrapper'
    $env:A7MC_AUTH_RELEASE_ID       = $auth_release_id
    $env:A7MC_AUTH_BUILD_ID         = $BuildId
    $env:A7MC_AUTH_BINDING_HASH_B64 = get_bootstrap_auth_binding -AuthReleaseId $auth_release_id -BuildId $BuildId -SourceSha $SourceSha
    $env:A7MC_AUTH_SOURCE_SHA       = $SourceSha
    $env:A7MC_SCRIPT_ID             = '20000000-0000-4000-8000-000000000005'
    $env:A7MC_CLIENT_RELEASE_ID     = $client_release
    $env:A7MC_CLIENT_BUILD_ID       = $BuildId
    $env:A7MC_BOOTSTRAPPER_PUBLISHER_POLICY = 'free'
    $env:A7MC_SERVER_SPKI_CURRENT_B64 = convert_to_b64url -Value $current_server
    $env:A7MC_SERVER_SPKI_NEXT_B64    = convert_to_b64url -Value $next_server
    $env:A7MC_UPDATE_ROOT_CURRENT_KID = convert_to_b64url -Value $current_root_kid
    $env:A7MC_UPDATE_ROOT_CURRENT_SPKI_B64 = convert_to_b64url -Value $current_root
    $env:CARGO_INCREMENTAL           = '0'
    $env:CARGO_PROFILE_RELEASE_DEBUG = '0'
    $env:CARGO_PROFILE_RELEASE_STRIP = 'symbols'
    $env:CARGO_TARGET_DIR             = $TargetRoot

    invoke_external -File $cargo_path -Arguments $cargo_arguments -WorkingDirectory $RepositoryRoot

    $executable = Join-Path $TargetRoot 'release/A7omicBootstrapper.exe'

    if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
      throw 'synthetic release build did not produce A7omicBootstrapper.exe'
    }

    return $executable
  }
  finally {
    restore_environment -Previous $previous
    [System.Array]::Clear($current_server, 0, $current_server.Length)
    [System.Array]::Clear($next_server, 0, $next_server.Length)
    [System.Array]::Clear($current_root, 0, $current_root.Length)
    [System.Array]::Clear($current_root_kid, 0, $current_root_kid.Length)
  }
}

function write_report {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [Parameter(Mandatory = $true)]
    [object]$Report
  )

  $full_path = [System.IO.Path]::GetFullPath($Path)
  $parent    = Split-Path -Parent $full_path

  if ([string]::IsNullOrWhiteSpace($parent)) {
    throw 'E2E report parent is invalid'
  }

  [void][System.IO.Directory]::CreateDirectory($parent)
  $temp_path = Join-Path $parent ".a7mc_update_e2e_$([Guid]::NewGuid().ToString('N')).tmp"
  $json      = $Report | ConvertTo-Json -Depth 10

  try {
    [System.IO.File]::WriteAllText(
      $temp_path,
      $json + [Environment]::NewLine,
      [System.Text.UTF8Encoding]::new($false)
    )
    [System.IO.File]::Move($temp_path, $full_path, $true)
  }
  finally {
    if (Test-Path -LiteralPath $temp_path -PathType Leaf) {
      Remove-Item -LiteralPath $temp_path -Force
    }
  }
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

$repo_root      = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$work_parent    = Join-Path $repo_root 'work/a7mc_update_e2e'
$scratch_root   = Join-Path $work_parent "run_$([Guid]::NewGuid().ToString('N'))"
$checker_path   = Join-Path $repo_root 'scripts/__check_a7mc_update_payload.ps1'
$qualify_path   = Join-Path $repo_root 'scripts/__qualify_a7mc_update.ps1'
$pwsh_path      = (Get-Command pwsh.exe -ErrorAction Stop).Source
$bun_path       = (Get-Command bun.cmd -ErrorAction Stop).Source
$cargo_path     = (Get-Command cargo.exe -ErrorAction Stop).Source
$source_sha     = '0123456789abcdef0123456789abcdef01234567'
$run_id         = '1'
$app_build_id   = "a7mc-app-$source_sha-$run_id"
$bootstrap_build_id = "a7mc-bootstrapper-$source_sha-$run_id"
$core_build_id  = 'a7mc-core-fixture-0001'
$release_id     = '20000000-0000-4000-8000-000000000001'
$runtime_release_id = '20000000-0000-4000-8000-000000000002'
$version        = '1.0.0'
$version_label  = "version-$($source_sha.Substring(0, 16))"
$workflow_ref   = 'bimoraa/a7omic-external/.github/workflows/a7mc_update_release.yml@refs/heads/main'
$checks         = [System.Collections.Generic.List[object]]::new()
$gate_errors     = [System.Collections.Generic.List[string]]::new()
$status         = 'failed'
$error_message  = ''
$bootstrap_kind = if ($Mode -ceq 'full') { 'compiled_release_fixture' } else { 'synthetic_pe_fixture' }
$bootstrap_size = 0
$bootstrap_hash = ''
$manifest_size  = 0
$manifest_hash  = ''
$failure        = $null

if ([string]::IsNullOrWhiteSpace($OutputPath)) {
  $OutputPath = Join-Path $work_parent 'report.json'
}

if ([string]::IsNullOrWhiteSpace($BackendRoot)) {
  $BackendRoot = Join-Path (Split-Path -Parent $repo_root) 'lua-aegis/lua-aegis'
}

try {
  [void][System.IO.Directory]::CreateDirectory($scratch_root)

  invoke_step -Name 'release_scripts_parse' -Action {
    $scripts = @(
      'scripts/__build_a7mc_release.ps1',
      'scripts/__build_a7mc_update.ps1',
      'scripts/__check_a7mc_update_payload.ps1',
      'scripts/__prepare_a7mc_core_release.ps1',
      'scripts/__promote_a7mc_core_release.ps1',
      'scripts/__publish_a7mc_core_candidate.ps1',
      'scripts/__publish_a7mc_update.ps1',
      'scripts/__qualify_a7mc_update.ps1',
      'scripts/__reserve_a7mc_update.ps1',
      'scripts/__run_a7mc_update_e2e.ps1',
      'scripts/__test_a7mc_update_e2e.ps1',
      'scripts/__verify_a7mc_core_candidate.ps1'
    )

    foreach ($relative_path in $scripts) {
      $tokens = $null
      $errors = $null
      [void][System.Management.Automation.Language.Parser]::ParseFile(
        (Resolve-Path -LiteralPath (Join-Path $repo_root $relative_path)).Path,
        [ref]$tokens,
        [ref]$errors
      )

      if ($errors.Count -ne 0) {
        throw "PowerShell parse failed for $relative_path`: $($errors -join '; ')"
      }
    }

    "parsed $($scripts.Count) release scripts"
  }

  invoke_step -Name 'qualification_range_fixture' -Action {
    invoke_external -File $pwsh_path -Arguments @(
      '-NoLogo',
      '-NoProfile',
      '-File',
      $qualify_path,
      '-RangeFixture'
    ) -WorkingDirectory $repo_root
    'multi-commit and core-boundary fixture passed'
  }

  $bootstrapper_path = Join-Path $scratch_root 'bootstrapper_fixture.exe'

  if ($Mode -ceq 'full') {
    [void](invoke_gate -Name 'root_frontend' -Action {
      invoke_external -File $bun_path -Arguments @('run', 'typecheck') -WorkingDirectory $repo_root
      invoke_external -File $bun_path -Arguments @('run', 'test') -WorkingDirectory $repo_root
      invoke_external -File $bun_path -Arguments @('run', 'build') -WorkingDirectory $repo_root
      'root typecheck, tests, and build passed'
    })

    [void](invoke_gate -Name 'v2_frontend' -Action {
      $v2_root = Join-Path $repo_root 'apps/frontend'

      invoke_external -File $bun_path -Arguments @('run', 'typecheck') -WorkingDirectory $v2_root
      invoke_external -File $bun_path -Arguments @('run', 'test') -WorkingDirectory $v2_root
      invoke_external -File $bun_path -Arguments @('run', 'build') -WorkingDirectory $v2_root
      'V2 typecheck, tests, and build passed'
    })

    [void](invoke_gate -Name 'shared_client' -Action {
      $manifest = Join-Path $repo_root 'crates/a7mc_client/Cargo.toml'
      invoke_external -File $cargo_path -Arguments @('fmt', '--manifest-path', $manifest, '--all', '--', '--check') -WorkingDirectory $repo_root
      invoke_external -File $cargo_path -Arguments @('test', '--locked', '--manifest-path', $manifest) -WorkingDirectory $repo_root
      invoke_external -File $cargo_path -Arguments @('clippy', '--locked', '--manifest-path', $manifest, '--all-targets', '--', '-D', 'warnings') -WorkingDirectory $repo_root
      'shared update verifier passed'
    })

    [void](invoke_gate -Name 'bootstrapper' -Action {
      $manifest = Join-Path $repo_root 'bootstrapper/Cargo.toml'
      invoke_external -File $cargo_path -Arguments @('fmt', '--manifest-path', $manifest, '--all', '--', '--check') -WorkingDirectory $repo_root
      invoke_external -File $cargo_path -Arguments @('test', '--locked', '--manifest-path', $manifest) -WorkingDirectory $repo_root
      invoke_external -File $cargo_path -Arguments @('clippy', '--locked', '--manifest-path', $manifest, '--all-targets', '--', '-D', 'warnings') -WorkingDirectory $repo_root
      'bootstrapper tests and clippy passed'
    })

    [void](invoke_gate -Name 'tauri_health_contract' -Action {
      $manifest = Join-Path $repo_root 'apps/desktop/Cargo.toml'
      invoke_external -File $cargo_path -Arguments @('test', '--locked', '--manifest-path', $manifest, '--lib', 'bootstrap_health') -WorkingDirectory $repo_root
      'main-app health pipe contract passed'
    })

    [void](invoke_gate -Name 'backend_update_contract' -Action {
      if (-not (Test-Path -LiteralPath $BackendRoot -PathType Container)) {
        throw "Luaegis backend checkout is missing: $BackendRoot"
      }

      $resolved_backend = (Resolve-Path -LiteralPath $BackendRoot).Path
      invoke_external -File $bun_path -Arguments @('run', 'type-check') -WorkingDirectory $resolved_backend
      invoke_external -File $bun_path -Arguments @(
        'x',
        'tsx',
        '--test',
        'test/a7mc_backend_contract.test.ts',
        'test/a7mc_update_gateway_contract.test.ts'
      ) -WorkingDirectory $resolved_backend
      'Luaegis update gateway and shared transcript contract passed'
    })

    $release_build_passed = invoke_gate -Name 'bootstrapper_release_build' -Action {
      $target_root = Join-Path $scratch_root 'bootstrapper_target'
      $built_path  = build_bootstrapper_fixture -RepositoryRoot $repo_root -TargetRoot $target_root -SourceSha $source_sha -BuildId $bootstrap_build_id
      [System.IO.File]::Copy($built_path, $bootstrapper_path, $false)
      'release bootstrapper built with synthetic public identities'
    }

    if (-not $release_build_passed) {
      $bootstrap_kind = 'synthetic_pe_fallback'
      write_pe_fixture -Path $bootstrapper_path -Identity $bootstrap_build_id
    }
  }
  else {
    write_pe_fixture -Path $bootstrapper_path -Identity $bootstrap_build_id
  }

  $payload_root = Join-Path $scratch_root 'payload'
  $manifest_root = Join-Path $scratch_root 'manifests'
  [void][System.IO.Directory]::CreateDirectory($payload_root)
  [void][System.IO.Directory]::CreateDirectory($manifest_root)
  write_pe_fixture -Path (Join-Path $payload_root 'A7OMIC.exe') -Identity $app_build_id
  write_core_fixture -Path (Join-Path $payload_root 'core.bin')
  [System.IO.File]::Copy($bootstrapper_path, (Join-Path $payload_root 'A7omicBootstrapper.exe'), $false)

  $base_params = @{
    PayloadRoot          = $payload_root
    ManifestPath         = (Join-Path $manifest_root 'upload_manifest.json')
    ReleaseId            = $release_id
    AppBuildId           = $app_build_id
    BootstrapperBuildId  = $bootstrap_build_id
    BootstrapperVersion  = $version
    RuntimeAuthReleaseId = $runtime_release_id
    RuntimeAuthBuildId   = $core_build_id
    CoreBuildId          = $core_build_id
    Version              = $version
    VersionLabel         = $version_label
    SourceSha            = $source_sha
    Repository           = 'bimoraa/a7omic-external'
    WorkflowRef          = $workflow_ref
    RunId                = $run_id
    RunAttempt           = '1'
    MinBootstrapVersion  = $version
    AuthenticodePolicy   = 'free'
  }

  invoke_step -Name 'payload_allowlist' -Action {
    & $checker_path @base_params | Out-Host
    'production payload checker accepted the exact three-file fixture'
  }

  invoke_step -Name 'manifest_round_trip' -Action {
    $manifest_path = [string]$base_params.ManifestPath
    $manifest      = Get-Content -LiteralPath $manifest_path -Raw | ConvertFrom-Json

    if (
      [string]$manifest.schema -cne 'a7mc-update-upload-manifest/1' -or
      [string]$manifest.app_build_id -cne $app_build_id -or
      [string]$manifest.source.workflow_ref -cne $workflow_ref -or
      @($manifest.files).Count -ne 3
    ) {
      throw 'generated upload manifest identity or shape drifted'
    }

    foreach ($file in @($manifest.files)) {
      $path = Join-Path $payload_root ([string]$file.name)

      if (
        -not (Test-Path -LiteralPath $path -PathType Leaf) -or
        [int64]$file.size -ne (Get-Item -LiteralPath $path).Length -or
        [string]$file.sha256_b64url -cne (get_sha256_b64url -Path $path)
      ) {
        throw "generated manifest digest drifted for $($file.name)"
      }
    }

    if ((Get-Item -LiteralPath $manifest_path).Length -gt 65536) {
      throw 'generated upload manifest exceeds 64 KiB'
    }

    $script:manifest_size = (Get-Item -LiteralPath $manifest_path).Length
    $script:manifest_hash = get_sha256_hex -Path $manifest_path
    'manifest identities, sizes, and full-file hashes match the payload'
  }

  invoke_step -Name 'source_marker_rejected' -Action {
    $negative_root = Join-Path $scratch_root 'source_marker_payload'
    copy_payload -Source $payload_root -Destination $negative_root
    $marker = [System.Text.Encoding]::ASCII.GetBytes('sourceMappingURL=fixture')
    $stream = [System.IO.File]::Open((Join-Path $negative_root 'A7OMIC.exe'), [System.IO.FileMode]::Append)

    try {
      $stream.Write($marker, 0, $marker.Length)
    }
    finally {
      $stream.Dispose()
      [System.Array]::Clear($marker, 0, $marker.Length)
    }

    $params = $base_params.Clone()
    $params.PayloadRoot  = $negative_root
    $params.ManifestPath = Join-Path $manifest_root 'source_marker.json'
    assert_rejected -Action { & $checker_path @params } -MessagePattern 'forbidden source or credential marker'
    'source marker was rejected'
  }

  invoke_step -Name 'extra_file_rejected' -Action {
    $negative_root = Join-Path $scratch_root 'extra_file_payload'
    copy_payload -Source $payload_root -Destination $negative_root
    [System.IO.File]::WriteAllBytes((Join-Path $negative_root 'debug.pdb'), [byte[]](1, 2, 3, 4))
    $params = $base_params.Clone()
    $params.PayloadRoot  = $negative_root
    $params.ManifestPath = Join-Path $manifest_root 'extra_file.json'
    assert_rejected -Action { & $checker_path @params } -MessagePattern 'payload must contain exactly'
    'extra debug artifact was rejected'
  }

  invoke_step -Name 'plaintext_core_rejected' -Action {
    $negative_root = Join-Path $scratch_root 'plaintext_core_payload'
    copy_payload -Source $payload_root -Destination $negative_root
    $bytes    = [byte[]]::new(64)
    $bytes[0] = 0x00
    $bytes[1] = 0x61
    $bytes[2] = 0x73
    $bytes[3] = 0x6d
    [System.IO.File]::WriteAllBytes((Join-Path $negative_root 'core.bin'), $bytes)
    [System.Array]::Clear($bytes, 0, $bytes.Length)
    $params = $base_params.Clone()
    $params.PayloadRoot  = $negative_root
    $params.ManifestPath = Join-Path $manifest_root 'plaintext_core.json'
    assert_rejected -Action { & $checker_path @params } -MessagePattern 'plaintext WebAssembly'
    'plaintext WASM core was rejected'
  }

  invoke_step -Name 'wrong_provenance_rejected' -Action {
    $params = $base_params.Clone()
    $params.ManifestPath = Join-Path $manifest_root 'wrong_provenance.json'
    $params.WorkflowRef  = 'bimoraa/a7omic-external/.github/workflows/a7mc_update_release.yml@refs/heads/dev'
    assert_rejected -Action { & $checker_path @params } -MessagePattern 'workflow ref must identify the protected update workflow on main'
    'non-main workflow provenance was rejected'
  }

  $bootstrap_info = Get-Item -LiteralPath (Join-Path $payload_root 'A7omicBootstrapper.exe')
  $bootstrap_size = $bootstrap_info.Length
  $bootstrap_hash = get_sha256_hex -Path $bootstrap_info.FullName

  if ($bootstrap_size -le 0 -or $bootstrap_size -gt 10485760) {
    throw 'E2E bootstrapper artifact is outside the 10 MiB release limit'
  }

  if ($gate_errors.Count -ne 0) {
    throw "full E2E gates failed: $($gate_errors -join '; ')"
  }

  $status = 'passed'
}
catch {
  $failure       = $_
  $error_message = $_.Exception.Message
}
finally {
  $report = [ordered]@{
    schema             = 'a7mc-update-e2e-report/1'
    status             = $status
    mode               = $Mode
    production_ready   = $false
    publish_attempted  = $false
    created_at_utc     = [DateTimeOffset]::UtcNow.ToString('o')
    source_sha         = $source_sha
    app_build_id       = $app_build_id
    bootstrapper_build_id = $bootstrap_build_id
    artifacts          = [ordered]@{
      bootstrapper = [ordered]@{
        kind   = $bootstrap_kind
        size   = $bootstrap_size
        sha256 = $bootstrap_hash
      }
      manifest = [ordered]@{
        size   = $manifest_size
        sha256 = $manifest_hash
      }
    }
    checks             = @($checks)
    error              = $error_message
  }

  write_report -Path $OutputPath -Report $report

  if ([System.IO.Directory]::Exists($scratch_root)) {
    $resolved_scratch = [System.IO.Path]::GetFullPath($scratch_root)
    $resolved_work    = [System.IO.Path]::GetFullPath($work_parent).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar

    if (-not $resolved_scratch.StartsWith($resolved_work, [System.StringComparison]::OrdinalIgnoreCase)) {
      throw 'refusing to remove an E2E directory outside the task work root'
    }

    Remove-Item -LiteralPath $resolved_scratch -Recurse -Force
  }
}

if ($null -ne $failure) {
  throw $failure
}

Write-Output "A7MC update $Mode E2E passed"
Write-Output "report: $([System.IO.Path]::GetFullPath($OutputPath))"
