param(
    [Parameter(Mandatory = $false)]
    [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
    [string]$BuildId = $env:A7MC_BUILD_ID,

    [Parameter(Mandatory = $false)]
    [string]$ScriptId = $env:A7MC_SCRIPT_ID,

    [Parameter(Mandatory = $false)]
    [string]$CurrentServerSpkiB64 = $env:A7MC_SERVER_SPKI_CURRENT_B64,

    [Parameter(Mandatory = $false)]
    [string]$NextServerSpkiB64 = $env:A7MC_SERVER_SPKI_NEXT_B64,

    [Parameter(Mandatory = $false)]
    [string]$CertificateThumbprint = $env:A7MC_WINDOWS_SIGNING_THUMBPRINT,

    [ValidateSet('free', 'trusted_publisher')]
    [string]$AuthenticodePolicy = 'free',

    [switch]$ReadOnly,

    [Parameter(Mandatory = $false)]
    [switch]$SkipLiveOrigin
)

$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion -lt [Version]'7.4') {
    throw 'PowerShell 7.4 or newer is required for binary-safe A7MC tooling'
}
Add-Type -AssemblyName System.Security
Add-Type -AssemblyName System.Net.Http
$repo = Split-Path -Parent $PSScriptRoot
$releaseRoot = Join-Path $repo 'apps/desktop\assets\a7mc\releases'
if (-not $BuildId -and (Test-Path -LiteralPath $releaseRoot -PathType Container)) {
    $candidates = @(Get-ChildItem -LiteralPath $releaseRoot -Directory | Where-Object {
        (Test-Path -LiteralPath (Join-Path $_.FullName 'core.bin') -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'release_manifest.json') -PathType Leaf)
    })
    if ($candidates.Count -eq 1) {
        $BuildId = $candidates[0].Name
    }
}
$manifestPath = Join-Path $releaseRoot "$BuildId\release_manifest.json"
$corePath = Join-Path $releaseRoot "$BuildId\core.bin"
$backendReceiptPath = Join-Path $repo "artifacts\a7mc\$BuildId.backend_registration.json"
$packerManifest = Join-Path $repo 'tools\a7mc_pack\Cargo.toml'
$packerExe = Join-Path $repo 'tools\a7mc_pack\target\release\a7mc_pack.exe'
$toolchainText = Get-Content -Raw -LiteralPath (Join-Path $repo 'rust-toolchain.toml')
if ($toolchainText -notmatch '(?m)^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
    throw 'rust-toolchain.toml must pin an exact Rust version'
}
$toolchainBin = Join-Path $env:USERPROFILE ".rustup\toolchains\$($Matches[1])-x86_64-pc-windows-msvc\bin"
$cargo = Join-Path $toolchainBin 'cargo.exe'
$rustc = Join-Path $toolchainBin 'rustc.exe'
$rustdoc = Join-Path $toolchainBin 'rustdoc.exe'
$clientTarget = if ([string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) {
    Join-Path $repo 'apps/desktop\target'
} else {
    $env:CARGO_TARGET_DIR
}
$previousRustc = $env:RUSTC
$previousRustdoc = $env:RUSTDOC
$env:RUSTC = $rustc
$env:RUSTDOC = $rustdoc
$checks = [Collections.Generic.List[object]]::new()
$failed = $false

function add_check {

    param(
        [string]$Name,
        [bool]$Passed,
        [string]$Detail
    )

    $script:checks.Add([ordered]@{
        name = $Name
        passed = $Passed
        detail = $Detail
    })
    if (-not $Passed) {
        $script:failed = $true
    }

}

function decode_b64url {

    param([string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value) -or $Value -notmatch '^[A-Za-z0-9_-]+$') {
        throw 'value is not canonical unpadded base64url'
    }
    $padding = (4 - ($Value.Length % 4)) % 4
    $padded = $Value.Replace('-', '+').Replace('_', '/') + ('=' * $padding)
    $bytes = [Convert]::FromBase64String($padded)
    $canonical = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    if ($canonical -cne $Value) {
        [Array]::Clear($bytes, 0, $bytes.Length)
        throw 'value is not canonical unpadded base64url'
    }
    return $bytes

}

function get_publisher_check {

    param(
        [ValidateSet('free', 'trusted_publisher')]
        [string]$Policy,
        [string]$Thumbprint
    )

    if ($Policy -ceq 'free') {
        return [ordered]@{
            name = 'unsigned_release_policy'
            passed = [string]::IsNullOrWhiteSpace($Thumbprint)
            detail = 'intentional unsigned release; no Authenticode identity may be configured; artifact verification is separate'
        }
    }
    try {
        $normalized = $Thumbprint.Replace(' ', '').ToUpperInvariant()
        if ($normalized -cnotmatch '^[0-9A-F]{40}$') {
            throw 'thumbprint is invalid'
        }
        $certificate = Get-Item -LiteralPath "Cert:\CurrentUser\My\$normalized" -ErrorAction Stop
        $valid = $certificate.HasPrivateKey -and
            $certificate.NotAfter.ToUniversalTime() -gt [DateTime]::UtcNow.AddDays(1) -and
            ($certificate.EnhancedKeyUsageList.ObjectId -contains '1.3.6.1.5.5.7.3.3') -and
            $certificate.Subject -ne $certificate.Issuer
        return [ordered]@{
            name = 'code_signing'
            passed = $valid
            detail = 'trusted publisher mode requires a non-self-signed Windows code-signing identity'
        }
    } catch {
        return [ordered]@{
            name = 'code_signing'
            passed = $false
            detail = 'trusted Windows code-signing identity is missing or invalid'
        }
    }

}

try {
    $manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
    $core = [IO.File]::ReadAllBytes($corePath)
    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $hash = $sha256.ComputeHash($core)
    } finally {
        $sha256.Dispose()
    }
    $actualHash = [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    add_check 'encrypted_core' ($actualHash -ceq [string]$manifest.cipher_hash) 'bundled ciphertext hash matches the release manifest'
    add_check 'core_is_ciphertext' (-not ($core.Length -ge 4 -and $core[0] -eq 0 -and $core[1] -eq 97 -and $core[2] -eq 115 -and $core[3] -eq 109)) 'bundled core is not plaintext WebAssembly'
    $archiveValid = $manifest.schema -ceq 'a7mc-release/1' -and
        $manifest.script_id -ceq $ScriptId -and
        $manifest.build_id -ceq $BuildId -and
        $manifest.algorithm -ceq 'aes-256-gcm' -and
        $manifest.ciphertext_size -eq $core.Length -and
        (Split-Path -Leaf (Split-Path -Parent $manifestPath)) -ceq $BuildId -and
        -not (Get-ChildItem -LiteralPath (Split-Path -Parent $manifestPath) -File | Where-Object { $_.Name -match '\.(next|tmp)$' })
    add_check 'immutable_release' $archiveValid 'current encrypted core and manifest match the immutable BuildId archive'
    [Array]::Clear($hash, 0, $hash.Length)
    [Array]::Clear($core, 0, $core.Length)
} catch {
    add_check 'encrypted_core' $false 'encrypted core or release manifest is invalid'
}

$secretPath = if ($manifest -and $manifest.build_id) {
    Join-Path $env:LOCALAPPDATA "A7OMIC\release-secrets\$($manifest.build_id).dek.dpapi"
} else {
    ''
}
$protected = $null
$releaseKey = $null
$entropy = [Text.Encoding]::UTF8.GetBytes('lua-aegis/a7mc-release-dek/v1')
try {
    if ($ReadOnly) {
        add_check 'release_dek' $false 'read-only preflight did not open the DPAPI release DEK'
        add_check 'release_dek_core_binding' $false 'read-only preflight did not build or run the core verifier'
        throw 'native core verification was explicitly skipped'
    }
    if (-not $secretPath -or -not (Test-Path -LiteralPath $secretPath -PathType Leaf)) {
        throw 'release key is missing'
    }
    if (-not (Test-Path -LiteralPath $cargo -PathType Leaf) -or
        -not (Test-Path -LiteralPath $rustc -PathType Leaf) -or
        -not (Test-Path -LiteralPath $rustdoc -PathType Leaf)) {
        throw 'the exact pinned Rust x64 toolchain is missing or incomplete'
    }
    & $cargo build --quiet --locked --release --manifest-path $packerManifest --bin a7mc_pack
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $packerExe -PathType Leaf)) {
        throw 'A7MC release verifier build failed'
    }
    $protected = [IO.File]::ReadAllBytes($secretPath)
    $releaseKey = [Security.Cryptography.ProtectedData]::Unprotect(
        $protected,
        $entropy,
        [Security.Cryptography.DataProtectionScope]::CurrentUser
    )
    add_check 'release_dek' ($releaseKey.Length -eq 32) 'DPAPI-protected release DEK is readable only for the current Windows user'
    if ($releaseKey.Length -ne 32) {
        throw 'release key or verifier is invalid'
    }
    $verifyStart = [Diagnostics.ProcessStartInfo]::new()
    $verifyStart.FileName = $packerExe
    $verifyStart.UseShellExecute = $false
    $verifyStart.RedirectStandardInput = $true
    $verifyStart.RedirectStandardOutput = $true
    $verifyStart.RedirectStandardError = $true
    foreach ($argument in @(
        'verify',
        $corePath,
        $manifestPath
    )) {
        $verifyStart.ArgumentList.Add($argument)
    }
    $verifyProcess = [Diagnostics.Process]::Start($verifyStart)
    try {
        $verifyOutput = $verifyProcess.StandardOutput.ReadToEndAsync()
        $verifyError = $verifyProcess.StandardError.ReadToEndAsync()
        $verifyProcess.StandardInput.BaseStream.Write($releaseKey, 0, $releaseKey.Length)
        $verifyProcess.StandardInput.Close()
        if (-not $verifyProcess.WaitForExit(120000)) {
            $verifyProcess.Kill($true)
            $verifyProcess.WaitForExit()
            throw 'release bundle verification timed out'
        }
        [void]$verifyOutput.GetAwaiter().GetResult()
        [void]$verifyError.GetAwaiter().GetResult()
        $verifyExitCode = $verifyProcess.ExitCode
    } finally {
        $verifyProcess.Dispose()
    }
    add_check 'release_dek_core_binding' ($verifyExitCode -eq 0) 'DPAPI release DEK authenticates the exact core, hashes, manifest, and required WebAssembly ABI'
    if ($verifyExitCode -ne 0) {
        throw 'release DEK does not match the immutable core bundle'
    }
    $secretAcl = Get-Acl -LiteralPath (Split-Path -Parent $secretPath)
    $currentSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $aclRules = @($secretAcl.Access)
    $aclValid = $secretAcl.AreAccessRulesProtected -and $aclRules.Count -ge 1 -and
        @($aclRules | Where-Object {
            $_.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value -ne $currentSid -or
            $_.AccessControlType -ne [Security.AccessControl.AccessControlType]::Allow
        }).Count -eq 0
    add_check 'release_dek_acl' $aclValid 'release secret directory has protected current-user-only ACLs'
} catch {
    if (-not @($checks | Where-Object { $_.name -eq 'release_dek' }).Count) {
        add_check 'release_dek' $false 'DPAPI-protected release DEK is missing or invalid'
    }
    if (-not @($checks | Where-Object { $_.name -eq 'release_dek_core_binding' }).Count) {
        add_check 'release_dek_core_binding' $false 'release DEK could not authenticate the immutable core bundle'
    }
} finally {
    if ($null -ne $protected) {
        [Array]::Clear($protected, 0, $protected.Length)
    }
    if ($null -ne $releaseKey) {
        [Array]::Clear($releaseKey, 0, $releaseKey.Length)
    }
    [Array]::Clear($entropy, 0, $entropy.Length)
}

$fixtureScript = '11111111-1111-4111-8111-111111111111'
$scriptValid = $ScriptId -match '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -and $ScriptId -ne $fixtureScript
add_check 'dedicated_script' $scriptValid 'dedicated non-fixture A7MC script UUID is configured'
try {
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
    $backendReceiptShape = $backendReceiptFields.Count -eq $expectedBackendReceiptFields.Count -and
        @($expectedBackendReceiptFields | Where-Object { $_ -cnotin $backendReceiptFields }).Count -eq 0
    $backendStaged = $backendReceiptShape -and $scriptValid -and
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
    add_check 'backend_release_staged' $backendStaged 'fixed importer receipt binds the dedicated script and exact immutable release metadata'
} catch {
    add_check 'backend_release_staged' $false 'matching staged backend release receipt is missing or invalid'
}

$fixtureSpki = 'MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg'
$spki = $null
try {
    $spki = decode_b64url $CurrentServerSpkiB64
    $prefix = [byte[]](0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00)
    $prefixMatches = $spki.Length -eq 44
    for ($index = 0; $prefixMatches -and $index -lt $prefix.Length; $index++) {
        $prefixMatches = $spki[$index] -eq $prefix[$index]
    }
    $pinValid = $prefixMatches -and $CurrentServerSpkiB64 -cne $fixtureSpki
    add_check 'server_signing_pin' $pinValid 'current non-fixture Ed25519 SPKI pin is configured'
    [Array]::Clear($prefix, 0, $prefix.Length)
} catch {
    add_check 'server_signing_pin' $false 'current Ed25519 SPKI pin is missing or invalid'
} finally {
    if ($null -ne $spki) {
        [Array]::Clear($spki, 0, $spki.Length)
    }
}

$nextSpki = $null
try {
    $nextSpki = decode_b64url $NextServerSpkiB64
    $nextPrefix = [byte[]](0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00)
    $nextPrefixMatches = $nextSpki.Length -eq 44
    for ($index = 0; $nextPrefixMatches -and $index -lt $nextPrefix.Length; $index++) {
        $nextPrefixMatches = $nextSpki[$index] -eq $nextPrefix[$index]
    }
    $nextPinValid = $nextPrefixMatches -and
        $NextServerSpkiB64 -cne $fixtureSpki -and
        $NextServerSpkiB64 -cne $CurrentServerSpkiB64
    add_check 'next_server_signing_pin' $nextPinValid 'distinct non-fixture next Ed25519 SPKI pin is configured for emergency rotation'
    [Array]::Clear($nextPrefix, 0, $nextPrefix.Length)
} catch {
    add_check 'next_server_signing_pin' $false 'next Ed25519 SPKI pin is missing, invalid, or duplicates the current pin'
} finally {
    if ($null -ne $nextSpki) {
        [Array]::Clear($nextSpki, 0, $nextSpki.Length)
    }
}

$publisher = get_publisher_check -Policy $AuthenticodePolicy -Thumbprint $CertificateThumbprint
add_check $publisher.name $publisher.passed $publisher.detail

try {
    if ($ReadOnly) {
        throw 'read-only preflight skipped native TPM tests'
    }
    if (-not (Test-Path -LiteralPath $cargo -PathType Leaf) -or
        -not (Test-Path -LiteralPath $rustc -PathType Leaf) -or
        -not (Test-Path -LiteralPath $rustdoc -PathType Leaf)) {
        throw 'the exact pinned Rust x64 toolchain is missing or incomplete'
    }
    $providerOutput = & $cargo test --quiet --locked --manifest-path (Join-Path $repo 'crates\a7mc_client\Cargo.toml') --target-dir $clientTarget --lib device::tests::platform_provider_reports_hardware -- --ignored --exact 2>&1 | Out-String
    $providerExitCode = $LASTEXITCODE
    if ($providerExitCode -ne 0 -or $providerOutput -notmatch 'test result: ok\. 1 passed;') {
        throw 'platform provider test failed'
    }
    $deviceOutput = & $cargo test --quiet --locked --manifest-path (Join-Path $repo 'crates\a7mc_client\Cargo.toml') --target-dir $clientTarget --lib device::tests::persisted_device_keys_sign_and_derive -- --ignored --exact 2>&1 | Out-String
    $deviceExitCode = $LASTEXITCODE
    if ($deviceExitCode -ne 0 -or $deviceOutput -notmatch 'test result: ok\. 1 passed;') {
        throw 'device key test failed'
    }
    add_check 'tpm_device_keys' $true 'Microsoft Platform Crypto Provider keys are hardware-backed, persistent, and non-exportable'
} catch {
    $detail = if ($ReadOnly) { 'read-only preflight did not run native TPM tests' } else { 'hardware-backed CNG device key verification failed' }
    add_check 'tpm_device_keys' $false $detail
}

try {
    $git = Get-Command git.exe, git -ErrorAction Stop | Select-Object -First 1
    $status = & $git.Source -C $repo status --porcelain=v1 --untracked-files=all
    add_check 'clean_worktree' ($LASTEXITCODE -eq 0 -and @($status).Count -eq 0) 'release evidence must come from a clean Git worktree'
} catch {
    add_check 'clean_worktree' $false 'Git worktree state could not be verified'
}

if ($SkipLiveOrigin) {
    add_check 'live_origin' $false 'live origin check was explicitly skipped; production readiness is unproven'
} else {
    $handler = $null
    $client = $null
    $request = $null
    $response = $null
    try {
        [void][Net.Dns]::GetHostAddresses('ext.luaegis.net')
        $handler = [Net.Http.HttpClientHandler]::new()
        $handler.AllowAutoRedirect = $false
        $handler.UseProxy = $false
        $client = [Net.Http.HttpClient]::new($handler)
        $client.Timeout = [TimeSpan]::FromSeconds(10)
        $request = [Net.Http.HttpRequestMessage]::new([Net.Http.HttpMethod]::Get, 'https://ext.luaegis.net/api/v9/auth/init')
        $response = $client.SendAsync($request).GetAwaiter().GetResult()
        $statusCode = [int]$response.StatusCode
        $originValid = ($statusCode -eq 404 -or $statusCode -eq 405) -and
            $null -eq $response.Headers.Location -and
            -not $response.Headers.Contains('Access-Control-Allow-Origin') -and
            $response.Headers.Contains('Strict-Transport-Security')
        add_check 'live_origin' $originValid 'ext.luaegis.net resolves with trusted TLS, no redirect/CORS, HSTS, and a fail-closed wrong-method response'
    } catch {
        add_check 'live_origin' $false 'ext.luaegis.net DNS/TLS edge is unavailable or misconfigured'
    } finally {
        if ($null -ne $response) { $response.Dispose() }
        if ($null -ne $request) { $request.Dispose() }
        if ($null -ne $client) { $client.Dispose() }
        if ($null -ne $handler) { $handler.Dispose() }
    }
}

if ($null -eq $previousRustc) {
    Remove-Item Env:RUSTC -ErrorAction SilentlyContinue
} else {
    $env:RUSTC = $previousRustc
}
if ($null -eq $previousRustdoc) {
    Remove-Item Env:RUSTDOC -ErrorAction SilentlyContinue
} else {
    $env:RUSTDOC = $previousRustdoc
}

[ordered]@{
    ready = -not $failed
    authenticode_policy = $AuthenticodePolicy
    read_only = [bool]$ReadOnly
    build_id = if ($manifest) { [string]$manifest.build_id } else { $null }
    checks = $checks
} | ConvertTo-Json -Depth 5

if ($failed) {
    exit 1
}
