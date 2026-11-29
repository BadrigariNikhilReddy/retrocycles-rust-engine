# Build the Retrocycles Windows client

Run these commands in PowerShell from the repository root. The build uses Python
3.9 or later, Ninja, 32-bit MinGW GCC and the Rust `i686-pc-windows-gnu`
target. The tested C++ compiler is MinGW.org GCC 6.3.0 (or the MSYS2
`mingw-w64-i686-gcc` package used by CI). Use `--mingw` to point at its `bin`
directory and `--ninja` to specify Ninja when needed.

The original Windows build manifest and headers come from the two revisions
pinned in Retrocycles' original build pipeline. The original SDL DLLs
provide its audio, rendering and window behavior.

```powershell
# The CI workflow fetches these automatically in the upstream/ directory.
# They are listed here for reference only.
git clone https://gitlab.com/armagetronad/build_codeblocks.git upstream/build-codeblocks
git -C upstream/build-codeblocks checkout --detach c633fa6599c888d92156648a882d76f3ca15b610
git clone https://gitlab.com/armagetronad/winlibs.git upstream/winlibs
git -C upstream/winlibs checkout --detach d03e20bf8973a6cbd1e0ecb47dd8333c5614b139
```

The pinned original source revision is
`c8489cf5cf43316ec04b55cddb2cfe5165e02ba3`. The integration patch is
applied directly to the upstream checkout (no separate worktree needed).

```powershell
$patch = (Resolve-Path 'integration/original-source.patch').Path
git -C upstream/armagetronad apply --check $patch
git -C upstream/armagetronad apply $patch
New-Item -ItemType Directory -Force upstream/armagetronad/integration/include | Out-Null
Copy-Item -LiteralPath integration/include/arena_engine_bridge.h -Destination upstream/armagetronad/integration/include/
```

```powershell
rustup target add i686-pc-windows-gnu
cargo build --manifest-path integration/bridge/Cargo.toml --release --target i686-pc-windows-gnu --locked

$mingw = "C:/MinGW/bin"  # or the MSYS2 mingw32/bin path from msys2/setup-msys2
$env:PATH = "$mingw;$env:PATH"

$buildArgs = @(
    '--source', 'upstream/armagetronad'
    '--build', 'build/integrated-client'
    '--codeblocks', 'upstream/build-codeblocks'
    '--winlibs', 'upstream/winlibs'
    '--runtime', 'upstream/runtime'
    '--mingw', $mingw
    '--ninja', (Join-Path $mingw 'ninja.exe')
    '--output', 'Retrocycles.exe'
    '--overlay-source', 'upstream/armagetronad'
    '--overlay', 'src/engine/eGrid.cpp'
    '--define', 'HAVE_ARENA_ENGINE_BRIDGE=1'
    '--cxx-flag=-msse2', '--cxx-flag=-mfpmath=sse'
    '--link', 'target/i686-pc-windows-gnu/release/libretrocycles_arena_bridge.a'
    '--link-flag=-lwinmm', '--link-flag=-lgdiplus', '--link-flag=-luserenv'
    '--link-flag=-lws2_32', '--link-flag=-lntdll'
)
python integration/build_windows.py @buildArgs

if (-not (Test-Path build/integrated-client/Retrocycles.exe)) {
    throw 'Integrated client was not produced'
}
$symbols = & (Join-Path $mingw 'objdump.exe') -t build/integrated-client/Retrocycles.exe
if ($symbols -notmatch 'arena_checked_half_edge_intersection' -or
    $symbols -notmatch 'arena_unchecked_half_edge_intersection') {
    throw 'Integrated client does not contain both Rust bridge symbols'
}
```

For a rebuild from the proposed GitHub Release assets, extract the binary ZIP
and use its top-level directory as `--runtime`. It contains the audited x86 DLLs
needed to create the SDL import libraries. The original executable in that
directory is only an output/reference binary and is not used as compiler input.
The packaged data directories may also be used for the subsequent launch test.

The build writes `Retrocycles.exe` in `build/integrated-client`.

For local testing, package the binary with the runtime DLLs and resources:

```powershell
# This uses the same packaging scripts as CI.
./integration/package_windows_preview.ps1 `
    -ClientExe build/integrated-client/Retrocycles.exe `
    -RuntimeRoot upstream/runtime `
    -OriginalSourceRoot upstream/armagetronad `
    -WinlibsRoot upstream/winlibs `
    -ThirdPartySourceRoot upstream/third-party/extracted `
    -OutputDirectory dist

./integration/package_source_preview.ps1 `
    -ArenaEngineRoot . `
    -OriginalSourceRoot upstream/armagetronad `
    -CodeblocksRoot upstream/build-codeblocks `
    -WinlibsRoot upstream/winlibs `
    -ThirdPartyArchiveRoot upstream/third-party `
    -OutputDirectory dist
```

Verify the packages:

```powershell
$dist = Resolve-Path dist
$sums = Get-Content (Join-Path $dist 'SHA256SUMS.txt')
foreach ($line in $sums) {
    $parts = $line -split '  ', 2
    $actual = (Get-FileHash (Join-Path $dist $parts[1]) -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $parts[0]) { throw "Release checksum mismatch: $($parts[1])" }
}

# Test extraction and independent launch
$test = Join-Path $env:TEMP 'retrocycles-clean-test'
if (Test-Path $test) { Remove-Item $test -Recurse -Force }
New-Item -ItemType Directory -Force $test | Out-Null
Expand-Archive (Join-Path $dist "Retrocycles-Rust-Integration-Preview-eca770e-win32.zip") -DestinationPath $test
$package = Join-Path $test "Retrocycles-Rust-Integration-Preview-eca770e-win32"
$manifest = Join-Path $package 'MANIFEST-SHA256.txt'
foreach ($line in Get-Content $manifest) {
    $parts = $line -split '  ', 2
    $file = Join-Path $package $parts[1].Replace('/', '\')
    $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $parts[0]) { throw "Package manifest mismatch: $($parts[1])" }
}

# Create isolated profile for settings and logs
$profile = Join-Path $env:TEMP 'retrocycles-profile'
if (Test-Path $profile) { Remove-Item $profile -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $profile 'var') | Out-Null
@('FIRST_USE 0', 'LANGUAGE_FIRST American\ English', 'LANGUAGE_SECOND American\ English') |
    Set-Content -Encoding ascii (Join-Path $profile 'var/user.cfg')

$arguments = '--datadir "' + $package + '" --configdir "' +
    (Join-Path $package 'config') + '" --userdatadir "' + $profile + '"'
$process = Start-Process -FilePath (Join-Path $package 'Retrocycles.exe') -ArgumentList $arguments -WorkingDirectory $package -PassThru
Start-Sleep -Seconds 12
$process.Refresh()
if ($process.HasExited) { throw "Game exited during smoke test: $($process.ExitCode)" }
if ($process.MainWindowTitle -ne 'Retrocycles') {
    throw "Unexpected game window title: $($process.MainWindowTitle)"
}
if (-not $process.CloseMainWindow()) { throw 'Could not request a clean game shutdown' }
if (-not $process.WaitForExit(10000)) {
    Stop-Process -Id $process.Id -Force
    throw 'Game did not close after the smoke test'
}
```