//! Geometric collision primitives ported from the original half-edge engine.
//!
//! Source: Armagetron Advanced 0.2.9.3, `eHalfEdge::IntersectWith` in
//! `src/engine/eGrid.cpp` and the wall-crossing path in
//! `src/engine/eGameObject.cpp`. The spatial grid supplies candidate walls
//! while the sweep functions calculate the exact intersection.

use crate::coord::Coord;
use crate::geometry::WallSegment;
use std::collections::{HashMap, HashSet};

const MAX_GRID_CELLS: i64 = 4096;

#[derive(Clone, Copy, Debug)]
struct CellBounds {
    left: i32,
    right: i32,
    bottom: i32,
    top: i32,
}

impl CellBounds {
    fn between(start: Coord, end: Coord, cell_size: f32) -> Self {
        let cell = |coord: f32| (coord / cell_size).floor() as i32;
        Self {
            left: cell(start.x.min(end.x)),
            right: cell(start.x.max(end.x)),
            bottom: cell(start.y.min(end.y)),
            top: cell(start.y.max(end.y)),
        }
    }

    fn is_oversized(self) -> bool {
        let width = i64::from(self.right) - i64::from(self.left) + 1;
        let height = i64::from(self.top) - i64::from(self.bottom) + 1;
        width.saturating_mul(height) > MAX_GRID_CELLS
    }

    fn overlaps(self, other: Self) -> bool {
        self.left <= other.right
            && other.left <= self.right
            && self.bottom <= other.top
            && other.bottom <= self.top
    }
}

/// Uniform spatial buckets used to narrow static and moving-wall queries.
#[derive(Clone, Debug)]
pub struct WallGrid {
    cell_size: f32,
    cells: HashMap<(i32, i32), Vec<usize>>,
    oversized: HashMap<usize, CellBounds>,
    segment_count: usize,
}

impl Default for WallGrid {
    fn default() -> Self {
        Self {
            cell_size: 16.0,
            cells: HashMap::new(),
            oversized: HashMap::new(),
            segment_count: 0,
        }
    }
}

impl WallGrid {
    pub fn is_empty(&self) -> bool {
        self.segment_count == 0
    }

    pub fn clear(&mut self) {
        self.cells.clear();
        self.oversized.clear();
        self.segment_count = 0;
    }

    pub fn insert(&mut self, index: usize, wall: &WallSegment) {
        self.segment_count = self.segment_count.max(index + 1);
        let bounds = CellBounds::between(wall.start, wall.end, self.cell_size);
        if bounds.is_oversized() {
            self.oversized.insert(index, bounds);
        } else {
            self.oversized.remove(&index);
            self.insert_cells(index, bounds);
        }
    }

    pub fn update(&mut self, index: usize, old_wall: &WallSegment, new_wall: &WallSegment) {
        self.segment_count = self.segment_count.max(index + 1);
        let bounds = CellBounds::between(new_wall.start, new_wall.end, self.cell_size);
        if bounds.is_oversized() {
            // Previously bucketed portions remain valid. Subsequent growth
            // only updates the bounds, so bucket storage is capped per wall.
            self.oversized.insert(index, bounds);
        } else if self.oversized.remove(&index).is_some() {
            self.insert_cells(index, bounds);
        } else {
            let old_bounds = CellBounds::between(old_wall.start, old_wall.end, self.cell_size);
            self.insert_new_cells(index, old_bounds, bounds);
        }
    }

    pub fn candidates(&self, start: Coord, end: Coord) -> Vec<usize> {
        let bounds = CellBounds::between(start, end, self.cell_size);
        if bounds.is_oversized() {
            return (0..self.segment_count).collect();
        }
        let mut seen: HashSet<_> = self
            .oversized
            .iter()
            .filter_map(|(&index, &wall)| bounds.overlaps(wall).then_some(index))
            .collect();
        for x in bounds.left..=bounds.right {
            for y in bounds.bottom..=bounds.top {
                if let Some(indices) = self.cells.get(&(x, y)) {
                    seen.extend(indices.iter().copied());
                }
            }
        }
        let mut candidates: Vec<_> = seen.into_iter().collect();
        candidates.sort_unstable();
        candidates
    }

    fn insert_cells(&mut self, index: usize, bounds: CellBounds) {
        for x in bounds.left..=bounds.right {
            for y in bounds.bottom..=bounds.top {
                let bucket = self.cells.entry((x, y)).or_default();
                if !bucket.contains(&index) {
                    bucket.push(index);
                }
            }
        }
    }

    fn insert_new_cells(&mut self, index: usize, old: CellBounds, new: CellBounds) {
        if !old.overlaps(new) {
            self.insert_cells(index, new);
            return;
        }

        // Cover the new bounding rectangle with only the strips that weren't
        // already indexed. Indexing the short extension alone could miss
        // cells along the existing span when the wall changes angle slightly.
        if new.left < old.left {
            self.insert_cells(
                index,
                CellBounds {
                    right: old.left - 1,
                    ..new
                },
            );
        }
        if new.right > old.right {
            self.insert_cells(
                index,
                CellBounds {
                    left: old.right + 1,
                    ..new
                },
            );
        }

        let shared_columns = CellBounds {
            left: new.left.max(old.left),
            right: new.right.min(old.right),
            ..new
        };
        if new.bottom < old.bottom {
            self.insert_cells(
                index,
                CellBounds {
                    top: old.bottom - 1,
                    ..shared_columns
                },
            );
        }
        if new.top > old.top {
            self.insert_cells(
                index,
                CellBounds {
                    bottom: old.top + 1,
                    ..shared_columns
                },
            );
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WallIntersection {
    pub segment_index: usize,
    pub position: Coord,
    /// Fraction along the object's movement segment.
    pub movement_ratio: f32,
    /// Fraction along the map wall segment.
    pub wall_ratio: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct WallRayHit {
    pub intersection: WallIntersection,
    /// Distance parameter along the ray direction (the direction need not be normalized).
    pub distance: f32,
    pub wall_length: f32,
}

impl WallIntersection {
    pub fn time(self, start_time: f32, end_time: f32) -> f32 {
        start_time + (end_time - start_time) * self.movement_ratio
    }
}

/// Wall geometry and spatial candidates for a sweep. Implementations may
/// return extra candidates, but must include every wall that the sweep may hit.
/// Candidate order can be arbitrary. Equal-time hits select the smallest index.
pub trait WallProvider {
    fn wall_at_index(&self, index: usize) -> Option<&WallSegment>;
    fn candidates(&self, start: Coord, end: Coord) -> Vec<usize>;
}

impl WallProvider for [WallSegment] {
    fn wall_at_index(&self, index: usize) -> Option<&WallSegment> {
        self.get(index)
    }

    fn candidates(&self, _start: Coord, _end: Coord) -> Vec<usize> {
        (0..self.len()).collect()
    }
}

/// Find the earliest wall contact along a nonzero movement span.
///
/// Both segments accept endpoint hits. Contacts at the movement start within
/// the normalized tolerance are suppressed so an object can leave a contact.
///
/// ```
/// use arena_engine::{collision::first_wall_intersection, coord::Coord, geometry::WallSegment};
///
/// let walls = [WallSegment {
///     start: Coord::new(2.0, -1.0),
///     end: Coord::new(2.0, 1.0),
///     height: 1.0,
///     obstacle: true,
/// }];
/// let hit = first_wall_intersection(walls.as_slice(), Coord::ZERO, Coord::new(4.0, 0.0));
/// assert_eq!(hit.unwrap().movement_ratio, 0.5);
/// ```
pub fn first_wall_intersection(
    field: &(impl WallProvider + ?Sized),
    movement_start: Coord,
    movement_end: Coord,
) -> Option<WallIntersection> {
    let mut earliest: Option<WallIntersection> = None;
    let mut earliest_ratio = f64::INFINITY;
    let candidates = field.candidates(movement_start, movement_end);
    for segment_index in candidates {
        let Some(wall) = field.wall_at_index(segment_index) else {
            continue;
        };
        let Some((position, movement_ratio, wall_ratio)) =
            intersect_segments(movement_start, movement_end, wall)
        else {
            continue;
        };
        // Ignore contacts at the start of the sweep rather than repeatedly
        // hitting a surface the moving object is just leaving.
        if movement_ratio <= 1.0e-6 {
            continue;
        }
        // Keep full precision when comparing hits from different candidates.
        if movement_ratio < earliest_ratio
            || (movement_ratio == earliest_ratio
                && earliest.is_some_and(|hit| segment_index < hit.segment_index))
        {
            earliest_ratio = movement_ratio;
            earliest = Some(WallIntersection {
                segment_index,
                position,
                movement_ratio: movement_ratio as f32,
                wall_ratio: wall_ratio as f32,
            });
        }
    }
    earliest
}

/// Raycast against walls, returning the nearest forward hit.
pub fn raycast_walls(
    field: &(impl WallProvider + ?Sized),
    origin: Coord,
    direction: Coord,
    max_distance: f32,
) -> Option<WallRayHit> {
    let hit = first_wall_intersection(field, origin, origin + direction * max_distance)?;
    let wall = field.wall_at_index(hit.segment_index)?;
    Some(WallRayHit {
        intersection: hit,
        distance: hit.movement_ratio * max_distance,
        wall_length: (wall.end - wall.start).norm(),
    })
}

fn intersect_segments(
    movement_start: Coord,
    movement_end: Coord,
    wall: &WallSegment,
) -> Option<(Coord, f64, f64)> {
    let difference = |a: Coord, b: Coord| {
        [
            f64::from(a.x) - f64::from(b.x),
            f64::from(a.y) - f64::from(b.y),
        ]
    };
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let movement = difference(movement_end, movement_start);
    let wall_direction = difference(wall.end, wall.start);
    let offset = difference(wall.start, movement_start);
    let divisor = cross(movement, wall_direction);
    // Preserve the existing policy for parallel, collinear and zero-length spans.
    if !divisor.is_finite() || divisor == 0.0 {
        return None;
    }

    // Solve start + t * movement = wall.start + u * wall_direction before
    // rounding the position back to engine coordinates. Reprojecting a rounded
    // position can turn an interior hit into an apparent start contact.
    let movement_ratio = cross(offset, wall_direction) / divisor;
    let wall_ratio = cross(offset, movement) / divisor;
    if !(0.0..=1.0).contains(&movement_ratio) || !(0.0..=1.0).contains(&wall_ratio) {
        return None;
    }
    let position = if movement_ratio <= 0.5 {
        Coord::new(
            (f64::from(movement_start.x) + movement[0] * movement_ratio) as f32,
            (f64::from(movement_start.y) + movement[1] * movement_ratio) as f32,
        )
    } else {
        let remaining = 1.0 - movement_ratio;
        Coord::new(
            (f64::from(movement_end.x) - movement[0] * remaining) as f32,
            (f64::from(movement_end.y) - movement[1] * remaining) as f32,
        )
    };
    Some((position, movement_ratio, wall_ratio))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(start: Coord, end: Coord) -> WallSegment {
        WallSegment {
            start,
            end,
            height: 1.0,
            obstacle: false,
        }
    }

    #[test]
    fn short_sweep_keeps_interior_hit_when_position_rounds_to_start() {
        let start = Coord::new(16_777_216.0, 16_777_216.0);
        let end = start + Coord::new(2.0, 2.0);
        let walls = [wall(
            start + Coord::new(0.0, 2.0),
            start + Coord::new(2.0, -2.0),
        )];

        let hit = first_wall_intersection(walls.as_slice(), start, end).expect("interior wall hit");

        assert_eq!(hit.movement_ratio, 1.0 / 3.0);
        assert_eq!(hit.wall_ratio, 1.0 / 3.0);
        assert_eq!(hit.position.x, start.x);
        assert_eq!(hit.position.y, start.y);
    }

    #[test]
    fn ignores_start_contact_and_keeps_first_tied_endpoint_hit() {
        let start = Coord::ZERO;
        let end = Coord::new(4.0, 0.0);
        let walls = [
            wall(start, Coord::new(0.0, 2.0)),
            wall(end, Coord::new(4.0, 2.0)),
            wall(Coord::new(4.0, -2.0), end),
        ];

        let hit = first_wall_intersection(walls.as_slice(), start, end).expect("endpoint wall hit");

        assert_eq!(hit.segment_index, 1);
        assert_eq!(hit.movement_ratio, 1.0);
        assert_eq!(hit.wall_ratio, 0.0);
        assert_eq!(hit.position.x, end.x);
        assert_eq!(hit.position.y, end.y);
    }

    #[test]
    fn equal_time_hits_use_segment_index_even_when_candidates_are_unsorted() {
        struct UnsortedWalls([WallSegment; 2]);

        impl WallProvider for UnsortedWalls {
            fn wall_at_index(&self, index: usize) -> Option<&WallSegment> {
                self.0.get(index)
            }

            fn candidates(&self, _start: Coord, _end: Coord) -> Vec<usize> {
                vec![1, 0]
            }
        }

        let contact = Coord::new(2.0, 0.0);
        let walls = UnsortedWalls([
            wall(contact, Coord::new(2.0, 1.0)),
            wall(contact, Coord::new(2.0, -1.0)),
        ]);
        let hit = first_wall_intersection(&walls, Coord::ZERO, Coord::new(4.0, 0.0)).unwrap();
        assert_eq!(hit.segment_index, 0);
    }
}
