param([Parameter(Mandatory)][string] $Installer, [Parameter(Mandatory)][string] $Manifest)

$ErrorActionPreference = 'Stop'
$Installer = (Resolve-Path -LiteralPath $Installer).Path
$root = Join-Path $env:RUNNER_TEMP "Retrocycles installer test $([guid]::NewGuid())"
$install = Join-Path $root 'Installed Game'
New-Item -ItemType Directory -Path $root | Out-Null
$desktop = Join-Path ([Environment]::GetFolderPath('CommonDesktopDirectory')) 'Retrocycles Integration Preview.lnk'
$menu = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Retrocycles Integration Preview/Retrocycles.lnk'
$manifestLines = Get-Content -LiteralPath $Manifest
$exe = Join-Path $install 'Retrocycles.exe'
$uninstall = Join-Path $install 'unins000.exe'
$silent = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'

function Invoke-Setup([string] $Path, [string] $Arguments) {
    $process = Start-Process -FilePath $Path -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    try {
        if (!$process.WaitForExit(60000)) {
            $process.Kill($true)
            throw "Timed out running $Path"
        }
        if ($process.ExitCode -ne 0) { throw "$Path exited with code $($process.ExitCode)" }
    } finally { $process.Dispose() }
}

try {
    Invoke-Setup $Installer "$silent /SP- /DIR=`"$install`""
    foreach ($line in $manifestLines) {
        $hash, $relative = $line -split '  ', 2
        $file = Join-Path $install $relative
        if ((Get-FileHash -LiteralPath $file).Hash -ine $hash) { throw "Installed file mismatch: $relative" }
    }
    if ((Get-FileHash -LiteralPath (Join-Path $install 'MANIFEST-SHA256.txt')).Hash -ne
        (Get-FileHash -LiteralPath $Manifest).Hash) { throw 'Installed manifest differs from the portable manifest' }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($shortcutPath in $desktop, $menu) {
        if (!(Test-Path -LiteralPath $shortcutPath -PathType Leaf)) { throw "Missing shortcut: $shortcutPath" }
        $shortcut = $shell.CreateShortcut($shortcutPath)
        if ($shortcut.TargetPath -ine $exe -or $shortcut.WorkingDirectory -ine $install) {
            throw "Incorrect target or working directory: $shortcutPath"
        }
    }
    $registered = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\RetrocyclesRustIntegrationPreview_is1',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\RetrocyclesRustIntegrationPreview_is1' -ErrorAction SilentlyContinue
    if (!$registered -or $registered.UninstallString -notlike "*$uninstall*") { throw 'Uninstaller registration is missing or incorrect' }
    & "$PSScriptRoot/test_windows_launch.ps1" -Package $install -Profile (Join-Path $root 'Separate Profile')
} finally {
    if (Test-Path -LiteralPath $uninstall) {
        Invoke-Setup $uninstall $silent
        # Inno removes its original uninstaller from a temporary process.
        $deadline = [DateTime]::UtcNow.AddSeconds(15)
        while ((Test-Path -LiteralPath $uninstall) -and [DateTime]::UtcNow -lt $deadline) {
            Start-Sleep -Milliseconds 250
        }
    }
}
foreach ($line in $manifestLines) {
    $relative = ($line -split '  ', 2)[1]
    if (Test-Path -LiteralPath (Join-Path $install $relative)) { throw "Uninstall left installed file: $relative" }
}
foreach ($path in $desktop, $menu, $uninstall, (Join-Path $install 'MANIFEST-SHA256.txt')) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left $path" }
}
Write-Host 'Verified silent install, installed manifest, both shortcuts, independent launch, and uninstall.'
