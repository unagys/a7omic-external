$ErrorActionPreference = "Stop"

$source_url = "https://raw.githubusercontent.com/bimoraa/a7omic/main/__offsets.json"
$repo_root  = Split-Path -Parent $PSScriptRoot
$target     = Join-Path $repo_root "src-tauri\offsets\__offsets.json"
$response   = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
$data       = $response.Content | ConvertFrom-Json

if (-not $data."Roblox Version" -or -not $data.Offsets) {
    throw "The downloaded offsets file has an invalid schema."
}

[IO.File]::WriteAllText(
    $target,
    $response.Content.TrimEnd() + [Environment]::NewLine,
    [Text.UTF8Encoding]::new($false)
)

Write-Host "Synced offsets for $($data.'Roblox Version') to $target"
