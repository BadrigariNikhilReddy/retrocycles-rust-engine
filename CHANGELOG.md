# Changelog

## Unreleased

- Added explicit `RETROCYCLES_VSYNC` swap-interval control to the Windows
  OpenGL backend and a profiling-only GPU completion primitive.
- Documented the controlled Retrocycles performance comparison and published
  its per-run frame summary.
- Added CI, contribution guidance, issue and pull-request templates, an explicit
  roadmap, testing documentation, and a subsystem compatibility matrix.
- Fixed strict Clippy findings in networking and settings dispatch, and reduced
  the size of the world's internal spatial-grid enum without changing its API.
- Reconciled the verified test count: 32 unit tests, 20 integration tests, 4 native
  C ABI bridge tests, and one documentation test, for 56 total in both debug
  and release profiles.
- Documented the project's Rust motivation, engineering goals, and the guiding
  principle to replace the engine while preserving the original game.

## 0.4.0

Experimental source release.

- Edits, collision indexing, and walkable face connectivity share an arena
  revision. Wall handles remain stable across unrelated edits.
- Added directed half-edge pathfinding with object-specific passability,
  travel cost, clearance, and traversable steering waypoints.
- Included the original single-precision checked and unchecked intersection
  routines used by the separate native bridge.
- Included the fixed-tick world, input queue, replay format, TCP input exchange,
  configuration, resource and mesh loaders, and Windows media backends.
- Documented the standalone architecture and included the lockfile for
  repeatable builds. The Windows suite passed 56 tests.

Known limitations include differences in mesh construction and movement
relative to the original engine, point routing without a body radius, the
engine-specific TCP protocol, and Windows-only built-in graphics and
audio. Per-object network prediction, menu and text rendering integration,
and full replacement of the original engine remain in development.
