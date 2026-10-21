param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
    [string]$BuildId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
    [string]$ScriptId,

    [Parameter(Mandatory = $false)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$ClientVersion = '1.0.0',

    [Parameter(Mandatory = $false)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$MinClientVersion = '1.0.0'
)

$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion -lt [Version]'7.4') {
    throw 'PowerShell 7.4 or newer is required for binary-safe A7MC tooling'
}
$repo = Split-Path -Parent $PSScriptRoot
$source = Join-Path $repo 'apps/desktop\a7mc-core\core.wat'
$output = Join-Path $repo 'apps/desktop\assets\a7mc'
$releaseRoot = Join-Path $output 'releases'
$releasePath = Join-Path $releaseRoot $BuildId
$stagingPath = Join-Path $output ".staging-$BuildId-$([Guid]::NewGuid().ToString('N'))"
$tool = Join-Path $repo 'tools\a7mc_pack\Cargo.toml'
$secretRoot = Join-Path $env:LOCALAPPDATA 'A7OMIC\release-secrets'
$secretPath = Join-Path $secretRoot "$BuildId.dek.dpapi"
$lockPath = Join-Path $secretRoot "$BuildId.pack.lock"
$entropy = [Text.Encoding]::UTF8.GetBytes('lua-aegis/a7mc-release-dek/v1')
$key = $null
$lockStream = $null
$toolchainText = Get-Content -Raw -LiteralPath (Join-Path $repo 'rust-toolchain.toml')
if ($toolchainText -notmatch '(?m)^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
    throw 'rust-toolchain.toml must pin an exact Rust version'
}
$cargo = Join-Path $env:USERPROFILE ".rustup\toolchains\$($Matches[1])-x86_64-pc-windows-msvc\bin\cargo.exe"
$packerExe = Join-Path $repo 'tools\a7mc_pack\target\release\a7mc_pack.exe'
if (-not (Test-Path -LiteralPath $cargo -PathType Leaf)) {
    throw 'the exact pinned Rust x64 toolchain is required to pack the A7MC core'
}
try {
    New-Item -ItemType Directory -Force -Path $secretRoot | Out-Null
    $currentSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    & icacls.exe $secretRoot /inheritance:r /grant:r "*$currentSid`:(OI)(CI)F" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw 'release secret directory ACL could not be enforced'
    }
    try {
        $lockStream = [IO.File]::Open(
            $lockPath,
            [IO.FileMode]::OpenOrCreate,
            [IO.FileAccess]::ReadWrite,
            [IO.FileShare]::None
        )
    } catch {
        throw 'another A7MC pack operation already owns this BuildId'
    }
    if (Test-Path -LiteralPath $secretPath -PathType Leaf) {
        throw 'this A7MC BuildId already has a release key and cannot be repacked'
    }
    if (Test-Path -LiteralPath $releasePath) {
        throw 'this A7MC BuildId already has an immutable release bundle'
    }
    New-Item -ItemType Directory -Force -Path $releaseRoot | Out-Null
    New-Item -ItemType Directory -Path $stagingPath | Out-Null
    & $cargo build --quiet --locked --release --manifest-path $tool --bin a7mc_pack
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $packerExe -PathType Leaf)) {
        throw 'A7MC core packer build failed'
    }
    $key = [byte[]]::new(32)
    [Security.Cryptography.RandomNumberGenerator]::Fill($key)
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $packerExe
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    foreach ($argument in @($source, $stagingPath, $BuildId, $ScriptId, $ClientVersion, $MinClientVersion)) {
        $start.ArgumentList.Add($argument)
    }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $process.StandardInput.BaseStream.Write($key, 0, $key.Length)
        $process.StandardInput.Close()
        if (-not $process.WaitForExit(120000)) {
            $process.Kill($true)
            $process.WaitForExit()
            throw 'A7MC core packer timed out'
        }
        $exitCode = $process.ExitCode
    } finally {
        $process.Dispose()
    }
    if ($exitCode -ne 0) {
        throw 'A7MC core packer failed'
    }
    $stagedCore = Join-Path $stagingPath 'core.bin'
    $stagedManifest = Join-Path $stagingPath 'release_manifest.json'
    if (-not (Test-Path -LiteralPath $stagedCore -PathType Leaf) -or -not (Test-Path -LiteralPath $stagedManifest -PathType Leaf)) {
        throw 'A7MC core packer did not produce a complete release pair'
    }
    $manifest = Get-Content -Raw -LiteralPath $stagedManifest | ConvertFrom-Json
    if ($manifest.schema -cne 'a7mc-release/1' -or
        $manifest.script_id -cne $ScriptId -or
        $manifest.build_id -cne $BuildId -or
        $manifest.algorithm -cne 'aes-256-gcm' -or
        $manifest.ciphertext_size -ne (Get-Item -LiteralPath $stagedCore).Length) {
        throw 'staged A7MC release manifest identity is invalid'
    }
    $protected = [Security.Cryptography.ProtectedData]::Protect(
        $key,
        $entropy,
        [Security.Cryptography.DataProtectionScope]::CurrentUser
    )
    [IO.File]::WriteAllBytes($secretPath, $protected)
    [Array]::Clear($protected, 0, $protected.Length)

    Move-Item -LiteralPath $stagingPath -Destination $releasePath

    Write-Output "Immutable A7MC release bundle: $releasePath"
    Write-Output "DPAPI-protected release key: $secretPath"
} finally {
    if ($null -ne $lockStream) {
        $lockStream.Dispose()
        $lockStream = $null
        Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $key) {
        [Array]::Clear($key, 0, $key.Length)
    }
    [Array]::Clear($entropy, 0, $entropy.Length)
    $currentSid = $null
    if (Test-Path -LiteralPath $stagingPath) {
        $resolvedStaging = [IO.Path]::GetFullPath($stagingPath)
        $resolvedOutput = [IO.Path]::GetFullPath($output).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
        if (-not $resolvedStaging.StartsWith($resolvedOutput, [StringComparison]::OrdinalIgnoreCase) -or
            -not (Split-Path -Leaf $resolvedStaging).StartsWith(".staging-$BuildId-", [StringComparison]::Ordinal)) {
            throw 'A7MC staging cleanup escaped the encrypted core output root'
        }
        Remove-Item -LiteralPath $resolvedStaging -Recurse -Force
    }
}
