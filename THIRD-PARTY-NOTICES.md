# Third-party notices

## Armagetron Advanced

Parts of the coordinate operations, half-edge geometry, half-edge search,
heap ordering, and waypoint traversal derive from Armagetron Advanced.
Copyright (C) 2000 Manuel Moos and the Armagetron Advanced contributors.
The port preserves the original source notices. The reference revision is
`c8489cf5cf43316ec04b55cddb2cfe5165e02ba3`.
[Upstream source](https://gitlab.com/armagetronad/armagetronad/-/commit/c8489cf5cf43316ec04b55cddb2cfe5165e02ba3)
· [GPL version 2](LICENSE.txt)

## Cargo dependencies

Cargo fetches these packages separately. This repository includes their
versions and checksums in [Cargo.lock](Cargo.lock). Each package
distribution supplies its own license text and copyright notices.

| Package | Version | License expression |
| --- | --- | --- |
| [spade](https://crates.io/crates/spade/2.15.1) | 2.15.1 | MIT OR Apache-2.0 |
| [allocator-api2](https://crates.io/crates/allocator-api2/0.2.21) | 0.2.21 | MIT OR Apache-2.0 |
| [autocfg](https://crates.io/crates/autocfg/1.5.1) | 1.5.1 | Apache-2.0 OR MIT |
| [equivalent](https://crates.io/crates/equivalent/1.0.3) | 1.0.3 | Apache-2.0 OR MIT |
| [foldhash](https://crates.io/crates/foldhash/0.2.0) | 0.2.0 | Zlib |
| [hashbrown](https://crates.io/crates/hashbrown/0.16.1) | 0.16.1 | MIT OR Apache-2.0 |
| [num-traits](https://crates.io/crates/num-traits/0.2.19) | 0.2.19 | MIT OR Apache-2.0 |
| [robust](https://crates.io/crates/robust/1.2.0) | 1.2.0 | MIT OR Apache-2.0 |
| [smallvec](https://crates.io/crates/smallvec/1.16.5) | 1.16.5 | MIT OR Apache-2.0 |

For distributions using the GPL-2.0 option, use the MIT option for
dual-licensed dependencies and retain their notices. The Windows backend
links to system libraries at build time.
