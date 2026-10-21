param(
  [string]$Version = "latest",
  [Nullable[long]]$VerifiedFrameCounter
)

$ErrorActionPreference = "Stop"
if ($PSVersionTable.PSVersion.Major -lt 7) {
    throw "Offset sync requires PowerShell 7 for case-sensitive JSON keys."
}

function map_properties {
    param($Map)
    foreach ($name in $Map.Keys) {
        [pscustomobject]@{ Name = $name; Value = $Map[$name] }
    }
}

function map_property {
    param($Map, [string]$Name)
    if ($null -ne $Map -and $Map.Contains($Name)) {
        [pscustomobject]@{ Name = $Name; Value = $Map[$Name] }
    }
}

function check_required_offsets {
    param($Data, [string]$BuildSource)

    $fields = [regex]::Matches($BuildSource, '\(\s*"[^"]+"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)')
    if ($fields.Count -eq 0) {
        throw "The build source has no required offset fields."
    }
    $missing = foreach ($field in $fields) {
        $group = $field.Groups[1].Value
        $key = $field.Groups[2].Value
        if (-not $Data.Offsets.Contains($group) -or -not $Data.Offsets[$group].Contains($key)) {
            "$group.$key"
        }
    }
    if (@($missing).Count -ne 0) {
        throw "The new Roblox build is missing required offsets: $($missing -join ', ')."
    }
}

$verified_frame_counters = @{
    "version-4310300497aa4917" = 16
    "version-f5a60436d48947d3" = 16
    "version-02c37bc51a384b8f" = 16
    "version-cec3ad5889b447cf" = 16
}
$metadata_url = "https://www.rbxoffsets.com/api/v1/windows/offsets/$Version"
$upstream_url = "https://offsets.imtheo.lol/offsets.json"
$client_url   = "https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer"
$repo_root    = Split-Path -Parent $PSScriptRoot
$target       = Join-Path $repo_root "apps/desktop\offsets\__offsets.json"
$fastflag_target = Join-Path $repo_root "apps/desktop\offsets\__fastflags.json"
$binary_hash_target = Join-Path $repo_root "apps/desktop\offsets\__binary_hashes.json"
$versions_root = Join-Path $repo_root "apps/desktop\offsets\versions"
$fastflag_assets = Join-Path $repo_root "apps/desktop\assets\fastflags"
$current_source = if (Test-Path -LiteralPath $target) {
    Get-Content -Raw -LiteralPath $target
} else {
    $null
}
$current_data = if ($null -ne $current_source) {
    $current_source | ConvertFrom-Json -AsHashtable
} else {
    $null
}
$current_fastflag_source = if (Test-Path -LiteralPath $fastflag_target) {
    Get-Content -Raw -LiteralPath $fastflag_target
} else {
    $null
}
$current_fastflag_data = if ($null -ne $current_fastflag_source) {
    $current_fastflag_source | ConvertFrom-Json -AsHashtable
} else {
    $null
}
$metadata     = Invoke-RestMethod -UseBasicParsing -Uri $metadata_url -TimeoutSec 30
$metadata_version = [string]$metadata.version
$root_data = $current_data
$root_fastflag_data = $current_fastflag_data
$root_source = $current_source
$root_fastflag_source = $current_fastflag_source
$binary_hash_source = Get-Content -Raw -LiteralPath $binary_hash_target
$binary_hash_data = $binary_hash_source | ConvertFrom-Json -AsHashtable
if ($Version -ne "latest" -and $null -ne $root_data -and $root_data."Roblox Version" -ne $metadata_version) {
    $target = Join-Path $versions_root "$metadata_version.json"
    $fastflag_target = Join-Path (Join-Path $versions_root "fastflags") "$metadata_version.json"
    $current_source = if (Test-Path -LiteralPath $target) { Get-Content -Raw -LiteralPath $target } else { $null }
    $current_data = if ($null -ne $current_source) { $current_source | ConvertFrom-Json -AsHashtable } else { $null }
    $current_fastflag_source = if (Test-Path -LiteralPath $fastflag_target) { Get-Content -Raw -LiteralPath $fastflag_target } else { $null }
    $current_fastflag_data = if ($null -ne $current_fastflag_source) { $current_fastflag_source | ConvertFrom-Json -AsHashtable } else { $null }
}
$verified_game_ids = @{
    "version-2366ba214ec740ca" = 384
}
$verified_velocities = @{
    "version-2366ba214ec740ca" = 564
    "version-4310300497aa4917" = 580
    # getter 0xdc plus reflected adapter 0x158 for this exact client.
    "version-02c37bc51a384b8f" = 564
    # getter 0xdc plus reflected adapter 0x158 for this exact client.
    "version-cec3ad5889b447cf" = 564
}
$source_url   = "https://www.rbxoffsets.com/api/v1/windows/offsets/$metadata_version/json"
$fastflag_url = "https://www.rbxoffsets.com/api/v1/windows/fflags/$metadata_version/json"
$response     = Invoke-WebRequest -UseBasicParsing -Uri $source_url -TimeoutSec 30
$data         = $response.Content | ConvertFrom-Json -AsHashtable
$upstream_response = Invoke-WebRequest -UseBasicParsing -Uri $upstream_url -TimeoutSec 30
$upstream_data = $upstream_response.Content | ConvertFrom-Json -AsHashtable
$fastflag_response = Invoke-WebRequest -UseBasicParsing -Uri $fastflag_url -TimeoutSec 30
$fastflag_data = $fastflag_response.Content | ConvertFrom-Json -AsHashtable
$client       = Invoke-RestMethod -UseBasicParsing -Uri $client_url -TimeoutSec 30

if (-not $data."Roblox Version" -or -not $data.Offsets) {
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
    if (
        $Version -ne "latest" -and
        $null -ne $current_data -and
        $null -ne $current_fastflag_data -and
        $current_data."Roblox Version" -eq $metadata_version -and
        $current_fastflag_data."Roblox Version" -eq $metadata_version
    ) {
        Write-Warning "The provider checksum for $metadata_version differs from its response. Retaining the existing version-specific snapshots."
        return
    }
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
    foreach ($group in (map_properties $upstream_data.Offsets)) {
        $mirror_group = map_property $data.Offsets $group.Name
        foreach ($key in (map_properties $group.Value)) {
            if (
                [long]$key.Value -ne 0 -and
                (
                    $null -eq $mirror_group -or
                    $null -eq (map_property $mirror_group.Value $key.Name) -or
                    $mirror_group.Value[$key.Name] -ne $key.Value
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

if ($verified_game_ids.ContainsKey($data."Roblox Version")) {
    # reflected getter and adapter resolve to 0x180 for this exact client.
    $data.Offsets.DataModel["GameId"] = $verified_game_ids[$data."Roblox Version"]
}
if ($verified_velocities.ContainsKey($data."Roblox Version")) {
    if ($null -eq $data.Offsets.LinearVelocity) {
        $data.Offsets["LinearVelocity"] = [ordered]@{}
    }
    $data.Offsets.LinearVelocity["VectorVelocity"] = $verified_velocities[$data."Roblox Version"]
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
    $data.Offsets.VisualEngine["FrameCounter"] = $frame_counter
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
    $source_group = map_property $data.Offsets $alias.SourceGroup
    $source_key = if ($null -ne $source_group) {
        map_property $source_group.Value $alias.SourceKey
    } else {
        $null
    }
    if ($null -eq $source_key) {
        throw "The downloaded offsets are missing $($alias.SourceGroup).$($alias.SourceKey)."
    }
    $target_group = map_property $data.Offsets $alias.TargetGroup
    if ($null -eq $target_group) {
        $data.Offsets[$alias.TargetGroup] = [ordered]@{}
        $target_group = map_property $data.Offsets $alias.TargetGroup
    }
    if ($null -eq (map_property $target_group.Value $alias.TargetKey)) {
        $target_group.Value[$alias.TargetKey] = $source_key.Value
    }
}

if ($null -ne $current_data) {
    foreach ($group in (map_properties $current_data.Offsets)) {
        $incoming_group = map_property $data.Offsets $group.Name
        if ($null -eq $incoming_group -and $current_data."Roblox Version" -eq $data."Roblox Version") {
            $data.Offsets[$group.Name] = $group.Value
            continue
        }
        foreach ($key in (map_properties $group.Value)) {
            if (
                $null -ne $incoming_group -and
                $null -eq (map_property $incoming_group.Value $key.Name) -and
                $current_data."Roblox Version" -eq $data."Roblox Version"
            ) {
                $incoming_group.Value[$key.Name] = $key.Value
            }
        }
    }
}
$build_source = Get-Content -Raw -LiteralPath (Join-Path $repo_root "apps/desktop/build/support.rs")
check_required_offsets -Data $data -BuildSource $build_source

if ($null -ne $current_data -and $current_data."Roblox Version" -eq $data."Roblox Version") {
    foreach ($group in (map_properties $current_data.Offsets)) {
        $incoming_group = map_property $data.Offsets $group.Name
        $ordered_group = [ordered]@{}
        foreach ($key in (map_properties $group.Value)) {
            $ordered_group[$key.Name] = $incoming_group.Value[$key.Name]
        }
        foreach ($key in (map_properties $incoming_group.Value)) {
            if (-not $ordered_group.Contains($key.Name)) {
                $ordered_group[$key.Name] = $key.Value
            }
        }
        $data.Offsets[$group.Name] = $ordered_group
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

$fastflag_count = $fastflag_offsets.Count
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

$resolved_names = @($required_names | Where-Object { $fastflag_offsets.Contains($_) })
$minimum_required = [Math]::Floor($required_names.Count * 0.9)
if (
    $resolved_names.Count -lt $minimum_required -or
    -not $fastflag_offsets.Contains("DebugDisplayFPS") -or
    -not $fastflag_offsets.Contains("DebugFRMQualityLevelOverride")
) {
    throw "The FastFlag dump resolves only $($resolved_names.Count) of $($required_names.Count) required values."
}

$selected_offsets = [ordered]@{}
foreach ($name in $resolved_names) {
    $selected_offsets[$name] = $fastflag_offsets[$name]
}
$missing_names = @($required_names | Where-Object { -not $fastflag_offsets.Contains($_) })
$missing_fastflag_keys = @()
if ($null -ne $current_fastflag_data) {
    foreach ($key in (map_properties $current_fastflag_data.Offsets)) {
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
    $current_fastflag_data.Offsets.Count -eq $selected_offsets.Count -and
    -not @((map_properties $current_fastflag_data.Offsets) | Where-Object { $selected_offsets[$_.Name] -ne $_.Value }) -and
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

if (-not $binary_hash_data.Contains($metadata_version)) {
    $manifest_url = "https://www.rbxoffsets.com/api/v1/windows/manifest/$metadata_version"
    $manifest = Invoke-RestMethod -UseBasicParsing -Uri $manifest_url -TimeoutSec 30
    $packages = @($manifest.packages | Where-Object { $_.fileName -ceq 'RobloxApp.zip' })
    if ($manifest.version -cne $metadata_version -or $packages.Count -ne 1 -or
        $packages[0].md5 -notmatch '^[0-9a-f]{32}$' -or
        [long]$packages[0].packedSize -le 0 -or [long]$packages[0].packedSize -gt 256MB) {
        throw "The official package manifest for $metadata_version is invalid."
    }

    $temp_root = Join-Path $repo_root 'work/offset-sync'
    [IO.Directory]::CreateDirectory($temp_root) | Out-Null
    $temp_zip = Join-Path $temp_root ("$metadata_version-$([Guid]::NewGuid().ToString('N')).zip")
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "https://setup.rbxcdn.com/$metadata_version-RobloxApp.zip" -OutFile $temp_zip -TimeoutSec 300
        if ((Get-Item -LiteralPath $temp_zip).Length -ne [long]$packages[0].packedSize) {
            throw "The RobloxApp.zip size differs from the package manifest."
        }
        $package_md5 = (Get-FileHash -LiteralPath $temp_zip -Algorithm MD5).Hash.ToLowerInvariant()
        if ($package_md5 -cne [string]$packages[0].md5) {
            throw "The RobloxApp.zip MD5 differs from the package manifest."
        }

        $zip = [IO.Compression.ZipFile]::OpenRead($temp_zip)
        try {
            $executables = @($zip.Entries | Where-Object { $_.FullName -ceq 'RobloxPlayerBeta.exe' })
            if ($executables.Count -ne 1 -or $executables[0].Length -le 0 -or $executables[0].Length -gt 256MB) {
                throw "RobloxApp.zip has no unique RobloxPlayerBeta.exe."
            }
            $stream = $executables[0].Open()
            $sha = [Security.Cryptography.SHA256]::Create()
            try {
                $executable_sha256 = [Convert]::ToHexString($sha.ComputeHash($stream)).ToLowerInvariant()
            } finally {
                $sha.Dispose()
                $stream.Dispose()
            }
        } finally {
            $zip.Dispose()
        }

        if (@($binary_hash_data.Values | Where-Object { $_.sha256 -ceq $executable_sha256 }).Count -ne 0) {
            throw "The executable SHA-256 is already assigned to another Roblox build."
        }
        $binary_hash_data[$metadata_version] = [ordered]@{
            sha256 = $executable_sha256
            package_md5 = $package_md5
        }
    } finally {
        if ([IO.File]::Exists($temp_zip)) {
            [IO.File]::Delete($temp_zip)
        }
    }
} elseif ($binary_hash_data[$metadata_version].sha256 -notmatch '^[0-9a-f]{64}$' -or
        $binary_hash_data[$metadata_version].package_md5 -notmatch '^[0-9a-f]{32}$') {
    throw "The stored executable hashes for $metadata_version are invalid."
}

$binary_hash_formatted = $binary_hash_data | ConvertTo-Json -Depth 5
if (($binary_hash_source | ConvertFrom-Json -AsHashtable | ConvertTo-Json -Depth 5 -Compress) -eq
    ($binary_hash_data | ConvertTo-Json -Depth 5 -Compress)) {
    $binary_hash_formatted = $binary_hash_source
}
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
    if ([IO.File]::Exists($Path) -and [IO.File]::ReadAllText($Path) -ceq $Content) {
        return
    }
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

$root_target = Join-Path $repo_root "apps/desktop\offsets\__offsets.json"
$root_fastflag_target = Join-Path $repo_root "apps/desktop\offsets\__fastflags.json"
if ($target -eq $root_target) {
    if ((Get-Content -Raw -LiteralPath $root_target) -ne $root_source -or
        (Get-Content -Raw -LiteralPath $root_fastflag_target) -ne $root_fastflag_source) {
        throw "The vendored offsets changed during sync. Retry after the other writer finishes."
    }
    if ($null -ne $root_data -and $root_data."Roblox Version" -ne $data."Roblox Version") {
        $archive = Join-Path $versions_root "$($root_data.'Roblox Version').json"
        if (Test-Path -LiteralPath $archive) {
            $archived = Get-Content -Raw -LiteralPath $archive | ConvertFrom-Json -AsHashtable
            if (($archived | ConvertTo-Json -Depth 100 -Compress) -ne ($root_data | ConvertTo-Json -Depth 100 -Compress)) {
                throw "Existing historical offset snapshot differs from the current vendored version."
            }
        } else {
            [IO.Directory]::CreateDirectory($versions_root) | Out-Null
            write_utf8_atomic -Path $archive -Content $root_source
        }
    }
    if ($null -ne $root_fastflag_data -and $root_fastflag_data."Roblox Version" -ne $normalized_fastflags."Roblox Version") {
        $archive = Join-Path (Join-Path $versions_root "fastflags") "$($root_fastflag_data.'Roblox Version').json"
        if (Test-Path -LiteralPath $archive) {
            $archived = Get-Content -Raw -LiteralPath $archive | ConvertFrom-Json -AsHashtable
            if (($archived | ConvertTo-Json -Depth 10 -Compress) -ne ($root_fastflag_data | ConvertTo-Json -Depth 10 -Compress)) {
                throw "Existing historical FastFlag snapshot differs from the current vendored version."
            }
        } else {
            [IO.Directory]::CreateDirectory((Split-Path -Parent $archive)) | Out-Null
            write_utf8_atomic -Path $archive -Content $root_fastflag_source
        }
    }
} else {
    [IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
    [IO.Directory]::CreateDirectory((Split-Path -Parent $fastflag_target)) | Out-Null
}

write_utf8_atomic -Path $target -Content ($formatted.TrimEnd() + [Environment]::NewLine)
write_utf8_atomic -Path $fastflag_target -Content ($fastflag_formatted.TrimEnd() + [Environment]::NewLine)
if ((Get-Content -Raw -LiteralPath $binary_hash_target) -cne $binary_hash_source) {
    throw "The executable hash registry changed during sync. Retry after the other writer finishes."
}
write_utf8_atomic -Path $binary_hash_target -Content ($binary_hash_formatted.TrimEnd() + [Environment]::NewLine)

Write-Host "Synced offsets for $($data.'Roblox Version') to $target"
Write-Host "Synced $($selected_offsets.Count) FastFlag offsets to $fastflag_target"
