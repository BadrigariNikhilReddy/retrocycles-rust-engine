# Retrocycles compatibility status

The long-term objective is to replace engine internals while preserving the
original game. This crate alone is not that replacement.

| Area | Current state |
| --- | --- |
| Coordinates and half-edge intersections | Ported with original attribution; regression-tested |
| Half-edge path search and waypoints | Ported behavior on the Rust/Spade mesh; mesh differences remain |
| Editable arena and collision index | Rust implementation with stable wall IDs and atomic rebuilds |
| Fixed-tick world and input | Rust implementation; application supplies movement/game rules |
| Replay | Engine-specific tick-input format, not original recording compatibility |
| TCP networking | Two-peer input protocol, not original server protocol |
| Resources/configuration/models | Partial loaders; not a complete original client resource pipeline |
| Rendering/audio/windowing | Minimal Windows adapters; menus, HUD, and full scene parity absent |
| Original assets | Not redistributed by this repository |

The pinned reference is Armagetron Advanced commit
`c8489cf5cf43316ec04b55cddb2cfe5165e02ba3`. Derived files remain
GPL-2.0-or-later and retain source notices. Original assets may carry separate
terms and must be reviewed before redistribution.
