param(
  [Parameter(Mandatory = $true)]
  [string]$BrokerUrl,

  [Parameter(Mandatory = $true)]
  [string]$OidcAudience,

  [Parameter(Mandatory = $true)]
  [string]$ScriptId,

  [Parameter(Mandatory = $true)]
  [string]$AppBuildId,

  [Parameter(Mandatory = $true)]
  [string]$RuntimeAuthBuildId,

  [Parameter(Mandatory = $true)]
  [string]$CoreBuildId,

  [Parameter(Mandatory = $true)]
  [ValidateSet('true', 'false')]
  [string]$BootstrapperRelevant,

  [Parameter(Mandatory = $true)]
  [string]$BootstrapperBuildId,

  [Parameter(Mandatory = $true)]
  [string]$BootstrapperVersion,

  [Parameter(Mandatory = $true)]
  [string]$Version,

  [Parameter(Mandatory = $true)]
  [string]$VersionLabel,

  [Parameter(Mandatory = $true)]
  [string]$MinBootstrapSemver,

  [Parameter(Mandatory = $true)]
  [ValidateSet('free', 'trusted_publisher')]
  [string]$PublisherPolicy,

  [Parameter(Mandatory = $true)]
  [string]$SourceSha,

  [Parameter(Mandatory = $true)]
  [string]$Repository,

  [Parameter(Mandatory = $true)]
  [string]$WorkflowRef,

  [Parameter(Mandatory = $true)]
  [string]$RunId,

  [Parameter(Mandatory = $true)]
  [string]$RunAttempt,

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

function read_limited_text {
  param(
    [Parameter(Mandatory = $true)]
    [System.Net.Http.HttpContent]$Content,

    [int]$Limit = 65536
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
  $client.Timeout = [TimeSpan]::FromMinutes(2)
  [void]$client.DefaultRequestHeaders.UserAgent.ParseAdd('fatomic-a7mc-release/1')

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
  $request = [System.Net.Http.HttpRequestMessage]::new(
    [System.Net.Http.HttpMethod]::Get,
    $token_uri
  )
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

      $body = read_limited_text -Content $response.Content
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

  $json    = $Body | ConvertTo-Json -Depth 8 -Compress
  $bytes   = [System.Text.Encoding]::UTF8.GetBytes($json)
  $content = [System.Net.Http.ByteArrayContent]::new($bytes)
  $content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::new('application/json')
  $request = [System.Net.Http.HttpRequestMessage]::new([System.Net.Http.HttpMethod]::Post, $Uri)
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

function write_output_value {
  param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [Parameter(Mandatory = $true)]
    [string]$Name,

    [AllowEmptyString()]
    [string]$Value
  )

  if ($Value.Contains("`r") -or $Value.Contains("`n")) {
    throw "output value contains a newline: $Name"
  }

  [System.IO.File]::AppendAllText(
    $Path,
    "$Name=$Value$([Environment]::NewLine)",
    [System.Text.UTF8Encoding]::new($false)
  )
}

if ($PSVersionTable.PSVersion -lt [version]'7.4') {
  throw 'PowerShell 7.4 or newer is required'
}

Add-Type -AssemblyName System.Net.Http

if ($AppBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'app build id is invalid'
}

if ($RuntimeAuthBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'runtime auth build id is invalid'
}

if ($CoreBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'core build id is invalid'
}

if ($BootstrapperBuildId -cnotmatch '^[A-Za-z0-9._-]{8,96}$') {
  throw 'bootstrapper build id is invalid'
}

if ($RuntimeAuthBuildId -cne $CoreBuildId) {
  throw 'current runtime auth and encrypted core build ids must match'
}

if ($ScriptId -cnotmatch '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$') {
  throw 'script id must be a canonical lowercase version 4 UUID'
}

if ($Version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
  throw 'version must be a release semver'
}

foreach ($field in @($BootstrapperVersion, $MinBootstrapSemver)) {
  if ($field -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
    throw 'bootstrapper versions must be release semvers'
  }
}

if ($VersionLabel -cnotmatch '^[0-9A-Za-z.+-]{5,128}$') {
  throw 'version label is invalid'
}

if ($SourceSha -cnotmatch '^[0-9a-f]{40}$') {
  throw 'source sha must be 40 lowercase hexadecimal characters'
}

if ($Repository -cne 'bimoraa/a7omic-external') {
  throw 'repository identity is not the canonical private repository'
}

if ($WorkflowRef -cne "$Repository/.github/workflows/a7mc_update_release.yml@refs/heads/main") {
  throw 'workflow ref must identify the protected update workflow on main'
}

if ($RunId -cnotmatch '^[1-9][0-9]{0,19}$' -or $RunAttempt -cnotmatch '^[1-9][0-9]{0,9}$') {
  throw 'workflow run identity is invalid'
}

if ($AppBuildId -cne "a7mc-app-$SourceSha-$RunId") {
  throw 'app build id must bind the full source sha and GitHub run id'
}

if ($BootstrapperBuildId -cne "a7mc-bootstrapper-$SourceSha-$RunId") {
  throw 'bootstrapper build id must bind the full source sha and GitHub run id'
}

if ($VersionLabel -cne "version-$($SourceSha.Substring(0, 16))") {
  throw 'version label must bind the first 16 source sha characters'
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

$broker_base = $BrokerUrl.TrimEnd('/')
$reserve_uri = [System.Uri]::new($broker_base + '/api/internal/a7mc/update/reserve')
$run_key     = "$Repository`:$RunId`:$RunAttempt"
$client      = new_http_client
$token       = get_oidc_token -Client $client -Audience $OidcAudience
$uuid_pattern = '^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$'

try {
  $app_body = [ordered]@{
    schema                           = 'a7mc-update-reserve/1'
    purpose                          = 'app'
    script_id                        = $ScriptId
    semver                           = $Version
    version_label                    = $VersionLabel
    build_id                         = $AppBuildId
    core_build_id_or_empty           = $CoreBuildId
    source_sha                       = $SourceSha
    min_bootstrap_semver             = $MinBootstrapSemver
    publisher_policy                 = $PublisherPolicy
    runtime_auth_release_id_or_empty = ''
    runtime_auth_build_id_or_empty   = $RuntimeAuthBuildId
  }
  $app_params = @{
    Client         = $client
    Uri            = $reserve_uri
    Body           = $app_body
    Token          = $token
    IdempotencyKey = "$run_key`:reserve`:app"
    Context        = 'Luaegis app reservation'
  }
  $app_reservation = send_broker_json @app_params
  $reserve_schema  = @{
    Object   = $app_reservation
    Expected = @(
      'schema',
      'status',
      'release_id',
      'auth_release_id_or_empty',
      'deployment_reservation_id',
      'build_id'
    )
    Context  = 'Luaegis app reserve response'
  }
  assert_exact_properties @reserve_schema

  if (
    [string]$app_reservation.schema -cne 'a7mc-update-reserve/1' -or
    [string]$app_reservation.status -cne 'reserved' -or
    [string]$app_reservation.release_id -cnotmatch $uuid_pattern -or
    [string]$app_reservation.auth_release_id_or_empty -cnotmatch $uuid_pattern -or
    [string]$app_reservation.deployment_reservation_id -cnotmatch $uuid_pattern -or
    [string]$app_reservation.build_id -cne $AppBuildId
  ) {
    throw 'Luaegis app reserve response failed validation'
  }

  $release_id                        = [string]$app_reservation.release_id
  $runtime_auth_release_id           = [string]$app_reservation.auth_release_id_or_empty
  $app_deployment_reservation_id     = [string]$app_reservation.deployment_reservation_id
  $bootstrapper_release_id           = ''
  $bootstrapper_auth_release_id      = ''
  $bootstrap_deployment_reservation_id = ''

  if (@($release_id, $runtime_auth_release_id, $app_deployment_reservation_id | Sort-Object -Unique).Count -ne 3) {
    throw 'Luaegis app reserve returned overlapping release identities'
  }

  if ($BootstrapperRelevant -ceq 'true') {
    $bootstrap_body = [ordered]@{
      schema                           = 'a7mc-update-reserve/1'
      purpose                          = 'bootstrapper'
      script_id                        = $ScriptId
      semver                           = $BootstrapperVersion
      version_label                    = $VersionLabel
      build_id                         = $BootstrapperBuildId
      core_build_id_or_empty           = ''
      source_sha                       = $SourceSha
      min_bootstrap_semver             = $MinBootstrapSemver
      publisher_policy                 = $PublisherPolicy
      runtime_auth_release_id_or_empty = ''
      runtime_auth_build_id_or_empty   = ''
    }
    $bootstrap_params = @{
      Client         = $client
      Uri            = $reserve_uri
      Body           = $bootstrap_body
      Token          = $token
      IdempotencyKey = "$run_key`:reserve`:bootstrapper"
      Context        = 'Luaegis bootstrapper reservation'
    }
    $bootstrap_reservation = send_broker_json @bootstrap_params
    $bootstrap_schema = @{
      Object   = $bootstrap_reservation
      Expected = $reserve_schema.Expected
      Context  = 'Luaegis bootstrapper reserve response'
    }
    assert_exact_properties @bootstrap_schema

    if (
      [string]$bootstrap_reservation.schema -cne 'a7mc-update-reserve/1' -or
      [string]$bootstrap_reservation.status -cne 'reserved' -or
      [string]$bootstrap_reservation.release_id -cnotmatch $uuid_pattern -or
      [string]$bootstrap_reservation.auth_release_id_or_empty -cnotmatch $uuid_pattern -or
      [string]$bootstrap_reservation.deployment_reservation_id -cnotmatch $uuid_pattern -or
      [string]$bootstrap_reservation.build_id -cne $BootstrapperBuildId
    ) {
      throw 'Luaegis bootstrapper reserve response failed validation'
    }

    $bootstrapper_release_id             = [string]$bootstrap_reservation.release_id
    $bootstrapper_auth_release_id        = [string]$bootstrap_reservation.auth_release_id_or_empty
    $bootstrap_deployment_reservation_id = [string]$bootstrap_reservation.deployment_reservation_id

    if (@(
      $release_id,
      $runtime_auth_release_id,
      $app_deployment_reservation_id,
      $bootstrapper_release_id,
      $bootstrapper_auth_release_id,
      $bootstrap_deployment_reservation_id |
        Sort-Object -Unique
    ).Count -ne 6) {
      throw 'Luaegis bootstrapper reserve returned overlapping release identities'
    }
  }

  if (-not [string]::IsNullOrWhiteSpace($OutputPath)) {
    write_output_value -Path $OutputPath -Name 'release_id' -Value $release_id
    write_output_value -Path $OutputPath -Name 'runtime_auth_release_id' -Value $runtime_auth_release_id
    write_output_value -Path $OutputPath -Name 'app_deployment_reservation_id' -Value $app_deployment_reservation_id
    write_output_value -Path $OutputPath -Name 'bootstrapper_release_id' -Value $bootstrapper_release_id
    write_output_value -Path $OutputPath -Name 'bootstrapper_auth_release_id' -Value $bootstrapper_auth_release_id
    write_output_value -Path $OutputPath -Name 'bootstrap_deployment_reservation_id' -Value $bootstrap_deployment_reservation_id
  }

  [ordered]@{
    schema                              = 'a7mc-update-reservation/1'
    release_id                          = $release_id
    runtime_auth_release_id             = $runtime_auth_release_id
    app_build_id                        = $AppBuildId
    app_deployment_reservation_id       = $app_deployment_reservation_id
    bootstrapper_release_id             = $bootstrapper_release_id
    bootstrapper_auth_release_id        = $bootstrapper_auth_release_id
    bootstrap_deployment_reservation_id = $bootstrap_deployment_reservation_id
    status                              = 'reserved'
  } | ConvertTo-Json -Compress
}
finally {
  $client.Dispose()
}
