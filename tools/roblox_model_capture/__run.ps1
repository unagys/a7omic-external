param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Model,
    [ValidateRange(0, 10000)]
    [int]$Index = 0,
    [int]$TargetPid,
    [string]$Username,
    [UInt64]$UserId,
    [string]$Output,
    [ValidateRange(0, 3600)]
    [int]$WaitSeconds = 600,
    [switch]$KeepWork
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function run_step {

    param(
        [string]$Command,
        [string[]]$Arguments
    )

    & $Command @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Command failed with exit code $LASTEXITCODE"
    }

}

function get_model {

    param(
        [string]$Selector,
        [int]$SelectedIndex,
        [string]$Destination,
        [int]$TimeoutSeconds,
        [int]$PinnedPid,
        [string]$ExpectedUsername,
        [UInt64]$ExpectedUserId,
        [switch]$RetainWork
    )

    $repo_root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../..")).Path
    $python    = (Get-Command python -ErrorAction Stop).Source
    $node      = (Get-Command node -ErrorAction Stop).Source
    $stamp     = Get-Date -Format "yyyyMMdd_HHmmss"
    $safe_name = ($Selector -replace '[^a-zA-Z0-9_.-]+', '_').Trim('_').ToLowerInvariant()
    if ([string]::IsNullOrWhiteSpace($safe_name)) {
        $safe_name = "model"
    }
    $work_root = Join-Path $repo_root "work/roblox_model_capture"
    $task_dir  = Join-Path $work_root "$stamp-$PID"

    $system_drive = Get-PSDrive -Name C
    $free_gib     = $system_drive.Free / 1GB
    if ($free_gib -lt 30) {
        throw ("C: has {0:N2} GiB free; the repository floor is 30 GiB" -f $free_gib)
    }

    if ([string]::IsNullOrWhiteSpace($Destination)) {
        $output_path = Join-Path $repo_root "outputs/roblox_models/${safe_name}_$stamp"
    } elseif ([IO.Path]::IsPathRooted($Destination)) {
        $output_path = [IO.Path]::GetFullPath($Destination)
    } else {
        $output_path = [IO.Path]::GetFullPath((Join-Path $repo_root $Destination))
    }

    if (Test-Path -LiteralPath $output_path) {
        $existing = Get-ChildItem -LiteralPath $output_path -Force | Select-Object -First 1
        if ($null -ne $existing) {
            throw "output directory is not empty: $output_path"
        }
    }

    $decoder = Join-Path $repo_root "apps/frontend/node_modules/three/examples/jsm/libs/draco/draco_decoder.js"
    if (-not (Test-Path -LiteralPath $decoder)) {
        throw "Three.js Draco decoder is missing. Install the existing apps/frontend dependencies first."
    }

    run_step $python @("-c", "import numpy; from PIL import Image")
    New-Item -ItemType Directory -Path $task_dir -Force | Out-Null

    $capture_path = Join-Path $task_dir "live_capture.json"
    $cache_path   = Join-Path $task_dir "cache_meshes.json"
    $matches_path = Join-Path $task_dir "mesh_matches.json"
    $completed    = $false

    try {
        $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
        while ($true) {
            $capture_arguments = @(
                (Join-Path $PSScriptRoot "__capture.py"),
                "--model", $Selector,
                "--index", $SelectedIndex,
                "--out", $capture_path
            )
            if ($PinnedPid -gt 0) {
                $capture_arguments += @("--pid", $PinnedPid)
            }
            if (-not [string]::IsNullOrWhiteSpace($ExpectedUsername) -or $ExpectedUserId -gt 0) {
                if ([string]::IsNullOrWhiteSpace($ExpectedUsername) -or $ExpectedUserId -eq 0) {
                    throw "Username and UserId must be provided together"
                }
                $capture_arguments += @("--username", $ExpectedUsername, "--user-id", $ExpectedUserId)
            }
            run_step $python $capture_arguments
            $capture = Get-Content -Raw -LiteralPath $capture_path | ConvertFrom-Json
            if ($null -ne $capture.model -and $capture.model.part_count -gt 0) {
                break
            }
            if ((Get-Date) -ge $deadline) {
                throw "model '$Selector' was not observed with 3D descendants"
            }
            Write-Host "waiting for model '$Selector'..."
            Start-Sleep -Seconds 5
        }

        run_step $node @((Join-Path $PSScriptRoot "__cache_meshes.cjs"), $cache_path)
        run_step $python @(
            (Join-Path $PSScriptRoot "__match.py"),
            "--capture", $capture_path,
            "--cache", $cache_path,
            "--out", $matches_path
        )
        run_step $node @(
            (Join-Path $PSScriptRoot "__export_model.cjs"),
            $capture_path,
            $matches_path,
            $cache_path,
            $output_path
        )
        run_step $python @((Join-Path $PSScriptRoot "__preview.py"), "--output", $output_path)

        $manifest = Join-Path $output_path "model.manifest.json"
        if (-not (Test-Path -LiteralPath $manifest)) {
            throw "capture finished without a model manifest"
        }

        $completed = $true
        Write-Host "model ready: $output_path"
    } finally {
        if ($completed -and -not $RetainWork) {
            $resolved_work = [IO.Path]::GetFullPath($work_root)
            $resolved_task = [IO.Path]::GetFullPath($task_dir)
            if (-not $resolved_task.StartsWith($resolved_work + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
                throw "refusing to clean an unexpected task directory: $resolved_task"
            }
            Remove-Item -LiteralPath $resolved_task -Recurse -Force
        } elseif (-not $completed) {
            Write-Warning "capture work retained for diagnosis: $task_dir"
        }
    }

}

get_model -Selector $Model -SelectedIndex $Index -Destination $Output -TimeoutSeconds $WaitSeconds -PinnedPid $TargetPid -ExpectedUsername $Username -ExpectedUserId $UserId -RetainWork:$KeepWork
