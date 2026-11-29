param(
    [Parameter(Mandatory)][string] $Package,
    [Parameter(Mandatory)][string] $Profile
)

$ErrorActionPreference = 'Stop'
$Package = (Resolve-Path -LiteralPath $Package).Path
New-Item -ItemType Directory -Force (Join-Path $Profile 'var') | Out-Null
$Profile = (Resolve-Path -LiteralPath $Profile).Path
$languageRoot = Join-Path $Package 'language'
$languageIndex = Join-Path $languageRoot 'languages.txt'
$selectedLanguage = 'British English'
$registered = foreach ($line in Get-Content -LiteralPath $languageIndex) {
    if ($line -match '^\s*include\s+(\S+)\s*$') {
        $name = $Matches[1]
        $file = Join-Path $languageRoot $name
        if ($name -eq 'custom.txt' -and !(Test-Path -LiteralPath $file)) { continue }
        $declaration = Get-Content -LiteralPath $file |
            Where-Object { $_ -match '^\s*language\s+' } | Select-Object -First 1
        if ($declaration) { $declaration -replace '^\s*language\s+', '' }
    }
}
if ($registered -cnotcontains $selectedLanguage -or
    !(Test-Path -LiteralPath (Join-Path $languageRoot 'english_base.txt') -PathType Leaf)) {
    throw "The extracted package cannot resolve $selectedLanguage and its base strings"
}
@('FIRST_USE 0', 'FULLSCREEN 0', 'SOUND_QUALITY 0', "LANGUAGE_FIRST $selectedLanguage", "LANGUAGE_SECOND $selectedLanguage") |
    Set-Content -Encoding ascii (Join-Path $Profile 'var/user.cfg')
$arguments = '--userdatadir "' + $Profile + '"'
$stdout = Join-Path $Package 'stdout.txt'
$session = (Get-Process -Id $PID).SessionId
$interactive = ($session -ne 0) -and [Environment]::UserInteractive
Write-Host "Smoke test runner session=$session interactive=$interactive"
$process = Start-Process -FilePath (Join-Path $Package 'Retrocycles.exe') -ArgumentList $arguments -WorkingDirectory $Profile -Environment @{ SDL_AUDIODRIVER = 'dummy' } -PassThru
try {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 500
        $process.Refresh()
        if ($process.HasExited) { throw "Game exited during startup with code $($process.ExitCode)" }
        $window = $process.MainWindowHandle
        $started = (Test-Path -LiteralPath $stdout) -and
            (Select-String -LiteralPath $stdout -SimpleMatch 'Trying to start sound.' -Quiet)
        if ($timer.Elapsed.TotalSeconds -ge 12 -and ($window -ne 0 -or (!$interactive -and $started))) {
            break
        }
    } while ($timer.Elapsed.TotalSeconds -lt 45)
    Write-Host "Game pid=$($process.Id) session=$($process.SessionId) window=$window title='$($process.MainWindowTitle)' startupLog=$started"
    if ($window -ne 0) {
        if (!$process.Responding) { throw 'The game window is not responding' }
    } elseif ($interactive -or !$started) {
        throw 'Game did not expose a main window or demonstrate startup on a non-interactive desktop'
    } else {
        Write-Host 'Game reached SDL sound initialization and remained alive for 12 seconds. Window verification requires an interactive desktop.'
    }
} finally {
    if (!$process.HasExited) {
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(5000)) {
            Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
            $null = $process.WaitForExit(5000)
        }
    }
    foreach ($log in 'stdout.txt', 'stderr.txt') {
        $path = Join-Path $Package $log
        if (Test-Path -LiteralPath $path) { Get-Content -LiteralPath $path -Tail 15 }
    }
    $process.Dispose()
}
