param(
  [string]$Version = "latest",
  [Nullable[long]]$VerifiedFrameCounter
)

$ErrorActionPreference = "Stop"

$verified_frame_counters = @{
    "version-4310300497aa4917" = 16
    "version-f5a60436d48947d3" = 16
}
$metadata_url = "https://www.rbxoffsets.com/api/v1/windows/offsets/$Version"
$upstream_url = "https://offsets.imtheo.lol/offsets.json"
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

function convert_offset_json {

    param(
        [Parameter(Mandatory = $true)]
        [string]$Content
    )

    Add-Type -AssemblyName System.Web.Extensions
    $serializer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
    $serializer.MaxJsonLength = [int]::MaxValue
    $root = $serializer.DeserializeObject($Content)
    $pending = New-Object 'System.Collections.Generic.Stack[object]'
    $pending.Push($root)

    while ($pending.Count -gt 0) {
        $token = $pending.Pop()
        if ($token -is [System.Collections.IDictionary]) {
            $seen = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([StringComparer]::OrdinalIgnoreCase)
            foreach ($key in @($token.Keys)) {
                $previous = $null
                if ($seen.TryGetValue($key, [ref]$previous)) {
                    if ($serializer.Serialize($token[$previous]) -ne $serializer.Serialize($token[$key])) {
                        throw "The downloaded offsets contain conflicting keys $previous and $key."
                    }
                    [void]$token.Remove($key)
                } else {
                    $seen.Add($key, $key)
                    $pending.Push($token[$key])
                }
            }
        } elseif ($token -is [array]) {
            foreach ($item in $token) {
                $pending.Push($item)
            }
        }
    }

    return ($serializer.Serialize($root) | ConvertFrom-Json)
}
$metadata     = Invoke-RestMethod -UseBasicParsing -Uri $metadata_url -TimeoutSec 30
$metadata_version = [string]$metadata.version
$source_url   = "https://www.rbxoffsets.com/api/v1/windows/offsets/$metadata_version/json"
$response     = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
$data         = convert_offset_json $response.Content
$upstream_response = Invoke-WebRequest -UseBasicParsing -Uri $upstream_url -TimeoutSec 30
$upstream_data = $upstream_response.Content | ConvertFrom-Json
$fastflag_response = Invoke-WebRequest -UseBasicParsing -Uri $fastflag_url -TimeoutSec 30
$fastflag_data = $fastflag_response.Content | ConvertFrom-Json
$client       = Invoke-RestMethod -UseBasicParsing -Uri $client_url -TimeoutSec 30

if ($data -isnot [pscustomobject] -or -not $data."Roblox Version" -or -not $data.Offsets) {
    throw "The downloaded offsets file has an invalid schema."
}
if (-not $upstream_data."Roblox Version" -or -not $upstream_data.Offsets) {
    throw "The upstream offsets file has an invalid schema."
}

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

$json_files = @($metadata.files | Where-Object { $_.format -eq "json" })
if ($json_files.Count -ne 1 -or $json_files[0].sha256 -notmatch '^[0-9a-f]{64}$') {
    throw "The offset metadata does not contain one valid JSON checksum."
}
$expected_hash = [string]$json_files[0].sha256
$sha256        = [Security.Cryptography.SHA256]::Create()
try {
    $bytes       = [Text.Encoding]::UTF8.GetBytes($response.Content)
    $actual_hash = ([BitConverter]::ToString($sha256.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()
} finally {
    $sha256.Dispose()
}

if (-not $expected_hash) {
    throw "The downloaded offsets checksum is invalid."
}
if ($actual_hash -ne $expected_hash) {
    $confirm_response = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
    $confirm_hash = $null
    $confirm_sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $confirm_bytes = [Text.Encoding]::UTF8.GetBytes($confirm_response.Content)
        $confirm_hash = ([BitConverter]::ToString($confirm_sha256.ComputeHash($confirm_bytes))).Replace("-", "").ToLowerInvariant()
    } finally {
        $confirm_sha256.Dispose()
    }
    if ($confirm_hash -ne $actual_hash -or $upstream_data."Roblox Version" -ne $metadata_version) {
        throw "The downloaded offsets checksum is invalid."
    }

    $upstream_mismatches = @()
    foreach ($group in $upstream_data.Offsets.PSObject.Properties) {
        $mirror_group = $data.Offsets.PSObject.Properties[$group.Name]
        foreach ($key in $group.Value.PSObject.Properties) {
            if (
                [long]$key.Value -ne 0 -and
                (
                    $null -eq $mirror_group -or
                    $null -eq $mirror_group.Value.PSObject.Properties[$key.Name] -or
                    $mirror_group.Value.PSObject.Properties[$key.Name].Value -ne $key.Value
                )
            ) {
                $upstream_mismatches += "$($group.Name).$($key.Name)"
            }
        }
    }
    if ($upstream_mismatches.Count -ne 0) {
        throw "The offset mirror disagrees with upstream: $($upstream_mismatches -join ', ')."
    }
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
        $frame_counter = 0
    }
    if ([long]$frame_counter -lt 0 -or [long]$frame_counter -gt 0xffff) {
        throw "VisualEngine.FrameCounter must be a 16-bit offset."
    }
    $data.Offsets.VisualEngine | Add-Member -NotePropertyName "FrameCounter" -NotePropertyValue $frame_counter
}

$legacy_offset_aliases = @(
    @{ TargetGroup = "MeshContentProvider"; TargetKey = "Cache"; SourceGroup = "MeshContentProvider"; SourceKey = "LRUHolder" }
    @{ TargetGroup = "MeshContentProvider"; TargetKey = "LRUCache"; SourceGroup = "LRUHolder"; SourceKey = "MemEnforcedLRUCache" }
    @{ TargetGroup = "MeshContentProvider"; TargetKey = "MeshData"; SourceGroup = "CachedItem"; SourceKey = "FileMeshData" }
    @{ TargetGroup = "MeshContentProvider"; TargetKey = "ToMeshData"; SourceGroup = "LRUNode"; SourceKey = "CachedItem" }
    @{ TargetGroup = "MeshContentProvider"; TargetKey = "AssetID"; SourceGroup = "LRUNode"; SourceKey = "AssetID" }
    @{ TargetGroup = "MeshData"; TargetKey = "FaceEnd"; SourceGroup = "FileMeshData"; SourceKey = "FacesEnd" }
    @{ TargetGroup = "MeshData"; TargetKey = "FaceStart"; SourceGroup = "FileMeshData"; SourceKey = "Faces" }
    @{ TargetGroup = "MeshData"; TargetKey = "VertexEnd"; SourceGroup = "FileMeshData"; SourceKey = "VerticesEnd" }
    @{ TargetGroup = "MeshData"; TargetKey = "VertexStart"; SourceGroup = "FileMeshData"; SourceKey = "Vertices" }
)
foreach ($alias in $legacy_offset_aliases) {
    $source_group = $data.Offsets.PSObject.Properties[$alias.SourceGroup]
    $source_key = if ($null -ne $source_group) {
        $source_group.Value.PSObject.Properties[$alias.SourceKey]
    } else {
        $null
    }
    if ($null -eq $source_key) {
        throw "The downloaded offsets are missing $($alias.SourceGroup).$($alias.SourceKey)."
    }
    $target_group = $data.Offsets.PSObject.Properties[$alias.TargetGroup]
    if ($null -eq $target_group) {
        $data.Offsets | Add-Member -NotePropertyName $alias.TargetGroup -NotePropertyValue ([pscustomobject]@{})
        $target_group = $data.Offsets.PSObject.Properties[$alias.TargetGroup]
    }
    if ($null -eq $target_group.Value.PSObject.Properties[$alias.TargetKey]) {
        $target_group.Value | Add-Member -NotePropertyName $alias.TargetKey -NotePropertyValue $source_key.Value
    }
}

if ($null -ne $current_data -and $current_data."Roblox Version" -eq $data."Roblox Version") {
    foreach ($group in $current_data.Offsets.PSObject.Properties) {
        $incoming_group = $data.Offsets.PSObject.Properties[$group.Name]
        if ($null -eq $incoming_group) {
            $data.Offsets | Add-Member -NotePropertyName $group.Name -NotePropertyValue $group.Value
            continue
        }
        foreach ($key in $group.Value.PSObject.Properties) {
            if (
                $null -ne $incoming_group -and
                $null -eq $incoming_group.Value.PSObject.Properties[$key.Name]
            ) {
                $incoming_group.Value | Add-Member -NotePropertyName $key.Name -NotePropertyValue $key.Value
            }
        }
    }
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
            } elseif ($required_names -contains $key.Name) {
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
