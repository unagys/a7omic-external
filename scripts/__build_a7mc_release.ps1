param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
    [string]$ScriptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
    [string]$BuildId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9_-]+$')]
    [string]$CurrentServerSpkiB64,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9A-Fa-f ]+$')]
    [string]$CertificateThumbprint,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^https://\S+$')]
    [string]$TimestampUrl,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9_-]+$')]
    [string]$NextServerSpkiB64,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^(?:[0-9A-Fa-f]{40}|[0-9A-Fa-f]{64}|SHA256:[A-Za-z0-9+/]{43})$')]
    [string]$ReleaseTagSignerFingerprint
)

$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion -lt [Version]'7.4') {
    throw 'PowerShell 7.4 or newer is required for binary-safe A7MC tooling'
}
Add-Type -AssemblyName System.Net.Http
$repo = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $repo "src-tauri\assets\a7mc\releases\$BuildId\release_manifest.json"
$corePath = Join-Path $repo "src-tauri\assets\a7mc\releases\$BuildId\core.bin"
$releaseKeyPath = Join-Path $env:LOCALAPPDATA "Fatomic\release-secrets\$BuildId.dek.dpapi"
$backendReceiptPath = Join-Path $repo "artifacts\a7mc\$BuildId.backend_registration.json"
$cargoManifest = Join-Path $repo 'src-tauri\Cargo.toml'
$packerManifest = Join-Path $repo 'tools\a7mc_pack\Cargo.toml'
$package = Get-Content -Raw -LiteralPath (Join-Path $repo 'package.json') | ConvertFrom-Json
if ([string]$package.packageManager -notmatch '^bun@(\d+\.\d+\.\d+)$') {
    throw 'package.json must pin an exact Bun version'
}
$expectedBun = $Matches[1]
$toolchainText = Get-Content -Raw -LiteralPath (Join-Path $repo 'rust-toolchain.toml')
if ($toolchainText -notmatch '(?m)^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
    throw 'rust-toolchain.toml must pin an exact Rust version'
}
$expectedRust = $Matches[1]
$expectedCargoAudit = '0.22.2'

function run_gate {

    param(
        [string]$Name,
        [string]$FilePath,
        [string[]]$Arguments
    )

    & $FilePath @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Name failed"
    }

}

function file_hash {

    param([string]$Path)

    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()

}

function decode_b64url {

    param([string]$Value)

    if ($Value -notmatch '^[A-Za-z0-9_-]+$') {
        throw 'server signing pin is not canonical base64url'
    }
    $padding = (4 - ($Value.Length % 4)) % 4
    $bytes = [Convert]::FromBase64String($Value.Replace('-', '+').Replace('_', '/') + ('=' * $padding))
    $canonical = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    if ($canonical -cne $Value) {
        [Array]::Clear($bytes, 0, $bytes.Length)
        throw 'server signing pin is not canonical base64url'
    }
    return $bytes

}

function pin_kid {

    param([string]$SpkiB64)

    $bytes = decode_b64url $SpkiB64
    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $digest = $sha256.ComputeHash($bytes)
        return [Convert]::ToBase64String($digest).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    } finally {
        $sha256.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
        if ($null -ne $digest) {
            [Array]::Clear($digest, 0, $digest.Length)
        }
    }

}

function assert_git_release_state {

    param(
        [string]$ExpectedCommit,
        [string]$ExpectedTag,
        [string]$ExpectedTagSignerFingerprint
    )

    $commit = (& $git.Source -C $repo rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0 -or $commit -notmatch '^[0-9a-f]{40}$') {
        throw 'release Git commit could not be resolved'
    }
    if ($ExpectedCommit -and $commit -cne $ExpectedCommit) {
        throw 'release Git commit changed during the build'
    }
    $status = & $git.Source -C $repo status --porcelain=v1 --untracked-files=all
    if ($LASTEXITCODE -ne 0 -or @($status).Count -ne 0) {
        throw 'production releases require a clean Git worktree'
    }
    $tags = @(& $git.Source -C $repo tag --points-at HEAD --list $ExpectedTag)
    if ($LASTEXITCODE -ne 0 -or $tags.Count -ne 1 -or $tags[0] -cne $ExpectedTag) {
        throw "production release commit must have the exact tag $ExpectedTag"
    }
    $tagVerification = @(& $git.Source -C $repo verify-tag --raw -- $ExpectedTag 2>&1)
    if ($LASTEXITCODE -ne 0) {
        throw 'production release tag signature could not be verified'
    }
    $tagVerificationText = $tagVerification -join [Environment]::NewLine
    $validSignatures = [regex]::Matches(
        $tagVerificationText,
        '(?m)^\[GNUPG:\] VALIDSIG ([0-9A-Fa-f]{40}|[0-9A-Fa-f]{64}) '
    )
    $sshSignature = [regex]::Match(
        $tagVerificationText,
        'Good "git" signature for .+ with [A-Za-z0-9-]+ key (SHA256:[A-Za-z0-9+/]{43})'
    )
    $observedSigner = if ($validSignatures.Count -eq 1) {
        $validSignatures[0].Groups[1].Value.ToUpperInvariant()
    } elseif ($sshSignature.Success) {
        $sshSignature.Groups[1].Value
    } else {
        ''
    }
    $expectedSigner = if ($ExpectedTagSignerFingerprint.StartsWith('SHA256:', [StringComparison]::Ordinal)) {
        $ExpectedTagSignerFingerprint
    } else {
        $ExpectedTagSignerFingerprint.ToUpperInvariant()
    }
    if ($observedSigner -cne $expectedSigner) {
        throw 'production release tag is not signed by the approved key'
    }
    return $commit

}

$buildLockPath = Join-Path $repo 'src-tauri\target\.a7mc-build.lock'
$buildLockStream = $null
$nodeModulesPath = Join-Path $repo 'node_modules'
$nodeModulesBackup = $null
$nodeModulesIsolationActive = $false
$hadNodeModules = $false
try {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $buildLockPath) | Out-Null
    try {
        $buildLockStream = [IO.File]::Open(
            $buildLockPath,
            [IO.FileMode]::OpenOrCreate,
            [IO.FileAccess]::ReadWrite,
            [IO.FileShare]::None
        )
    } catch {
        throw 'another A7MC release build is already running'
    }

if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf) -or -not (Test-Path -LiteralPath $corePath -PathType Leaf)) {
    throw 'immutable A7MC release bundle is missing'
}
if (-not (Test-Path -LiteralPath $releaseKeyPath -PathType Leaf)) {
    throw 'DPAPI-protected A7MC release key is missing'
}
if (-not (Test-Path -LiteralPath $backendReceiptPath -PathType Leaf)) {
    throw 'staged backend registration receipt is missing'
}
$manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
if ($manifest.schema -cne 'a7mc-release/1' -or
    $manifest.script_id -cne $ScriptId -or
    $manifest.build_id -cne $BuildId -or
    $manifest.algorithm -cne 'aes-256-gcm' -or
    $manifest.ciphertext_size -ne (Get-Item -LiteralPath $corePath).Length) {
    throw 'release identity does not match the encrypted core manifest'
}
$backendReceipt = Get-Content -Raw -LiteralPath $backendReceiptPath | ConvertFrom-Json
$backendReceiptFields = @($backendReceipt.PSObject.Properties.Name)
$expectedBackendReceiptFields = @(
    'schema',
    'status',
    'release_id',
    'request_id',
    'script_id',
    'build_id',
    'cipher_hash',
    'plain_hash',
    'kek_kid',
    'current_kid',
    'next_kid'
)
$backendReceiptValid = $backendReceiptFields.Count -eq $expectedBackendReceiptFields.Count -and
        @($expectedBackendReceiptFields | Where-Object { $_ -cnotin $backendReceiptFields }).Count -eq 0 -and
    [string]$backendReceipt.schema -ceq 'a7mc-release-import/1' -and
    (@('allow', 'already_staged') -ccontains ([string]$backendReceipt.status)) -and
    [string]$backendReceipt.script_id -ceq $ScriptId -and
    [string]$backendReceipt.build_id -ceq $BuildId -and
    [string]$backendReceipt.cipher_hash -ceq [string]$manifest.cipher_hash -and
    [string]$backendReceipt.plain_hash -ceq [string]$manifest.plain_hash -and
    [string]$backendReceipt.release_id -match '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -and
    [string]$backendReceipt.request_id -match '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -and
    [string]$backendReceipt.kek_kid -match '^[A-Za-z0-9_-]{43}$' -and
    [string]$backendReceipt.current_kid -match '^[A-Za-z0-9_-]{43}$' -and
    [string]$backendReceipt.next_kid -match '^[A-Za-z0-9_-]{43}$' -and
    [string]$backendReceipt.current_kid -cne [string]$backendReceipt.next_kid
if (-not $backendReceiptValid) {
    throw 'staged backend registration receipt does not match the release'
}
$git = Get-Command git.exe, git -ErrorAction Stop | Select-Object -First 1
$releaseTag = "a7mc/$BuildId"
$releaseCommit = assert_git_release_state -ExpectedCommit '' -ExpectedTag $releaseTag -ExpectedTagSignerFingerprint $ReleaseTagSignerFingerprint
$requiredTracked = @(
    'bun.lock',
    'package.json',
    'rust-toolchain.toml',
    'src-tauri/Cargo.lock',
    'src-tauri/build.rs',
    'src-tauri/a7mc-core/core.wat',
    "src-tauri/assets/a7mc/releases/$BuildId/core.bin",
    "src-tauri/assets/a7mc/releases/$BuildId/release_manifest.json",
    'scripts/__pack_a7mc_core.ps1',
    'scripts/__import_a7mc_release.ps1',
    'scripts/__build_a7mc_release.ps1',
    'scripts/__check_a7mc_production.ps1',
    'scripts/__verify_a7mc_archive.ps1',
    'tools/a7mc_pack/Cargo.lock',
    'tools/a7mc_pack/src/main.rs'
)
foreach ($path in $requiredTracked) {
    & $git.Source -C $repo ls-files --error-unmatch -- $path *> $null
    if ($LASTEXITCODE -ne 0) {
        throw "release input is not tracked by Git: $path"
    }
}
$thumbprint = $CertificateThumbprint.Replace(' ', '').ToUpperInvariant()
if ($thumbprint -notmatch '^[0-9A-F]{40}$') {
    throw 'Windows signing thumbprint must be 40 hexadecimal characters'
}
$certificate = Get-Item -LiteralPath "Cert:\CurrentUser\My\$thumbprint" -ErrorAction Stop
if (-not $certificate.HasPrivateKey) {
    throw 'Windows signing certificate has no accessible private key'
}
if ($certificate.NotAfter.ToUniversalTime() -le [DateTime]::UtcNow.AddDays(1)) {
    throw 'Windows signing certificate is expired or expires within one day'
}
if (-not ($certificate.EnhancedKeyUsageList.ObjectId -contains '1.3.6.1.5.5.7.3.3')) {
    throw 'Windows certificate is not valid for code signing'
}
if ($certificate.Subject -eq $certificate.Issuer) {
    throw 'self-signed Windows certificates are forbidden for A7MC releases'
}
$chain = [Security.Cryptography.X509Certificates.X509Chain]::new()
try {
    $chain.ChainPolicy.RevocationMode = [Security.Cryptography.X509Certificates.X509RevocationMode]::Online
    $chain.ChainPolicy.RevocationFlag = [Security.Cryptography.X509Certificates.X509RevocationFlag]::EntireChain
    $chain.ChainPolicy.VerificationFlags = [Security.Cryptography.X509Certificates.X509VerificationFlags]::NoFlag
    if (-not $chain.Build($certificate) -or $chain.ChainElements.Count -lt 2) {
        throw 'Windows code-signing certificate chain or revocation status is invalid'
    }
} finally {
    $chain.Dispose()
}
$timestamp = [Uri]$TimestampUrl
if (-not $timestamp.IsAbsoluteUri -or $timestamp.Scheme -ne 'https' -or $timestamp.UserInfo) {
    throw 'timestamp URL must be absolute HTTPS without user information'
}

$bunCommand = Get-Command bun.exe, bun.cmd, bun -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $bunCommand) {
    throw 'Bun is required to build the A7MC release'
}
$bun = if ([IO.Path]::GetExtension($bunCommand.Source) -ieq '.exe') {
    $bunCommand.Source
} else {
    Join-Path (Split-Path -Parent $bunCommand.Source) 'node_modules\bun\bin\bun.exe'
}
if (-not (Test-Path -LiteralPath $bun -PathType Leaf)) {
    throw 'the real Bun executable could not be resolved from the launcher'
}
$bunSignature = Get-AuthenticodeSignature -LiteralPath $bun
if ($bunSignature.Status -ne 'Valid' -or
    $null -eq $bunSignature.SignerCertificate -or
    $null -eq $bunSignature.TimeStamperCertificate) {
    throw 'the Bun executable is not Authenticode-signed and timestamped by a trusted publisher'
}
$bunVersion = (& $bun --version).Trim()
if ($LASTEXITCODE -ne 0 -or $bunVersion -cne $expectedBun) {
    throw "A7MC release requires Bun $expectedBun"
}
$rustToolchain = Join-Path $env:USERPROFILE ".rustup\toolchains\$expectedRust-x86_64-pc-windows-msvc\bin"
$cargo = Join-Path $rustToolchain 'cargo.exe'
$rustc = Join-Path $rustToolchain 'rustc.exe'
if (-not (Test-Path -LiteralPath $cargo -PathType Leaf) -or
    -not (Test-Path -LiteralPath $rustc -PathType Leaf)) {
    throw "the exact Rust $expectedRust x86_64-pc-windows-msvc toolchain is missing"
}
$rustVersion = (& $rustc --version).Trim()
if ($LASTEXITCODE -ne 0 -or $rustVersion -notmatch "^rustc $([regex]::Escape($expectedRust)) ") {
    throw "A7MC release requires rustc $expectedRust"
}
$cargoAudit = (Get-Command cargo-audit.exe -ErrorAction SilentlyContinue).Source
if (-not $cargoAudit -or -not (Test-Path -LiteralPath $cargoAudit -PathType Leaf)) {
    throw 'cargo-audit is required for an A7MC release'
}
$cargoAuditVersion = (& $cargoAudit --version).Trim()
if ($LASTEXITCODE -ne 0 -or $cargoAuditVersion -cne "cargo-audit $expectedCargoAudit") {
    throw "A7MC release requires cargo-audit $expectedCargoAudit"
}

$targetRoot = Join-Path $repo 'src-tauri\target'
$staleNodeBackups = @(Get-ChildItem -LiteralPath $targetRoot -Directory -Filter '.a7mc-node-modules-*' -ErrorAction SilentlyContinue)
if ($staleNodeBackups.Count -ne 0) {
    throw 'stale A7MC node_modules backup requires operator recovery before release'
}
$nodeModulesBackup = Join-Path $targetRoot ".a7mc-node-modules-$PID-$([Guid]::NewGuid().ToString('N'))"
$resolvedNodeModules = [IO.Path]::GetFullPath($nodeModulesPath)
$expectedNodeModules = [IO.Path]::GetFullPath((Join-Path $repo 'node_modules'))
$resolvedNodeBackup = [IO.Path]::GetFullPath($nodeModulesBackup)
$resolvedTargetRoot = [IO.Path]::GetFullPath($targetRoot).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
if ($resolvedNodeModules -cne $expectedNodeModules -or
    -not $resolvedNodeBackup.StartsWith($resolvedTargetRoot, [StringComparison]::OrdinalIgnoreCase) -or
    -not (Split-Path -Leaf $resolvedNodeBackup).StartsWith('.a7mc-node-modules-', [StringComparison]::Ordinal)) {
    throw 'A7MC dependency isolation path escaped its fixed roots'
}
$hadNodeModules = Test-Path -LiteralPath $nodeModulesPath -PathType Container
if (Test-Path -LiteralPath $nodeModulesPath -and -not $hadNodeModules) {
    throw 'node_modules must be a directory'
}
if ($hadNodeModules) {
    Move-Item -LiteralPath $nodeModulesPath -Destination $nodeModulesBackup
}
$nodeModulesIsolationActive = $true

run_gate 'clean frozen Bun install' $bun @(
    'install',
    '--frozen-lockfile',
    '--force',
    '--no-cache',
    '--ignore-scripts',
    '--backend',
    'copyfile'
)
if (-not (Test-Path -LiteralPath $nodeModulesPath -PathType Container)) {
    throw 'clean frozen Bun install did not create node_modules'
}
$distPath = Join-Path $repo 'dist'
if (Test-Path -LiteralPath $distPath) {
    $resolvedDist = [IO.Path]::GetFullPath($distPath)
    $expectedDist = [IO.Path]::GetFullPath((Join-Path $repo 'dist'))
    if ($resolvedDist -cne $expectedDist) {
        throw 'frontend output cleanup escaped the repository'
    }
    Remove-Item -LiteralPath $distPath -Recurse -Force
}
run_gate 'frontend tests' $bun @('run', 'test')
run_gate 'frontend typecheck' $bun @('run', 'typecheck')
run_gate 'frontend build' $bun @('run', 'build')
run_gate 'frontend dependency audit' $bun @('audit')
run_gate 'Rust formatting' $cargo @('fmt', '--manifest-path', $cargoManifest, '--all', '--', '--check')
run_gate 'Rust tests' $cargo @('test', '--locked', '--manifest-path', $cargoManifest, '--lib')
run_gate 'Rust lint' $cargo @('clippy', '--locked', '--manifest-path', $cargoManifest, '--lib', '--', '-D', 'warnings')
run_gate 'Rust build' $cargo @('build', '--locked', '--manifest-path', $cargoManifest, '--lib')
run_gate 'Rust dependency audit' $cargoAudit @('audit', '--file', (Join-Path $repo 'src-tauri\Cargo.lock'))
run_gate 'core packer tests' $cargo @('test', '--locked', '--manifest-path', $packerManifest)
run_gate 'core packer lint' $cargo @('clippy', '--locked', '--manifest-path', $packerManifest, '--', '-D', 'warnings')
run_gate 'core packer dependency audit' $cargoAudit @('audit', '--file', (Join-Path $repo 'tools\a7mc_pack\Cargo.lock'))

$powershell = (Get-Command pwsh.exe, pwsh -ErrorAction Stop | Select-Object -First 1).Source
run_gate 'A7MC production preflight' $powershell @(
    '-NoProfile',
    '-ExecutionPolicy',
    'Bypass',
    '-File',
    (Join-Path $repo 'scripts\__check_a7mc_production.ps1'),
    '-BuildId',
    $BuildId,
    '-ScriptId',
    $ScriptId,
    '-CurrentServerSpkiB64',
    $CurrentServerSpkiB64,
    '-NextServerSpkiB64',
    $NextServerSpkiB64,
    '-CertificateThumbprint',
    $thumbprint
)

[void](assert_git_release_state -ExpectedCommit $releaseCommit -ExpectedTag $releaseTag -ExpectedTagSignerFingerprint $ReleaseTagSignerFingerprint)

$configPath = Join-Path ([IO.Path]::GetTempPath()) "a7mc-tauri-$PID-$([Guid]::NewGuid().ToString('N')).json"
$releaseTarget = Join-Path $repo "src-tauri\target\a7mc-release-$BuildId-$([Guid]::NewGuid().ToString('N'))"
$override = @{
    bundle = @{
        active = $true
        resources = @(
            'assets/fastflags/*.json'
            "assets/a7mc/releases/$BuildId/core.bin"
        )
        targets = @('nsis')
        windows = @{
            certificateThumbprint = $thumbprint
            digestAlgorithm = 'sha256'
            timestampUrl = $TimestampUrl
        }
    }
}
[IO.File]::WriteAllText($configPath, ($override | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))

$env:A7MC_SCRIPT_ID = $ScriptId
$env:A7MC_BUILD_ID = $BuildId
$env:A7MC_CORE_CIPHER_SHA256_B64 = [string]$manifest.cipher_hash
$env:A7MC_SERVER_SPKI_CURRENT_B64 = $CurrentServerSpkiB64
$env:A7MC_WINDOWS_SIGNING_THUMBPRINT = $thumbprint
$env:A7MC_WINDOWS_TIMESTAMP_URL = $TimestampUrl
$env:A7MC_SERVER_SPKI_NEXT_B64 = $NextServerSpkiB64

try {
    $releaseRoot = Join-Path $releaseTarget 'release'
    $appOutput = Join-Path $releaseRoot 'fatomic.exe'
    $nsisRoot = Join-Path $releaseRoot 'bundle\nsis'
    $resolvedRepo = [IO.Path]::GetFullPath($repo).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    foreach ($path in @($appOutput, $nsisRoot)) {
        $resolvedPath = [IO.Path]::GetFullPath($path)
        if (-not $resolvedPath.StartsWith($resolvedRepo, [StringComparison]::OrdinalIgnoreCase)) {
            throw 'release output path escaped the repository'
        }
        if (Test-Path -LiteralPath $resolvedPath) {
            Remove-Item -LiteralPath $resolvedPath -Recurse -Force
        }
    }

    $artifactRoot = Join-Path $repo 'artifacts\a7mc'
    $archiveFinal = Join-Path $artifactRoot $BuildId
    $archiveRoot = Join-Path $artifactRoot ".staging-$BuildId-$([Guid]::NewGuid().ToString('N'))"
    if (Test-Path -LiteralPath $archiveFinal) {
        throw 'immutable A7MC artifact archive already exists for this BuildId'
    }

    $started = [DateTime]::UtcNow
    $previousOffline = $env:CARGO_NET_OFFLINE
    $previousTarget = $env:CARGO_TARGET_DIR
    $previousCargo = $env:CARGO
    $previousRustc = $env:RUSTC
    $env:CARGO_NET_OFFLINE = 'true'
    $env:CARGO_TARGET_DIR = $releaseTarget
    $env:CARGO = $cargo
    $env:RUSTC = $rustc
    try {
        run_gate 'signed A7MC Tauri build' $bun @('run', 'app:build', '--', '--config', $configPath, '--bundles', 'nsis')
    } finally {
        if ($null -eq $previousOffline) {
            Remove-Item Env:CARGO_NET_OFFLINE -ErrorAction SilentlyContinue
        } else {
            $env:CARGO_NET_OFFLINE = $previousOffline
        }
        if ($null -eq $previousTarget) {
            Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
        } else {
            $env:CARGO_TARGET_DIR = $previousTarget
        }
        if ($null -eq $previousCargo) {
            Remove-Item Env:CARGO -ErrorAction SilentlyContinue
        } else {
            $env:CARGO = $previousCargo
        }
        if ($null -eq $previousRustc) {
            Remove-Item Env:RUSTC -ErrorAction SilentlyContinue
        } else {
            $env:RUSTC = $previousRustc
        }
    }

    $appArtifact = Get-Item -LiteralPath $appOutput -ErrorAction Stop
    $installers = @(Get-ChildItem -LiteralPath $nsisRoot -File -Filter '*.exe' -ErrorAction Stop)
    if ($appArtifact.LastWriteTimeUtc -lt $started -or $installers.Count -ne 1 -or $installers[0].LastWriteTimeUtc -lt $started) {
        throw 'signed build did not produce exactly one fresh app and NSIS installer'
    }
    $artifacts = @($appArtifact, $installers[0])
    $evidence = foreach ($artifact in $artifacts) {
        $signature = Get-AuthenticodeSignature -LiteralPath $artifact.FullName
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $thumbprint) {
            throw "invalid Authenticode signature: $($artifact.FullName)"
        }
        if ($null -eq $signature.TimeStamperCertificate) {
            throw "missing Authenticode timestamp: $($artifact.FullName)"
        }
        [ordered]@{
            file = $artifact.Name
            sha256 = file_hash $artifact.FullName
            signer_thumbprint = $signature.SignerCertificate.Thumbprint
            timestamp_thumbprint = $signature.TimeStamperCertificate.Thumbprint
        }
    }

    New-Item -ItemType Directory -Path $archiveRoot | Out-Null
    foreach ($artifact in $artifacts) {
        $archivedArtifact = Join-Path $archiveRoot $artifact.Name
        Copy-Item -LiteralPath $artifact.FullName -Destination $archivedArtifact
        if ((file_hash $archivedArtifact) -cne (file_hash $artifact.FullName)) {
            throw "archived artifact hash mismatch: $($artifact.Name)"
        }
    }
    Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $archiveRoot 'release_manifest.json')
    Copy-Item -LiteralPath $corePath -Destination (Join-Path $archiveRoot 'core.bin')
    Copy-Item -LiteralPath $releaseKeyPath -Destination (Join-Path $archiveRoot 'release_dek.dpapi')
    Copy-Item -LiteralPath $backendReceiptPath -Destination (Join-Path $archiveRoot 'backend_registration.json')
    Copy-Item -LiteralPath (Join-Path $repo 'bun.lock') -Destination (Join-Path $archiveRoot 'bun.lock')
    Copy-Item -LiteralPath (Join-Path $repo 'src-tauri\Cargo.lock') -Destination (Join-Path $archiveRoot 'app_Cargo.lock')
    Copy-Item -LiteralPath (Join-Path $repo 'tools\a7mc_pack\Cargo.lock') -Destination (Join-Path $archiveRoot 'packer_Cargo.lock')
    $appMetadata = & $cargo metadata --locked --offline --format-version 1 --manifest-path $cargoManifest
    if ($LASTEXITCODE -ne 0) {
        throw 'application dependency inventory failed'
    }
    $packerMetadata = & $cargo metadata --locked --offline --format-version 1 --manifest-path $packerManifest
    if ($LASTEXITCODE -ne 0) {
        throw 'packer dependency inventory failed'
    }
    $bunTree = & $bun pm ls --all
    if ($LASTEXITCODE -ne 0) {
        throw 'frontend dependency inventory failed'
    }
    [IO.File]::WriteAllText((Join-Path $archiveRoot 'app_cargo_metadata.json'), ($appMetadata -join [Environment]::NewLine), [Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $archiveRoot 'packer_cargo_metadata.json'), ($packerMetadata -join [Environment]::NewLine), [Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $archiveRoot 'bun_dependency_tree.txt'), ($bunTree -join [Environment]::NewLine), [Text.UTF8Encoding]::new($false))

    [void](assert_git_release_state -ExpectedCommit $releaseCommit -ExpectedTag $releaseTag -ExpectedTagSignerFingerprint $ReleaseTagSignerFingerprint)
    $commit = $releaseCommit
    $branch = (& $git.Source -C $repo branch --show-current).Trim()
    $currentKid = pin_kid $CurrentServerSpkiB64
    $nextKid = pin_kid $NextServerSpkiB64
    $evidenceDocument = [ordered]@{
        version = 1
        build_id = $BuildId
        client_version = [string]$manifest.client_version
        min_client_version = [string]$manifest.min_client_version
        script_id = $ScriptId
        current_server_spki_b64url = $CurrentServerSpkiB64
        next_server_spki_b64url = $NextServerSpkiB64
        current_server_kid = $currentKid
        next_server_kid = $nextKid
        git = [ordered]@{
            commit = $commit
            branch = $branch
            tag = $releaseTag
            tag_signer_fingerprint = if ($ReleaseTagSignerFingerprint.StartsWith('SHA256:', [StringComparison]::Ordinal)) {
                $ReleaseTagSignerFingerprint
            } else {
                $ReleaseTagSignerFingerprint.ToUpperInvariant()
            }
            tag_verified = $true
            clean = $true
        }
        core = [ordered]@{
            cipher_sha256_b64url = [string]$manifest.cipher_hash
            plain_sha256_b64url = [string]$manifest.plain_hash
            manifest_sha256 = file_hash $manifestPath
            archive_core_sha256 = file_hash (Join-Path $archiveRoot 'core.bin')
            dpapi_release_dek_sha256 = file_hash (Join-Path $archiveRoot 'release_dek.dpapi')
            dpapi_scope = 'current-user'
        }
        locks = [ordered]@{
            bun_lock_sha256 = file_hash (Join-Path $archiveRoot 'bun.lock')
            app_cargo_lock_sha256 = file_hash (Join-Path $archiveRoot 'app_Cargo.lock')
            packer_cargo_lock_sha256 = file_hash (Join-Path $archiveRoot 'packer_Cargo.lock')
        }
        dependency_inventory = [ordered]@{
            app_cargo_metadata_sha256 = file_hash (Join-Path $archiveRoot 'app_cargo_metadata.json')
            packer_cargo_metadata_sha256 = file_hash (Join-Path $archiveRoot 'packer_cargo_metadata.json')
            bun_tree_sha256 = file_hash (Join-Path $archiveRoot 'bun_dependency_tree.txt')
        }
        verification = [ordered]@{
            frontend_tests = $true
            frontend_typecheck = $true
            frontend_build = $true
            frontend_audit = $true
            rust_fmt = $true
            rust_tests = $true
            rust_clippy = $true
            rust_build = $true
            rust_audit = $true
            packer_tests = $true
            packer_clippy = $true
            packer_audit = $true
            production_preflight = $true
        }
        tools = [ordered]@{
            bun = $bunVersion
            bun_sha256 = file_hash $bun
            bun_signer_thumbprint = $bunSignature.SignerCertificate.Thumbprint
            rustc = $rustVersion
            rustc_sha256 = file_hash $rustc
            cargo_sha256 = file_hash $cargo
            cargo_audit = $cargoAuditVersion
            cargo_audit_sha256 = file_hash $cargoAudit
            powershell = $PSVersionTable.PSVersion.ToString()
            windows = [Environment]::OSVersion.VersionString
        }
        signer = [ordered]@{
            thumbprint = $certificate.Thumbprint
            serial = $certificate.SerialNumber
            subject = $certificate.Subject
            not_before_utc = $certificate.NotBefore.ToUniversalTime().ToString('o')
            not_after_utc = $certificate.NotAfter.ToUniversalTime().ToString('o')
        }
        artifacts = @($evidence)
        backend_release_id = [string]$backendReceipt.release_id
        backend_registration = 'staged'
        backend_registration_receipt_sha256 = file_hash (Join-Path $archiveRoot 'backend_registration.json')
        provenance_timestamp_url = $TimestampUrl
        provenance_timestamped = $true
        created_at_utc = [DateTime]::UtcNow.ToString('o')
    }
    $evidencePath = Join-Path $archiveRoot 'a7mc_release_evidence.json'
    $evidenceJson = $evidenceDocument | ConvertTo-Json -Depth 8
    [IO.File]::WriteAllText(
        $evidencePath,
        $evidenceJson,
        [Text.UTF8Encoding]::new($false)
    )
    Add-Type -AssemblyName System.Security
    $evidenceBytes = [Text.Encoding]::UTF8.GetBytes($evidenceJson)
    try {
        $content = [Security.Cryptography.Pkcs.ContentInfo]::new($evidenceBytes)
        $cms = [Security.Cryptography.Pkcs.SignedCms]::new($content, $true)
        $cmsSigner = [Security.Cryptography.Pkcs.CmsSigner]::new($certificate)
        $cmsSigner.IncludeOption = [Security.Cryptography.X509Certificates.X509IncludeOption]::ExcludeRoot
        $cmsSigner.DigestAlgorithm = [Security.Cryptography.Oid]::new('2.16.840.1.101.3.4.2.1')
        $cms.ComputeSignature($cmsSigner)
        $cmsBytes = $cms.Encode()
        $cmsPath = Join-Path $archiveRoot 'a7mc_release_evidence.p7s'
        [IO.File]::WriteAllBytes($cmsPath, $cmsBytes)
        $verifiedCms = [Security.Cryptography.Pkcs.SignedCms]::new(
            [Security.Cryptography.Pkcs.ContentInfo]::new($evidenceBytes),
            $true
        )
        $verifiedCms.Decode([IO.File]::ReadAllBytes($cmsPath))
        $verifiedCms.CheckSignature($true)
        $timestampRequest = [Security.Cryptography.Pkcs.Rfc3161TimestampRequest]::CreateFromData(
            $cmsBytes,
            [Security.Cryptography.HashAlgorithmName]::SHA256,
            $null,
            $null,
            $true,
            $null
        )
        $timestampQuery = $timestampRequest.Encode()
        $timestampContent = [Net.Http.ByteArrayContent]::new($timestampQuery)
        $timestampContent.Headers.ContentType = [Net.Http.Headers.MediaTypeHeaderValue]::new('application/timestamp-query')
        $timestampClient = [Net.Http.HttpClient]::new()
        $timestampClient.Timeout = [TimeSpan]::FromSeconds(30)
        try {
            $timestampResponse = $timestampClient.PostAsync($TimestampUrl, $timestampContent).GetAwaiter().GetResult()
            try {
                $timestampResponse.EnsureSuccessStatusCode() | Out-Null
                $timestampBytes = $timestampResponse.Content.ReadAsByteArrayAsync().GetAwaiter().GetResult()
            } finally {
                $timestampResponse.Dispose()
            }
        } finally {
            $timestampClient.Dispose()
            $timestampContent.Dispose()
            [Array]::Clear($timestampQuery, 0, $timestampQuery.Length)
        }
        $timestampBytesConsumed = 0
        $timestampToken = $timestampRequest.ProcessResponse($timestampBytes, [ref]$timestampBytesConsumed)
        if ($timestampBytesConsumed -ne $timestampBytes.Length) {
            throw 'provenance timestamp response has trailing data'
        }
        $timestampCertificate = $null
        $timestampCms = $timestampToken.AsSignedCms()
        if (-not $timestampToken.VerifySignatureForData(
            $cmsBytes,
            [ref]$timestampCertificate,
            $timestampCms.Certificates
        )) {
            throw 'provenance timestamp signature is invalid'
        }
        $trustedTime = $timestampToken.TokenInfo.Timestamp.UtcDateTime
        if ($trustedTime -lt $certificate.NotBefore.ToUniversalTime() -or
            $trustedTime -gt $certificate.NotAfter.ToUniversalTime()) {
            throw 'provenance timestamp is outside the signer certificate lifetime'
        }
        [IO.File]::WriteAllBytes((Join-Path $archiveRoot 'a7mc_release_evidence.tsr'), $timestampBytes)
    } finally {
        [Array]::Clear($evidenceBytes, 0, $evidenceBytes.Length)
        if ($null -ne $cmsBytes) {
            [Array]::Clear($cmsBytes, 0, $cmsBytes.Length)
        }
        if ($null -ne $timestampBytes) {
            [Array]::Clear($timestampBytes, 0, $timestampBytes.Length)
        }
    }
    Move-Item -LiteralPath $archiveRoot -Destination $archiveFinal
    run_gate 'signed A7MC archive verification' $powershell @(
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-File',
        (Join-Path $repo 'scripts\__verify_a7mc_archive.ps1'),
        '-ArchivePath',
        $archiveFinal,
        '-CertificateThumbprint',
        $thumbprint
    )
    Write-Output "Immutable signed A7MC release archive: $archiveFinal"
} finally {
    foreach ($name in @(
        'A7MC_SCRIPT_ID',
        'A7MC_BUILD_ID',
        'A7MC_CORE_CIPHER_SHA256_B64',
        'A7MC_SERVER_SPKI_CURRENT_B64',
        'A7MC_SERVER_SPKI_NEXT_B64',
        'A7MC_WINDOWS_SIGNING_THUMBPRINT',
        'A7MC_WINDOWS_TIMESTAMP_URL'
    )) {
        Remove-Item "Env:$name" -ErrorAction SilentlyContinue
    }
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    $resolvedConfig = [IO.Path]::GetFullPath($configPath)
    if ($resolvedConfig.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -and (Test-Path -LiteralPath $resolvedConfig)) {
        Remove-Item -LiteralPath $resolvedConfig -Force
    }
    if ($null -ne $archiveRoot -and (Test-Path -LiteralPath $archiveRoot)) {
        $resolvedArchive = [IO.Path]::GetFullPath($archiveRoot)
        $resolvedArtifactRoot = [IO.Path]::GetFullPath((Join-Path $repo 'artifacts\a7mc')).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
        if ($resolvedArchive.StartsWith($resolvedArtifactRoot, [StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $resolvedArchive).StartsWith('.staging-', [StringComparison]::Ordinal)) {
            Remove-Item -LiteralPath $resolvedArchive -Recurse -Force
        }
    }
    if ($null -ne $releaseTarget -and (Test-Path -LiteralPath $releaseTarget)) {
        $resolvedReleaseTarget = [IO.Path]::GetFullPath($releaseTarget)
        $resolvedTargetRoot = [IO.Path]::GetFullPath((Join-Path $repo 'src-tauri\target')).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
        if (-not $resolvedReleaseTarget.StartsWith($resolvedTargetRoot, [StringComparison]::OrdinalIgnoreCase) -or
            -not (Split-Path -Leaf $resolvedReleaseTarget).StartsWith("a7mc-release-$BuildId-", [StringComparison]::Ordinal)) {
            throw 'A7MC release target cleanup escaped the Cargo target root'
        }
        Remove-Item -LiteralPath $resolvedReleaseTarget -Recurse -Force
    }
}
} finally {
    try {
        if ($nodeModulesIsolationActive) {
            $resolvedNodeModules = [IO.Path]::GetFullPath($nodeModulesPath)
            $expectedNodeModules = [IO.Path]::GetFullPath((Join-Path $repo 'node_modules'))
            if ($resolvedNodeModules -cne $expectedNodeModules) {
                throw 'A7MC dependency cleanup escaped the repository'
            }
            if (Test-Path -LiteralPath $nodeModulesPath) {
                Remove-Item -LiteralPath $nodeModulesPath -Recurse -Force
            }
            if ($hadNodeModules) {
                if (-not (Test-Path -LiteralPath $nodeModulesBackup -PathType Container)) {
                    throw 'original node_modules backup is missing'
                }
                Move-Item -LiteralPath $nodeModulesBackup -Destination $nodeModulesPath
            }
        }
    } finally {
        if ($null -ne $buildLockStream) {
            $buildLockStream.Dispose()
            $buildLockStream = $null
            Remove-Item -LiteralPath $buildLockPath -Force -ErrorAction SilentlyContinue
        }
    }
}
