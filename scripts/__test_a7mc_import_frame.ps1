$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion -lt [Version]'7.4') {
    throw 'PowerShell 7.4 or newer is required for the A7I1 frame self-test'
}

$importerPath = Join-Path $PSScriptRoot '__import_a7mc_release.ps1'
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile(
    $importerPath,
    [ref]$tokens,
    [ref]$errors
)
if ($errors.Count -ne 0) {
    throw 'the A7MC release importer does not parse'
}

$wanted = @('write_u32be', 'invoke_with_frame')
$definitions = $ast.FindAll({
    param($node)

    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -in $wanted
}, $true)
foreach ($name in $wanted) {
    $matches = @($definitions | Where-Object { $_.Name -ceq $name })
    if ($matches.Count -ne 1) {
        throw "expected exactly one $name definition"
    }
    Invoke-Expression $matches[0].Extent.Text
}

$manifest = [byte[]](1, 2, 3)
$core = [byte[]](0xaa, 0xbb)
$dek = [byte[]](0..31)
$expected = [Convert]::FromHexString(
    '413749310000000301020300000002aabb000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f'
)
$pwsh = (Get-Command pwsh -CommandType Application -ErrorAction Stop).Source
$child = '$stream=[IO.MemoryStream]::new(); try { [Console]::OpenStandardInput().CopyTo($stream); [Convert]::ToBase64String($stream.ToArray()) } finally { $stream.Dispose() }'

try {
    $actualBase64 = invoke_with_frame -FilePath $pwsh -Arguments @(
        '-NoLogo',
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        $child
    ) -Manifest $manifest -Core $core -Dek $dek
    $actual = [Convert]::FromBase64String($actualBase64.Trim())
    if (-not [Security.Cryptography.CryptographicOperations]::FixedTimeEquals($actual, $expected)) {
        throw 'A7I1 frame bytes do not match the locked contract'
    }
    Write-Output 'A7I1 frame self-test passed'
} finally {
    if ($null -ne $actual) {
        [Array]::Clear($actual, 0, $actual.Length)
    }
    [Array]::Clear($manifest, 0, $manifest.Length)
    [Array]::Clear($core, 0, $core.Length)
    [Array]::Clear($dek, 0, $dek.Length)
    [Array]::Clear($expected, 0, $expected.Length)
}
