param(
  [Parameter(Mandatory = $true)]
  [string]$PayloadRoot,

  [Parameter(Mandatory = $true)]
  [string]$ManifestPath,

  [Parameter(Mandatory = $true)]
  [string]$BrokerUrl,

  [Parameter(Mandatory = $true)]
  [string]$OidcAudience,

  [Parameter(Mandatory = $true)]
  [string]$R2UploadHost,

  [Parameter(Mandatory = $true)]
  [string]$ReleaseId,

  [Parameter(Mandatory = $true)]
  [string]$RuntimeAuthReleaseId,

  [Parameter(Mandatory = $true)]
  [string]$AppDeploymentReservationId,

  [AllowEmptyString()]
  [string]$BootstrapperReleaseId = '',

  [AllowEmptyString()]
  [string]$BootstrapperAuthReleaseId = '',

  [AllowEmptyString()]
  [string]$BootstrapDeploymentReservationId = '',

  [Parameter(Mandatory = $true)]
  [string]$RootCurrentSpkiB64,

  [AllowEmptyString()]
  [string]$RootNextSpkiB64 = '',

  [string]$OutputPath = $env:GITHUB_OUTPUT
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function assert_exact_properties {
  param(
    [Parameter(Mandatory = $true)]
    [object]$Object,

    [Parameter(Mandatory = $true)]
    [string[]]$Expected,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $actual = @($Object.PSObject.Properties.Name)
  $names  = [System.Collections.Generic.HashSet[string]]::new(
    [System.StringComparer]::Ordinal
  )

  foreach ($name in $actual) {
    [void]$names.Add([string]$name)
  }

  $missing = @($Expected | Where-Object { -not $names.Contains($_) })

  if ($actual.Count -ne $Expected.Count -or $missing.Count -ne 0) {
    throw "$Context has an unexpected schema"
  }
}

function write_output_value {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [Parameter(Mandatory = $true)]
    [string]$Name,

    [AllowEmptyString()]
    [string]$Value
  )

  if ($Name -cnotmatch '^[a-z_]+$' -or $Value.Contains("`r") -or $Value.Contains("`n")) {
    throw 'GitHub output value is invalid'
  }

  [System.IO.File]::AppendAllText(
    $Path,
    "$Name=$Value$([Environment]::NewLine)",
    [System.Text.UTF8Encoding]::new($false)
  )
}

function get_sha256_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  $stream = [System.IO.File]::Open(
    $Path,
    [System.IO.FileMode]::Open,
    [System.IO.FileAccess]::Read,
    [System.IO.FileShare]::Read
  )

  try {
    $hash = [System.Security.Cryptography.SHA256]::HashData($stream)

    try {
      return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    }
    finally {
      [System.Array]::Clear($hash, 0, $hash.Length)
    }
  }
  finally {
    $stream.Dispose()
  }
}

function get_sha256_hex {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path
  )

  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function get_bytes_sha256_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [byte[]]$Bytes
  )

  $hash = [System.Security.Cryptography.SHA256]::HashData($Bytes)

  try {
    return [Convert]::ToBase64String($hash).TrimEnd('=').Replace('+', '-').Replace('/', '_')
  }
  finally {
    [System.Array]::Clear($hash, 0, $hash.Length)
  }
}

function decode_b64url {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value,

    [Parameter(Mandatory = $true)]
    [string]$Context,

    [int]$MaxBytes = 65536
  )

  if ($Value -cnotmatch '^[A-Za-z0-9_-]+$') {
    throw "$Context is not canonical unpadded base64url"
  }

  $padding = switch ($Value.Length % 4) {
    0 { '' }
    2 { '==' }
    3 { '=' }
    default { throw "$Context has an invalid base64url length" }
  }

  try {
    $bytes = [Convert]::FromBase64String($Value.Replace('-', '+').Replace('_', '/') + $padding)
  }
  catch {
    throw "$Context is not valid base64url"
  }

  if ($bytes.Length -gt $MaxBytes) {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
    throw "$Context exceeds its size limit"
  }

  $canonical = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')

  if ($canonical -cne $Value) {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
    throw "$Context is not canonical base64url"
  }

  return ,$bytes
}

function assert_b64url_length {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value,

    [Parameter(Mandatory = $true)]
    [int]$Length,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $bytes = decode_b64url -Value $Value -Context $Context -MaxBytes $Length

  try {
    if ($bytes.Length -ne $Length) {
      throw "$Context has an invalid decoded length"
    }
  }
  finally {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
  }
}

function get_ed25519_spki_kid {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Value,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $spki = decode_b64url -Value $Value -Context $Context -MaxBytes 44

  try {
    if (
      $spki.Length -ne 44 -or
      [Convert]::ToHexString([byte[]]$spki[0..11]) -cne '302A300506032B6570032100'
    ) {
      throw "$Context is not an Ed25519 SPKI"
    }

    return get_bytes_sha256_b64url -Bytes $spki
  }
  finally {
    [System.Array]::Clear($spki, 0, $spki.Length)
  }
}

function read_limited_text {
  param(
    [Parameter(Mandatory = $true)]
    [System.Net.Http.HttpContent]$Content,

    [int]$Limit = 131072
  )

  if ($null -ne $Content.Headers.ContentLength -and [long]$Content.Headers.ContentLength -gt $Limit) {
    throw 'HTTP response exceeded the size limit'
  }

  $stream = $Content.ReadAsStream()
  $memory = [System.IO.MemoryStream]::new()
  $buffer = [byte[]]::new(4096)

  try {
    while (($read = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
      if ($memory.Length + $read -gt $Limit) {
        throw 'HTTP response exceeded the size limit'
      }

      $memory.Write($buffer, 0, $read)
    }

    return [System.Text.Encoding]::UTF8.GetString($memory.ToArray())
  }
  finally {
    [System.Array]::Clear($buffer, 0, $buffer.Length)
    $memory.Dispose()
    $stream.Dispose()
  }
}

function new_http_client {

  $handler = [System.Net.Http.HttpClientHandler]::new()
  $handler.AllowAutoRedirect      = $false
  $handler.UseCookies             = $false
  $handler.UseDefaultCredentials = $false
  $handler.UseProxy               = $false
  $handler.AutomaticDecompression = (
    [System.Net.DecompressionMethods]::GZip -bor
    [System.Net.DecompressionMethods]::Deflate
  )
  $client = [System.Net.Http.HttpClient]::new($handler, $true)
  $client.Timeout = [TimeSpan]::FromMinutes(10)
  [void]$client.DefaultRequestHeaders.UserAgent.ParseAdd('fatomic-a7mc-release/3')

  return $client
}

function get_oidc_token {
  param(
    [Parameter(Mandatory = $true)]
    [System.Net.Http.HttpClient]$Client,

    [Parameter(Mandatory = $true)]
    [string]$Audience
  )

  $request_url   = $env:ACTIONS_ID_TOKEN_REQUEST_URL
  $request_token = $env:ACTIONS_ID_TOKEN_REQUEST_TOKEN

  if ([string]::IsNullOrWhiteSpace($request_url) -or [string]::IsNullOrWhiteSpace($request_token)) {
    throw 'GitHub Actions OIDC is unavailable for this job'
  }

  $oidc_uri = $null

  if (-not [System.Uri]::TryCreate($request_url, [System.UriKind]::Absolute, [ref]$oidc_uri)) {
    throw 'GitHub Actions supplied an invalid OIDC request URL'
  }

  $oidc_host = $oidc_uri.DnsSafeHost

  if (
    $oidc_uri.Scheme -cne 'https' -or
    -not $oidc_uri.IsDefaultPort -or
    -not [string]::IsNullOrEmpty($oidc_uri.UserInfo) -or
    -not [string]::IsNullOrEmpty($oidc_uri.Fragment) -or
    -not (
      $oidc_host -ceq 'actions.githubusercontent.com' -or
      $oidc_host.EndsWith('.actions.githubusercontent.com', [System.StringComparison]::Ordinal)
    )
  ) {
    throw 'GitHub Actions OIDC request URL is outside the canonical HTTPS token host'
  }

  if ($Audience -cnotmatch '^[A-Za-z0-9:/._-]{3,256}$') {
    throw 'OIDC audience is invalid'
  }

  $separator = if ($request_url.Contains('?')) { '&' } else { '?' }
  $token_uri = [System.Uri]::new(
    $request_url + $separator + 'audience=' + [System.Uri]::EscapeDataString($Audience)
  )
  $request = [System.Net.Http.HttpRequestMessage]::new([System.Net.Http.HttpMethod]::Get, $token_uri)
  $request.Headers.Authorization = [System.Net.Http.Headers.AuthenticationHeaderValue]::new(
    'Bearer',
    $request_token
  )

  try {
    $response = $Client.Send($request)

    try {
      if (-not $response.IsSuccessStatusCode) {
        throw "GitHub OIDC request failed with HTTP $([int]$response.StatusCode)"
      }

      $body = read_limited_text -Content $response.Content -Limit 65536
      $data = $body | ConvertFrom-Json
      assert_exact_properties -Object $data -Expected @('value') -Context 'OIDC response'

      if ([string]::IsNullOrWhiteSpace([string]$data.value) -or [string]$data.value -notmatch '^eyJ') {
        throw 'GitHub OIDC response did not contain a JWT'
      }

      return [string]$data.value
    }
    finally {
      $response.Dispose()
    }
  }
  finally {
    $request.Dispose()
  }
}

function send_broker_json {
  param(
    [Parameter(Mandatory = $true)]
    [System.Net.Http.HttpClient]$Client,

    [Parameter(Mandatory = $true)]
    [System.Uri]$Uri,

    [Parameter(Mandatory = $true)]
    [object]$Body,

    [Parameter(Mandatory = $true)]
    [string]$Token,

    [Parameter(Mandatory = $true)]
    [string]$IdempotencyKey,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $json    = $Body | ConvertTo-Json -Depth 12 -Compress
  $bytes   = [System.Text.Encoding]::UTF8.GetBytes($json)
  $request = [System.Net.Http.HttpRequestMessage]::new([System.Net.Http.HttpMethod]::Post, $Uri)
  $content = [System.Net.Http.ByteArrayContent]::new($bytes)
  $content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::new('application/json')
  $request.Content = $content
  $request.Headers.Authorization = [System.Net.Http.Headers.AuthenticationHeaderValue]::new('Bearer', $Token)
  [void]$request.Headers.Accept.ParseAdd('application/json')
  [void]$request.Headers.TryAddWithoutValidation('Idempotency-Key', $IdempotencyKey)

  try {
    $response = $Client.Send($request)

    try {
      if (-not $response.IsSuccessStatusCode) {
        throw "$Context failed with HTTP $([int]$response.StatusCode)"
      }

      return (read_limited_text -Content $response.Content) | ConvertFrom-Json
    }
    finally {
      $response.Dispose()
    }
  }
  finally {
    [System.Array]::Clear($bytes, 0, $bytes.Length)
    $request.Dispose()
  }
}

function new_artifact_id {
  param(
    [Parameter(Mandatory = $true)]
    [string]$NamespaceId,

    [Parameter(Mandatory = $true)]
    [string]$Kind
  )

  $namespace = [Convert]::FromHexString($NamespaceId.Replace('-', ''))
  $name      = [System.Text.Encoding]::ASCII.GetBytes($Kind)
  $input     = [byte[]]::new($namespace.Length + $name.Length)

  try {
    [System.Buffer]::BlockCopy($namespace, 0, $input, 0, $namespace.Length)
    [System.Buffer]::BlockCopy($name, 0, $input, $namespace.Length, $name.Length)
    $digest = [System.Security.Cryptography.SHA1]::HashData($input)

    try {
      $uuid = [byte[]]$digest[0..15]
      $uuid[6] = ($uuid[6] -band 0x0f) -bor 0x50
      $uuid[8] = ($uuid[8] -band 0x3f) -bor 0x80
      $hex = [Convert]::ToHexString($uuid).ToLowerInvariant()

      return '{0}-{1}-{2}-{3}-{4}' -f (
        $hex.Substring(0, 8),
        $hex.Substring(8, 4),
        $hex.Substring(12, 4),
        $hex.Substring(16, 4),
        $hex.Substring(20, 12)
      )
    }
    finally {
      [System.Array]::Clear($digest, 0, $digest.Length)
    }
  }
  finally {
    foreach ($bytes in @($namespace, $name, $input)) {
      [System.Array]::Clear($bytes, 0, $bytes.Length)
    }
  }
}

function send_r2_file {
  param(
    [Parameter(Mandatory = $true)]
    [System.Net.Http.HttpClient]$Client,

    [Parameter(Mandatory = $true)]
    [System.Uri]$Uri,

    [Parameter(Mandatory = $true)]
    [System.IO.FileInfo]$File,

    [Parameter(Mandatory = $true)]
    [string]$ExpectedHashB64Url,

    [Parameter(Mandatory = $true)]
    [string]$ExpectedHashHex
  )

  if (
    $Uri.Scheme -cne 'https' -or
    -not [string]::IsNullOrEmpty($Uri.UserInfo) -or
    -not [string]::IsNullOrEmpty($Uri.Fragment) -or
    -not $Uri.IsDefaultPort -or
    $Uri.DnsSafeHost -cne $R2UploadHost
  ) {
    throw 'broker returned an upload URL outside the configured private R2 host'
  }

  $stream = [System.IO.File]::Open(
    $File.FullName,
    [System.IO.FileMode]::Open,
    [System.IO.FileAccess]::Read,
    [System.IO.FileShare]::Read
  )
  $digest  = $null
  $request = $null

  try {
    $digest = [System.Security.Cryptography.SHA256]::HashData($stream)
    $actual_b64 = [Convert]::ToBase64String($digest).TrimEnd('=').Replace('+', '-').Replace('/', '_')
    $actual_hex = [Convert]::ToHexString($digest).ToLowerInvariant()

    if (
      $stream.Length -ne $File.Length -or
      $actual_b64 -cne $ExpectedHashB64Url -or
      $actual_hex -cne $ExpectedHashHex
    ) {
      throw "payload changed before private R2 upload: $($File.Name)"
    }

    $stream.Position = 0
    $content = [System.Net.Http.StreamContent]::new($stream)
    $content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::new(
      'application/octet-stream'
    )
    $content.Headers.ContentLength = $stream.Length
    $request = [System.Net.Http.HttpRequestMessage]::new([System.Net.Http.HttpMethod]::Put, $Uri)
    $request.Content = $content
    [void]$request.Headers.TryAddWithoutValidation('x-amz-meta-sha256', $ExpectedHashHex)

    try {
      $response = $Client.Send($request)
    }
    catch {
      throw "private R2 upload transport failed for $($File.Name)"
    }

    try {
      if (-not $response.IsSuccessStatusCode) {
        throw "private R2 upload failed for $($File.Name) with HTTP $([int]$response.StatusCode)"
      }

      [void](read_limited_text -Content $response.Content -Limit 4096)
    }
    finally {
      $response.Dispose()
    }
  }
  finally {
    if ($null -ne $digest) {
      [System.Array]::Clear($digest, 0, $digest.Length)
    }

    if ($null -ne $request) {
      $request.Dispose()
    }
    else {
      $stream.Dispose()
    }
  }
}

function find_openssl {

  $command = Get-Command openssl.exe -ErrorAction SilentlyContinue | Select-Object -First 1

  if ($null -ne $command) {
    return $command.Source
  }

  $git = Get-Command git.exe -ErrorAction SilentlyContinue | Select-Object -First 1

  if ($null -eq $git) {
    throw 'Git for Windows is unavailable for Ed25519 verification'
  }

  $git_root = Split-Path -Parent (Split-Path -Parent $git.Source)

  foreach ($candidate in @(
    (Join-Path $git_root 'usr/bin/openssl.exe'),
    (Join-Path $git_root 'mingw64/bin/openssl.exe')
  )) {
    if (Test-Path -LiteralPath $candidate -PathType Leaf) {
      return $candidate
    }
  }

  throw 'OpenSSL with Ed25519 verification support is unavailable'
}

function assert_ed25519_signature {
  param(
    [Parameter(Mandatory = $true)]
    [string]$OpenSsl,

    [Parameter(Mandatory = $true)]
    [byte[]]$Spki,

    [Parameter(Mandatory = $true)]
    [byte[]]$Raw,

    [Parameter(Mandatory = $true)]
    [byte[]]$Signature,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  if ([string]::IsNullOrWhiteSpace($env:RUNNER_TEMP)) {
    throw 'RUNNER_TEMP is unavailable for public signature verification'
  }

  $runner_temp = [System.IO.Path]::GetFullPath($env:RUNNER_TEMP)
  $verify_root = Join-Path $runner_temp "a7mc-signature-$([Guid]::NewGuid().ToString('N'))"
  $key_path    = Join-Path $verify_root 'key.der'
  $raw_path    = Join-Path $verify_root 'raw.bin'
  $sig_path    = Join-Path $verify_root 'signature.bin'

  try {
    [void][System.IO.Directory]::CreateDirectory($verify_root)
    [System.IO.File]::WriteAllBytes($key_path, $Spki)
    [System.IO.File]::WriteAllBytes($raw_path, $Raw)
    [System.IO.File]::WriteAllBytes($sig_path, $Signature)
    & $OpenSsl pkeyutl -verify -pubin -keyform DER -inkey $key_path -rawin -in $raw_path -sigfile $sig_path *> $null

    if ($LASTEXITCODE -ne 0) {
      throw "$Context failed Ed25519 verification"
    }
  }
  finally {
    foreach ($path in @($key_path, $raw_path, $sig_path)) {
      if (Test-Path -LiteralPath $path -PathType Leaf) {
        [System.IO.File]::Delete($path)
      }
    }

    if (Test-Path -LiteralPath $verify_root -PathType Container) {
      [System.IO.Directory]::Delete($verify_root, $false)
    }
  }
}

function read_canonical_tuple {
  param(
    [Parameter(Mandatory = $true)]
    [byte[]]$Raw,

    [Parameter(Mandatory = $true)]
    [int]$Count,

    [Parameter(Mandatory = $true)]
    [string]$Context
  )

  $strict_utf8 = [System.Text.UTF8Encoding]::new($false, $true)

  try {
    $text = $strict_utf8.GetString($Raw)
  }
  catch {
    throw "$Context is not strict UTF-8"
  }

  try {
    $value = ConvertFrom-Json -InputObject $text -NoEnumerate
  }
  catch {
    throw "$Context is not valid JSON"
  }

  if ($value -isnot [System.Array] -or $value.Count -ne $Count) {
    throw "$Context must contain exactly $Count tuple fields"
  }

  $canonical = ConvertTo-Json -InputObject $value -Depth 20 -Compress

  if ($canonical -cne $text) {
    throw "$Context is not exact compact canonical JSON"
  }

  return ,$value
}

function assert_finalize {
  param(
    [Parameter(Mandatory = $true)]
    [object]$Finalized,

    [Parameter(Mandatory = $true)]
    [ValidateSet('app', 'bootstrapper')]
    [string]$Purpose,

    [Parameter(Mandatory = $true)]
    [string]$ExpectedReleaseId,

    [Parameter(Mandatory = $true)]
    [string]$ExpectedAuthReleaseId,

    [Parameter(Mandatory = $true)]
    [object]$Submission,

    [Parameter(Mandatory = $true)]
    [System.Collections.Generic.Dictionary[string, byte[]]]$RootKeys,

    [Parameter(Mandatory = $true)]
    [string]$OpenSsl,

    [Parameter(Mandatory = $true)]
    [string]$Repository
  )

  $uuid_pattern = '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'
  $response_schema = @{
    Object   = $Finalized
    Expected = @(
      'schema',
      'status',
      'purpose',
      'release_id',
      'auth_release_id_or_empty',
      'deployment_id',
      'deployment_seq_dec',
      'manifest_raw_b64',
      'manifest_sha256_b64',
      'manifest_kid',
      'manifest_sig_b64',
      'delegation_raw_b64',
      'delegation_root_kid',
      'delegation_root_sig_b64'
    )
    Context  = "Luaegis $Purpose finalize response"
  }
  assert_exact_properties @response_schema

  if (
    [string]$Finalized.schema -cne 'a7mc-update-finalize/1' -or
    [string]$Finalized.status -cne 'owner' -or
    [string]$Finalized.purpose -cne $Purpose -or
    [string]$Finalized.release_id -cne $ExpectedReleaseId -or
    [string]$Finalized.auth_release_id_or_empty -cne $ExpectedAuthReleaseId -or
    [string]$Finalized.deployment_id -cnotmatch $uuid_pattern -or
    [string]$Finalized.deployment_seq_dec -cnotmatch '^[1-9][0-9]{0,19}$'
  ) {
    throw "Luaegis $Purpose finalize identity is invalid"
  }

  assert_b64url_length -Value ([string]$Finalized.manifest_sha256_b64) -Length 32 -Context "$Purpose manifest hash"
  assert_b64url_length -Value ([string]$Finalized.manifest_kid) -Length 32 -Context "$Purpose manifest kid"
  assert_b64url_length -Value ([string]$Finalized.manifest_sig_b64) -Length 64 -Context "$Purpose manifest signature"
  assert_b64url_length -Value ([string]$Finalized.delegation_root_kid) -Length 32 -Context "$Purpose root kid"
  assert_b64url_length -Value ([string]$Finalized.delegation_root_sig_b64) -Length 64 -Context "$Purpose root signature"

  if (-not $RootKeys.ContainsKey([string]$Finalized.delegation_root_kid)) {
    throw "$Purpose delegation is not bound to a configured offline root"
  }

  $manifest_raw_params = @{
    Value    = [string]$Finalized.manifest_raw_b64
    Context  = "$Purpose manifest raw bytes"
    MaxBytes = 65536
  }
  $delegation_raw_params = @{
    Value    = [string]$Finalized.delegation_raw_b64
    Context  = "$Purpose delegation raw bytes"
    MaxBytes = 4096
  }
  $manifest_sig_params = @{
    Value    = [string]$Finalized.manifest_sig_b64
    Context  = "$Purpose manifest signature"
    MaxBytes = 64
  }
  $root_sig_params = @{
    Value    = [string]$Finalized.delegation_root_sig_b64
    Context  = "$Purpose root signature"
    MaxBytes = 64
  }
  $manifest_raw  = decode_b64url @manifest_raw_params
  $delegation_raw = decode_b64url @delegation_raw_params
  $manifest_sig  = decode_b64url @manifest_sig_params
  $root_sig      = decode_b64url @root_sig_params

  try {
    if ((get_bytes_sha256_b64url -Bytes $manifest_raw) -cne [string]$Finalized.manifest_sha256_b64) {
      throw "$Purpose signed manifest hash does not match its raw bytes"
    }

    $root_signature_params = @{
      OpenSsl   = $OpenSsl
      Spki      = $RootKeys[[string]$Finalized.delegation_root_kid]
      Raw       = $delegation_raw
      Signature = $root_sig
      Context   = "$Purpose offline-root delegation"
    }
    assert_ed25519_signature @root_signature_params

    $delegation = read_canonical_tuple -Raw $delegation_raw -Count 14 -Context "$Purpose delegation"
    $delegated_purpose = if ($Purpose -ceq 'app') { 'update_manifest' } else { 'bootstrapper_manifest' }

    if (
      [long]$delegation[0] -ne 1 -or
      [string]$delegation[1] -cne 'a7mc-update-delegation/1' -or
      [string]$delegation[2] -cne [string]$Finalized.manifest_kid -or
      [string]$delegation[4] -cne $Repository -or
      [string]$delegation[5] -cne '.github/workflows/a7mc_update_release.yml' -or
      [string]$delegation[6] -cne 'refs/heads/main' -or
      [string]$delegation[7] -cne 'stable' -or
      [string]$delegation[8] -cne $delegated_purpose
    ) {
      throw "$Purpose delegated certificate identity tuple is invalid"
    }

    foreach ($position in 9..13) {
      if ([string]$delegation[$position] -cnotmatch '^(0|[1-9][0-9]{0,19})$') {
        throw "$Purpose delegated certificate has a non-canonical decimal"
      }
    }

    $deployment_seq = [uint64]$Finalized.deployment_seq_dec
    $min_seq        = [uint64]$delegation[9]
    $max_seq        = [uint64]$delegation[10]
    $issued_at      = [uint64]$delegation[11]
    $not_before     = [uint64]$delegation[12]
    $expires_at     = [uint64]$delegation[13]
    $now            = [uint64][DateTimeOffset]::UtcNow.ToUnixTimeSeconds()

    if (
      $deployment_seq -lt $min_seq -or
      $deployment_seq -gt $max_seq -or
      $issued_at -gt $not_before -or
      $expires_at -le $not_before -or
      $expires_at - $not_before -gt 7776000 -or
      $now -lt $not_before -or
      $now -gt $expires_at
    ) {
      throw "$Purpose delegated certificate is outside its authorized sequence or 90-day time window"
    }

    $leaf_spki_params = @{
      Value    = [string]$delegation[3]
      Context  = "$Purpose delegated Ed25519 SPKI"
      MaxBytes = 44
    }
    $leaf_spki = decode_b64url @leaf_spki_params

    try {
      if (
        $leaf_spki.Length -ne 44 -or
        [Convert]::ToHexString([byte[]]$leaf_spki[0..11]) -cne '302A300506032B6570032100' -or
        (get_bytes_sha256_b64url -Bytes $leaf_spki) -cne [string]$Finalized.manifest_kid
      ) {
        throw "$Purpose delegated leaf key or kid is invalid"
      }

      $manifest_signature_params = @{
        OpenSsl   = $OpenSsl
        Spki      = $leaf_spki
        Raw       = $manifest_raw
        Signature = $manifest_sig
        Context   = "$Purpose immutable manifest"
      }
      assert_ed25519_signature @manifest_signature_params
    }
    finally {
      [System.Array]::Clear($leaf_spki, 0, $leaf_spki.Length)
    }

    if ($Purpose -ceq 'app') {
      $manifest = read_canonical_tuple -Raw $manifest_raw -Count 17 -Context 'app update manifest v2'

      if (
        [long]$manifest[0] -ne 1 -or
        [string]$manifest[1] -cne 'a7mc-update-manifest/2' -or
        [string]$manifest[2] -cne $ExpectedReleaseId -or
        [string]$manifest[3] -cne 'stable' -or
        [string]$manifest[4] -cne 'windows' -or
        [string]$manifest[5] -cne 'x86_64' -or
        [string]$manifest[6] -cne [string]$Submission.version -or
        [string]$manifest[7] -cne [string]$Submission.version_label -or
        [string]$manifest[8] -cne [string]$Submission.app_build_id -or
        [string]$manifest[9] -cne [string]$Submission.core_build_id -or
        [string]$manifest[10] -cne [string]$Submission.source.sha -or
        [string]$manifest[11] -cne $ExpectedAuthReleaseId -or
        [string]$manifest[12] -cne [string]$Submission.runtime_auth_build_id -or
        [string]$manifest[13] -cne [string]$Submission.min_bootstrap_version -or
        [string]$manifest[14] -cne [string]$Submission.authenticode_policy -or
        [string]$manifest[15] -cnotmatch '^(0|[1-9][0-9]{0,19})$'
      ) {
        throw 'signed app update manifest identity tuple is invalid'
      }

      $created_at = [uint64]$manifest[15]

      if ($created_at -lt $not_before -or $created_at -gt $expires_at -or $created_at -gt $now + 300) {
        throw 'signed app update manifest creation time is invalid'
      }

      $artifacts = @($manifest[16])

      if ($artifacts.Count -ne 2) {
        throw 'signed app update manifest must contain exactly two artifacts'
      }

      $expected_artifacts = @(
        [ordered]@{ kind = 'app_exe'; record = $Submission.files_by_name['Fatomic.exe'] },
        [ordered]@{ kind = 'app_core'; record = $Submission.files_by_name['core.bin'] }
      )

      for ($index = 0; $index -lt 2; $index++) {
        $artifact = @($artifacts[$index])
        $expected = $expected_artifacts[$index]

        if (
          $artifact.Count -ne 5 -or
          [string]$artifact[0] -cne (new_artifact_id -NamespaceId $ExpectedReleaseId -Kind $expected.kind) -or
          [string]$artifact[1] -cne $expected.kind -or
          [string]$artifact[2] -cne ([long]$expected.record.size).ToString([Globalization.CultureInfo]::InvariantCulture) -or
          [string]$artifact[3] -cne [string]$expected.record.sha256_b64url -or
          [string]$artifact[4] -cne [string]$expected.record.signer_spki_sha256_b64url
        ) {
          throw "signed app artifact tuple is invalid for $($expected.kind)"
        }
      }
    }
    else {
      $manifest = read_canonical_tuple -Raw $manifest_raw -Count 14 -Context 'bootstrapper update manifest v1'
      $record   = $Submission.files_by_name['A7omicBootstrapper.exe']

      if (
        [long]$manifest[0] -ne 1 -or
        [string]$manifest[1] -cne 'a7mc-bootstrapper-manifest/1' -or
        [string]$manifest[2] -cne $ExpectedReleaseId -or
        [string]$manifest[3] -cne 'stable' -or
        [string]$manifest[4] -cne 'windows' -or
        [string]$manifest[5] -cne 'x86_64' -or
        [string]$manifest[6] -cne [string]$Submission.bootstrapper_version -or
        [string]$manifest[7] -cne [string]$Submission.version_label -or
        [string]$manifest[8] -cne [string]$Submission.bootstrapper_build_id -or
        [string]$manifest[9] -cne [string]$Submission.source.sha -or
        [string]$manifest[10] -cne [string]$Submission.min_bootstrap_version -or
        [string]$manifest[11] -cne [string]$Submission.authenticode_policy -or
        [string]$manifest[12] -cnotmatch '^(0|[1-9][0-9]{0,19})$'
      ) {
        throw 'signed bootstrapper manifest identity tuple is invalid'
      }

      $created_at = [uint64]$manifest[12]

      if ($created_at -lt $not_before -or $created_at -gt $expires_at -or $created_at -gt $now + 300) {
        throw 'signed bootstrapper manifest creation time is invalid'
      }

      $artifact = @($manifest[13])

      if (
        $artifact.Count -ne 5 -or
        [string]$artifact[0] -cne (new_artifact_id -NamespaceId $ExpectedReleaseId -Kind 'bootstrapper_exe') -or
        [string]$artifact[1] -cne 'bootstrapper_exe' -or
        [string]$artifact[2] -cne ([long]$record.size).ToString([Globalization.CultureInfo]::InvariantCulture) -or
        [string]$artifact[3] -cne [string]$record.sha256_b64url -or
        [string]$artifact[4] -cne [string]$record.signer_spki_sha256_b64url
      ) {
        throw 'signed bootstrapper artifact tuple is invalid'
      }
    }

    return [pscustomobject]@{
      deployment_id       = [string]$Finalized.deployment_id
      deployment_seq_dec  = [string]$Finalized.deployment_seq_dec
      manifest_kid        = [string]$Finalized.manifest_kid
      delegation_root_kid = [string]$Finalized.delegation_root_kid
    }
  }
  finally {
    foreach ($bytes in @($manifest_raw, $delegation_raw, $manifest_sig, $root_sig)) {
      [System.Array]::Clear($bytes, 0, $bytes.Length)
    }
  }
}

function request_upload_grant {
  param(
    [Parameter(Mandatory = $true)]
    [System.Net.Http.HttpClient]$Client,

    [Parameter(Mandatory = $true)]
    [string]$Token,

    [Parameter(Mandatory = $true)]
    [System.Uri]$UploadEndpoint,

    [Parameter(Mandatory = $true)]
    [string]$RunKey,

    [Parameter(Mandatory = $true)]
    [string]$ReleaseId,

    [Parameter(Mandatory = $true)]
    [string]$Kind,

    [Parameter(Mandatory = $true)]
    [object]$Record,

    [Parameter(Mandatory = $true)]
    [System.IO.FileInfo]$File
  )

  $artifact_id = new_artifact_id -NamespaceId $ReleaseId -Kind $Kind
  $grant_body  = [ordered]@{
    schema                      = 'a7mc-update-upload/1'
    release_id                  = $ReleaseId
    artifact_id                 = $artifact_id
    kind                        = $Kind
    size_dec                    = ([long]$Record.size).ToString([Globalization.CultureInfo]::InvariantCulture)
    sha256_b64url               = [string]$Record.sha256_b64url
    signer_spki_b64url_or_empty = [string]$Record.signer_spki_sha256_b64url
  }
  $grant_params = @{
    Client         = $Client
    Uri            = $UploadEndpoint
    Body           = $grant_body
    Token          = $Token
    IdempotencyKey = "$RunKey`:grant`:$Kind"
    Context        = "Luaegis $Kind upload grant"
  }
  $grant = send_broker_json @grant_params
  $grant_schema = @{
    Object   = $grant
    Expected = @(
      'schema',
      'status',
      'grant_id',
      'method',
      'upload_url',
      'required_headers',
      'expires_at_dec'
    )
    Context  = "Luaegis $Kind upload grant response"
  }
  assert_exact_properties @grant_schema
  $header_schema = @{
    Object   = $grant.required_headers
    Expected = @('content-type', 'x-amz-meta-sha256')
    Context  = "Luaegis $Kind upload grant headers"
  }
  assert_exact_properties @header_schema
  $uuid_pattern = '^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'
  $expected_hex = get_sha256_hex -Path $File.FullName

  if (
    [string]$grant.schema -cne 'a7mc-update-upload/1' -or
    [string]$grant.status -cne 'granted' -or
    [string]$grant.grant_id -cnotmatch $uuid_pattern -or
    [string]$grant.method -cne 'PUT' -or
    [string]$grant.required_headers.'content-type' -cne 'application/octet-stream' -or
    [string]$grant.required_headers.'x-amz-meta-sha256' -cne $expected_hex -or
    [string]$grant.expires_at_dec -cnotmatch '^[1-9][0-9]{0,19}$'
  ) {
    throw "Luaegis $Kind upload grant failed validation"
  }

  $now     = [uint64][DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
  $expires = [uint64]$grant.expires_at_dec

  if ($expires -le $now -or $expires -gt $now + 300) {
    throw "Luaegis $Kind upload grant is not short-lived"
  }

  $upload_uri = $null

  if (-not [System.Uri]::TryCreate([string]$grant.upload_url, [System.UriKind]::Absolute, [ref]$upload_uri)) {
    throw "Luaegis $Kind upload URL is invalid"
  }

  $r2_params = @{
    Client             = $Client
    Uri                = $upload_uri
    File               = $File
    ExpectedHashB64Url = [string]$Record.sha256_b64url
    ExpectedHashHex    = $expected_hex
  }
  send_r2_file @r2_params

  return [string]$grant.grant_id
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

Add-Type -AssemblyName System.Net.Http

$uuid_pattern = '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'

if (
  $ReleaseId -cnotmatch $uuid_pattern -or
  $RuntimeAuthReleaseId -cnotmatch $uuid_pattern -or
  $AppDeploymentReservationId -cnotmatch $uuid_pattern -or
  @($ReleaseId, $RuntimeAuthReleaseId, $AppDeploymentReservationId | Sort-Object -Unique).Count -ne 3
) {
  throw 'app release identities must be distinct canonical lowercase UUIDs'
}

if ($R2UploadHost -cnotmatch '^[a-z0-9](?:[a-z0-9.-]{0,251}[a-z0-9])?$') {
  throw 'private R2 upload host is invalid'
}

$payload_root = (Resolve-Path -LiteralPath $PayloadRoot).Path
$manifest     = Get-Item -LiteralPath $ManifestPath -Force

if ($manifest.PSIsContainer -or $manifest.Length -le 0 -or $manifest.Length -gt 131072) {
  throw 'submission manifest must be a non-empty JSON file no larger than 128 KiB'
}

$root_prefix = $payload_root.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar

if ($manifest.FullName.StartsWith($root_prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
  throw 'submission manifest cannot be part of the upload payload'
}

$manifest_data = Get-Content -LiteralPath $manifest.FullName -Raw | ConvertFrom-Json
$manifest_schema = @{
  Object   = $manifest_data
  Expected = @(
    'schema',
    'release_id',
    'runtime_auth_release_id',
    'app_build_id',
    'bootstrapper_build_id',
    'bootstrapper_version',
    'runtime_auth_build_id',
    'core_build_id',
    'version',
    'version_label',
    'min_bootstrap_version',
    'authenticode_policy',
    'created_at_utc',
    'source',
    'files'
  )
  Context  = 'submission manifest'
}
assert_exact_properties @manifest_schema

if (
  [string]$manifest_data.schema -cne 'a7mc-update-upload-manifest/1' -or
  [string]$manifest_data.release_id -cne $ReleaseId -or
  [string]$manifest_data.runtime_auth_release_id -cne $RuntimeAuthReleaseId
) {
  throw 'submission manifest release binding is invalid'
}

if (
  [string]$manifest_data.app_build_id -cnotmatch '^[A-Za-z0-9._-]{8,96}$' -or
  [string]$manifest_data.bootstrapper_build_id -cnotmatch '^[A-Za-z0-9._-]{8,96}$' -or
  [string]$manifest_data.runtime_auth_build_id -cnotmatch '^[A-Za-z0-9._-]{8,96}$' -or
  [string]$manifest_data.core_build_id -cnotmatch '^[A-Za-z0-9._-]{8,96}$' -or
  [string]$manifest_data.runtime_auth_build_id -cne [string]$manifest_data.core_build_id
) {
  throw 'submission manifest build identity is invalid'
}

foreach ($field in @('version', 'bootstrapper_version', 'min_bootstrap_version')) {
  if ([string]$manifest_data.$field -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
    throw "submission manifest $field is not a release semver"
  }
}

if ([string]$manifest_data.authenticode_policy -cnotin @('free', 'trusted_publisher')) {
  throw 'submission manifest publisher policy is invalid'
}

$source_schema = @{
  Object   = $manifest_data.source
  Expected = @('repository', 'sha', 'ref', 'workflow_ref', 'run_id', 'run_attempt')
  Context  = 'submission manifest source'
}
assert_exact_properties @source_schema

if (
  [string]$manifest_data.source.repository -cne 'bimoraa/a7omic-external' -or
  [string]$manifest_data.source.ref -cne 'refs/heads/main' -or
  [string]$manifest_data.source.sha -cnotmatch '^[0-9a-f]{40}$' -or
  [string]$manifest_data.source.run_id -cnotmatch '^[1-9][0-9]{0,19}$' -or
  [string]$manifest_data.source.run_attempt -cnotmatch '^[1-9][0-9]{0,9}$' -or
  [string]$manifest_data.source.workflow_ref -cne "$($manifest_data.source.repository)/.github/workflows/a7mc_update_release.yml@refs/heads/main"
) {
  throw 'submission manifest source binding is invalid'
}

if (
  [string]$manifest_data.app_build_id -cne "a7mc-app-$($manifest_data.source.sha)-$($manifest_data.source.run_id)" -or
  [string]$manifest_data.bootstrapper_build_id -cne "a7mc-bootstrapper-$($manifest_data.source.sha)-$($manifest_data.source.run_id)" -or
  [string]$manifest_data.version_label -cne "version-$(([string]$manifest_data.source.sha).Substring(0, 16))"
) {
  throw 'submission manifest display and build identities are invalid'
}

$allowed_names = @('Fatomic.exe', 'core.bin', 'A7omicBootstrapper.exe')
$expected_roles = @{
  'Fatomic.exe'            = 'app'
  'core.bin'               = 'encrypted_core'
  'A7omicBootstrapper.exe' = 'bootstrapper'
}
$manifest_files = [System.Collections.Generic.Dictionary[string, object]]::new(
  [System.StringComparer]::OrdinalIgnoreCase
)

foreach ($record in @($manifest_data.files)) {
  $record_schema = @{
    Object   = $record
    Expected = @('name', 'role', 'size', 'sha256_b64url', 'signer_spki_sha256_b64url')
    Context  = 'submission manifest file'
  }
  assert_exact_properties @record_schema
  $name = [string]$record.name

  if (
    $name -cnotin $allowed_names -or
    [string]$record.role -cne $expected_roles[$name] -or
    [long]$record.size -le 0
  ) {
    throw "submission manifest contains a non-allowlisted file or role: $name"
  }

  assert_b64url_length -Value ([string]$record.sha256_b64url) -Length 32 -Context "$name hash"

  if ([string]$manifest_data.authenticode_policy -ceq 'free') {
    if (-not [string]::IsNullOrEmpty([string]$record.signer_spki_sha256_b64url)) {
      throw "$name signer must be empty in free publisher mode"
    }
  }
  elseif ($name -ceq 'core.bin') {
    if (-not [string]::IsNullOrEmpty([string]$record.signer_spki_sha256_b64url)) {
      throw 'core.bin signer must always be empty'
    }
  }
  else {
    $signer_params = @{
      Value   = [string]$record.signer_spki_sha256_b64url
      Length  = 32
      Context = "$name signer SPKI hash"
    }
    assert_b64url_length @signer_params
  }

  $manifest_files.Add($name, $record)
}

if (-not $manifest_files.ContainsKey('Fatomic.exe') -or -not $manifest_files.ContainsKey('core.bin')) {
  throw 'submission manifest is missing Fatomic.exe or core.bin'
}

$has_bootstrapper = $manifest_files.ContainsKey('A7omicBootstrapper.exe')

if ($has_bootstrapper) {
  if (
    $BootstrapperReleaseId -cnotmatch $uuid_pattern -or
    $BootstrapperAuthReleaseId -cnotmatch $uuid_pattern -or
    $BootstrapDeploymentReservationId -cnotmatch $uuid_pattern -or
    @(
      $ReleaseId,
      $RuntimeAuthReleaseId,
      $AppDeploymentReservationId,
      $BootstrapperReleaseId,
      $BootstrapperAuthReleaseId,
      $BootstrapDeploymentReservationId |
        Sort-Object -Unique
    ).Count -ne 6
  ) {
    throw 'bootstrapper payload requires distinct self-update, auth, and deployment reservation UUIDs'
  }
}
elseif (
  -not [string]::IsNullOrEmpty($BootstrapperReleaseId) -or
  -not [string]::IsNullOrEmpty($BootstrapperAuthReleaseId) -or
  -not [string]::IsNullOrEmpty($BootstrapDeploymentReservationId)
) {
  throw 'bootstrapper release identities are forbidden without a bootstrapper payload'
}

$payload_entries = @(Get-ChildItem -LiteralPath $payload_root -Force)

if ($payload_entries.Count -ne $manifest_files.Count) {
  throw 'payload inventory changed after validation'
}

$files_by_name = [System.Collections.Generic.Dictionary[string, System.IO.FileInfo]]::new(
  [System.StringComparer]::OrdinalIgnoreCase
)

foreach ($entry in $payload_entries) {
  if (
    $entry.PSIsContainer -or
    ($entry.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0 -or
    -not $manifest_files.ContainsKey($entry.Name) -or
    $entry.Name -cne [string]$manifest_files[$entry.Name].name
  ) {
    throw "payload inventory contains an unsafe or non-manifest entry: $($entry.Name)"
  }

  $record = $manifest_files[$entry.Name]

  if (
    $entry.Length -ne [long]$record.size -or
    (get_sha256_b64url -Path $entry.FullName) -cne [string]$record.sha256_b64url
  ) {
    throw "payload file changed after validation: $($entry.Name)"
  }

  if ($entry.Name -ceq 'A7omicBootstrapper.exe' -and $entry.Length -gt 10485760) {
    throw 'A7omicBootstrapper.exe exceeds 10 MiB'
  }

  $files_by_name.Add($entry.Name, [System.IO.FileInfo]$entry)
}

$broker_uri = $null

if (-not [System.Uri]::TryCreate($BrokerUrl, [System.UriKind]::Absolute, [ref]$broker_uri)) {
  throw 'Luaegis broker URL is invalid'
}

if (
  $broker_uri.Scheme -cne 'https' -or
  $broker_uri.DnsSafeHost -cne 'api.luaegis.net' -or
  -not $broker_uri.IsDefaultPort -or
  -not [string]::IsNullOrEmpty($broker_uri.UserInfo) -or
  -not [string]::IsNullOrEmpty($broker_uri.Query) -or
  -not [string]::IsNullOrEmpty($broker_uri.Fragment) -or
  $broker_uri.AbsolutePath -cne '/'
) {
  throw 'Luaegis broker URL must be exactly the HTTPS api.luaegis.net origin'
}

$root_keys = [System.Collections.Generic.Dictionary[string, byte[]]]::new(
  [System.StringComparer]::Ordinal
)

$configured_roots = @(
  [ordered]@{ value = $RootCurrentSpkiB64; context = 'current update root' }
)

if (-not [string]::IsNullOrWhiteSpace($RootNextSpkiB64)) {
  $configured_roots += [ordered]@{ value = $RootNextSpkiB64; context = 'next update root' }
}

foreach ($root in $configured_roots) {
  $kid  = get_ed25519_spki_kid -Value $root.value -Context $root.context
  $spki = decode_b64url -Value $root.value -Context $root.context -MaxBytes 44
  $root_keys.Add($kid, $spki)
}

if ($root_keys.Count -ne $configured_roots.Count) {
  throw 'configured offline update roots must be distinct'
}

$submission = [pscustomobject]@{
  version               = [string]$manifest_data.version
  version_label         = [string]$manifest_data.version_label
  app_build_id          = [string]$manifest_data.app_build_id
  bootstrapper_build_id = [string]$manifest_data.bootstrapper_build_id
  bootstrapper_version  = [string]$manifest_data.bootstrapper_version
  runtime_auth_build_id = [string]$manifest_data.runtime_auth_build_id
  core_build_id         = [string]$manifest_data.core_build_id
  min_bootstrap_version = [string]$manifest_data.min_bootstrap_version
  authenticode_policy   = [string]$manifest_data.authenticode_policy
  source                = $manifest_data.source
  files_by_name         = $manifest_files
}
$broker_base       = $BrokerUrl.TrimEnd('/')
$upload_endpoint   = [System.Uri]::new($broker_base + '/api/internal/a7mc/update/upload')
$finalize_endpoint = [System.Uri]::new($broker_base + '/api/internal/a7mc/update/finalize')
$client            = new_http_client
$oidc_token        = get_oidc_token -Client $client -Audience $OidcAudience
$run_key           = "$($manifest_data.source.repository):$($manifest_data.source.run_id):$($manifest_data.source.run_attempt)"
$openssl           = find_openssl
$bootstrap_result  = $null
$app_result        = $null

try {
  $app_grants = @()

  foreach ($upload in @(
    [ordered]@{ name = 'Fatomic.exe'; kind = 'app_exe' },
    [ordered]@{ name = 'core.bin'; kind = 'app_core' }
  )) {
    $grant_params = @{
      Client         = $client
      Token          = $oidc_token
      UploadEndpoint = $upload_endpoint
      RunKey         = $run_key
      ReleaseId      = $ReleaseId
      Kind           = $upload.kind
      Record         = $manifest_files[$upload.name]
      File           = $files_by_name[$upload.name]
    }
    $app_grants += request_upload_grant @grant_params
  }

  if ($has_bootstrapper) {
    $bootstrap_grant_params = @{
      Client         = $client
      Token          = $oidc_token
      UploadEndpoint = $upload_endpoint
      RunKey         = $run_key
      ReleaseId      = $BootstrapperReleaseId
      Kind           = 'bootstrapper_exe'
      Record         = $manifest_files['A7omicBootstrapper.exe']
      File           = $files_by_name['A7omicBootstrapper.exe']
    }
    $bootstrap_grant = request_upload_grant @bootstrap_grant_params
    $bootstrap_finalize_body = [ordered]@{
      schema                          = 'a7mc-update-finalize/1'
      release_id                      = $BootstrapperReleaseId
      deployment_reservation_id       = $BootstrapDeploymentReservationId
      artifact_grant_ids              = @($bootstrap_grant)
      fallback_deployment_id_or_empty = ''
    }
    $bootstrap_finalize_params = @{
      Client         = $client
      Uri            = $finalize_endpoint
      Body           = $bootstrap_finalize_body
      Token          = $oidc_token
      IdempotencyKey = "$run_key`:finalize`:bootstrapper"
      Context        = 'Luaegis bootstrapper finalize'
    }
    $bootstrap_finalized = send_broker_json @bootstrap_finalize_params
    $bootstrap_assert = @{
      Finalized             = $bootstrap_finalized
      Purpose               = 'bootstrapper'
      ExpectedReleaseId     = $BootstrapperReleaseId
      ExpectedAuthReleaseId = $BootstrapperAuthReleaseId
      Submission            = $submission
      RootKeys              = $root_keys
      OpenSsl               = $openssl
      Repository            = [string]$manifest_data.source.repository
    }
    $bootstrap_result = assert_finalize @bootstrap_assert
  }

  $app_finalize_body = [ordered]@{
    schema                          = 'a7mc-update-finalize/1'
    release_id                      = $ReleaseId
    deployment_reservation_id       = $AppDeploymentReservationId
    artifact_grant_ids              = @($app_grants)
    fallback_deployment_id_or_empty = ''
  }
  $app_finalize_params = @{
    Client         = $client
    Uri            = $finalize_endpoint
    Body           = $app_finalize_body
    Token          = $oidc_token
    IdempotencyKey = "$run_key`:finalize`:app"
    Context        = 'Luaegis app finalize'
  }
  $app_finalized = send_broker_json @app_finalize_params
  $app_assert = @{
    Finalized             = $app_finalized
    Purpose               = 'app'
    ExpectedReleaseId     = $ReleaseId
    ExpectedAuthReleaseId = $RuntimeAuthReleaseId
    Submission            = $submission
    RootKeys              = $root_keys
    OpenSsl               = $openssl
    Repository            = [string]$manifest_data.source.repository
  }
  $app_result = assert_finalize @app_assert

  $bootstrap_deployment_id  = if ($null -eq $bootstrap_result) { '' } else { $bootstrap_result.deployment_id }
  $bootstrap_deployment_seq = if ($null -eq $bootstrap_result) { '' } else { $bootstrap_result.deployment_seq_dec }
  $bootstrap_manifest_kid   = if ($null -eq $bootstrap_result) { '' } else { $bootstrap_result.manifest_kid }

  if (-not [string]::IsNullOrWhiteSpace($OutputPath)) {
    write_output_value -Path $OutputPath -Name 'release_id' -Value $ReleaseId
    write_output_value -Path $OutputPath -Name 'runtime_auth_release_id' -Value $RuntimeAuthReleaseId
    write_output_value -Path $OutputPath -Name 'deployment_id' -Value $app_result.deployment_id
    write_output_value -Path $OutputPath -Name 'deployment_seq' -Value $app_result.deployment_seq_dec
    write_output_value -Path $OutputPath -Name 'manifest_kid' -Value $app_result.manifest_kid
    write_output_value -Path $OutputPath -Name 'cert_root_kid' -Value $app_result.delegation_root_kid
    write_output_value -Path $OutputPath -Name 'bootstrapper_release_id' -Value $BootstrapperReleaseId
    write_output_value -Path $OutputPath -Name 'bootstrapper_auth_release_id' -Value $BootstrapperAuthReleaseId
    write_output_value -Path $OutputPath -Name 'bootstrapper_deployment_id' -Value $bootstrap_deployment_id
    write_output_value -Path $OutputPath -Name 'bootstrapper_deployment_seq' -Value $bootstrap_deployment_seq
    write_output_value -Path $OutputPath -Name 'bootstrapper_manifest_kid' -Value $bootstrap_manifest_kid
  }

  [ordered]@{
    schema                       = 'a7mc-update-publish/1'
    status                       = 'owner'
    release_id                   = $ReleaseId
    runtime_auth_release_id      = $RuntimeAuthReleaseId
    deployment_id                = $app_result.deployment_id
    deployment_seq_dec           = $app_result.deployment_seq_dec
    app_build_id                 = [string]$manifest_data.app_build_id
    bootstrapper_release_id      = $BootstrapperReleaseId
    bootstrapper_auth_release_id = $BootstrapperAuthReleaseId
    bootstrapper_deployment_id   = $bootstrap_deployment_id
    ed25519_evidence             = 'cryptographically_verified'
    stable_promotion             = 'backend_health_evaluator'
  } | ConvertTo-Json -Compress
}
finally {
  $client.Dispose()

  foreach ($key in $root_keys.Values) {
    [System.Array]::Clear($key, 0, $key.Length)
  }
}
