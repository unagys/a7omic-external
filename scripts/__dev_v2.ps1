$ErrorActionPreference = 'Stop'

$repo       = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$viteBin    = [IO.Path]::GetFullPath((Join-Path $repo 'apps/frontend\node_modules\.bin\vite.exe'))
$viteScript = [IO.Path]::GetFullPath((Join-Path $repo 'apps/frontend\node_modules\vite\bin\vite.js'))
$listener   = @(Get-NetTCPConnection -State Listen -LocalPort 1111 -ErrorAction SilentlyContinue | Select-Object -First 1)

if ($listener.Count -gt 0) {
    $process = Get-CimInstance Win32_Process -Filter "ProcessId = $($listener[0].OwningProcess)" -ErrorAction SilentlyContinue
    $executable = [string]$process.ExecutablePath
    $commandLine = [string]$process.CommandLine
    $isVite = $executable -ieq $viteBin -or
        $commandLine.IndexOf($viteScript, [StringComparison]::OrdinalIgnoreCase) -ge 0

    if ($isVite) {
        Write-Host '[dev] reusing the existing v2 web server on port 1111'
        exit 0
    }

    throw 'Port 1111 is already in use by another process.'
}

$bun = (Get-Command bun.cmd -ErrorAction Stop).Path
& $bun run --cwd apps/frontend dev
exit $LASTEXITCODE
