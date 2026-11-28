//! Waypoint storage and traversal ported from `src/engine/ePath.cpp` and
//! `ePath.h` in Armagetron Advanced 0.2.9.3.
//!
//! Copyright (C) 2000 Manuel Moos and the Armagetron Advanced contributors.
//! Distributed under GPL-2.0-or-later.

use crate::coord::Coord;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    /// The goal or a starting vertex of a half edge in the path.
    pub position: Coord,
    /// An inward displacement toward the triangle that owns the half edge.
    /// The goal has no displacement.
    pub offset: Coord,
}

/// Waypoints reconstructed from the goal back toward the starting triangle.
/// The most recently added waypoint becomes current. Proceeding moves toward
/// the goal and leaves the goal current when there is nowhere further to go.
#[derive(Clone, Debug, Default)]
pub struct WaypointPath {
    waypoints: Vec<Waypoint>,
    cursor: Option<usize>,
}

impl WaypointPath {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn valid(&self) -> bool {
        self.current().is_some()
    }

    pub fn current(&self) -> Option<Waypoint> {
        self.waypoints.get(self.cursor?).copied()
    }

    pub fn current_position(&self) -> Option<Coord> {
        self.current().map(|waypoint| waypoint.position)
    }

    pub fn current_offset(&self) -> Option<Coord> {
        self.current().map(|waypoint| waypoint.offset)
    }

    /// Move one waypoint toward the goal and return whether the cursor moved.
    pub fn proceed(&mut self) -> bool {
        let Some(previous) = self.cursor.and_then(|cursor| cursor.checked_sub(1)) else {
            return false;
        };
        self.cursor = Some(previous);
        true
    }

    /// Move one waypoint toward the starting triangle.
    pub fn go_back(&mut self) -> bool {
        let next = self.cursor.map_or(0, |cursor| cursor + 1);
        if next >= self.waypoints.len() {
            return false;
        }
        self.cursor = Some(next);
        true
    }

    pub fn clear(&mut self) {
        self.waypoints.clear();
        self.cursor = None;
    }

    pub(crate) fn add_goal(&mut self, point: Coord) {
        self.add(Waypoint {
            position: point,
            offset: Coord::ZERO,
        });
    }

    pub(crate) fn add_edge(&mut self, origin: Coord, next_vertex: Coord, previous_vertex: Coord) {
        // The original takes half of the displacement to the midpoint of the
        // opposite side, then caps the resulting offset at one world unit.
        let mut offset = ((previous_vertex + next_vertex) * 0.5 - origin) * 0.5;
        let length = offset.norm();
        if length > 1.0 {
            offset *= 1.0 / length;
        }
        self.add(Waypoint {
            position: origin,
            offset,
        });
    }

    fn add(&mut self, waypoint: Waypoint) {
        let index = self.cursor.map_or(0, |cursor| cursor + 1);
        if let Some(entry) = self.waypoints.get_mut(index) {
            *entry = waypoint;
        } else {
            self.waypoints.push(waypoint);
        }
        self.cursor = Some(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_cleared_paths_have_no_current_waypoint() {
        let mut path = WaypointPath::new();
        assert!(!path.valid());
        assert_eq!(path.current(), None);
        assert!(!path.proceed());
        assert!(!path.go_back());

        let goal = Coord::new(4.0, -2.0);
        path.add_goal(goal);
        assert!(path.valid());
        assert_eq!(path.current_position(), Some(goal));
        assert_eq!(path.current_offset(), Some(Coord::ZERO));
        assert!(!path.proceed());
        assert!(!path.go_back());

        path.clear();
        assert!(!path.valid());
        assert_eq!(path.current_position(), None);
        assert_eq!(path.current_offset(), None);
        assert!(!path.proceed());
        assert!(!path.go_back());
        path.add_goal(Coord::new(2.0, 3.0));
        assert_eq!(path.current_position(), Some(Coord::new(2.0, 3.0)));
    }

    #[test]
    fn triangle_offset_is_halfway_to_opposite_midpoint_and_orientation_independent() {
        let mut path = WaypointPath::new();
        let origin = Coord::new(2.0, -3.0);
        let adjacent = [Coord::new(3.0, -3.0), Coord::new(2.0, -2.0)];
        let expected = Waypoint {
            position: origin,
            offset: Coord::new(0.25, 0.25),
        };
        path.add_edge(origin, adjacent[0], adjacent[1]);
        assert_eq!(path.current(), Some(expected));
        path.add_edge(origin, adjacent[1], adjacent[0]);
        assert_eq!(path.current(), Some(expected));
    }

    #[test]
    fn long_offsets_are_normalized_to_one_world_unit() {
        let mut path = WaypointPath::new();
        path.add_edge(
            Coord::new(1.0, -2.0),
            Coord::new(21.0, -2.0),
            Coord::new(1.0, 13.0),
        );
        let offset = path.current_offset().unwrap();
        assert!((offset.x - 0.8).abs() < 1.0e-6);
        assert!((offset.y - 0.6).abs() < 1.0e-6);
        assert!((offset.norm() - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn traversal_follows_reverse_insertion_order_and_stops_at_both_ends() {
        let mut path = WaypointPath::new();
        let goal = Coord::new(6.0, 5.0);
        let middle = Coord::new(4.0, 2.0);
        let first = Coord::new(1.0, 3.0);
        path.add_goal(goal);
        path.add_edge(middle, Coord::new(3.0, 2.0), Coord::new(4.0, 4.0));
        path.add_edge(first, Coord::new(2.0, 3.0), Coord::new(1.0, 4.0));

        assert_eq!(path.current_position(), Some(first));
        assert!(!path.go_back());
        assert!(path.proceed());
        assert_eq!(path.current_position(), Some(middle));
        assert!(path.proceed());
        assert!(!path.proceed());
        assert!(path.valid());
        assert_eq!(path.current_position(), Some(goal));
        assert!(path.go_back());
        assert_eq!(path.current_position(), Some(middle));
        assert!(path.go_back());
        assert!(!path.go_back());
        assert_eq!(path.current_position(), Some(first));
    }
}
