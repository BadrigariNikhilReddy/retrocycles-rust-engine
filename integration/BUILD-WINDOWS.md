# Build the Retrocycles Windows client

Run these commands in PowerShell from the checkout containing `work` and
`outputs`. The build uses Python 3.9 or later, Ninja, 32-bit MinGW GCC and
the Rust `i686-pc-windows-gnu` target. The tested C++ compiler is MinGW.org
GCC 6.3.0. Use `--mingw` to point at its `bin` directory and `--ninja` to
specify Ninja when needed.

The original Windows build manifest and headers come from the two revisions
pinned in Retrocycles' original build pipeline. The original SDL DLLs
provide its audio, rendering and window behavior.

```powershell
git clone https://gitlab.com/armagetronad/build_codeblocks.git work/retrocycles-codeblocks
git -C work/retrocycles-codeblocks checkout --detach c633fa6599c888d92156648a882d76f3ca15b610
git clone https://gitlab.com/armagetronad/winlibs.git work/retrocycles-winlibs
git -C work/retrocycles-winlibs checkout --detach d03e20bf8973a6cbd1e0ecb47dd8333c5614b139
```

The source directories in the next command are the original checkout at
`c8489cf5cf43316ec04b55cddb2cfe5165e02ba3` and its integration worktree. The
script compiles the original client and selects the patched `eGrid.cpp`
from the integration worktree. For this file, SSE math keeps the precision
consistent with the single-precision Rust bridge.

If the integration worktree is missing, create it and apply the supplied
patch from the workspace root.

```powershell
$patch = (Resolve-Path 'integration/original-source.patch').Path
git -C work/armagetron-source worktree add --detach ../retrocycles-engine-integration c8489cf5cf43316ec04b55cddb2cfe5165e02ba3
git -C work/retrocycles-engine-integration apply $patch
New-Item -ItemType Directory -Force 'work/retrocycles-engine-integration/integration/include' | Out-Null
Copy-Item -LiteralPath 'integration/include/arena_engine_bridge.h' -Destination 'work/retrocycles-engine-integration/integration/include/'
```

```powershell
rustup target add i686-pc-windows-gnu
cargo build --manifest-path integration/bridge/Cargo.toml --release --target i686-pc-windows-gnu --locked

$buildArgs = @(
    '--source', 'work/armagetron-source'
    '--build', 'work/retrocycles-windows-build/baseline'
    '--codeblocks', 'work/retrocycles-codeblocks'
    '--winlibs', 'work/retrocycles-winlibs'
    '--runtime', 'outputs/retrocycles-rust/original-game'
    '--output', 'Retrocycles-Rust.exe'
    '--overlay-source', 'work/retrocycles-engine-integration'
    '--overlay', 'src/engine/eGrid.cpp'
    '--define', 'HAVE_ARENA_ENGINE_BRIDGE=1'
    '--cxx-flag=-msse2', '--cxx-flag=-mfpmath=sse'
    '--link', 'target/i686-pc-windows-gnu/release/libretrocycles_arena_bridge.a'
    '--link-flag=-lwinmm', '--link-flag=-lgdiplus', '--link-flag=-luserenv'
    '--link-flag=-lws2_32', '--link-flag=-lntdll'
)
python integration/build_windows.py @buildArgs
```

For a rebuild from the proposed GitHub Release assets, extract the binary ZIP
and use its top-level directory as `--runtime`. It contains the audited x86 DLLs
needed to create the SDL import libraries. The original executable in that
directory is only an output/reference binary and is not used as compiler input.
The packaged data directories may also be used for the subsequent launch test.

The build writes `Retrocycles-Rust.exe` in
`work/retrocycles-windows-build/baseline`. For the supplied launcher, stage
the new executable and the original x86 DLLs in the client directory.

```powershell
$integration = 'outputs/retrocycles-engine-integration'
New-Item -ItemType Directory -Force "$integration/client" | Out-Null
Copy-Item -LiteralPath 'work/retrocycles-windows-build/baseline/Retrocycles-Rust.exe' -Destination "$integration/client/Retrocycles.exe"
Get-ChildItem -LiteralPath 'outputs/retrocycles-rust/original-game' -File -Filter '*.dll' | Copy-Item -Destination "$integration/client"
& "$integration/verification/compare_half_edges.ps1"
& "$integration/Play Retrocycles.cmd"
```

The launcher reads the original game assets and uses an isolated profile
for settings and logs.

