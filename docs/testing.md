# Testing and verification

The repository contains the arena-engine library crate and the
retrocycles-arena-bridge library crate. `cargo test --workspace` therefore
covers both crates, three integration-test binaries, and one documentation test.

| Target | Kind | Tests |
| --- | --- | ---: |
| `src/lib.rs` modules | Unit and regression tests | 32 |
| `tests/dynamic_navigation.rs` | Dynamic-grid/navigation integration | 6 |
| `tests/edge_path.rs` | Half-edge routing integration | 7 |
| `tests/world_objects.rs` | World lifecycle integration | 6 |
| `integration/bridge/src/lib.rs` | Native C ABI bridge tests | 4 |
| `collision::first_wall_intersection` example | Documentation test | 1 |
| **Total** |  | **56** |

Run both optimization profiles because floating-point and unsafe platform code
can behave differently after optimization:

```sh
cargo test --workspace --locked
cargo test --release --workspace --locked
```

Strict static checks and build verification:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --release --workspace --locked
cargo doc --workspace --no-deps --locked
```

The separate development workspace contains C++ comparison tools and full-game
tests. They are not shipped here, are not run by this repository's CI, and must
not be included in the 56-test count. When a comparison is published, record
the upstream commit, compiler, fixture, and exact command.
