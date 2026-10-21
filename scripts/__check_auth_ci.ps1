$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if ($env:GITHUB_ACTIONS -cne 'true' -or $env:GITHUB_EVENT_NAME -cne 'pull_request') {
    throw 'this verification entrypoint requires an isolated GitHub pull-request runner'
}

$repo = Split-Path -Parent $PSScriptRoot
$paths = @($env:SystemRoot, $repo, $env:TEMP, $env:USERPROFILE, $env:CARGO_TARGET_DIR)
foreach ($name in @('CARGO_HOME', 'RUSTUP_HOME')) {
    $value = [Environment]::GetEnvironmentVariable($name)
    if ($value) { $paths += $value }
}
$roots = @($paths | ForEach-Object { [IO.Path]::GetPathRoot([IO.Path]::GetFullPath($_)) } | Sort-Object -Unique)

function assert_space {

    param([int]$ReserveGiB)

    foreach ($root in $script:roots) {
        $free = [IO.DriveInfo]::new($root).AvailableFreeSpace
        if ($free -lt ((30 + $ReserveGiB) * 1GB)) {
            throw "Storage guard: $root has $([math]::Round($free / 1GB, 2)) GiB free"
        }
    }

}

function invoke_check {

    param([string]$Command, [string[]]$Arguments)

    assert_space -ReserveGiB 8
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = (Get-Command $Command -CommandType Application -ErrorAction Stop).Source
    $start.WorkingDirectory = $script:repo
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    Write-Output "Running $Command $($Arguments -join ' ')"
    $child = [Diagnostics.Process]::Start($start)
    $stdout = $child.StandardOutput.ReadToEndAsync()
    $stderr = $child.StandardError.ReadToEndAsync()
    try {
        while (-not $child.WaitForExit(1000)) { assert_space -ReserveGiB 2 }
        $output = $stdout.GetAwaiter().GetResult()
        $diagnostics = $stderr.GetAwaiter().GetResult()
        if ($output) { Write-Output $output.TrimEnd() }
        if ($diagnostics) { Write-Output $diagnostics.TrimEnd() }
        if ($child.ExitCode -ne 0) { throw "$Command failed with exit code $($child.ExitCode)" }
        if ($Command -ceq 'cargo.exe' -and $Arguments[0] -ceq 'test' -and
            $output -notmatch '(?m)^test result: ok\. [1-9][0-9]* passed; 0 failed;') {
            throw 'Cargo did not report a nonempty passing test suite'
        }
        assert_space -ReserveGiB 2
    } catch {
        if (-not $child.HasExited) {
            $child.Kill($true)
            $child.WaitForExit()
        }
        throw
    } finally {
        $child.Dispose()
    }

}

$toolchain = Get-Content -Raw -LiteralPath (Join-Path $repo 'rust-toolchain.toml')
if ($toolchain -notmatch '(?m)^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
    throw 'auth verification requires the pinned Rust toolchain'
}
$version = $Matches[1]
invoke_check 'rustup.exe' @('toolchain', 'install', $version, '--profile', 'minimal', '--component', 'rustfmt')
invoke_check 'pwsh.exe' @('-NoLogo', '-NoProfile', '-File', 'scripts/__test_a7mc_publisher.ps1')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'crates/a7mc_client/Cargo.toml', '--lib')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'crates/a7mc_client/Cargo.toml', '--test', 'auth_envelope')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'crates/a7mc_client/Cargo.toml', '--test', 'release_manifest')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'crates/a7mc_client/Cargo.toml', '--test', '__auth_lease')
invoke_check 'bun.exe' @('install', '--frozen-lockfile', '--ignore-scripts')
invoke_check 'bun.exe' @('install', '--cwd', 'apps/frontend', '--frozen-lockfile', '--ignore-scripts')
invoke_check 'bun.exe' @('run', 'build')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'apps/desktop/Cargo.toml', '--lib', 'security::auth_service::auth_refresh::tests::')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'apps/desktop/Cargo.toml', '--lib', 'security::auth::auth_tests::')
invoke_check 'cargo.exe' @('test', '--locked', '--manifest-path', 'apps/desktop/Cargo.toml', '--test', 'security_contract', 'production_release_inputs_and_outputs_stay_immutable', '--', '--exact')

@'
Auth regression verification completed on the PR merge revision.
The two native TPM tests remain ignored. This job does not install the app,
authenticate with production credentials, publish payloads, or deploy services.
'@ | Tee-Object -FilePath $env:GITHUB_STEP_SUMMARY -Append
