param(
  [string]$Version = "latest",
  [Nullable[long]]$VerifiedFrameCounter
)

$ErrorActionPreference = "Stop"

$verified_frame_counters = @{
    "version-f5a60436d48947d3" = 16
}
$metadata_url = "https://www.rbxoffsets.com/api/v1/windows/offsets/$Version"
$fastflag_url = "https://offsets.imtheo.lol/FFlags.json"
$client_url   = "https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer"
$repo_root    = Split-Path -Parent $PSScriptRoot
$target       = Join-Path $repo_root "src-tauri\offsets\__offsets.json"
$fastflag_target = Join-Path $repo_root "src-tauri\offsets\__fastflags.json"
$fastflag_assets = Join-Path $repo_root "src-tauri\assets\fastflags"
$current_source = if (Test-Path -LiteralPath $target) {
    Get-Content -Raw -LiteralPath $target
} else {
    $null
}
$current_data = if ($null -ne $current_source) {
    $current_source | ConvertFrom-Json
} else {
    $null
}
$current_fastflag_source = if (Test-Path -LiteralPath $fastflag_target) {
    Get-Content -Raw -LiteralPath $fastflag_target
} else {
    $null
}
$current_fastflag_data = if ($null -ne $current_fastflag_source) {
    $current_fastflag_source | ConvertFrom-Json
} else {
    $null
}
$metadata     = Invoke-RestMethod -UseBasicParsing -Uri $metadata_url -TimeoutSec 30
$metadata_version = [string]$metadata.version
$source_url   = "https://www.rbxoffsets.com/api/v1/windows/offsets/$metadata_version/json"
$response     = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
$fastflag_response = Invoke-WebRequest -UseBasicParsing -Uri $fastflag_url -TimeoutSec 30
$fastflag_data = $fastflag_response.Content | ConvertFrom-Json
$client       = Invoke-RestMethod -UseBasicParsing -Uri $client_url -TimeoutSec 30

function get_content_hash {

    param([Parameter(Mandatory = $true)][string]$Content)

    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes($Content)
        ([BitConverter]::ToString($sha256.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()
    } finally {
        $sha256.Dispose()
    }

}

$json_files = @($metadata.files | Where-Object { $_.format -eq "json" })
if ($json_files.Count -ne 1 -or $json_files[0].sha256 -notmatch '^[0-9a-f]{64}$') {
    throw "The offset metadata does not contain one valid JSON checksum."
}
$expected_hash = [string]$json_files[0].sha256
$actual_hash   = get_content_hash -Content $response.Content
if ($actual_hash -ne $expected_hash) {
    if (
        $metadata.source -ne "imtheo" -or
        $metadata.credit.url -ne "https://offsets.imtheo.lol" -or
        $metadata_version -notmatch '^version-[0-9a-f]{16}$'
    ) {
        throw "The downloaded offsets checksum is invalid."
    }
    $source_url  = "https://offsets.imtheo.lol/$metadata_version/offsets.json"
    $response    = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
    $actual_hash = get_content_hash -Content $response.Content
}
if ($actual_hash -ne $expected_hash) {
    throw "The downloaded offsets checksum is invalid."
}
$data = $response.Content | ConvertFrom-Json

if (-not $data."Roblox Version" -or -not $data.Offsets) {
    throw "The downloaded offsets file has an invalid schema."
}

function add_mesh_aliases {

    param([Parameter(Mandatory = $true)]$Offsets)

    $provider = $Offsets.MeshContentProvider
    $holder   = $Offsets.LRUHolder
    $cache    = $Offsets.MemEnforcedLRUCache
    $node     = $Offsets.LRUNode
    $item     = $Offsets.CachedItem
    $mesh     = $Offsets.FileMeshData
    if (
        $null -eq $provider -or
        $null -eq $provider.LRUHolder -or
        $null -eq $holder -or
        $null -eq $holder.MemEnforcedLRUCache -or
        $null -eq $cache -or
        $null -eq $cache.Head -or
        $null -eq $node -or
        $null -eq $node.AssetID -or
        $null -eq $node.CachedItem -or
        $null -eq $item -or
        $null -eq $item.FileMeshData -or
        $null -eq $mesh -or
        $null -eq $mesh.Vertices -or
        $null -eq $mesh.VerticesEnd -or
        $null -eq $mesh.Faces -or
        $null -eq $mesh.FacesEnd
    ) {
        return
    }

    $cached_item_ref = [long]$node.CachedItem + 8
    $mesh_data       = [long]$item.FileMeshData + 24
    $aliases         = [ordered]@{
        Cache         = [long]$provider.LRUHolder
        LRUCache      = [long]$holder.MemEnforcedLRUCache
        Head          = [long]$cache.Head
        Count         = [long]$cache.Head + 8
        CachedItem    = [long]$node.CachedItem
        CachedItemRef = $cached_item_ref
        MeshData      = $mesh_data
        MeshDataRef   = $mesh_data + 8
        ToMeshData    = $mesh_data
        AssetID       = [long]$node.AssetID
    }
    foreach ($entry in $aliases.GetEnumerator()) {
        if ($null -eq $provider.PSObject.Properties[$entry.Key]) {
            $provider | Add-Member -NotePropertyName $entry.Key -NotePropertyValue $entry.Value
        }
    }
    if ($null -eq $Offsets.MeshData) {
        $Offsets | Add-Member -NotePropertyName "MeshData" -NotePropertyValue ([pscustomobject][ordered]@{
            VertexStart = [long]$mesh.Vertices
            VertexEnd   = [long]$mesh.VerticesEnd
            FaceStart   = [long]$mesh.Faces
            FaceEnd     = [long]$mesh.FacesEnd
        })
    }

}

add_mesh_aliases -Offsets $data.Offsets

if (
    $metadata.platform -ne "windows" -or
    $metadata_version -notmatch '^version-[0-9a-f]{16}$' -or
    $data."Roblox Version" -ne $metadata_version
) {
    throw "The offset metadata and snapshot identities do not match."
}

if ($Version -eq "latest" -and (-not $metadata.isProduction -or -not $metadata.isLatest)) {
    throw "The latest offset metadata is not marked as the production snapshot."
}

if (
    $Version -eq "latest" -and
    ($client.clientVersionUpload -notmatch '^version-[0-9a-f]{16}$' -or $client.clientVersionUpload -ne $metadata_version)
) {
    throw "The offset provider does not match the current Roblox WindowsPlayer build."
}

if ($Version -ne "latest" -and $metadata_version -ne $Version) {
    throw "The downloaded offsets version does not match $Version."
}

if ($null -eq $data.Offsets.VisualEngine.FrameCounter) {
    $frame_counter = $VerifiedFrameCounter
    if ($null -eq $frame_counter -and $verified_frame_counters.ContainsKey($data."Roblox Version")) {
        $frame_counter = $verified_frame_counters[$data."Roblox Version"]
    }
    if (
        $null -eq $frame_counter -and
        $null -ne $current_data -and
        $current_data."Roblox Version" -eq $data."Roblox Version"
    ) {
        $frame_counter = $current_data.Offsets.VisualEngine.FrameCounter
    }
    if ($null -eq $frame_counter) {
        throw "The downloaded offsets are missing VisualEngine.FrameCounter. Supply a live-verified value."
    }
    if ([long]$frame_counter -le 0 -or [long]$frame_counter -gt 0xffff) {
        throw "VisualEngine.FrameCounter must be a positive 16-bit offset."
    }
    $data.Offsets.VisualEngine | Add-Member -NotePropertyName "FrameCounter" -NotePropertyValue $frame_counter
}

$missing_offset_keys = @()
if ($null -ne $current_data) {
    foreach ($group in $current_data.Offsets.PSObject.Properties) {
        $incoming_group = $data.Offsets.PSObject.Properties[$group.Name]
        if ($null -eq $incoming_group -and $current_data."Roblox Version" -eq $data."Roblox Version") {
            $data.Offsets | Add-Member -NotePropertyName $group.Name -NotePropertyValue $group.Value
            continue
        }
        foreach ($key in $group.Value.PSObject.Properties) {
            if (
                $null -ne $incoming_group -and
                $null -eq $incoming_group.Value.PSObject.Properties[$key.Name] -and
                $current_data."Roblox Version" -eq $data."Roblox Version"
            ) {
                $incoming_group.Value | Add-Member -NotePropertyName $key.Name -NotePropertyValue $key.Value
            } elseif ($null -eq $incoming_group -or $null -eq $incoming_group.Value.PSObject.Properties[$key.Name]) {
                $missing_offset_keys += "$($group.Name).$($key.Name)"
            }
        }
    }
}
if ($missing_offset_keys.Count -ne 0) {
    throw "The new Roblox build is missing required vendored offsets: $($missing_offset_keys -join ', ')."
}

if ($null -ne $current_data -and $current_data."Roblox Version" -eq $data."Roblox Version") {
    foreach ($group in $current_data.Offsets.PSObject.Properties) {
        $incoming_group = $data.Offsets.PSObject.Properties[$group.Name]
        $ordered_group = [ordered]@{}
        foreach ($key in $group.Value.PSObject.Properties) {
            $ordered_group[$key.Name] = $incoming_group.Value.PSObject.Properties[$key.Name].Value
        }
        foreach ($key in $incoming_group.Value.PSObject.Properties) {
            if (-not $ordered_group.Contains($key.Name)) {
                $ordered_group[$key.Name] = $key.Value
            }
        }
        $incoming_group.Value = [pscustomobject]$ordered_group
    }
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
$missing_fastflag_keys = @()
if ($null -ne $current_fastflag_data) {
    foreach ($key in $current_fastflag_data.Offsets.PSObject.Properties) {
        if ($null -eq $selected_offsets[$key.Name]) {
            if ($current_fastflag_data."Roblox Version" -eq $fastflag_version) {
                $selected_offsets[$key.Name] = $key.Value
                $missing_names = @($missing_names | Where-Object { $_ -ne $key.Name })
            } else {
                $missing_fastflag_keys += $key.Name
            }
        }
    }
}
if ($missing_fastflag_keys.Count -ne 0) {
    throw "The new Roblox build is missing required vendored FastFlag offsets: $($missing_fastflag_keys -join ', ')."
}

$fastflag_dumped_at = $fastflag_data."Dumped At"
if (
    $null -ne $current_fastflag_data -and
    $current_fastflag_data.Source -eq $fastflag_data.Source -and
    $current_fastflag_data."Roblox Version" -eq $fastflag_version -and
    $current_fastflag_data.FFlagList.Pointer -eq $fastflag_list.Pointer -and
    $current_fastflag_data.FFlagList.ToFlag -eq $fastflag_list.ToFlag -and
    $current_fastflag_data.FFlagList.ToValue -eq $fastflag_list.ToValue -and
    @($current_fastflag_data.Offsets.PSObject.Properties).Count -eq $selected_offsets.Count -and
    -not @($current_fastflag_data.Offsets.PSObject.Properties | Where-Object { $selected_offsets[$_.Name] -ne $_.Value }) -and
    (@($current_fastflag_data.Missing) -join "`n") -eq (@($missing_names) -join "`n")
) {
    $fastflag_dumped_at = $current_fastflag_data."Dumped At"
}
$normalized_fastflags = [ordered]@{
    "Source" = $fastflag_data.Source
    "Roblox Version" = $fastflag_version
    "Dumped At" = $fastflag_dumped_at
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
if (
    $null -ne $current_data -and
    ($current_data | ConvertTo-Json -Depth 100 -Compress) -eq ($data | ConvertTo-Json -Depth 100 -Compress)
) {
    $formatted = $current_source
}
if (
    $null -ne $current_fastflag_data -and
    ($current_fastflag_data | ConvertTo-Json -Depth 10 -Compress) -eq ($normalized_fastflags | ConvertTo-Json -Depth 10 -Compress)
) {
    $fastflag_formatted = $current_fastflag_source
}

function write_utf8_atomic {

    param(
        [Parameter(Mandatory = $true)]
        [string]$Path,

        [Parameter(Mandatory = $true)]
        [string]$Content
    )

    $directory = [IO.Path]::GetDirectoryName($Path)
    $temporary = Join-Path $directory (".{0}.{1}.tmp" -f [IO.Path]::GetFileName($Path), [Guid]::NewGuid().ToString("N"))
    $backup    = "$temporary.bak"

    try {
        [IO.File]::WriteAllText($temporary, $Content, [Text.UTF8Encoding]::new($false))
        if ([IO.File]::Exists($Path)) {
            [IO.File]::Replace($temporary, $Path, $backup)
            [IO.File]::Delete($backup)
        } else {
            [IO.File]::Move($temporary, $Path)
        }
    } finally {
        if ([IO.File]::Exists($temporary)) {
            [IO.File]::Delete($temporary)
        }
        if ([IO.File]::Exists($backup)) {
            [IO.File]::Delete($backup)
        }
    }

}

write_utf8_atomic -Path $target -Content ($formatted.TrimEnd() + [Environment]::NewLine)
write_utf8_atomic -Path $fastflag_target -Content ($fastflag_formatted.TrimEnd() + [Environment]::NewLine)

Write-Host "Synced offsets for $($data.'Roblox Version') to $target"
Write-Host "Synced $($selected_offsets.Count) FastFlag offsets to $fastflag_target"
