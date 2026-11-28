# Retrocycles native integration

This directory contains the source-only compatibility boundary used to connect
Arena Engine to the pinned Retrocycles source revision documented in
[`docs/integration-gap-report.md`](../docs/integration-gap-report.md).

## Current scope

The `retrocycles-arena-bridge` crate builds a C-compatible static library. The
current native prototype delegates two original half-edge intersection paths to
Rust. All other original engine systems still run in C++.

This is an integration foundation, not a complete engine replacement.

## ABI policy

- Transfer fixed-layout values or opaque handles only.
- Never expose Rust or C++ class layouts across the boundary.
- Document ownership and nullability for every pointer.
- Do not unwind a Rust panic through C++. Rust `extern \"C\"` entry points use
  the non-unwinding ABI and abort if an unexpected panic reaches the boundary.
- Add ABI and compatibility tests with every exported operation.
- Keep the pinned upstream revision explicit in patches and build instructions.

## Build the bridge

Install the GNU 32-bit Windows target, then build the static library:

```powershell
rustup target add i686-pc-windows-gnu
cargo build -p retrocycles-arena-bridge --release --target i686-pc-windows-gnu --locked
```

The archive is written to
`target/i686-pc-windows-gnu/release/libretrocycles_arena_bridge.a`.

## Apply the original-client patch

Use a clean checkout of the pinned source revision and copy the public header to
the location expected by the patch before applying it:

```powershell
git -C path/to/armagetronad checkout --detach c8489cf5cf43316ec04b55cddb2cfe5165e02ba3
New-Item -ItemType Directory -Force path/to/armagetronad/integration/include | Out-Null
Copy-Item integration/include/arena_engine_bridge.h path/to/armagetronad/integration/include/
git -C path/to/armagetronad apply path/to/arena-engine/integration/original-source.patch
```

Compile the patched `eGrid.cpp` with `HAVE_ARENA_ENGINE_BRIDGE=1` and link the
static archive plus its GNU Windows system libraries. A self-contained build and
staging command remains a Phase 2 deliverable.

Installed game resources, runtime DLLs, user profiles, and generated
executables must not be committed here.
