# Arena Engine

Arena Engine is a Rust library for fixed-tick arena simulations. Its geometry
and half-edge search draw on the Retrocycles engine in Armagetron Advanced.
Applications supply their own game rules, objects, controls, geometry, and
scene data.

**0.4.0 is an experimental development release.** The Rust API can change as
the remaining compatibility work progresses.

## Features

- **Arena and collision.** Insert, replace, or remove walls by stable ID.
  Edits update the triangulation and the collision index together. Swept
  wall tests and ray casts report contact positions and fractions along the
  movement and wall.
- **Simulation and input.** A 120 Hz clock drives fixed ticks. Ordered input
  processing preserves short taps. The world manages object updates,
  interactions, deferred changes, and round events.
- **Pathfinding.** Point routing crosses open triangle edges. Half-edge
  routing supports per-object wall rules, clearance penalties, and steering
  waypoints.
- **Settings and assets.** Resolve files within a resource root, expand
  configuration includes, apply typed settings, and load OBJ and MOD meshes.
- **Replay and networking.** Record and replay tick inputs. Synchronize input
  frames between two TCP peers using the Arena Engine protocol.
- **Windows media.** The Win32 backend provides a window, OpenGL rendering,
  texture loading, and WAV playback.

## Architecture

The repository contains one library crate, integration tests, and a headless
example. The simulation and media modules are independent, so the headless
example runs without textures, sound files, or a window.

| Area | Modules |
| --- | --- |
| Geometry and collision | `coord`, `geometry`, `collision`, `legacy_edges`, `topology`, `dynamic_grid` |
| Simulation and controls | `clock`, `input`, `world` |
| Routing | `navigation`, `edge_path`, `waypoints` |
| Settings and asset access | `config`, `settings`, `resource`, `mesh` |
| Session data | `replay`, `net` |
| Windows backend | `window`, `graphics`, `audio` |

[Architecture guide](docs/architecture.md)

## Build and test

Install a current stable Rust toolchain using [rustup](https://rustup.rs/).
The crate uses edition 2024 and requires a compiler supporting let chains.
This release was verified with Rust 1.99.1 on 64-bit Windows with the MSVC
linker and Windows SDK. Cargo fetches the dependencies recorded in
`Cargo.lock`. On a fresh clone, allow access to crates.io.

```sh
cargo check --workspace --locked
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo doc --workspace --no-deps --locked
```

The standalone Windows run passed **52 tests**, including the doctest. The
parent development workspace passed 57 tests with the separate game
application included. Seven half-edge fixtures also matched the original
C++ search on a shared test mesh with an adapted sensor.

## Use the library

For another Cargo project, add the engine from a local checkout. Adjust
the path relative to that project's manifest.

```toml
[dependencies]
arena-engine = { path = "../arena-engine" }
```

The headless example creates a rectangular arena, spawns an object,
advances the world until a wall stops the object, then removes the wall
and checks that a route opens.

```sh
cargo run --locked --example headless
```

[Headless example](examples/headless.rs)

## Roadmap

- Match original mesh construction, movement, and collision traversal.
- Add per-object network prediction, interpolation, and reconciliation.
- Expand networking and media support.
- Preserve the original menus and text rendering through integration.
- Extend the native compatibility interface. The separate Retrocycles
  integration has exercised two Rust intersection routines. Full engine
  replacement remains in development.

## Contributing

Open a GitHub issue with steps to reproduce a bug, expected behavior, and
your operating system and Rust version. For changes, open a pull request
with the reasoning and the verification commands you ran. For a behavior
comparison with Retrocycles, include the upstream revision and a small
reproducible fixture. Run formatting and the locked tests before submitting.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
```

## License

Arena Engine is distributed under GPL-2.0-or-later. Source attribution and
dependency license information are listed in the notices.
[GNU GPL version 2](LICENSE.txt) · [Third-party notices](THIRD-PARTY-NOTICES.md)
