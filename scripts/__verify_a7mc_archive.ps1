param(
    [Parameter(Mandatory = $true)]
    [string]$ArchivePath,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9A-Fa-f ]+$')]
    [string]$CertificateThumbprint
)

$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion -lt [Version]'7.4') {
    throw 'PowerShell 7.4 or newer is required for A7MC archive verification'
}
Add-Type -AssemblyName System.Security
$archive = (Resolve-Path -LiteralPath $ArchivePath -ErrorAction Stop).Path
if (-not (Test-Path -LiteralPath $archive -PathType Container)) {
    throw 'A7MC archive path must be a directory'
}
$thumbprint = $CertificateThumbprint.Replace(' ', '').ToUpperInvariant()
if ($thumbprint -notmatch '^[0-9A-F]{40}$') {
    throw 'archive signer thumbprint is invalid'
}

function file_hash {

    param([string]$Path)

    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()

}

function decode_b64url {

    param([string]$Value)

    if ([string]::IsNullOrWhiteSpace($Value) -or $Value -notmatch '^[A-Za-z0-9_-]+$') {
        throw 'archive contains invalid base64url'
    }
    $padding = (4 - ($Value.Length % 4)) % 4
    $bytes = [Convert]::FromBase64String($Value.Replace('-', '+').Replace('_', '/') + ('=' * $padding))
    $canonical = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    if ($canonical -cne $Value) {
        [Array]::Clear($bytes, 0, $bytes.Length)
        throw 'archive contains noncanonical base64url'
    }
    return $bytes

}

function pin_kid {

    param([string]$SpkiB64)

    $bytes = decode_b64url $SpkiB64
    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $prefix = [byte[]](0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00)
        $prefixValid = $bytes.Length -eq 44
        for ($index = 0; $prefixValid -and $index -lt $prefix.Length; $index++) {
            $prefixValid = $bytes[$index] -eq $prefix[$index]
        }
        if (-not $prefixValid) {
            throw 'archive server pin is not an Ed25519 SPKI'
        }
        $digest = $sha256.ComputeHash($bytes)
        return [Convert]::ToBase64String($digest).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    } finally {
        $sha256.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
        if ($null -ne $digest) {
            [Array]::Clear($digest, 0, $digest.Length)
        }
        if ($null -ne $prefix) {
            [Array]::Clear($prefix, 0, $prefix.Length)
        }
    }

}

$evidencePath = Join-Path $archive 'a7mc_release_evidence.json'
$cmsPath = Join-Path $archive 'a7mc_release_evidence.p7s'
$timestampPath = Join-Path $archive 'a7mc_release_evidence.tsr'
foreach ($path in @($evidencePath, $cmsPath, $timestampPath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw 'archive provenance file is missing'
    }
}
$evidenceBytes = [IO.File]::ReadAllBytes($evidencePath)
$cmsBytes = [IO.File]::ReadAllBytes($cmsPath)
$timestampBytes = [IO.File]::ReadAllBytes($timestampPath)
try {
    $evidence = [Text.Encoding]::UTF8.GetString($evidenceBytes) | ConvertFrom-Json
    if ($evidence.version -ne 1 -or
        [string]$evidence.build_id -cne (Split-Path -Leaf $archive) -or
        [string]$evidence.git.tag -cne "a7mc/$($evidence.build_id)" -or
        [string]$evidence.git.tag_signer_fingerprint -notmatch '^(?:[0-9A-F]{40}|[0-9A-F]{64}|SHA256:[A-Za-z0-9+/]{43})$' -or
        -not $evidence.git.tag_verified -or
        -not $evidence.git.clean) {
        throw 'archive identity or Git provenance is invalid'
    }
    $fixtureScript = '11111111-1111-4111-8111-111111111111'
    $fixtureSpki = 'MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg'
    if ([string]$evidence.script_id -notmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -or
        [string]$evidence.script_id -ceq $fixtureScript -or
        [string]$evidence.current_server_spki_b64url -ceq $fixtureSpki -or
        [string]$evidence.next_server_spki_b64url -ceq $fixtureSpki) {
        throw 'archive contains a fixture or invalid production identity'
    }
    $expectedVerification = @(
        'frontend_tests',
        'frontend_typecheck',
        'frontend_build',
        'frontend_audit',
        'rust_fmt',
        'rust_tests',
        'rust_clippy',
        'rust_build',
        'rust_audit',
        'packer_tests',
        'packer_clippy',
        'packer_audit',
        'production_preflight'
    )
    $verificationNames = @($evidence.verification.PSObject.Properties.Name)
    if ($verificationNames.Count -ne $expectedVerification.Count -or
        @($expectedVerification | Where-Object { $_ -notin $verificationNames }).Count -ne 0 -or
        @($evidence.verification.PSObject.Properties | Where-Object { $_.Value -ne $true }).Count -ne 0) {
        throw 'archive production verification evidence is incomplete'
    }
    if ((pin_kid ([string]$evidence.current_server_spki_b64url)) -cne [string]$evidence.current_server_kid -or
        (pin_kid ([string]$evidence.next_server_spki_b64url)) -cne [string]$evidence.next_server_kid -or
        [string]$evidence.current_server_kid -ceq [string]$evidence.next_server_kid) {
        throw 'archive server pin provenance is invalid'
    }
    $expectedTools = @(
        'bun',
        'bun_sha256',
        'bun_signer_thumbprint',
        'rustc',
        'rustc_sha256',
        'cargo_sha256',
        'cargo_audit',
        'cargo_audit_sha256',
        'powershell',
        'windows'
    )
    $toolNames = @($evidence.tools.PSObject.Properties.Name)
    if ($toolNames.Count -ne $expectedTools.Count -or
        @($expectedTools | Where-Object { $_ -notin $toolNames }).Count -ne 0 -or
        [string]$evidence.tools.bun -notmatch '^\d+\.\d+\.\d+$' -or
        [string]$evidence.tools.rustc -notmatch '^rustc \d+\.\d+\.\d+ ' -or
        [string]$evidence.tools.cargo_audit -notmatch '^cargo-audit \d+\.\d+\.\d+$' -or
        [string]$evidence.tools.bun_signer_thumbprint -notmatch '^[0-9A-Fa-f]{40}$' -or
        @(@(
            $evidence.tools.bun_sha256,
            $evidence.tools.rustc_sha256,
            $evidence.tools.cargo_sha256,
            $evidence.tools.cargo_audit_sha256
        ) | Where-Object { [string]$_ -notmatch '^[0-9a-f]{64}$' }).Count -ne 0) {
        throw 'archive toolchain provenance is incomplete or invalid'
    }

    $content = [Security.Cryptography.Pkcs.ContentInfo]::new($evidenceBytes)
    $cms = [Security.Cryptography.Pkcs.SignedCms]::new($content, $true)
    $cms.Decode($cmsBytes)
    $cms.CheckSignature($true)
    if ($cms.SignerInfos.Count -ne 1 -or
        $null -eq $cms.SignerInfos[0].Certificate -or
        $cms.SignerInfos[0].Certificate.Thumbprint -cne $thumbprint -or
        $cms.SignerInfos[0].DigestAlgorithm.Value -cne '2.16.840.1.101.3.4.2.1') {
        throw 'archive provenance signer is invalid'
    }

    $timestampRequest = [Security.Cryptography.Pkcs.Rfc3161TimestampRequest]::CreateFromData(
        $cmsBytes,
        [Security.Cryptography.HashAlgorithmName]::SHA256,
        $null,
        $null,
        $true,
        $null
    )
    $bytesConsumed = 0
    $timestampToken = $timestampRequest.ProcessResponse($timestampBytes, [ref]$bytesConsumed)
    if ($bytesConsumed -ne $timestampBytes.Length) {
        throw 'archive provenance timestamp has trailing data'
    }
    $timestampCms = $timestampToken.AsSignedCms()
    $timestampCertificate = $null
    if (-not $timestampToken.VerifySignatureForData(
        $cmsBytes,
        [ref]$timestampCertificate,
        $timestampCms.Certificates
    )) {
        throw 'archive provenance timestamp signature is invalid'
    }
    $trustedTime = $timestampToken.TokenInfo.Timestamp.UtcDateTime
    $signerCertificate = $cms.SignerInfos[0].Certificate
    $evidenceCreated = [DateTime]::Parse(
        [string]$evidence.created_at_utc,
        [Globalization.CultureInfo]::InvariantCulture,
        [Globalization.DateTimeStyles]::RoundtripKind
    ).ToUniversalTime()
    if ($trustedTime -lt $evidenceCreated.AddMinutes(-5) -or
        $trustedTime -gt $evidenceCreated.AddMinutes(10) -or
        $trustedTime -gt [DateTime]::UtcNow.AddMinutes(5)) {
        throw 'archive provenance timestamp is outside the accepted evidence window'
    }
    if ($trustedTime -lt $signerCertificate.NotBefore.ToUniversalTime() -or
        $trustedTime -gt $signerCertificate.NotAfter.ToUniversalTime()) {
        throw 'archive provenance was timestamped outside the signer certificate lifetime'
    }
    $signerChain = [Security.Cryptography.X509Certificates.X509Chain]::new()
    try {
        $signerChain.ChainPolicy.RevocationMode = [Security.Cryptography.X509Certificates.X509RevocationMode]::Online
        $signerChain.ChainPolicy.RevocationFlag = [Security.Cryptography.X509Certificates.X509RevocationFlag]::EntireChain
        $signerChain.ChainPolicy.VerificationFlags = [Security.Cryptography.X509Certificates.X509VerificationFlags]::NoFlag
        $signerChain.ChainPolicy.VerificationTime = $trustedTime
        [void]$signerChain.ChainPolicy.ApplicationPolicy.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3'))
        $signerChain.ChainPolicy.ExtraStore.AddRange($cms.Certificates)
        if (-not $signerChain.Build($signerCertificate)) {
            throw 'archive provenance signer chain or revocation status is invalid at trusted time'
        }
    } finally {
        $signerChain.Dispose()
    }
    $timestampChain = [Security.Cryptography.X509Certificates.X509Chain]::new()
    try {
        $timestampChain.ChainPolicy.RevocationMode = [Security.Cryptography.X509Certificates.X509RevocationMode]::Online
        $timestampChain.ChainPolicy.RevocationFlag = [Security.Cryptography.X509Certificates.X509RevocationFlag]::EntireChain
        $timestampChain.ChainPolicy.VerificationFlags = [Security.Cryptography.X509Certificates.X509VerificationFlags]::NoFlag
        $timestampChain.ChainPolicy.VerificationTime = $trustedTime
        [void]$timestampChain.ChainPolicy.ApplicationPolicy.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.8'))
        $timestampChain.ChainPolicy.ExtraStore.AddRange($timestampCms.Certificates)
        if (-not $timestampChain.Build($timestampCertificate)) {
            throw 'archive provenance timestamp chain or revocation status is invalid'
        }
    } finally {
        $timestampChain.Dispose()
    }

    $fixedHashes = [ordered]@{
        'release_manifest.json' = [string]$evidence.core.manifest_sha256
        'core.bin' = [string]$evidence.core.archive_core_sha256
        'release_dek.dpapi' = [string]$evidence.core.dpapi_release_dek_sha256
        'backend_registration.json' = [string]$evidence.backend_registration_receipt_sha256
        'bun.lock' = [string]$evidence.locks.bun_lock_sha256
        'app_Cargo.lock' = [string]$evidence.locks.app_cargo_lock_sha256
        'packer_Cargo.lock' = [string]$evidence.locks.packer_cargo_lock_sha256
        'app_cargo_metadata.json' = [string]$evidence.dependency_inventory.app_cargo_metadata_sha256
        'packer_cargo_metadata.json' = [string]$evidence.dependency_inventory.packer_cargo_metadata_sha256
        'bun_dependency_tree.txt' = [string]$evidence.dependency_inventory.bun_tree_sha256
    }
    foreach ($entry in $fixedHashes.GetEnumerator()) {
        $path = Join-Path $archive $entry.Key
        if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or
            (file_hash $path) -cne $entry.Value) {
            throw "archive file hash mismatch: $($entry.Key)"
        }
    }
    $manifest = Get-Content -Raw -LiteralPath (Join-Path $archive 'release_manifest.json') | ConvertFrom-Json
    $coreBytes = [IO.File]::ReadAllBytes((Join-Path $archive 'core.bin'))
    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $coreDigest = $sha256.ComputeHash($coreBytes)
        $coreB64 = [Convert]::ToBase64String($coreDigest).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    } finally {
        $sha256.Dispose()
        [Array]::Clear($coreBytes, 0, $coreBytes.Length)
        if ($null -ne $coreDigest) {
            [Array]::Clear($coreDigest, 0, $coreDigest.Length)
        }
    }
    if ([string]$manifest.schema -cne 'a7mc-release/1' -or
        [string]$manifest.script_id -cne [string]$evidence.script_id -or
        [string]$manifest.build_id -cne [string]$evidence.build_id -or
        [string]$manifest.algorithm -cne 'aes-256-gcm' -or
        [long]$manifest.ciphertext_size -ne (Get-Item -LiteralPath (Join-Path $archive 'core.bin')).Length -or
        [string]$manifest.cipher_hash -cne $coreB64 -or
        [string]$manifest.cipher_hash -cne [string]$evidence.core.cipher_sha256_b64url -or
        [string]$manifest.plain_hash -cne [string]$evidence.core.plain_sha256_b64url) {
        throw 'archive core manifest and provenance do not match'
    }
    $backendReceipt = Get-Content -Raw -LiteralPath (Join-Path $archive 'backend_registration.json') | ConvertFrom-Json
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
    if (-not $backendReceiptShape -or
        $evidence.backend_registration -cne 'staged' -or
        [string]$backendReceipt.schema -cne 'a7mc-release-import/1' -or
        -not (@('allow', 'already_staged') -ccontains [string]$backendReceipt.status) -or
        [string]$backendReceipt.release_id -cne [string]$evidence.backend_release_id -or
        [string]$backendReceipt.script_id -cne [string]$evidence.script_id -or
        [string]$backendReceipt.build_id -cne [string]$evidence.build_id -or
        [string]$backendReceipt.cipher_hash -cne [string]$manifest.cipher_hash -or
        [string]$backendReceipt.plain_hash -cne [string]$manifest.plain_hash -or
        [string]$backendReceipt.request_id -notmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -or
        [string]$backendReceipt.kek_kid -notmatch '^[A-Za-z0-9_-]{43}$' -or
        [string]$backendReceipt.current_kid -notmatch '^[A-Za-z0-9_-]{43}$' -or
        [string]$backendReceipt.next_kid -notmatch '^[A-Za-z0-9_-]{43}$' -or
        [string]$backendReceipt.current_kid -ceq [string]$backendReceipt.next_kid) {
        throw 'archive backend registration receipt does not match the release'
    }

    $artifactNames = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($artifact in @($evidence.artifacts)) {
        $name = [string]$artifact.file
        if ([IO.Path]::GetFileName($name) -cne $name -or -not $name.EndsWith('.exe', [StringComparison]::OrdinalIgnoreCase) -or
            -not $artifactNames.Add($name)) {
            throw 'archive artifact name is invalid'
        }
        $path = Join-Path $archive $name
        if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or
            (file_hash $path) -cne [string]$artifact.sha256) {
            throw "archive artifact hash mismatch: $name"
        }
        $signature = Get-AuthenticodeSignature -LiteralPath $path
        if ($signature.Status -ne 'Valid' -or
            $signature.SignerCertificate.Thumbprint -cne $thumbprint -or
            $null -eq $signature.TimeStamperCertificate -or
            [string]$artifact.signer_thumbprint -cne $signature.SignerCertificate.Thumbprint -or
            [string]$artifact.timestamp_thumbprint -cne $signature.TimeStamperCertificate.Thumbprint) {
            throw "archive artifact signature or timestamp is invalid: $name"
        }
    }
    if ([string]$evidence.signer.thumbprint -cne $thumbprint -or
        [string]$evidence.signer.serial -cne $signerCertificate.SerialNumber -or
        [string]$evidence.signer.subject -cne $signerCertificate.Subject) {
        throw 'archive signer evidence does not match the CMS signer'
    }
    if ($artifactNames.Count -ne 2) {
        throw 'archive must contain exactly the signed app and installer'
    }
    $expectedFiles = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($name in @(
        'a7mc_release_evidence.json',
        'a7mc_release_evidence.p7s',
        'a7mc_release_evidence.tsr',
        'release_manifest.json',
        'core.bin',
        'release_dek.dpapi',
        'backend_registration.json',
        'bun.lock',
        'app_Cargo.lock',
        'packer_Cargo.lock',
        'app_cargo_metadata.json',
        'packer_cargo_metadata.json',
        'bun_dependency_tree.txt'
    )) {
        [void]$expectedFiles.Add($name)
    }
    foreach ($name in $artifactNames) {
        [void]$expectedFiles.Add($name)
    }
    $actualFiles = @(Get-ChildItem -LiteralPath $archive -File -Recurse)
    if ($actualFiles.Count -ne $expectedFiles.Count -or
        @($actualFiles | Where-Object {
            $_.DirectoryName -cne $archive -or -not $expectedFiles.Contains($_.Name)
        }).Count -ne 0) {
        throw 'archive contains missing, nested, or unexpected files'
    }
    Write-Output "Verified immutable A7MC archive: $archive"
} finally {
    [Array]::Clear($evidenceBytes, 0, $evidenceBytes.Length)
    [Array]::Clear($cmsBytes, 0, $cmsBytes.Length)
    [Array]::Clear($timestampBytes, 0, $timestampBytes.Length)
}
