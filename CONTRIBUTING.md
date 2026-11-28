# Contributing

Thank you for improving Retrocycles Rust Engine. The project values behavioral
compatibility, reproducible evidence, and small reviewable changes.

## Before opening a change

1. Search existing issues and read `docs/architecture.md`.
2. Keep gameplay policy in the application unless the engine abstraction truly
   applies to multiple arena games.
3. For upstream behavior, cite the pinned Armagetron Advanced revision and add
   a minimal regression fixture.
4. Do not add original assets unless their redistribution terms are documented.

## Local checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --release --workspace --locked
cargo build --release --workspace --locked
cargo doc --workspace --no-deps --locked
```

Pull requests should explain the problem, design, compatibility impact, tests,
and measured performance impact when relevant. Do not report performance gains
without raw, repeatable before/after measurements under equivalent conditions.

## Commit and safety expectations

- Do not commit build output, game installations, credentials, or machine paths.
- Preserve copyright headers and GPL attribution.
- Avoid unrelated formatting or refactoring in behavior changes.
- Use unsafe code only at a documented platform boundary with a stated safety
  contract and a safe public wrapper where practical.
