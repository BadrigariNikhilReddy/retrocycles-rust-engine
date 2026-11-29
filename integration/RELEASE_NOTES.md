# Retrocycles – Rust Engine Integration Preview (Win32)

This preview is the original Retrocycles client with a limited, statically
linked Arena Engine Rust integration.

Rust currently handles only two half-edge geometry operations: the checked
segment intersection and the unchecked infinite-line intersection/fallback.
The rest of the original engine remains C++. This is not a complete Rust port
or engine replacement.

## Installation

1. Download the Win32 ZIP and `SHA256SUMS.txt` from this release.
2. Verify the ZIP's SHA-256 checksum.
3. Extract the entire directory.
4. Run `Retrocycles.exe` from the extracted directory.

No Rust toolchain or development environment is required.

## Included

- Integrated Win32 Retrocycles client.
- Required x86 runtime DLLs.
- Audited configuration, languages, models, maps, sounds, and textures.
- GPL and third-party license notices.
- File-level SHA-256 manifest and corresponding-source notice.

## Known limitations

- Only two geometry operations delegate to Rust.
- The preview is 32-bit Windows software using the original SDL 1.2/OpenGL
  client stack.
- Original server/network compatibility has not been revalidated as a new Rust
  implementation because networking remains original C++ code.
- Performance results for the standalone Rust prototype do not establish a
  performance advantage for this integrated client.

The matching source ZIP is provided alongside the binary ZIP to satisfy the
GPL corresponding-source obligation.
