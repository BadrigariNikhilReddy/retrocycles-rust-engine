# Retrocycles – Rust Engine Integration Preview (Win32)

This preview is the original Retrocycles client with a limited, statically
linked Arena Engine Rust integration.

Rust currently handles only two half-edge geometry operations: the checked
segment intersection and the unchecked infinite-line intersection/fallback.
The rest of the original engine remains C++. This is not a complete Rust port
or engine replacement.

## Installation

Download `Retrocycles-Setup.exe`, compare its SHA-256 to `SHA256SUMS.txt`,
and run the installer. Administrator access is required for installation.
Start Retrocycles from the Desktop or Start Menu. Uninstall it through
Windows Settings → Apps.

For portable use, verify the Windows ZIP checksum, extract the entire ZIP
into a new directory, and run `Retrocycles.exe` from that directory.

Requires Windows capable of running Win32 applications and an OpenGL-capable
graphics driver. No Rust toolchain or development environment is required.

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
