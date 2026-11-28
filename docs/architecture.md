# Engine architecture

Arena Engine is a Rust library for fixed-tick arena simulations. The calling
application supplies the arena geometry, objects, movement rules, control
bindings, and scene data. A headless simulation can use the same world, input,
and collision APIs as a Windows application.

```mermaid
flowchart TD
    App[Application rules and UI] --> Input[Digital input]
    App --> Clock[120 Hz tick clock]
    Clock --> World[World and object lifecycle]
    Input --> World
    World --> Grid[Dynamic grid or static topology]
    Grid --> Collision[Collision queries]
    Grid --> Nav[Point and half-edge routing]
    App --> Data[Config, settings, resources, meshes]
    App --> Session[Replay and TCP input exchange]
    App --> Media[Windows window, OpenGL, WAV]
```

| Subsystem | Primary interface | Direct dependencies | Status |
| --- | --- | --- | --- |
| Arena editing | `DynamicGrid`, `WallId` | Spade, collision index | Implemented; mesh parity remains experimental |
| Collision | `WallProvider`, sweep/raycast functions | Coordinates, wall geometry | Implemented and regression-tested |
| Simulation | `World`, `WorldObject`, `TickClock` | Arena snapshots, object callbacks | Implemented; application owns movement rules |
| Input | `DigitalInput` | Standard collections | Implemented with ordered press events |
| Routing | `find_path`, `find_edge_path` | Dynamic grid, waypoints | Experimental; point-body assumptions apply |
| Configuration/resources | `ConfigProgram`, `SettingRegistry`, `ResourceRoot` | Filesystem | Implemented subset, not a full client pipeline |
| Models | `Mesh` | Resource files | OBJ and indexed MOD implemented |
| Replay | `ReplayReader`, `ReplayWriter` | Input frames | Implemented engine-specific format |
| Networking | `Peer` | TCP, replay input frame | Implemented two-peer protocol; no upstream compatibility |
| Rendering/audio | `Graphics`, `Window`, `WaveClip` | Win32, WGL, GDI+, MCI | Windows-only compatibility backend |

## Arenas, walls, and collision

`Coord` stores a two-dimensional position. `WallSegment` stores two endpoints
with height and obstacle metadata. `WindingAxes` maps headings to the permitted
directions for an arena. [Coordinates](../src/coord.rs) · [Geometry](../src/geometry.rs)

`DynamicGrid` owns a rectangular arena with an implicit blocking perimeter.
Each successful edit rebuilds a constrained Delaunay triangulation and a
spatial index together. An invalid edit leaves both views intact. Use
`insert_walls` to batch geometry additions into one rebuild. Keep `WallId`
handles for walls you plan to replace or remove, and check `revision()` before
reusing triangle or collision indices. The static `GridTopology` represents
half-edge connectivity for segments whose intersections have already been
split into shared endpoints. [Editable grid](../src/dynamic_grid.rs) ·
[Static topology](../src/topology.rs)

`WallProvider` supplies candidates for `first_wall_intersection` and
`raycast_walls`. `WallGrid` narrows queries with spatial buckets. The sweep
returns the earliest contact along a movement segment, with its position and
fractions along the movement and wall. It skips near-zero movement fractions
so objects can move away from a wall they already touch. The application
decides how an object responds to contact. [Collision](../src/collision.rs)

The legacy half-edge intersection functions preserve the original
single-precision arithmetic. The checked function includes segment endpoint
contacts. The unchecked function intersects the supporting lines or computes
the original near-parallel fallback position. [Legacy edge geometry](../src/legacy_edges.rs)

## Simulation and input

`TickClock` converts elapsed wall time into 120 Hz simulation ticks and
carries fractional time between calls. It caps the catch-up interval at a
quarter second. `DigitalInput` keeps held controls and a first-in, first-out
queue of new press events. A brief press remains queued after release, and
platform key repeats generate no extra press events. [Clock](../src/clock.rs) ·
[Digital input](../src/input.rs)

`World` owns registered `WorldObject` values. During `step`, active objects
run in registration order and see the same start-of-tick object snapshot.
Interactions target objects flagged as interesting, including inactive
ones. Object callbacks can queue additions, removals, and activity changes
that take effect after the tick. A repeat request can receive up to eleven
extra calls with zero elapsed simulation time. A finish request removes or
deactivates the object according to its configured policy.

Objects receive lifecycle events when registered, activated, deactivated,
or removed. Active objects receive notifications from `begin_round` and
`end_round`. Edit the world's dynamic arena between ticks. The
[headless example](../examples/headless.rs) shows an object deactivating
when it hits a wall and a route opening after the wall is removed.
[World and object lifecycle](../src/world.rs)

## Pathfinding

- `navigation::find_path` finds a face corridor with A* and shortens it with
  a funnel. It checks the resulting line segments against the walls. Routes
  include their endpoints, treat walls as blocked, and model a point without
  a body radius. Corridor selection can miss a globally shorter route.
  [Point navigation](../src/navigation.rs)
- `edge_path::find_edge_path` searches directed half-edges using travel
  costs and clearance penalties. `EdgePathPolicy` lets an object set edge
  costs, classify dangerous and massive walls, and supply walls that are
  waiting to enter the mesh. `find_edge_path_in_faces` accepts face indices
  from the current revision when the caller already knows the start and goal
  faces. [Half-edge search](../src/edge_path.rs)
- A `WaypointPath` starts at the first waypoint after the starting point and
  ends at the goal. Edge waypoints pair a vertex with an offset toward its
  triangle for steering. The goal's offset is zero. Use `proceed` to advance
  the cursor toward the goal. [Waypoints](../src/waypoints.rs)

The half-edge search uses the Spade mesh and geometric clearance probes.
Mesh construction and floating-point differences can change the resulting
route relative to the original C++ engine.

## Replay and networking

`ReplayWriter` and `ReplayReader` stream one `InputFrame` per tick. The
version 1 format includes the tick rate in its header and encodes left, right,
brake, and restart as bits in a byte. Playback requires the same starting
world and settings as recording because the format stores inputs alone.
[Replay](../src/replay.rs)

`Peer` exchanges the same input frames between two TCP peers. The handshake
checks the protocol version, tick rate, seat, and a caller-provided simulation
signature. After the handshake, `poll_tick` services the connection without
blocking and yields a tick only when both frames are available. Tick results
are ordered host first, guest second. The application runs its own
simulation and advances it from those paired inputs. [Networking](../src/net.rs)

## Resources, rendering, and audio

`ResourceRoot` reads files relative to a caller-selected directory and
checks that resolved paths remain inside it. `ConfigProgram` expands
configuration includes and retains directives in load order. A
`SettingRegistry` applies known directives to typed settings and invokes
registered callbacks. `Mesh` loads polygonal OBJ geometry and indexed MOD
triangles. OBJ texture coordinates are retained when present. The MOD
loader generates them from the model's XZ plane.
[Resources](../src/resource.rs) · [Configuration](../src/config.rs) ·
[Typed settings](../src/settings.rs) · [Meshes](../src/mesh.rs)

The Windows backend provides a Win32 window, a double-buffered OpenGL
context, texture loading through GDI+, and frame operations for quads and
meshes. The application supplies camera transforms and draw calls. `WaveClip`
wraps Windows MCI WAV playback with operations to start from the beginning,
stop, and check playing status. [Window](../src/window.rs) ·
[Graphics](../src/graphics.rs) · [Audio](../src/audio.rs)

`RETROCYCLES_VSYNC=1` requests a swap interval of one; unset, `0`, or any
unrecognized value requests interval zero. Context creation fails when V-Sync
is explicitly requested but `WGL_EXT_swap_control` is unavailable. The engine
does not contain a render-loop FPS limiter or advance the simulation during
`present`; applications implement optional frame pacing separately.

## Compatibility and roadmap

The Rust API is experimental. Full Retrocycles engine replacement requires
compatibility for the original mesh construction and movement behavior,
per-object network prediction, additional networking and media support,
menus and text rendering, and a native integration interface. The current
TCP input exchange uses the Arena Engine protocol. The built-in window,
renderer, and WAV playback APIs are available on Windows.

The coordinate, half-edge, and waypoint ports derive from Armagetron
Advanced 0.2.9.3, the upstream project for Retrocycles. The matching
reference revision is `c8489cf5cf43316ec04b55cddb2cfe5165e02ba3`.
The source files carry their original attribution. Arena Engine is licensed
under GPL-2.0-or-later.
[Upstream reference revision](https://gitlab.com/armagetronad/armagetronad/-/commit/c8489cf5cf43316ec04b55cddb2cfe5165e02ba3)
· [License](../LICENSE.txt)
