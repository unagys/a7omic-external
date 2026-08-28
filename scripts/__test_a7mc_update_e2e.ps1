param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function assert_true {
  param(
    [Parameter(Mandatory = $true)]
    [bool]$Value,

    [Parameter(Mandatory = $true)]
    [string]$Message
  )

  if (-not $Value) {
    throw $Message
  }
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

$repo_root = (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
$runner    = Join-Path $repo_root 'scripts/__run_a7mc_update_e2e.ps1'

if (-not (Test-Path -LiteralPath $runner -PathType Leaf)) {
  throw 'A7MC update E2E runner is missing'
}

$work_parent = Join-Path $repo_root 'work/a7mc_update_e2e_tests'
$test_root   = Join-Path $work_parent ([Guid]::NewGuid().ToString('N'))
$report_path = Join-Path $test_root 'report.json'

try {
  [void][System.IO.Directory]::CreateDirectory($test_root)
  & $runner -Mode contract -OutputPath $report_path

  assert_true -Value (Test-Path -LiteralPath $report_path -PathType Leaf) -Message 'E2E report was not written'

  $report = Get-Content -LiteralPath $report_path -Raw | ConvertFrom-Json

  assert_true -Value ([string]$report.schema -ceq 'a7mc-update-e2e-report/1') -Message 'E2E report schema drifted'
  assert_true -Value ([string]$report.status -ceq 'passed') -Message 'contract E2E did not pass'
  assert_true -Value ([string]$report.mode -ceq 'contract') -Message 'contract E2E reported the wrong mode'
  assert_true -Value (-not [bool]$report.production_ready) -Message 'fixture E2E must never claim production readiness'
  assert_true -Value (-not [bool]$report.publish_attempted) -Message 'fixture E2E must never publish'

  $required_checks = @(
    'release_scripts_parse',
    'qualification_range_fixture',
    'payload_allowlist',
    'manifest_round_trip',
    'source_marker_rejected',
    'extra_file_rejected',
    'plaintext_core_rejected',
    'wrong_provenance_rejected'
  )
  $passed_checks = @(
    $report.checks |
      Where-Object { [string]$_.status -ceq 'passed' } |
      ForEach-Object { [string]$_.name }
  )

  foreach ($required_check in $required_checks) {
    assert_true -Value ($passed_checks -ccontains $required_check) -Message "E2E check is missing or failed: $required_check"
  }

  assert_true -Value ([int64]$report.artifacts.bootstrapper.size -gt 0) -Message 'bootstrapper fixture is empty'
  assert_true -Value ([int64]$report.artifacts.bootstrapper.size -le 10485760) -Message 'bootstrapper fixture exceeds 10 MiB'
  assert_true -Value ([string]$report.artifacts.bootstrapper.sha256 -cmatch '^[0-9a-f]{64}$') -Message 'bootstrapper digest is invalid'
  assert_true -Value ([string]$report.artifacts.manifest.sha256 -cmatch '^[0-9a-f]{64}$') -Message 'manifest digest is invalid'

  Write-Output 'A7MC update contract E2E test passed'
}
finally {
  if ([System.IO.Directory]::Exists($test_root)) {
    $resolved_test = [System.IO.Path]::GetFullPath($test_root)
    $resolved_work = [System.IO.Path]::GetFullPath($work_parent).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar

    if (-not $resolved_test.StartsWith($resolved_work, [System.StringComparison]::OrdinalIgnoreCase)) {
      throw 'refusing to remove an E2E test directory outside the task work root'
    }

    Remove-Item -LiteralPath $resolved_test -Recurse -Force
  }
}
