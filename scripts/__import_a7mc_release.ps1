param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9._-]{1,96}$')]
    [string]$BuildId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')]
    [string]$ScriptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z0-9._-]{1,64}@[A-Za-z0-9.-]{1,253}$')]
    [string]$ImportTarget,

    [Parameter(Mandatory = $true)]
    [string]$KnownHostsPath
)

$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion -lt [Version]'7.4') {
    throw 'PowerShell 7.4 or newer is required for binary-safe A7MC tooling'
}
Add-Type -AssemblyName System.Security
$repo = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $repo "src-tauri\assets\a7mc\releases\$BuildId\release_manifest.json"
$corePath = Join-Path $repo "src-tauri\assets\a7mc\releases\$BuildId\core.bin"
$packerManifest = Join-Path $repo 'tools\a7mc_pack\Cargo.toml'
$packerExe = Join-Path $repo 'tools\a7mc_pack\target\release\a7mc_pack.exe'
$secretRoot = Join-Path $env:LOCALAPPDATA 'Fatomic\release-secrets'
$secretPath = Join-Path $secretRoot "$BuildId.dek.dpapi"
$receiptPath = Join-Path $repo "artifacts\a7mc\$BuildId.backend_registration.json"
$remoteImporter = '/opt/lua-aegis-ext/bin/a7mc-import-release'
$entropy = [Text.Encoding]::UTF8.GetBytes('lua-aegis/a7mc-release-dek/v1')
$protected = $null
$releaseKey = $null
$manifestBytes = $null
$coreBytes = $null
$toolchainText = Get-Content -Raw -LiteralPath (Join-Path $repo 'rust-toolchain.toml')
if ($toolchainText -notmatch '(?m)^channel\s*=\s*"(\d+\.\d+\.\d+)"\s*$') {
    throw 'rust-toolchain.toml must pin an exact Rust version'
}
$cargo = Join-Path $env:USERPROFILE ".rustup\toolchains\$($Matches[1])-x86_64-pc-windows-msvc\bin\cargo.exe"
$windowsRoot = [Environment]::GetFolderPath([Environment+SpecialFolder]::Windows)
$ssh = Join-Path $windowsRoot 'System32\OpenSSH\ssh.exe'
$knownHosts = (Resolve-Path -LiteralPath $KnownHostsPath -ErrorAction Stop).Path
if (-not (Test-Path -LiteralPath $knownHosts -PathType Leaf) -or
    (Get-Item -LiteralPath $knownHosts).Length -le 0 -or
    (Get-Item -LiteralPath $knownHosts).Length -gt 65536) {
    throw 'dedicated SSH known_hosts file is missing or invalid'
}
$sshKnownHosts = $knownHosts.Replace('\', '/')

function invoke_with_dek {

    param(
        [string]$FilePath,
        [string[]]$Arguments,
        [byte[]]$Dek,
        [int]$TimeoutSeconds = 120
    )

    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $FilePath
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) {
        $start.ArgumentList.Add($argument)
    }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $outputTask = $process.StandardOutput.ReadToEndAsync()
        $errorTask = $process.StandardError.ReadToEndAsync()
        $process.StandardInput.BaseStream.Write($Dek, 0, $Dek.Length)
        $process.StandardInput.Close()
        if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
            $process.Kill($true)
            $process.WaitForExit()
            throw 'release import child process timed out'
        }
        $output = $outputTask.GetAwaiter().GetResult()
        [void]$errorTask.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0) {
            throw 'release import child process failed'
        }
        return $output
    } finally {
        $process.Dispose()
    }

}

function write_u32be {

    param(
        [IO.Stream]$Stream,
        [uint32]$Value
    )

    $bytes = [byte[]]::new(4)
    try {
        $bytes[0] = [byte](($Value -shr 24) -band 0xff)
        $bytes[1] = [byte](($Value -shr 16) -band 0xff)
        $bytes[2] = [byte](($Value -shr 8) -band 0xff)
        $bytes[3] = [byte]($Value -band 0xff)
        $Stream.Write($bytes, 0, $bytes.Length)
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }

}

function invoke_with_frame {

    param(
        [string]$FilePath,
        [string[]]$Arguments,
        [byte[]]$Manifest,
        [byte[]]$Core,
        [byte[]]$Dek,
        [int]$TimeoutSeconds = 120
    )

    if ($Manifest.Length -lt 1 -or $Manifest.Length -gt 16384) {
        throw 'A7I1 manifest length is invalid'
    }
    if ($Core.Length -lt 1 -or $Core.Length -gt 1048576) {
        throw 'A7I1 encrypted core length is invalid'
    }
    if ($Dek.Length -ne 32) {
        throw 'A7I1 release key length is invalid'
    }

    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $FilePath
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) {
        $start.ArgumentList.Add($argument)
    }
    $magic = [Text.Encoding]::ASCII.GetBytes('A7I1')
    $process = [Diagnostics.Process]::Start($start)
    try {
        $outputTask = $process.StandardOutput.ReadToEndAsync()
        $errorTask = $process.StandardError.ReadToEndAsync()
        $stream = $process.StandardInput.BaseStream
        $stream.Write($magic, 0, $magic.Length)
        write_u32be -Stream $stream -Value $Manifest.Length
        $stream.Write($Manifest, 0, $Manifest.Length)
        write_u32be -Stream $stream -Value $Core.Length
        $stream.Write($Core, 0, $Core.Length)
        $stream.Write($Dek, 0, $Dek.Length)
        $process.StandardInput.Close()
        if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
            $process.Kill($true)
            $process.WaitForExit()
            throw 'release import child process timed out'
        }
        $output = $outputTask.GetAwaiter().GetResult()
        [void]$errorTask.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0) {
            throw 'release import child process failed'
        }
        return $output
    } finally {
        [Array]::Clear($magic, 0, $magic.Length)
        $process.Dispose()
    }

}

try {
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf) -or
        -not (Test-Path -LiteralPath $corePath -PathType Leaf) -or
        -not (Test-Path -LiteralPath $secretPath -PathType Leaf)) {
        throw 'immutable release bundle or DPAPI release key is missing'
    }
    if (-not (Test-Path -LiteralPath $cargo -PathType Leaf)) {
        throw 'the exact pinned Rust x64 toolchain is required for release import'
    }
    if (-not (Test-Path -LiteralPath $ssh -PathType Leaf)) {
        throw 'the fixed Windows System32 OpenSSH client is required for release import'
    }
    $sshSignature = Get-AuthenticodeSignature -LiteralPath $ssh
    if ($sshSignature.Status -ne [Management.Automation.SignatureStatus]::Valid -or
        $null -eq $sshSignature.SignerCertificate -or
        $null -eq $sshSignature.TimeStamperCertificate -or
        $sshSignature.SignerCertificate.Subject -notmatch '(?i)Microsoft') {
        throw 'the fixed Windows System32 OpenSSH client is not trusted and timestamped by Microsoft'
    }
    if (Test-Path -LiteralPath $receiptPath) {
        throw 'a backend registration receipt already exists for this BuildId'
    }
    $manifestBytes = [IO.File]::ReadAllBytes($manifestPath)
    $coreBytes = [IO.File]::ReadAllBytes($corePath)
    if ($manifestBytes.Length -lt 1 -or $manifestBytes.Length -gt 16384) {
        throw 'release manifest length is invalid'
    }
    if ($coreBytes.Length -lt 1 -or $coreBytes.Length -gt 1048576) {
        throw 'encrypted release core length is invalid'
    }
    $manifestText = [Text.UTF8Encoding]::new($false, $true).GetString($manifestBytes)
    $manifest = $manifestText | ConvertFrom-Json
    if ($manifest.schema -cne 'a7mc-release/1' -or
        $manifest.script_id -cne $ScriptId -or
        $manifest.build_id -cne $BuildId -or
        $manifest.algorithm -cne 'aes-256-gcm' -or
        $manifest.ciphertext_size -ne $coreBytes.Length) {
        throw 'release manifest identity is invalid'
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
    if ($releaseKey.Length -ne 32) {
        throw 'stored release key has an invalid length'
    }
    [void](invoke_with_dek -FilePath $packerExe -Dek $releaseKey -Arguments @(
        'verify',
        $corePath,
        $manifestPath
    ))
    $remoteOutput = invoke_with_frame -FilePath $ssh -Manifest $manifestBytes -Core $coreBytes -Dek $releaseKey -Arguments @(
        '-T',
        '-F',
        'NUL',
        '-o',
        'BatchMode=yes',
        '-o',
        'ClearAllForwardings=yes',
        '-o',
        'StrictHostKeyChecking=yes',
        '-o',
        "UserKnownHostsFile=$sshKnownHosts",
        '-o',
        'GlobalKnownHostsFile=NUL',
        '-o',
        'UpdateHostKeys=no',
        '-o',
        'VerifyHostKeyDNS=no',
        '-o',
        'LogLevel=ERROR',
        '-o',
        'PermitLocalCommand=no',
        '--',
        $ImportTarget,
        $remoteImporter,
        '--commit',
        '--frame-fd',
        '0'
    ) -TimeoutSeconds 60
    if ([Text.Encoding]::UTF8.GetByteCount($remoteOutput) -gt 16384) {
        throw 'backend release receipt is too large'
    }
    $receipt = $remoteOutput | ConvertFrom-Json
    $receiptFields = @($receipt.PSObject.Properties.Name)
    $expectedReceiptFields = @(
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
    $receiptShapeValid = $receiptFields.Count -eq $expectedReceiptFields.Count -and
        @($expectedReceiptFields | Where-Object { $_ -cnotin $receiptFields }).Count -eq 0
    $receiptValid = $receiptShapeValid -and
        $receipt.schema -ceq 'a7mc-release-import/1' -and
        (@('allow', 'already_staged') -ccontains ([string]$receipt.status)) -and
        [string]$receipt.script_id -ceq $ScriptId -and
        [string]$receipt.build_id -ceq $BuildId -and
        [string]$receipt.cipher_hash -ceq [string]$manifest.cipher_hash -and
        [string]$receipt.plain_hash -ceq [string]$manifest.plain_hash -and
        [string]$receipt.release_id -match '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -and
        [string]$receipt.request_id -match '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$' -and
        [string]$receipt.kek_kid -match '^[A-Za-z0-9_-]{43}$' -and
        [string]$receipt.current_kid -match '^[A-Za-z0-9_-]{43}$' -and
        [string]$receipt.next_kid -match '^[A-Za-z0-9_-]{43}$' -and
        [string]$receipt.current_kid -cne [string]$receipt.next_kid
    if (-not $receiptValid) {
        throw 'backend release receipt is invalid or does not match the local release'
    }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $receiptPath) | Out-Null
    $receiptBytes = [Text.Encoding]::UTF8.GetBytes(($receipt | ConvertTo-Json -Depth 5 -Compress))
    try {
        $receiptFile = [IO.File]::Open(
            $receiptPath,
            [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write,
            [IO.FileShare]::None
        )
        try {
            $receiptFile.Write($receiptBytes, 0, $receiptBytes.Length)
            $receiptFile.Flush($true)
        } finally {
            $receiptFile.Dispose()
        }
    } finally {
        [Array]::Clear($receiptBytes, 0, $receiptBytes.Length)
    }
    Write-Output "Backend A7MC release staged. Receipt: $receiptPath"
} finally {
    if ($null -ne $releaseKey) {
        [Array]::Clear($releaseKey, 0, $releaseKey.Length)
    }
    if ($null -ne $protected) {
        [Array]::Clear($protected, 0, $protected.Length)
    }
    if ($null -ne $manifestBytes) {
        [Array]::Clear($manifestBytes, 0, $manifestBytes.Length)
    }
    if ($null -ne $coreBytes) {
        [Array]::Clear($coreBytes, 0, $coreBytes.Length)
    }
    [Array]::Clear($entropy, 0, $entropy.Length)
}
