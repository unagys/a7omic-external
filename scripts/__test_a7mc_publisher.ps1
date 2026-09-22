$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function load_function {

    param([string]$Path, [string]$Name)

    $tokens = $null
    $errors = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile($Path, [ref]$tokens, [ref]$errors)
    if ($errors.Count -ne 0) {
        throw "PowerShell parse failed: $Path"
    }
    $definitions = @($ast.FindAll({
        param($node)

        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -ceq $Name
    }, $true))
    if ($definitions.Count -ne 1) {
        throw "expected exactly one $Name definition"
    }
    return [scriptblock]::Create($definitions[0].Extent.Text)

}

function expect_failure {

    param([scriptblock]$Action, [string]$Name)

    $rejected = $false
    try { & $Action | Out-Null } catch { $rejected = $true }
    if (-not $rejected) { throw "expected rejection: $Name" }
    $script:passed++

}

. (load_function (Join-Path $PSScriptRoot '__check_a7mc_production.ps1') 'get_publisher_check')
. (load_function (Join-Path $PSScriptRoot '__check_a7mc_update_payload.ps1') 'get_signature_record')
. (load_function (Join-Path $PSScriptRoot '__build_a7mc_update.ps1') 'assert_publisher_options')
$passed = 0
$certificate_reads = 0
$signature_state = [System.Management.Automation.SignatureStatus]::NotSigned
$signer = $null
$timestamp = $null
$thumbprint = 'A' * 40

assert_publisher_options -Policy free -Thumbprint '' -Timestamp ''
$passed++
expect_failure { assert_publisher_options -Policy free -Thumbprint $thumbprint } 'certificate in unsigned build'
expect_failure { assert_publisher_options -Policy free -Timestamp 'https://timestamp.example.test' } 'timestamp in unsigned build'
expect_failure { assert_publisher_options -Policy trusted_publisher -Thumbprint '' -Timestamp '' } 'missing trusted build identity'
expect_failure { assert_publisher_options -Policy trusted_publisher -Thumbprint $thumbprint -Timestamp 'http://timestamp.example.test' } 'insecure trusted timestamp'
assert_publisher_options -Policy trusted_publisher -Thumbprint $thumbprint -Timestamp 'https://timestamp.example.test'
$passed++

function get-item {

    param([string]$LiteralPath, [string]$ErrorAction)

    $script:certificate_reads++
    throw 'no certificate exists in this test'

}

function get-authenticodesignature {

    param([string]$LiteralPath)

    return [pscustomobject]@{
        Status = $script:signature_state
        SignerCertificate = $script:signer
        TimeStamperCertificate = $script:timestamp
    }

}

$policy = get_publisher_check -Policy free -Thumbprint ''
if (-not $policy.passed -or $policy.name -cne 'unsigned_release_policy' -or $certificate_reads -ne 0) {
    throw 'unsigned preflight must pass without claiming code signing or opening a certificate'
}
$passed++
if ((get_publisher_check -Policy free -Thumbprint $thumbprint).passed) {
    throw 'unsigned preflight accepted an Authenticode identity'
}
$passed++
if ((get_publisher_check -Policy trusted_publisher -Thumbprint '').passed) {
    throw 'trusted publisher preflight accepted a missing identity'
}
$passed++
if ((get_publisher_check -Policy trusted_publisher -Thumbprint $thumbprint).passed) {
    throw 'trusted publisher preflight accepted an unavailable certificate'
}
$passed++
expect_failure { get_publisher_check -Policy invalid } 'unknown publisher policy'

$file = [IO.FileInfo]::new((Join-Path $PSScriptRoot 'publisher-fixture.exe'))
if ((get_signature_record -File $file -Policy free) -cne '') {
    throw 'unsigned artifact must have no publisher SPKI record'
}
$passed++
foreach ($status in [Enum]::GetValues([System.Management.Automation.SignatureStatus])) {
    if ($status -eq [System.Management.Automation.SignatureStatus]::NotSigned) { continue }
    $signature_state = $status
    expect_failure { get_signature_record -File $file -Policy free } "unsigned artifact status $status"
}
$signature_state = [System.Management.Automation.SignatureStatus]::NotSigned
expect_failure { get_signature_record -File $file -Policy trusted_publisher -ExpectedThumbprint $thumbprint } 'unsigned artifact in trusted mode'
$signature_state = [System.Management.Automation.SignatureStatus]::Valid
expect_failure { get_signature_record -File $file -Policy trusted_publisher -ExpectedThumbprint $thumbprint } 'missing signer certificate'
$signer = [pscustomobject]@{ Thumbprint = 'B' * 40 }
expect_failure { get_signature_record -File $file -Policy trusted_publisher -ExpectedThumbprint $thumbprint } 'wrong signer certificate'
$signer = [pscustomobject]@{ Thumbprint = $thumbprint }
expect_failure { get_signature_record -File $file -Policy trusted_publisher -ExpectedThumbprint $thumbprint } 'missing trusted timestamp'

Write-Output "A7MC publisher policy tests passed: $passed"
