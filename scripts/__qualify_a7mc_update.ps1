param(
  [string]$RepositoryRoot,
  [string]$Repository = $env:GITHUB_REPOSITORY,
  [string]$BaseSha = $env:GITHUB_EVENT_BEFORE,
  [string]$CommitSha = $env:GITHUB_SHA,
  [string]$Ref = $env:GITHUB_REF,
  [string]$RunId = $env:GITHUB_RUN_ID,
  [string]$OutputPath = $env:GITHUB_OUTPUT,
  [switch]$RangeFixture
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function read_cargo_version {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  $in_package = $false

  foreach ($line in Get-Content -LiteralPath $Path) {
    if ($line -match '^\s*\[([^]]+)\]\s*$') {
      $in_package = $Matches[1] -ceq 'package'
      continue
    }

    if ($in_package -and $line -match '^\s*version\s*=\s*"([^"]+)"\s*$') {
      return $Matches[1]
    }
  }

  throw "package version is missing from $Path"
}

function write_output_value {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [Parameter(Mandatory = $true)]
    [string]$Name,

    [Parameter(Mandatory = $true)]
    [string]$Value
  )

  if ($Name -notmatch '^[a-z_]+$') {
    throw "invalid output name: $Name"
  }

  if ($Value.Contains("`r") -or $Value.Contains("`n")) {
    throw "output value contains a newline: $Name"
  }

  [System.IO.File]::AppendAllText(
    $Path,
    "$Name=$Value$([Environment]::NewLine)",
    [System.Text.UTF8Encoding]::new($false)
  )
}

function get_push_paths {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Root,

    [Parameter(Mandatory = $true)]
    [string]$Base,

    [Parameter(Mandatory = $true)]
    [string]$Head
  )

  & git -C $Root cat-file -e "${Base}^{commit}" 2> $null

  if ($LASTEXITCODE -ne 0) {
    throw 'push base commit is unavailable; qualification requires complete protected-main history'
  }

  & git -C $Root merge-base --is-ancestor $Base $Head

  if ($LASTEXITCODE -ne 0) {
    throw 'push base is not an ancestor of the protected-main event commit'
  }

  $merge_commits = @(& git -C $Root rev-list --min-parents=2 "$Base..$Head")

  if ($LASTEXITCODE -ne 0 -or $merge_commits.Count -ne 0) {
    throw 'protected main releases require linear history without merge commits in the pushed range'
  }

  $paths = @(
    & git -C $Root log --format= --name-only --no-renames "$Base..$Head" --
  ) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Sort-Object -Unique

  if ($LASTEXITCODE -ne 0) {
    throw 'failed to inspect the complete protected-main push range'
  }

  return $paths
}

function assert_no_core_changes {
  param(
    [Parameter(Mandatory = $true)]
    [AllowEmptyCollection()]
    [string[]]$Paths
  )

  $core_paths = @(
    $Paths | Where-Object {
      $_ -like 'apps/desktop/a7mc-core/*' -or
      $_ -like 'apps/desktop/assets/a7mc/releases/*' -or
      $_ -like 'tools/a7mc_pack/*' -or
      $_ -ceq 'crates/a7mc_client/src/core_crypto.rs' -or
      $_ -ceq 'apps/desktop/build.rs' -or
      $_ -ceq 'apps/desktop/build/support.rs' -or
      $_ -ceq 'apps/desktop/src/security/auth_release.rs' -or
      $_ -ceq 'apps/desktop/src/security/core_crypto.rs' -or
      $_ -ceq 'apps/desktop/src/security/core_runtime.rs' -or
      $_ -cin @(
        'scripts/__prepare_a7mc_core_release.ps1',
        'scripts/__promote_a7mc_core_release.ps1',
        'scripts/__publish_a7mc_core_candidate.ps1',
        'scripts/__verify_a7mc_core_candidate.ps1'
      )
    }
  )

  if ($core_paths.Count -ne 0) {
    throw "CORE_RELEASE_REQUIRED: routine app updates cannot change core inputs or interfaces: $($core_paths -join ', ')"
  }
}

function get_non_test_paths {
  param(
    [Parameter(Mandatory = $true)]
    [AllowEmptyCollection()]
    [string[]]$Paths
  )

  $filtered = @(
    $Paths | Where-Object {
      $path = [string]$_

      return -not (
        $path -match '(^|/)(?:__tests__|tests?|testdata|fixtures|snapshots?|benches?)/' -or
        $path -match '\.(?:test|spec|stories?)\.(?:[cm]?[jt]sx?)$' -or
        $path -match '(?:^|/)_*test_setup\.(?:[cm]?[jt]sx?)$' -or
        $path -match '(?:^|/)(?:vitest|jest|playwright|cypress)\.config\.(?:[cm]?[jt]s)$' -or
        $path -match '(?:^|/)(?:tests?|.+_tests?|.+_spec)\.rs$' -or
        $path -match '^scripts/__test_[^/]+\.ps1$' -or
        $path -cin @(
          'apps/desktop/tests/architecture_contract.rs',
          'apps/desktop/tests/security_contract.rs'
        ) -or
        $path -match '\.(?:md|mdx|snap|txt)$'
      )
    }
  )

  return $filtered
}

function run_range_fixture {
  $temp_parent = if ([string]::IsNullOrWhiteSpace($env:RUNNER_TEMP)) {
    [System.IO.Path]::GetTempPath()
  } else {
    $env:RUNNER_TEMP
  }
  $temp_parent = [System.IO.Path]::GetFullPath($temp_parent).TrimEnd('\', '/')
  $fixture_name = "a7mc-range-fixture-$([Guid]::NewGuid().ToString('N'))"
  $fixture_root = [System.IO.Path]::GetFullPath((Join-Path $temp_parent $fixture_name))

  if (
    [System.IO.Path]::GetDirectoryName($fixture_root) -cne $temp_parent -or
    [System.IO.Path]::GetFileName($fixture_root) -cnotmatch '^a7mc-range-fixture-[0-9a-f]{32}$'
  ) {
    throw 'refusing to create the range fixture outside the task-scoped temporary parent'
  }

  try {
    [void][System.IO.Directory]::CreateDirectory($fixture_root)
    & git -C $fixture_root init --quiet
    & git -C $fixture_root config user.name 'A7MC fixture'
    & git -C $fixture_root config user.email 'a7mc-fixture@invalid.example'

    $base_path = Join-Path $fixture_root 'README.md'
    [System.IO.File]::WriteAllText($base_path, "base$([Environment]::NewLine)")
    & git -C $fixture_root add -- README.md
    & git -C $fixture_root commit --quiet -m 'fixture base'
    $base = (& git -C $fixture_root rev-parse HEAD).Trim()

    $app_directory = Join-Path $fixture_root 'src'
    [void][System.IO.Directory]::CreateDirectory($app_directory)
    [System.IO.File]::WriteAllText((Join-Path $app_directory 'app.ts'), "export {};$([Environment]::NewLine)")
    & git -C $fixture_root add -- src/app.ts
    & git -C $fixture_root commit --quiet -m 'fixture app change'

    $auth_directory = Join-Path $fixture_root 'apps/desktop/src/security'
    [void][System.IO.Directory]::CreateDirectory($auth_directory)
    [System.IO.File]::WriteAllText((Join-Path $auth_directory 'auth_release.rs'), "pub const FIXTURE: bool = true;$([Environment]::NewLine)")
    & git -C $fixture_root add -- apps/desktop/src/security/auth_release.rs
    & git -C $fixture_root commit --quiet -m 'fixture auth release change'

    [System.IO.File]::Delete((Join-Path $app_directory 'app.ts'))
    [System.IO.File]::Delete((Join-Path $auth_directory 'auth_release.rs'))
    & git -C $fixture_root add -u -- src/app.ts apps/desktop/src/security/auth_release.rs
    & git -C $fixture_root commit --quiet -m 'fixture reverted changes'
    $head = (& git -C $fixture_root rev-parse HEAD).Trim()

    $paths = @(get_push_paths -Root $fixture_root -Base $base -Head $head)

    if (
      $paths.Count -ne 2 -or
      $paths -cnotcontains 'src/app.ts' -or
      $paths -cnotcontains 'apps/desktop/src/security/auth_release.rs'
    ) {
      throw "multi-commit range fixture lost an earlier pushed change: $($paths -join ', ')"
    }

    $filtered = @(get_non_test_paths -Paths @(
      $paths
      'src/__test_setup.ts'
      'scripts/__test_a7mc_update_e2e.ps1'
      'apps/frontend/src/loader.test.tsx'
      'apps/desktop/tests/security_contract.rs'
    ))

    if (
      $filtered.Count -ne 2 -or
      $filtered -cnotcontains 'src/app.ts' -or
      $filtered -cnotcontains 'apps/desktop/src/security/auth_release.rs'
    ) {
      throw "test-only exclusion fixture failed: $($filtered -join ', ')"
    }

    $core_blocked = $false

    try {
      assert_no_core_changes -Paths $paths
    }
    catch {
      if ($_.Exception.Message -cnotlike 'CORE_RELEASE_REQUIRED:*auth_release.rs*') {
        throw
      }

      $core_blocked = $true
    }

    if (-not $core_blocked) {
      throw 'multi-commit range fixture did not fail closed on an auth-release change'
    }
  } finally {
    if ([System.IO.Directory]::Exists($fixture_root)) {
      Remove-Item -LiteralPath $fixture_root -Recurse -Force
    }
  }

  [ordered]@{
    schema = 'a7mc-update-range-fixture/1'
    status = 'passed'
  } | ConvertTo-Json -Compress
}

function assert_no_tracked_credentials {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Root
  )

  $tracked_paths = @(& git -C $Root -c core.quotepath=false ls-files)

  if ($LASTEXITCODE -ne 0) {
    throw 'failed to enumerate tracked files for the credential scan'
  }

  $credential_path_pattern = '(?i)(^|/)(?:\.env(?:\.(?!example$)[^/]+)?|id_(?:rsa|dsa|ecdsa|ed25519)|credentials(?:\.(?:json|ya?ml|toml))?|service[-_]?account(?:\.(?:json|ya?ml))?|[^/]+\.(?:pem|pfx|p12|jks|keystore))$'
  $credential_paths = @($tracked_paths | Where-Object { $_ -match $credential_path_pattern })

  if ($credential_paths.Count -ne 0) {
    throw "tracked credential container detected: $($credential_paths -join ', ')"
  }

  $credential_patterns = @(
    [ordered]@{ name = 'private key material'; regex = '-----BEGIN ([A-Z0-9 ]+ )?PRIVATE KEY-----' },
    [ordered]@{ name = 'PGP private key material'; regex = '-----BEGIN PGP PRIVATE KEY[ ]BLOCK-----' },
    [ordered]@{ name = 'GitHub personal access token'; regex = 'github_pat_[A-Za-z0-9_]{40,}' },
    [ordered]@{ name = 'GitHub legacy token'; regex = 'gh[pousr]_[A-Za-z0-9]{36,}' },
    [ordered]@{ name = 'AWS access key'; regex = 'AKIA[0-9A-Z]{16}' },
    [ordered]@{ name = 'Google API key'; regex = 'AIza[0-9A-Za-z_-]{35}' },
    [ordered]@{ name = 'Stripe live secret'; regex = 'sk_live_[0-9A-Za-z]{16,}' },
    [ordered]@{ name = 'Slack token'; regex = 'xox[baprs]-[0-9A-Za-z-]{10,}' },
    [ordered]@{ name = 'Azure storage key'; regex = 'AccountKey=[A-Za-z0-9+/]{40,}={0,2}' }
  )

  foreach ($credential in $credential_patterns) {
    $matches = @(& git -C $Root grep -I -l -E -- $credential.regex)
    $grep_exit = $LASTEXITCODE

    if ($grep_exit -gt 1) {
      throw "tracked source credential scan failed: $($credential.name)"
    }

    if ($grep_exit -eq 0) {
      throw "tracked source contains $($credential.name): $($matches -join ', ')"
    }
  }
}

function assert_core_publish_boundary {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Root
  )

  $path   = Join-Path $Root 'scripts/__publish_a7mc_core_candidate.ps1'
  $source = [System.IO.File]::ReadAllText($path)
  $forbidden = @(
    '__verify_a7mc_core_candidate',
    '__import_a7mc_release',
    'ProtectedData',
    'Unprotect',
    'release-secrets',
    '\.dek\.dpapi',
    'invoke_with_dek',
    'releaseKey'
  )

  foreach ($pattern in $forbidden) {
    if ($source -match $pattern) {
      throw "core publish trust-domain boundary contains a forbidden secret or verifier invocation: $pattern"
    }
  }

  $tokens = $null
  $errors = $null
  [void][System.Management.Automation.Language.Parser]::ParseFile(
    $path,
    [ref]$tokens,
    [ref]$errors
  )

  if ($errors.Count -ne 0) {
    throw 'core publish trust-domain script does not parse'
  }
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

if ($RangeFixture) {
  run_range_fixture
  exit 0
}

if ([string]::IsNullOrWhiteSpace($RepositoryRoot)) {
  $RepositoryRoot = Split-Path -Parent $PSScriptRoot
}

$repo_root = (Resolve-Path -LiteralPath $RepositoryRoot).Path

if ($Repository -cne 'bimoraa/a7omic-external') {
  throw 'release qualification only accepts the canonical private repository'
}

if ($Ref -cne 'refs/heads/main') {
  throw "release qualification only accepts refs/heads/main, got $Ref"
}

if ($CommitSha -cnotmatch '^[0-9a-f]{40}$') {
  throw 'commit sha must be 40 lowercase hexadecimal characters'
}

if ($BaseSha -cnotmatch '^[0-9a-f]{40}$' -or $BaseSha -ceq ('0' * 40)) {
  throw 'push base sha must identify the prior protected-main commit'
}

if ($RunId -cnotmatch '^[1-9][0-9]{0,19}$') {
  throw 'run id must be a positive integer'
}

$head_sha = (& git -C $repo_root rev-parse HEAD).Trim()

if ($LASTEXITCODE -ne 0 -or $head_sha -cne $CommitSha) {
  throw "checked-out commit $head_sha does not match event commit $CommitSha"
}

$tracked_changes = @(& git -C $repo_root status --porcelain=v1 --untracked-files=no)

if ($LASTEXITCODE -ne 0) {
  throw 'failed to inspect tracked repository state'
}

if ($tracked_changes.Count -ne 0) {
  throw "release qualification requires a clean tracked checkout: $($tracked_changes -join '; ')"
}

$changed_paths = @(get_push_paths -Root $repo_root -Base $BaseSha -Head $CommitSha)

$required_files = @(
  '.github/CODEOWNERS',
  '.github/workflows/a7mc_update_release.yml',
  'bootstrapper/Cargo.lock',
  'bootstrapper/Cargo.toml',
  'bun.lock',
  'crates/a7mc_client/Cargo.lock',
  'crates/a7mc_client/Cargo.toml',
  'package.json',
  'rust-toolchain.toml',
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
  'scripts/__verify_a7mc_core_candidate.ps1',
  'apps/desktop/Cargo.lock',
  'apps/desktop/Cargo.toml',
  'tools/a7mc_pack/Cargo.lock',
  'tools/a7mc_pack/Cargo.toml'
)

foreach ($required_file in $required_files) {
  & git -C $repo_root ls-files --error-unmatch -- $required_file *> $null

  if ($LASTEXITCODE -ne 0) {
    throw "required release input is not tracked: $required_file"
  }
}

assert_no_tracked_credentials -Root $repo_root
assert_core_publish_boundary -Root $repo_root

$package_path = Join-Path $repo_root 'package.json'
$cargo_path   = Join-Path $repo_root 'apps/desktop/Cargo.toml'
$bootstrapper_cargo_path = Join-Path $repo_root 'bootstrapper/Cargo.toml'
$package      = Get-Content -LiteralPath $package_path -Raw | ConvertFrom-Json
$web_version  = [string]$package.version
$rust_version = read_cargo_version -Path $cargo_path
$bootstrapper_version = read_cargo_version -Path $bootstrapper_cargo_path

if ($web_version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
  throw "package.json version is not a release semver: $web_version"
}

if ($rust_version -cne $web_version) {
  throw "package version $web_version does not match Cargo version $rust_version"
}

if ($bootstrapper_version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
  throw "bootstrapper version is not a release semver: $bootstrapper_version"
}

$release_root = Join-Path $repo_root 'apps/desktop/assets/a7mc/releases'
$release_candidates = @()

foreach ($release_directory in Get-ChildItem -LiteralPath $release_root -Directory) {
  $release_manifest_path = Join-Path $release_directory.FullName 'release_manifest.json'
  $release_core_path     = Join-Path $release_directory.FullName 'core.bin'

  if (
    -not (Test-Path -LiteralPath $release_manifest_path -PathType Leaf) -or
    -not (Test-Path -LiteralPath $release_core_path -PathType Leaf)
  ) {
    continue
  }

  $release_manifest = Get-Content -LiteralPath $release_manifest_path -Raw | ConvertFrom-Json

  if (
    [string]$release_manifest.build_id -cne $release_directory.Name -or
    [string]$release_manifest.client_version -cne $web_version
  ) {
    continue
  }

  if ($release_directory.Name -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
    throw "release bundle has an invalid build id: $($release_directory.Name)"
  }

  $release_candidates += [ordered]@{
    build_id      = $release_directory.Name
    manifest_path = $release_manifest_path
    core_path     = $release_core_path
  }
}

if ($release_candidates.Count -eq 0) {
  throw "no tracked encrypted core release bundle matches version $web_version"
}

$changed_release_paths = @(
  $changed_paths | Where-Object { $_ -like 'apps/desktop/assets/a7mc/releases/*' }
)

$changed_build_ids = @(
  $changed_release_paths |
    ForEach-Object {
      if ($_ -match '^apps/desktop/assets/a7mc/releases/([^/]+)/(?:core\.bin|release_manifest\.json)$') {
        $Matches[1]
      }
    } |
    Sort-Object -Unique
)
$changed_candidates = @(
  $release_candidates |
    Where-Object { $_.build_id -cin $changed_build_ids }
)

if ($changed_candidates.Count -gt 1) {
  throw 'one commit cannot qualify more than one A7MC release bundle'
}

if ($changed_candidates.Count -ne 0) {
  throw 'CORE_RELEASE_REQUIRED: routine app updates cannot change an encrypted core release bundle'
}

$selected_release = @($release_candidates | Sort-Object -Property build_id -Descending)[0]

foreach ($release_input in @($selected_release.manifest_path, $selected_release.core_path)) {
  $relative_input = [System.IO.Path]::GetRelativePath($repo_root, $release_input).Replace('\', '/')
  & git -C $repo_root ls-files --error-unmatch -- $relative_input *> $null

  if ($LASTEXITCODE -ne 0) {
    throw "selected release input is not tracked: $relative_input"
  }
}

$non_test_paths = @(get_non_test_paths -Paths $changed_paths)

assert_no_core_changes -Paths $non_test_paths

$release_relevant_paths = @(
  $non_test_paths | Where-Object {
    $path = [string]$_

    if ($path -like 'apps/frontend/*') {
      return $true
    }

    if ($path -like 'bootstrapper/*') {
      return $true
    }

    if ($path -like 'crates/a7mc_client/*') {
      return $true
    }

    return (
      $path -like 'src/*' -or
      $path -like 'apps/desktop/*' -or
      $path -ceq '.github/CODEOWNERS' -or
      $path -ceq '.github/workflows/a7mc_update_release.yml' -or
      $path -cin @(
        'scripts/__build_a7mc_update.ps1',
        'scripts/__check_a7mc_update_payload.ps1',
        'scripts/__prepare_a7mc_core_release.ps1',
        'scripts/__promote_a7mc_core_release.ps1',
        'scripts/__publish_a7mc_core_candidate.ps1',
        'scripts/__publish_a7mc_update.ps1',
        'scripts/__qualify_a7mc_update.ps1',
        'scripts/__reserve_a7mc_update.ps1',
        'scripts/__verify_a7mc_core_candidate.ps1'
      ) -or
      $path -ceq 'package.json' -or
      $path -ceq 'bun.lock' -or
      $path -ceq 'rust-toolchain.toml' -or
      $path -ceq 'index.html' -or
      $path -like 'vite.config.*' -or
      $path -like 'tsconfig*.json'
    )
  }
)
$bootstrapper_relevant_paths = @(
  $release_relevant_paths | Where-Object {
    $_ -like 'bootstrapper/*' -or $_ -like 'crates/a7mc_client/*'
  }
)

$app_build_id         = "a7mc-app-$CommitSha-$RunId"
$bootstrapper_build_id = "a7mc-bootstrapper-$CommitSha-$RunId"
$runtime_auth_build_id = [string]$selected_release.build_id
$core_build_id        = [string]$selected_release.build_id
$release_relevant     = if ($release_relevant_paths.Count -ne 0) { 'true' } else { 'false' }
$bootstrapper_relevant = if ($bootstrapper_relevant_paths.Count -ne 0) { 'true' } else { 'false' }
$version_label        = "version-$($CommitSha.Substring(0, 16))"

if (-not [string]::IsNullOrWhiteSpace($OutputPath)) {
  $output_parent = Split-Path -Parent $OutputPath

  if (-not [string]::IsNullOrWhiteSpace($output_parent)) {
    [void][System.IO.Directory]::CreateDirectory($output_parent)
  }

  write_output_value -Path $OutputPath -Name 'app_build_id' -Value $app_build_id
  write_output_value -Path $OutputPath -Name 'source_sha' -Value $CommitSha
  write_output_value -Path $OutputPath -Name 'version' -Value $web_version
  write_output_value -Path $OutputPath -Name 'version_label' -Value $version_label
  write_output_value -Path $OutputPath -Name 'runtime_auth_build_id' -Value $runtime_auth_build_id
  write_output_value -Path $OutputPath -Name 'core_build_id' -Value $core_build_id
  write_output_value -Path $OutputPath -Name 'release_relevant' -Value $release_relevant
  write_output_value -Path $OutputPath -Name 'bootstrapper_relevant' -Value $bootstrapper_relevant
  write_output_value -Path $OutputPath -Name 'bootstrapper_build_id' -Value $bootstrapper_build_id
  write_output_value -Path $OutputPath -Name 'bootstrapper_version' -Value $bootstrapper_version
}

[ordered]@{
  schema                = 'a7mc-update-qualification/1'
  app_build_id          = $app_build_id
  runtime_auth_build_id = $runtime_auth_build_id
  core_build_id         = $core_build_id
  version               = $web_version
  version_label         = $version_label
  source_sha            = $CommitSha
  release_relevant      = $release_relevant
  bootstrapper_relevant = $bootstrapper_relevant
  bootstrapper_build_id = $bootstrapper_build_id
  bootstrapper_version  = $bootstrapper_version
} | ConvertTo-Json -Compress
