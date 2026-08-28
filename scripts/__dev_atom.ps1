$ErrorActionPreference = 'Stop'

$repo       = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$viteBin    = [IO.Path]::GetFullPath((Join-Path $repo 'node_modules\.bin\vite.exe'))
$viteScript = [IO.Path]::GetFullPath((Join-Path $repo 'node_modules\vite\bin\vite.js'))
$v2ViteBin  = [IO.Path]::GetFullPath((Join-Path $repo 'v2_ui_beta\node_modules\.bin\vite.exe'))
$v2ViteScript = [IO.Path]::GetFullPath((Join-Path $repo 'v2_ui_beta\node_modules\vite\bin\vite.js'))
$targetExe  = [IO.Path]::GetFullPath((Join-Path $repo 'src-tauri\target\debug\fatomic.exe'))
$tauriBin   = [IO.Path]::GetFullPath((Join-Path $repo 'node_modules\.bin\tauri.exe'))
$launcher   = Join-Path $repo 'scripts\__dev_a7mc.ps1'
$powershell = (Get-Command powershell.exe -ErrorAction Stop).Path

function get_listener_process {

    param([int]$port)

    $connection = @(Get-NetTCPConnection -State Listen -LocalPort $port -ErrorAction SilentlyContinue | Select-Object -First 1)
    if ($connection.Count -eq 0) {
        return $null
    }

    return Get-CimInstance Win32_Process -Filter "ProcessId = $($connection[0].OwningProcess)" -ErrorAction SilentlyContinue
}

function is_vite_process {

    param(
        [object]$process,
        [string]$bin,
        [string]$script
    )

    if ($null -eq $process) {
        return $false
    }

    $executable = [string]$process.ExecutablePath
    $commandLine = [string]$process.CommandLine
    return $executable -ieq $bin -or
        $commandLine.IndexOf($script, [StringComparison]::OrdinalIgnoreCase) -ge 0
}

function get_descendant_ids {

    param(
        [object[]]$snapshot,
        [int]$parentId
    )

    $children = @($snapshot | Where-Object { $_.ParentProcessId -eq $parentId })
    foreach ($child in $children) {
        @(get_descendant_ids -snapshot $snapshot -parentId $child.ProcessId)
        $child.ProcessId
    }
}

function get_process_tree_ids {

    param(
        [object[]]$snapshot,
        [int]$rootId
    )

    $ids = @(get_descendant_ids -snapshot $snapshot -parentId $rootId)
    $ids += $rootId
    return @($ids | Select-Object -Unique)
}

function stop_process_tree {

    param(
        [object[]]$snapshot,
        [int]$rootId
    )

    foreach ($id in (get_process_tree_ids -snapshot $snapshot -rootId $rootId)) {
        Stop-Process -Id $id -Force -ErrorAction SilentlyContinue
    }
}

function find_dev_root {

    param(
        [object[]]$snapshot,
        [object]$process
    )

    $current = $process
    $root = $process
    while ($null -ne $current) {
        $parent = @($snapshot | Where-Object { $_.ProcessId -eq $current.ParentProcessId } | Select-Object -First 1)
        if ($parent.Count -eq 0) {
            break
        }

        $commandLine = [string]$parent[0].CommandLine
        if ($commandLine.IndexOf('run app:dev', [StringComparison]::OrdinalIgnoreCase) -ge 0 -or
            $commandLine.IndexOf('__dev_a7mc.ps1', [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            $root = $parent[0]
        }
        $current = $parent[0]
    }

    return $root
}

function stop_existing_dev_stack {

    $snapshot = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)
    $roots = @()
    $apps = @($snapshot | Where-Object {
        [string]$_.ExecutablePath -ieq $targetExe
    })

    foreach ($app in $apps) {
        $roots += find_dev_root -snapshot $snapshot -process $app
    }

    $tauriProcesses = @($snapshot | Where-Object {
        $commandLine = [string]$_.CommandLine
        $executable = [string]$_.ExecutablePath
        ($executable -ieq $tauriBin -or
            $commandLine.IndexOf('@tauri-apps\\cli\\tauri.js', [StringComparison]::OrdinalIgnoreCase) -ge 0) -and
        $commandLine.IndexOf('tauri_v2.conf.json', [StringComparison]::OrdinalIgnoreCase) -ge 0
    })
    $roots += $tauriProcesses

    $ids = @()
    foreach ($root in $roots) {
        $ids += get_process_tree_ids -snapshot $snapshot -rootId $root.ProcessId
    }
    $ids = @($ids | Select-Object -Unique)

    if ($ids.Count -gt 0) {
        Write-Host "[atom] stopping the existing Fatomic dev stack ($($ids.Count) processes)"
        foreach ($root in $roots) {
            stop_process_tree -snapshot $snapshot -rootId $root.ProcessId
        }
        Start-Sleep -Milliseconds 500
    }
}

function stop_vite_server {

    param(
        [int]$port,
        [string]$bin,
        [string]$script
    )

    $process = get_listener_process -port $port
    if ($null -eq $process) {
        return
    }
    if (-not (is_vite_process -process $process -bin $bin -script $script)) {
        throw "Port $port is already in use by another process."
    }

    $snapshot = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)
    $root = $process
    $current = $process
    while ($null -ne $current) {
        $parent = @($snapshot | Where-Object { $_.ProcessId -eq $current.ParentProcessId } | Select-Object -First 1)
        if ($parent.Count -eq 0 -or
            -not (is_vite_process -process $parent[0] -bin $bin -script $script)) {
            break
        }
        $root = $parent[0]
        $current = $parent[0]
    }

    Write-Host "[atom] stopping the existing web server on port $port"
    stop_process_tree -snapshot $snapshot -rootId $root.ProcessId
}

function wait_for_target_exit {

    $deadline = (Get-Date).AddSeconds(5)
    do {
        $process = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object {
            [string]$_.ExecutablePath -ieq $targetExe
        })
        if ($process.Count -eq 0) {
            return
        }
        Start-Sleep -Milliseconds 200
    } while ((Get-Date) -lt $deadline)

    throw 'The existing debug app did not exit before the new development build started.'
}

function stop_owned_web {

    $snapshot = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)
    $roots = @($snapshot | Where-Object {
        (is_vite_process -process $_ -bin $viteBin -script $viteScript)
    })
    $ids = @()

    foreach ($root in $roots) {
        $ids += @(get_descendant_ids -snapshot $snapshot -parentId $root.ProcessId)
        $ids += $root.ProcessId
    }

    foreach ($id in ($ids | Select-Object -Unique)) {
        Stop-Process -Id $id -Force -ErrorAction SilentlyContinue
    }
}

if (-not (Test-Path -LiteralPath $viteBin -PathType Leaf)) {
    throw 'Vite is missing. Run bun install before starting development mode.'
}

if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) {
    throw 'The desktop development launcher is missing.'
}

stop_existing_dev_stack
stop_vite_server -port 1111 -bin $v2ViteBin -script $v2ViteScript
stop_vite_server -port 1420 -bin $viteBin -script $viteScript
wait_for_target_exit

$webProcess = $null
$webOwned = $false
$exitCode = 1

try {
    $existingWeb = get_listener_process -port 1420
    if ($null -ne $existingWeb) {
        if (-not (is_vite_process -process $existingWeb -bin $viteBin -script $viteScript)) {
            throw 'Port 1420 is already in use by another process.'
        }

        Write-Host '[atom] reusing the existing root web server on port 1420'
    } else {
        $webProcess = Start-Process -FilePath $viteBin -WorkingDirectory $repo -WindowStyle Hidden -PassThru
        $webOwned = $true
        $deadline = (Get-Date).AddSeconds(10)
        do {
            Start-Sleep -Milliseconds 200
            $existingWeb = get_listener_process -port 1420
        } while ($null -eq $existingWeb -and (Get-Date) -lt $deadline)

        if ($null -eq $existingWeb) {
            $webProcess.Refresh()
            $exit = if ($webProcess.HasExited) { $webProcess.ExitCode } else { 'unknown' }
            throw "Root web server did not start on port 1420 (exit code $exit)."
        }

        if (-not (is_vite_process -process $existingWeb -bin $viteBin -script $viteScript)) {
            throw 'Port 1420 was claimed by another process while starting the root web server.'
        }
    }

    Write-Host '[atom] root web: http://localhost:1420'
    Write-Host '[atom] desktop app + v2 web: starting'

    & $powershell -NoLogo -NoProfile -ExecutionPolicy Bypass -File $launcher
    $exitCode = $LASTEXITCODE
} finally {
    if ($webOwned) {
        stop_owned_web
    }
}

exit $exitCode
