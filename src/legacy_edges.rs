//! Half-edge intersections for the original arena's movement and tessellation.
//!
//! Copyright (C) 2000 Manuel Moos and the Armagetron Advanced contributors.
//! Ported from `eHalfEdge::IntersectWith` and `IntersectWithCareless` in
//! Armagetron Advanced 0.2.9.3 `src/engine/eGrid.cpp`. GPL-2.0-or-later.

use crate::coord::{Coord, EPS};

/// The original closed-segment test, including contacts at either endpoint.
///
/// Computes in single precision and projects the rounded intersection onto
/// both edges, as required by the existing C++ movement and wall logic.
pub fn checked_half_edge_intersection(a: Coord, b: Coord, c: Coord, d: Coord) -> Option<Coord> {
    let direction = b - a;
    let other_direction = d - c;
    let divisor = direction * other_direction;
    if divisor == 0.0 {
        return None;
    }
    let point = a - direction * (((a - c) * other_direction) / divisor);
    let along = Coord::v(a, point, b);
    let other_along = Coord::v(c, point, d);

    // The upstream comparisons are ordered: NaN ratios do not reject a hit.
    #[allow(clippy::manual_range_contains)]
    if along < 0.0 || along > 1.0 || other_along < 0.0 || other_along > 1.0 {
        return None;
    }
    Some(point)
}

/// Intersect the supporting lines or return their original near-parallel
/// fallback point. Movement callers project this point onto the face edge.
pub fn unchecked_half_edge_intersection(a: Coord, b: Coord, c: Coord, d: Coord) -> Coord {
    let direction = b - a;
    let other_direction = d - c;
    let divisor = direction * other_direction;
    if divisor.abs() > EPS * Coord::estimated_range_of_mult(direction, other_direction) {
        return a - direction * (((a - c) * other_direction) / divisor);
    }

    let mut length = direction.norm();
    let mut other_length = other_direction.norm();
    if length + other_length <= 0.0 {
        length = 1.0;
        other_length = 1.0;
    }

    // Swap the weights so the shorter edge contributes more to the result.
    // The original `.5` literal promotes the rounded length sum to double.
    let scale = (0.5 / f64::from(length + other_length)) as f32;
    ((a + b) * other_length + (c + d) * length) * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_intersection_keeps_contacts_at_both_ends() {
        let start = Coord::ZERO;
        let end = Coord::new(4.0, 0.0);
        for contact in [start, end] {
            let wall_end = contact + Coord::new(0.0, 2.0);
            assert_eq!(
                checked_half_edge_intersection(start, end, contact, wall_end),
                Some(contact)
            );
        }
    }

    #[test]
    fn only_the_unchecked_intersection_accepts_a_point_beyond_an_edge() {
        let start = Coord::ZERO;
        let end = Coord::new(1.0, 0.0);
        let wall_start = Coord::new(2.0, -1.0);
        let wall_end = Coord::new(2.0, 1.0);
        assert!(checked_half_edge_intersection(start, end, wall_start, wall_end).is_none());
        assert_eq!(
            unchecked_half_edge_intersection(start, end, wall_start, wall_end),
            Coord::new(2.0, 0.0)
        );
    }

    #[test]
    fn nearly_parallel_line_uses_swapped_weights_for_the_fallback() {
        let start = Coord::ZERO;
        let end = Coord::new(8.0, 0.0);
        let short_start = Coord::new(0.0, 0.5);
        let short_end = Coord::new(1.0, 0.5f32.next_up());
        assert!(checked_half_edge_intersection(start, end, short_start, short_end).is_none());
        assert_eq!(
            unchecked_half_edge_intersection(start, end, short_start, short_end),
            Coord::new(8.0 / 9.0, 4.0 / 9.0)
        );
    }

    #[test]
    fn two_degenerate_edges_fall_back_to_the_midpoint_between_them() {
        let a = Coord::new(-2.0, 10.0);
        let b = Coord::new(4.0, -8.0);
        assert!(checked_half_edge_intersection(a, a, b, b).is_none());
        assert_eq!(
            unchecked_half_edge_intersection(a, a, b, b),
            Coord::new(1.0, 1.0)
        );
    }
}
