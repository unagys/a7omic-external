param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]] $InputArgs
)

$ErrorActionPreference = 'Stop'
$address = '127.0.0.1'
$port = 47631

function trim_value([string] $value) {
    $result = $value.Trim()
    if ($result.Length -ge 2) {
        $first = $result[0]
        $last = $result[$result.Length - 1]
        if (($first -eq '"' -and $last -eq '"') -or ($first -eq "'" -and $last -eq "'")) {
            return $result.Substring(1, $result.Length - 2)
        }
    }
    return $result
}

$raw = ($InputArgs -join ' ').Trim()
$title = $null
$description = $null

if ($InputArgs.Count -ge 3 -and $InputArgs[0] -eq 'notification') {
    $title = $InputArgs[1]
    $description = ($InputArgs[2..($InputArgs.Count - 1)] -join ' ')
} elseif ($raw -match '^notification\s*\(\s*(?<title>[^,]+?)\s*,\s*(?<description>.+?)\s*\)$') {
    $title = trim_value $Matches.title
    $description = trim_value $Matches.description
} else {
    Write-Error 'Usage: a7mc notification "title" "description"'
    exit 2
}

$title = trim_value $title
$description = trim_value $description
if ([string]::IsNullOrWhiteSpace($title) -or [string]::IsNullOrWhiteSpace($description)) {
    Write-Error 'Title and description cannot be empty.'
    exit 2
}

$payload = @{ title = $title; description = $description } | ConvertTo-Json -Compress
$client = [Net.Sockets.TcpClient]::new()

try {
    $connection = $client.ConnectAsync($address, $port)
    if (-not $connection.Wait(1500)) {
        throw 'Timed out connecting to Fatomic.'
    }
    $stream = $client.GetStream()
    $stream.ReadTimeout = 1500
    $bytes = [Text.Encoding]::UTF8.GetBytes($payload)
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Flush()
    $reader = [IO.StreamReader]::new($stream, [Text.Encoding]::UTF8, $false, 1024, $true)
    $response = $reader.ReadLine()
    $reader.Dispose()
    if ($response -eq 'roblox_inactive') {
        throw 'Roblox must be the foreground window before sending a notification.'
    }
    if ($response -eq 'backdrop_unavailable') {
        throw 'The live acrylic backdrop could not start.'
    }
    if ($response -ne 'ok') {
        throw 'Fatomic rejected the notification payload.'
    }
    Write-Output "Notification sent: $title"
} catch {
    Write-Error $_.Exception.Message
    exit 1
} finally {
    $client.Dispose()
}
