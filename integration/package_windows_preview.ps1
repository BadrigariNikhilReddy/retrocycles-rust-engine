[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $ClientExe,

    [Parameter(Mandatory = $true)]
    [string] $RuntimeRoot,

    [Parameter(Mandatory = $true)]
    [string] $OriginalSourceRoot,

    [Parameter(Mandatory = $true)]
    [string] $WinlibsRoot,

    [Parameter(Mandatory = $true)]
    [string] $ThirdPartySourceRoot,

    [Parameter(Mandatory = $true)]
    [string] $OutputDirectory,

    [ValidatePattern('^[0-9a-f]{40}$')]
    [string] $BuildRevision = (git -C $PSScriptRoot rev-parse HEAD),

    [string] $PackageName = 'Retrocycles-Rust-Integration-Preview-eca770e-win32'
)

$ErrorActionPreference = 'Stop'

$client = (Resolve-Path -LiteralPath $ClientExe).Path
$runtime = (Resolve-Path -LiteralPath $RuntimeRoot).Path
$source = (Resolve-Path -LiteralPath $OriginalSourceRoot).Path
$winlibs = (Resolve-Path -LiteralPath $WinlibsRoot).Path
$thirdParty = (Resolve-Path -LiteralPath $ThirdPartySourceRoot).Path
$output = [System.IO.Path]::GetFullPath($OutputDirectory)
$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$templateRoot = Join-Path $scriptRoot 'package'
$stage = Join-Path $output $PackageName
$zip = Join-Path $output ($PackageName + '.zip')

$requiredRuntimeFiles = @(
    'SDL.dll',
    'SDL_image.dll',
    'SDL_mixer.dll',
    'iconv.dll',
    'jpeg.dll',
    'libpng13.dll',
    'libxml2.dll',
    'zlib1.dll'
)
$requiredDataDirectories = @(
    'config',
    'language',
    'models',
    'resource',
    'sound',
    'textures'
)

foreach ($file in $requiredRuntimeFiles) {
    if (-not (Test-Path -LiteralPath (Join-Path $runtime $file) -PathType Leaf)) {
        throw "Required runtime library is missing: $file"
    }
}
foreach ($directory in $requiredDataDirectories) {
    if (-not (Test-Path -LiteralPath (Join-Path $runtime $directory) -PathType Container)) {
        throw "Required data directory is missing: $directory"
    }
}

if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}

New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage 'licenses') | Out-Null

Copy-Item -LiteralPath $client -Destination (Join-Path $stage 'Retrocycles.exe')
foreach ($file in $requiredRuntimeFiles) {
    Copy-Item -LiteralPath (Join-Path $runtime $file) -Destination $stage
}
foreach ($directory in $requiredDataDirectories) {
    Copy-Item -LiteralPath (Join-Path $runtime $directory) -Destination $stage -Recurse
}

# The installed Retrocycles title image is not present in the pinned source
# tree. Use the source-controlled upstream title instead of packaging that
# installation-specific branding file.
$installedTitle = Join-Path $stage 'textures\title.png'
if (Test-Path -LiteralPath $installedTitle) {
    Remove-Item -LiteralPath $installedTitle -Force
}
Copy-Item -LiteralPath (Join-Path $source 'textures\title.jpg') -Destination (Join-Path $stage 'textures\title.jpg') -Force

$readme = Get-Content -LiteralPath (Join-Path $templateRoot 'README.txt') -Raw
$readme.Replace('@BUILD_REVISION@', $BuildRevision) |
    Set-Content -LiteralPath (Join-Path $stage 'README.txt') -Encoding utf8 -NoNewline
Copy-Item -LiteralPath (Join-Path $templateRoot 'THIRD_PARTY_NOTICES.txt') -Destination $stage
Copy-Item -LiteralPath (Join-Path $templateRoot 'CORRESPONDING_SOURCE.txt') -Destination $stage
Copy-Item -LiteralPath (Join-Path $source 'COPYING.txt') -Destination (Join-Path $stage 'licenses\GPL-2.0.txt')
Copy-Item -LiteralPath (Join-Path $source 'AUTHORS') -Destination (Join-Path $stage 'licenses\AUTHORS.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'SDL-1.2.14\COPYING') -Destination (Join-Path $stage 'licenses\SDL-1.2.14-LGPL-2.1.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'SDL_image-1.2.4\COPYING') -Destination (Join-Path $stage 'licenses\SDL_image-1.2.4-LGPL-2.0.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'SDL_mixer-1.2.6\COPYING') -Destination (Join-Path $stage 'licenses\SDL_mixer-1.2.6-LGPL-2.0.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'libiconv-1.9.1\COPYING.LIB') -Destination (Join-Path $stage 'licenses\libiconv-1.9.1-LGPL-2.1.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'libxml2-2.6.20\Copyright') -Destination (Join-Path $stage 'licenses\libxml2-2.6.20-MIT.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'zlib-1.2.3\README') -Destination (Join-Path $stage 'licenses\zlib-1.2.3.txt')
Copy-Item -LiteralPath (Join-Path $thirdParty 'jpeg-6b\README') -Destination (Join-Path $stage 'licenses\IJG-JPEG-6b.txt')

$pngHeader = Join-Path $winlibs 'SDL_image\VisualC\graphics\include\png.h'
$pngLines = Get-Content -LiteralPath $pngHeader
$pngNotice = $pngLines[137..219]
[System.IO.File]::WriteAllLines(
    (Join-Path $stage 'licenses\libpng-1.2.8.txt'),
    $pngNotice,
    [System.Text.UTF8Encoding]::new($false)
)

$manifestPath = Join-Path $stage 'MANIFEST-SHA256.txt'
$manifest = Get-ChildItem -LiteralPath $stage -Recurse -File -Force |
    Where-Object { $_.FullName -ne $manifestPath } |
    Sort-Object FullName |
    ForEach-Object {
        $relative = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $relative"
    }
[System.IO.File]::WriteAllLines($manifestPath, $manifest, [System.Text.UTF8Encoding]::new($false))

[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $true)

[PSCustomObject]@{
    PackageDirectory = $stage
    ZipPath = $zip
    ZipBytes = (Get-Item -LiteralPath $zip).Length
    ZipSha256 = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
}
