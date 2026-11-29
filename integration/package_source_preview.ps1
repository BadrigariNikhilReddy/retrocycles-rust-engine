[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $ArenaEngineRoot,

    [Parameter(Mandatory = $true)]
    [string] $OriginalSourceRoot,

    [Parameter(Mandatory = $true)]
    [string] $CodeblocksRoot,

    [Parameter(Mandatory = $true)]
    [string] $WinlibsRoot,

    [Parameter(Mandatory = $true)]
    [string] $ThirdPartyArchiveRoot,

    [Parameter(Mandatory = $true)]
    [string] $OutputDirectory,

    [string] $PackageName = 'Retrocycles-Rust-Integration-Preview-eca770e-source'
)

$ErrorActionPreference = 'Stop'

$arena = (Resolve-Path -LiteralPath $ArenaEngineRoot).Path
$original = (Resolve-Path -LiteralPath $OriginalSourceRoot).Path
$codeblocks = (Resolve-Path -LiteralPath $CodeblocksRoot).Path
$winlibs = (Resolve-Path -LiteralPath $WinlibsRoot).Path
$thirdParty = (Resolve-Path -LiteralPath $ThirdPartyArchiveRoot).Path
$output = [System.IO.Path]::GetFullPath($OutputDirectory)
$stage = Join-Path $output $PackageName
$zip = Join-Path $output ($PackageName + '.zip')

$expectedRevisions = @{
    $original = 'c8489cf5cf43316ec04b55cddb2cfe5165e02ba3'
    $codeblocks = 'c633fa6599c888d92156648a882d76f3ca15b610'
    $winlibs = 'd03e20bf8973a6cbd1e0ecb47dd8333c5614b139'
}
foreach ($entry in $expectedRevisions.GetEnumerator()) {
    $actual = (git -C $entry.Key rev-parse HEAD).Trim()
    if ($actual -ne $entry.Value) {
        throw "Unexpected revision for $($entry.Key): $actual"
    }
}

if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}
New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage 'third-party') | Out-Null

git -C $arena archive --format=zip --output (Join-Path $stage 'arena-engine-source.zip') HEAD
git -C $original archive --format=zip --output (Join-Path $stage 'armagetronad-source.zip') HEAD
git -C $codeblocks archive --format=zip --output (Join-Path $stage 'build-codeblocks-source.zip') HEAD
git -C $winlibs archive --format=zip --output (Join-Path $stage 'winlibs-source.zip') HEAD

$requiredArchives = @(
    'SDL-1.2.14.tar.gz',
    'SDL_image-1.2.4.tar.gz',
    'SDL_mixer-1.2.6.tar.gz',
    'libiconv-1.9.1.tar.gz',
    'libxml2-2.6.20.tar.gz',
    'libpng-1.2.8.tar.gz',
    'zlib-1.2.3.tar.gz',
    'jpegsrc.v6b.tar.gz'
)
foreach ($archive in $requiredArchives) {
    $path = Join-Path $thirdParty $archive
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Required corresponding-source archive is missing: $archive"
    }
    Copy-Item -LiteralPath $path -Destination (Join-Path $stage 'third-party')
}

Copy-Item -LiteralPath (Join-Path $arena 'integration\BUILD-WINDOWS.md') -Destination $stage
Copy-Item -LiteralPath (Join-Path $arena 'integration\original-source.patch') -Destination $stage
Copy-Item -LiteralPath (Join-Path $arena 'integration\include\arena_engine_bridge.h') -Destination $stage

$manifestPath = Join-Path $stage 'MANIFEST-SHA256.txt'
$manifest = Get-ChildItem -LiteralPath $stage -Recurse -File |
    Where-Object { $_.FullName -ne $manifestPath } |
    Sort-Object FullName |
    ForEach-Object {
        $relative = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $relative"
    }
[System.IO.File]::WriteAllLines($manifestPath, $manifest, [System.Text.UTF8Encoding]::new($false))

Compress-Archive -LiteralPath $stage -DestinationPath $zip -CompressionLevel Optimal

[PSCustomObject]@{
    ZipPath = $zip
    ZipBytes = (Get-Item -LiteralPath $zip).Length
    ZipSha256 = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
}
