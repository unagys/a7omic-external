param(
  [string]$Version = "latest",
  [Nullable[long]]$VerifiedFrameCounter
)

$ErrorActionPreference = "Stop"

$verified_frame_counters = @{
    "version-f5a60436d48947d3" = 16
}
$metadata_url = "https://www.rbxoffsets.com/api/v1/windows/offsets/$Version"
$source_url   = "$metadata_url/json"
$repo_root    = Split-Path -Parent $PSScriptRoot
$target       = Join-Path $repo_root "src-tauri\offsets\__offsets.json"
$metadata     = Invoke-RestMethod -UseBasicParsing -Uri $metadata_url -TimeoutSec 30
$response     = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
$data         = $response.Content | ConvertFrom-Json

if (-not $data."Roblox Version" -or -not $data.Offsets) {
    throw "The downloaded offsets file has an invalid schema."
}

if ($Version -ne "latest" -and $data."Roblox Version" -ne $Version) {
    throw "The downloaded offsets version does not match $Version."
}

$expected_hash = ($metadata.files | Where-Object { $_.format -eq "json" }).sha256
$sha256        = [Security.Cryptography.SHA256]::Create()
try {
    $bytes       = [Text.Encoding]::UTF8.GetBytes($response.Content)
    $actual_hash = ([BitConverter]::ToString($sha256.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()
} finally {
    $sha256.Dispose()
}

if (-not $expected_hash -or $actual_hash -ne $expected_hash) {
    throw "The downloaded offsets checksum is invalid."
}

if ($null -eq $data.Offsets.VisualEngine.FrameCounter) {
    $frame_counter = $VerifiedFrameCounter
    if ($null -eq $frame_counter -and $verified_frame_counters.ContainsKey($data."Roblox Version")) {
        $frame_counter = $verified_frame_counters[$data."Roblox Version"]
    }
    if ($null -eq $frame_counter) {
        throw "The downloaded offsets are missing VisualEngine.FrameCounter. Supply a live-verified value."
    }
    $data.Offsets.VisualEngine | Add-Member -NotePropertyName "FrameCounter" -NotePropertyValue $frame_counter
}

$formatted = $data | ConvertTo-Json -Depth 100

[IO.File]::WriteAllText(
    $target,
    $formatted.TrimEnd() + [Environment]::NewLine,
    [Text.UTF8Encoding]::new($false)
)

Write-Host "Synced offsets for $($data.'Roblox Version') to $target"
