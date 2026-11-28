//! Reusable engine systems for arena simulations.
//!
//! The library owns geometry, timing, resource loading, settings, and session
//! primitives. The application supplies its rules, assets, and user interface.

#[cfg(windows)]
pub mod audio;
pub mod clock;
pub mod collision;
pub mod config;
pub mod coord;
pub mod dynamic_grid;
pub mod edge_path;
pub mod geometry;
#[cfg(windows)]
pub mod graphics;
pub mod input;
pub mod legacy_edges;
pub mod mesh;
pub mod navigation;
pub mod net;
pub mod replay;
pub mod resource;
pub mod settings;
pub mod topology;
pub mod waypoints;
#[cfg(windows)]
pub mod window;
pub mod world;
