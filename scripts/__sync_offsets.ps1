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
$fastflag_url = "https://offsets.imtheo.lol/FFlags.json"
$repo_root    = Split-Path -Parent $PSScriptRoot
$target       = Join-Path $repo_root "src-tauri\offsets\__offsets.json"
$fastflag_target = Join-Path $repo_root "src-tauri\offsets\__fastflags.json"
$fastflag_assets = Join-Path $repo_root "src-tauri\assets\fastflags"
$metadata     = Invoke-RestMethod -UseBasicParsing -Uri $metadata_url -TimeoutSec 30
$response     = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
$data         = $response.Content | ConvertFrom-Json
$fastflag_response = Invoke-WebRequest -UseBasicParsing -Uri $fastflag_url -TimeoutSec 30
$fastflag_data = $fastflag_response.Content | ConvertFrom-Json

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

$fastflag_version = $fastflag_data."Roblox Version"
$fastflag_list = if ($null -ne $fastflag_data.FFlagOffsets.FFlagList) {
    $fastflag_data.FFlagOffsets.FFlagList
} else {
    $fastflag_data.FFlagList
}
$fastflag_offsets = if ($null -ne $fastflag_data.FFlagOffsets.FFlags) {
    $fastflag_data.FFlagOffsets.FFlags
} else {
    $fastflag_data.Offsets
}

if ($fastflag_version -ne $data."Roblox Version") {
    throw "The FastFlag dump targets $fastflag_version instead of $($data.'Roblox Version')."
}

$fastflag_count = @($fastflag_offsets.PSObject.Properties).Count
if (
    $fastflag_count -lt 500 -or
    $null -eq $fastflag_list.Pointer -or
    $null -eq $fastflag_list.ToFlag -or
    $null -eq $fastflag_list.ToValue
) {
    throw "The downloaded FastFlag dump failed its size or structure gate."
}

$prefixes = @("DFString", "DFFlag", "DFInt", "DFLog", "FString", "FFlag", "FInt", "FLog")
$required_names = Get-ChildItem -LiteralPath $fastflag_assets -Filter "*.json" |
    Where-Object { $_.Name -ne "manifest.json" } |
    ForEach-Object {
        (Get-Content -Raw -LiteralPath $_.FullName | ConvertFrom-Json).PSObject.Properties.Name
    } |
    ForEach-Object {
        $name = $_
        foreach ($prefix in $prefixes) {
            if ($name.StartsWith($prefix, [StringComparison]::Ordinal)) {
                $name = $name.Substring($prefix.Length)
                break
            }
        }
        $name
    } |
    Sort-Object -Unique

$resolved_names = @($required_names | Where-Object { $null -ne $fastflag_offsets.PSObject.Properties[$_] })
$minimum_required = [Math]::Floor($required_names.Count * 0.9)
if (
    $resolved_names.Count -lt $minimum_required -or
    $null -eq $fastflag_offsets.PSObject.Properties["DebugDisplayFPS"] -or
    $null -eq $fastflag_offsets.PSObject.Properties["DebugFRMQualityLevelOverride"]
) {
    throw "The FastFlag dump resolves only $($resolved_names.Count) of $($required_names.Count) required values."
}

$selected_offsets = [ordered]@{}
foreach ($name in $resolved_names) {
    $selected_offsets[$name] = $fastflag_offsets.PSObject.Properties[$name].Value
}
$missing_names = @($required_names | Where-Object { $null -eq $fastflag_offsets.PSObject.Properties[$_] })
$normalized_fastflags = [ordered]@{
    "Source" = $fastflag_data.Source
    "Roblox Version" = $fastflag_version
    "Dumped At" = $fastflag_data."Dumped At"
    "FFlagList" = [ordered]@{
        "Pointer" = $fastflag_list.Pointer
        "ToFlag" = $fastflag_list.ToFlag
        "ToValue" = $fastflag_list.ToValue
    }
    "Offsets" = $selected_offsets
    "Missing" = $missing_names
}

$formatted = $data | ConvertTo-Json -Depth 100
$fastflag_formatted = $normalized_fastflags | ConvertTo-Json -Depth 10

[IO.File]::WriteAllText(
    $target,
    $formatted.TrimEnd() + [Environment]::NewLine,
    [Text.UTF8Encoding]::new($false)
)

[IO.File]::WriteAllText(
    $fastflag_target,
    $fastflag_formatted.TrimEnd() + [Environment]::NewLine,
    [Text.UTF8Encoding]::new($false)
)

Write-Host "Synced offsets for $($data.'Roblox Version') to $target"
Write-Host "Synced $($selected_offsets.Count) FastFlag offsets to $fastflag_target"
