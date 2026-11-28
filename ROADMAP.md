# Roadmap

This roadmap describes intended work, not promised functionality.

## Compatibility foundation

- Expand differential fixtures for geometry, collision, movement, and routing.
- Match upstream mesh construction and object movement edge cases.
- Define and test a stable native boundary for replacing engine subsystems.
- Document asset, configuration, and save-data compatibility requirements.

## Game integration

- Integrate original gameplay rules without moving them into the reusable crate.
- Add menus, HUD/text rendering, camera behavior, and complete resource wiring.
- Preserve the original client assets under their applicable licenses.

## Networking

- Add prediction, interpolation, reconciliation, and resynchronization.
- Specify protocol compatibility boundaries and version negotiation.
- Do not claim compatibility with original public servers until verified.

## Rendering and performance

- Improve V-Sync tail-frame pacing using repeatable frame-time captures.
- Trace allocation call sites before caching or scratch-buffer changes.
- Consider static geometry batching only after visual equivalence checks.
- Retain opt-in profiling and publish raw methodology with every claim.

## API maturity

- Complete public API documentation and examples.
- Establish a minimum supported Rust version before a stable release.
- Add migration notes for every intentional breaking change.
