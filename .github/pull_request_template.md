## Problem

What defect, compatibility gap, or maintenance issue does this change address?

## Solution

Describe the implementation and important tradeoffs.

## Compatibility impact

- Upstream revision/source location, when relevant:
- Gameplay, replay, network, or API impact:

## Verification

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `cargo test --release --workspace --locked`
- [ ] `cargo build --release --workspace --locked`
- [ ] Documentation updated where behavior changed

## Performance evidence

Include equivalent before/after conditions and raw data, or state “not applicable.”
