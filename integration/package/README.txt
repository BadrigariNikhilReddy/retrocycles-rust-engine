Retrocycles Rust Integration Preview
====================================

Extract the entire inner Windows ZIP into a new folder before launching
Retrocycles.exe. The language and config folders must be beside the executable.
In PowerShell, use Expand-Archive -LiteralPath <Windows ZIP> -DestinationPath <new folder>.

This package contains the original Retrocycles client with a limited Arena
Engine Rust integration. The executable delegates the checked and unchecked
half-edge intersection calculations to Rust. The rest of the original client,
including gameplay rules, rendering, menus, input, audio, and networking,
still runs in the original C++ implementation.

This preview must not be described as a complete Rust port.

Runtime data is staged from the pinned open-source Armagetron Advanced tree or
from generated files in the tested Retrocycles installation. User profiles,
logs, the original executable, and the dedicated server are not included.

On first launch, the game creates its user configuration below the current
Windows user profile. If startup fails, check stdout.txt in this directory.

Source and build information
----------------------------

Arena Engine repository:
https://github.com/BadrigariNikhilReddy/retrocycles-rust-engine

Arena Engine build commit:
@BUILD_REVISION@

Original source repository:
https://gitlab.com/armagetronad/armagetronad

Pinned original source commit:
c8489cf5cf43316ec04b55cddb2cfe5165e02ba3

The exact package contents and SHA-256 hashes are listed in
MANIFEST-SHA256.txt.
