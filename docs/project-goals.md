# Project motivation and engineering goals

## Why port Retrocycles to Rust?

This project began with a question: can the Retrocycles engine be reimplemented
in Rust while preserving the original game's identity, mechanics, and intended
experience?

Retrocycles is a useful systems-engineering challenge. Its engine combines
real-time simulation, cycle movement, collision detection, arena geometry,
pathfinding, rendering, input processing, and multiplayer synchronization.
The project explores rebuilding those foundations rather than designing a new
game around unrelated mechanics.

## Why Rust?

Rust was selected for concrete engineering properties:

- **Memory safety:** ownership and borrowing prevent many lifetime, aliasing,
  and use-after-free defects without requiring a garbage collector.
- **Native performance:** predictable compilation and low-level control fit
  real-time simulation, collision, networking, and rendering boundaries.
- **Concurrency safety:** the type system can reject many data races before
  execution, which is valuable for future networking and background work.
- **Reliability:** strong typing and explicit error handling expose invalid
  states and integration failures earlier.
- **Maintainability:** small modules and explicit interfaces make compatibility
  work easier to review, test, and evolve.

These properties are motivations, not performance claims. A Rust port can
still contain inefficient algorithms, poor frame pacing, compatibility bugs,
or unsafe platform code. Evidence must come from tests and measurements.

## Engineering goals

1. Reimplement the original engine's core systems in Rust.
2. Preserve gameplay mechanics and the intended player experience.
3. Improve module boundaries, testability, and failure reporting.
4. Investigate simulation, collision, pathfinding, and rendering performance.
5. Build a deterministic foundation for reliable multiplayer synchronization.
6. Use controlled, repeatable comparisons instead of assuming Rust is faster.

## Replace the engine, not the game

The central principle is:

> **Replace the original engine, not the original game.**

The intended outcome is not a standalone technology demo or an unrelated
light-cycle game. The long-term objective is to connect the Rust implementation
to the original game's systems and preserve its recognizable gameplay, assets,
interface, menus, and overall experience wherever licensing and technical
compatibility allow.

That requires separating reusable engine mechanisms from game-specific policy,
matching upstream behavior with regression fixtures, and documenting every
remaining compatibility boundary. Original assets and source code must only be
redistributed under their applicable licences.

## An ongoing experiment

This remains an experimental engine-porting project and a practical study of
systems programming, game-engine architecture, real-time simulation,
networking, and performance engineering. The repository does not claim that
Rust automatically makes Retrocycles faster or complete. Correctness,
performance, and compatibility must be demonstrated through implementation,
testing, and reproducible benchmarks.
