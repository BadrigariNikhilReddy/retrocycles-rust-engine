# Retrocycles integration gap report

Status date: 2026-11-28  
Target upstream revision: `c8489cf5cf43316ec04b55cddb2cfe5165e02ba3`  
Installed game identified as: Retrocycles / Armagetron Advanced 0.2.9.3 alpha

## Executive summary

Arena Engine 0.4.0 is a tested Rust library containing reusable arena, geometry,
collision, topology, navigation, replay, resource, graphics, audio, window,
networking, and world-management primitives. It is not yet a replacement for
the complete Retrocycles engine.

Two prototypes exist locally:

1. A standalone Rust application loads original configuration and map data and
   exercises a subset of the ported simulation. It does not reproduce the
   original renderer, menus, HUD, audio pipeline, game rules, AI, or network
   protocol, so it is not the original game.
2. A modified build of the original C++ client preserves the original game
   experience and links a Rust static library through a C ABI. At present, only
   the checked and unchecked half-edge intersection calculations are delegated
   to Rust. The rest of the engine remains C++.

The second approach is the appropriate incremental integration foundation. It
keeps a working game at every migration step and permits direct compatibility
testing. It must not be described as a complete Rust-powered engine until the
remaining systems have actually been moved and verified.

## Audited inputs

| Input | Evidence |
| --- | --- |
| Rust repository | `arena-engine` 0.4.0, GPL-2.0-or-later |
| Original source | Official Armagetron Advanced source at the pinned revision above |
| Installed runtime | User's legally obtained Retrocycles installation |
| Native integration prototype | Patched original source plus a Rust `staticlib` bridge |
| Standalone Rust prototype | `retrocycles-rust` local development application |

The upstream revision is pinned rather than tracking a moving branch. The
installed changelog identifies the same revision, which gives the compatibility
work a reproducible source reference.

## Original game architecture

The pinned source is predominantly C++ with some C and is organized into these
major areas:

| Area | Responsibility | Approximate C/C++ files |
| --- | --- | ---: |
| `src/tools` | configuration, strings, files, math, commands, utility infrastructure | 59 |
| `src/tron` | cycles, players, teams, scoring, game modes, zones, AI, menus, HUD | 50 |
| `src/engine` | grid, game objects, movement, sensors, networking-facing simulation | 46 |
| `src/network` | protocol, sockets, messages, server browser, recordings | 30 |
| `src/render` | OpenGL renderer, screen, textures, models, fonts, particles | 25 |
| `src/ui` | menu and input abstractions | 6 |
| `src/thirdparty` | bundled external source components | 9 |

The regular client enters through `src/tron/gArmagetron.cpp`. The original
window, input, and rendering stack uses SDL 1.x and OpenGL/GLU. Image and audio
support use SDL_image and SDL_mixer; XML resources use libxml2. The Windows
runtime also includes the corresponding native libraries.

Resources are not a single archive. They include configuration files, XML maps
and DTDs, PNG/JPEG textures, OBJ models, WAV/MOD audio, language files, and HTML
documentation. Menus and the HUD are implemented in the original source rather
than being replaceable static assets.

The original multiplayer implementation is intertwined with game objects,
players, teams, messages, recordings, server discovery, and simulation state.
The small `arena-engine::net` abstraction is not protocol-compatible evidence
and cannot replace this code without a protocol and behavior test program.

## Current Rust implementation

Arena Engine currently exposes the following modules:

- `coord`, `geometry`, `legacy_edges`, `collision`, `dynamic_grid`, and
  `topology` for spatial and grid operations;
- `edge_path`, `navigation`, and `waypoints` for graph/path operations;
- `clock`, `world`, `input`, `replay`, `settings`, and `config` for reusable
  simulation infrastructure;
- `graphics`, `mesh`, `window`, `audio`, and `resource` for platform-facing
  primitives;
- `net` for a small transport-neutral peer/message abstraction.

These modules have meaningful unit coverage, but their existence does not prove
compatibility with Retrocycles. Several are generic foundations rather than
ports of the original subsystem.

### Proven native integration

The current bridge exports exactly two C-compatible functions:

- `arena_checked_half_edge_intersection`
- `arena_unchecked_half_edge_intersection`

The original `eHalfEdge::IntersectWith` and
`eHalfEdge::IntersectWithCareless` methods call them when the bridge is enabled.
This proves that the original 32-bit Windows client can link and execute Rust
code. It does not prove that movement, collision ownership, simulation, game
rules, rendering, input, audio, or networking use the Rust engine.

## System-by-system gap matrix

| System | Rust foundation | Used by original client | Compatibility status | Required work |
| --- | --- | --- | --- | --- |
| Coordinate math | Implemented | Partially | Two intersection paths integrated | Expand parity fixtures for all migrated math |
| Arena geometry | Implemented in generic form | No, except intersections | Partial | Add stable ABI handles and migrate grid queries incrementally |
| Collision detection | Static/dynamic wall primitives implemented | No | Unverified | Port sensors, moving walls, ownership, rubber, death ordering, and compare traces |
| Fixed-step/world update | Generic world and clock implemented | No | Unverified | Map original timestep ordering and lifecycle semantics before replacement |
| Cycle movement | Separate prototype contains partial behavior | No | Incomplete | Port full timestep, turning, braking, rubber, acceleration, spawning, and death behavior |
| Game rules | Minimal reusable primitives | No | Missing | Port rounds, scoring, teams, zones, fortress and all supported modes |
| AI/pathfinding | Generic navigation implemented | No | Incomplete | Preserve original AI decisions and timing; generic pathfinding alone is insufficient |
| Rendering | Software/abstraction primitives exist | No | Not equivalent | Either wrap original renderer initially or implement exact model/texture/effect behavior with visual tests |
| Menus and HUD | None equivalent | No | Missing in Rust | Keep original UI during migration, then port only with behavior and screenshot parity |
| Input | Digital state primitive implemented | No | Incomplete | Integrate SDL events, bindings, mouse behavior, local multiplayer, focus, and text input |
| Audio | WAV parsing/playback foundation exists | No | Incomplete | Integrate event timing, SDL_mixer-compatible formats, volume and device behavior |
| Configuration | Parser/registry foundations implemented | No | Partial | Cover original command semantics, includes, callbacks, persistence, defaults, and migration |
| Resources/maps | Root and file loading implemented; standalone parser is broader | No | Partial | Move compatible map/resource parsing into the engine and validate legacy fallbacks |
| Replay/recording | Rust input replay format implemented | No | Not compatible | Preserve original deterministic recordings and playback semantics |
| Multiplayer | Generic peer abstraction implemented | No | Not compatible | Document protocol, serialize original messages, test client/server interoperability and desyncs |
| Dedicated server | No complete replacement | No | Missing | Preserve headless build, configuration, administration, networking, and recordings |
| Packaging | Library release only | N/A | Missing game distribution | Reproducible client build, legal resources, runtime DLLs, logs, icon, clean-machine test |

## Integration architecture decision

Use a narrow, versioned C ABI and a Rust `staticlib` as the initial compatibility
boundary.

Reasons:

- the original code is C++ and already builds as a working 32-bit Windows game;
- a C ABI avoids exposing Rust layout or C++ ABI details across the boundary;
- opaque handles can contain Rust-owned state while keeping ownership explicit;
- each migrated function can be compared against the original implementation;
- panics can be prevented from unwinding across FFI;
- the approach preserves a playable client throughout incremental replacement.

The bridge should use fixed-width scalar types, `#[repr(C)]` transfer structs,
explicit status codes, null checks, and documented ownership. Complex C++
objects must not be passed by layout. Bindgen or CXX may be introduced later for
large typed surfaces only if their maintenance benefit exceeds the additional
build complexity.

The immediate integration order should be:

1. Make the existing two-function bridge reproducible inside this repository.
2. Add ABI tests and C++/Rust parity fixtures.
3. Introduce an opaque Rust arena handle and read-only wall queries.
4. Migrate collision sensors and wall queries with side-by-side trace comparison.
5. Migrate movement state only after collision ordering matches.
6. Migrate round/game-rule state with deterministic scenario fixtures.
7. Keep the original renderer, menus, input, and audio working while simulation
   replacement proceeds.
8. Address rendering, UI, audio, and networking as independently testable
   migrations, not as one rewrite.

## Licensing and distribution findings

The original source checkout and installed runtime include the GNU GPL version
2 text, and the project identifies its code as GPL-2.0-or-later. A modified
client may therefore be built and distributed only while satisfying the GPL's
source, notice, and license obligations. Arena Engine already uses the
compatible `GPL-2.0-or-later` identifier.

The presence of `COPYING.txt` beside installed resources is evidence about the
program distribution, but it is not sufficient by itself to prove that every
individual texture, model, sound, font, map, or third-party DLL is
redistributable under identical terms. Asset provenance and native-library
licenses must be catalogued before uploading them to GitHub Releases.

Until that catalogue is complete, the safe release design is:

- publish source and build scripts;
- do not commit the user's installed runtime, profiles, or generated binaries;
- allow a user to select an existing legitimate Retrocycles installation;
- verify required files by manifest (and hashes for the tested version);
- stage only files whose redistribution terms have been confirmed;
- include all applicable license and attribution texts;
- provide corresponding source for distributed GPL binaries.

This is a project compliance assessment, not legal advice. Ambiguous assets
must remain user-supplied until upstream provenance or explicit permission is
documented.

## Build and distribution gap

The native prototype has a reproducible local recipe using Python, Ninja,
MinGW.org GCC 6.3.0, the Rust `i686-pc-windows-gnu` target, pinned original
source/build manifests, and the original x86 runtime libraries. It produces a
Windows GUI executable, so a normal launch does not require a console window.

That recipe is not yet a GitHub release pipeline. It depends on local paths and
a user runtime tree, lacks an audited redistributable manifest, and has not been
validated on a clean Windows machine. The current repository CI validates the
Rust library but does not build or package the integrated game.

## Verification requirements

Every migrated subsystem needs evidence at three levels:

1. **Unit parity:** identical outputs for captured inputs, including boundary
   and floating-point cases.
2. **Scenario parity:** deterministic state traces for movement, collision,
   rounds, scoring, zones, AI, and recordings.
3. **Application parity:** visual, input, audio, network, and clean-install tests
   against the pinned original build.

Performance comparisons must use identical resolution, settings, arena,
players, and gameplay, with uncapped and V-Sync states explicitly controlled.
Correctness and frame-time data are both required; language choice alone is not
evidence of improved performance.

## Phase status

| Phase | Status | Evidence needed to complete |
| --- | --- | --- |
| 1. Investigation | Complete for initial integration planning | This report and pinned inputs |
| 2. Integration foundation | Partial | Reproducible in-repository bridge, ABI tests, CI build |
| 3. Core gameplay | Not complete | Original-client use of Rust movement, collision, arena and rules with parity tests |
| 4. Rendering/resources | Not complete | Original-equivalent visuals/resources and automated comparisons |
| 5. Audio/input | Not complete | Original bindings, events, sounds, settings, and latency behavior verified |
| 6. Multiplayer | Not complete | Protocol interoperability and long-running desync tests |
| 7. Windows application | Not complete | Legal packaged resources and clean-machine launch verification |
| 8. GitHub release | Not started | Reproducible workflow and non-misleading downloadable release |

## Next milestone acceptance criteria

Phase 2 is complete only when the repository itself contains the source-only
bridge and patch, ordinary Rust checks cover the bridge, a documented build can
produce the pinned original client, parity tests exercise every exported ABI
operation, and no private paths, installed assets, generated profiles, or build
outputs are committed.

