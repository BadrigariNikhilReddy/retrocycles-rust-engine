# Development setup

## Requirements

- Current stable Rust with edition 2024 support.
- Git and network access to crates.io for the first dependency fetch.
- Windows SDK for `window`, `graphics`, and `audio` modules on Windows.

Clone the repository and use the committed lockfile:

```sh
git clone https://github.com/BadrigariNikhilReddy/retrocycles-rust-engine.git
cd retrocycles-rust-engine
cargo fetch --locked
cargo test --workspace --locked
```

The core library compiles headlessly on non-Windows systems because media
modules are conditionally compiled. CI runs formatting, Clippy, tests, docs,
and a release build. Windows CI additionally compiles the native media backend.

## Design rules

- Simulation advances through explicit fixed ticks; render loops must not alter
  simulation frequency.
- Arena edits occur between world ticks. Face indices are revision-scoped.
- Replay files contain inputs, not world snapshots; callers must reproduce the
  initial world and settings.
- Network peers exchange input only; the application owns deterministic state.
- Use profiling data before changing allocation or rendering strategies.
