# Retrocycles Rust Engine

[![CI](https://github.com/BadrigariNikhilReddy/retrocycles-rust-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/BadrigariNikhilReddy/retrocycles-rust-engine/actions/workflows/ci.yml)
[![License: GPL-2.0-or-later](https://img.shields.io/badge/license-GPL--2.0--or--later-blue.svg)](LICENSE.txt)

Retrocycles Rust Engine (`arena-engine`) is an experimental Rust library for
fixed-timestep arena simulations. It ports selected geometry and pathfinding
behavior from the Retrocycles/Armagetron Advanced engine while providing
reusable Rust APIs for editable arenas, collision queries, object simulation,
input, replay, networking, resources, and a small Windows media backend.

This repository is **not a complete or independently playable Retrocycles
replacement**. Game rules, menus, HUD, complete network compatibility, assets,
and the original client application live outside this crate or remain to be
integrated.

## Status

- Version: **0.4.0 experimental development release**
- Rust edition: **2024**
- API stability: **unstable; breaking changes are possible**
- Built-in graphics, windowing, and audio: **Windows only**
- Headless geometry, simulation, routing, replay, and networking: portable Rust

## Why port Retrocycles to Rust?

The project asks whether the Retrocycles engine can be reimplemented in Rust
while preserving the original game's identity, mechanics, and experience.
Rust offers native performance, memory safety without garbage collection,
compile-time data-race prevention, and explicit interfaces that can make a
complex real-time engine easier to test and maintain.

The guiding principle is **replace the engine, not the game**. This is not an
attempt to turn Retrocycles into an unrelated game or an engine demonstration.
The long-term target is integration with the original gameplay, assets, menus,
interface, and player experience wherever licensing and technical compatibility
permit. Correctness and compatibility come before novelty.

Rust is not assumed to be automatically faster. Simulation, collision,
pathfinding, rendering, and multiplayer behavior must be established through
implementation, regression tests, and controlled benchmarks. Read the full
[project motivation and engineering goals](docs/project-goals.md).

## Implemented systems

- Editable constrained arena geometry with stable wall IDs and revisions.
- Spatially narrowed swept-wall collision and ray casting.
- Original-style checked and unchecked half-edge intersections.
- A 120 Hz tick clock, ordered digital input, object lifecycle, and interactions.
- Point navigation plus experimental half-edge path search and steering offsets.
- Configuration includes, typed settings, sandboxed resource lookup, and
  OBJ/MOD model loading.
- Tick-input replay and a bounded two-peer TCP input protocol.
- Win32 windows, immediate-mode OpenGL drawing, texture loading, and WAV audio.

## Experimental or incomplete

- Mesh construction and movement do not yet reproduce every upstream edge case.
- Navigation models point objects and can miss the globally shortest route.
- TCP networking is engine-specific, not compatible with original servers.
- Prediction, interpolation, reconciliation, menus, text rendering, and the
  complete Retrocycles native compatibility layer are not implemented here.
- The Windows renderer is a compatibility backend, not a modern batched renderer.

See [architecture](docs/architecture.md), [compatibility status](docs/compatibility.md),
the [integration-gap report](docs/integration-gap-report.md), and the
[roadmap](ROADMAP.md) for subsystem-level detail.

## Architecture

```text
Application rules and UI
          │
          ├── input ── clock ── world/object lifecycle
          │                        │
          │                        └── dynamic grid ── collision
          │                                      └── navigation / edge path
          ├── config / settings / resources / meshes
          ├── replay / TCP input synchronization
          └── Windows window / OpenGL / WAV adapters
```

The application owns gameplay rules, movement policy, assets, and scene
composition. The engine supplies deterministic primitives and explicit update
boundaries; rendering frequency does not advance simulation by itself.

## Technical stack

- Stable Rust, edition 2024, with a committed `Cargo.lock`.
- [`spade` 2.15.1](https://crates.io/crates/spade/2.15.1) for constrained
  Delaunay triangulation.
- Win32, WGL/OpenGL 1.x-style commands, GDI+, and MCI for optional Windows media.
- No async runtime and no serialization framework.

## Build

Install the current stable Rust toolchain with [rustup](https://rustup.rs/),
then run:

```sh
git clone https://github.com/BadrigariNikhilReddy/retrocycles-rust-engine.git
cd retrocycles-rust-engine
cargo build --workspace --locked
cargo run --locked --example headless
```

The Windows media modules require the Windows SDK and system OpenGL libraries.
The headless example does not require game assets.

### Integration preview installation

The proposed Win32 integration preview is a separate packaged application, not
the standalone `arena-engine` crate. When an approved preview release is
available, Windows users will verify its checksum, extract the complete ZIP,
and run `Retrocycles.exe`; Rust and Cargo are not required.

The preview keeps the original C++ client and delegates only the checked and
unchecked half-edge intersection operations to the statically linked Rust
bridge. It is not a complete Rust engine replacement. See the
[release-preparation audit](docs/release-preparation.md),
[native integration instructions](integration/README.md), and
[Windows build guide](integration/BUILD-WINDOWS.md).

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --release --workspace --locked
cargo build --release --workspace --locked
cargo doc --workspace --no-deps --locked
```

Verified locally on 2026-11-28 with Rust 1.99.1:

| Test group | Count | Result |
| --- | ---: | --- |
| Library unit tests | 32 | Passed in debug and release |
| Integration: dynamic navigation | 6 | Passed in debug and release |
| Integration: half-edge pathfinding | 7 | Passed in debug and release |
| Integration: world objects | 6 | Passed in debug and release |
| Native C ABI bridge | 4 | Passed in debug and release |
| Documentation tests | 1 | Passed in debug and release |
| **Workspace total** | **56** | **Passed in debug and release** |

The original C++ differential fixtures are maintained in a separate development
workspace and are not part of this repository's 56-test suite or CI. No C++
comparison result is implied by a normal `cargo test` run. See
[testing](docs/testing.md).

## Performance

A controlled 640×480, one-player/one-AI comparison used three 60-second runs
per condition. The original client remained refresh-locked at 59.99 FPS. Rust
with V-Sync matched presentation at 59.79 FPS; uncapped Rust averaged 562.61
FPS for its currently simpler scene. Rust had worse V-Sync 1% lows, so the
uncapped result must not be read as proof that the port is faster.

The accidental fixed 60 FPS sleep existed in the separate game application,
not this library, and has been removed there. This crate exposes explicit WGL
swap-interval control through `RETROCYCLES_VSYNC`; simulation still advances
only when the caller consumes fixed ticks. Full methodology and per-run
summaries are in [the benchmark report](docs/performance-benchmark.md).

## Known limitations and roadmap

See [ROADMAP.md](ROADMAP.md). Highest-priority work is behavioral compatibility,
native integration, networking parity, and measured frame-pacing/allocation
improvements. Visual quality or gameplay correctness will not be traded for
unverified micro-optimizations.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[development guide](docs/development.md). Bug reports should include a minimal
fixture, expected behavior, platform, and Rust version. Compatibility changes
should name the pinned upstream revision and include a regression test.

## License and attribution

The project is licensed under **GPL-2.0-or-later** because portions derive from
GPL-covered Armagetron Advanced code. It cannot be relicensed as MIT without
permission from all relevant copyright holders or a legally reviewed clean-room
replacement. See [LICENSE.txt](LICENSE.txt) and
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Original game assets are not included in this repository. Dependency licensing
and the pinned upstream reference are documented in the third-party notices.
