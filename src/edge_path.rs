//! Directional edge search derived from upstream `eHalfEdge::FindPath` in
//! `src/engine/ePath.cpp`. Copyright (C) 2000 Manuel Moos and the
//! Armagetron Advanced contributors. Distributed under GPL-2.0-or-later.

use crate::collision::WallProvider;
use crate::coord::Coord;
use crate::dynamic_grid::{DynamicGrid, WallId};
use crate::geometry::WallSegment;
use crate::waypoints::WaypointPath;
mod open_set;

use open_set::OpenSet;

/// A wall as seen by one object's pathfinding policy.
#[derive(Clone, Copy, Debug)]
pub struct PathWall<'a> {
    /// Collision segment index in the current grid revision, or index in
    /// [`EdgePathPolicy::pending_walls`] when `pending` is set.
    pub index: usize,
    /// Stable identity for an installed editable wall. The arena perimeter
    /// and not-yet-inserted walls have no ID here.
    pub id: Option<WallId>,
    pub segment: &'a WallSegment,
    pub pending: bool,
}

/// The object properties used by the directional edge search. Callbacks
/// should return consistent values for the duration of a search.
pub trait EdgePathPolicy {
    fn last_time(&self) -> f32 {
        0.0
    }

    /// Distance multiplier for following an edge. `None` is an open edge.
    /// A nonfinite multiplier suppresses travel along the triangle edges.
    fn pathfinding_modifier(&self, _wall: Option<PathWall<'_>>) -> f32 {
        1.0
    }

    /// Return true if the object cannot pass this wall. `wall_ratio` is
    /// measured from the start of the original segment, so the midpoint of
    /// a split mesh edge need not have original wall ratio `0.5`.
    fn edge_is_dangerous(&self, wall: Option<PathWall<'_>>, _time: f32, _wall_ratio: f32) -> bool {
        wall.is_some()
    }

    /// The clearance sensor considers only massive walls. Crossing an edge
    /// still uses the object's danger policy, as in the original engine.
    fn wall_is_massive(&self, _wall: PathWall<'_>) -> bool {
        true
    }

    /// Walls drawn but not inserted into the mesh yet. Their crossings block
    /// movement along an edge regardless of danger, as in `CrossesNewWall`.
    /// The clearance probe applies the danger policy to them normally.
    fn pending_walls(&self) -> &[WallSegment] {
        &[]
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultEdgePathPolicy;

impl EdgePathPolicy for DefaultEdgePathPolicy {}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Edge {
    face: usize,
    index: usize,
}

impl Edge {
    fn next(self) -> Self {
        Self {
            index: (self.index + 1) % 3,
            ..self
        }
    }

    fn prev(self) -> Self {
        Self {
            index: (self.index + 2) % 3,
            ..self
        }
    }

    fn slot(self) -> usize {
        self.face * 3 + self.index
    }
}

#[derive(Clone, Copy)]
struct Record {
    length: f32,
    predecessor: Option<Edge>,
    closed: bool,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            length: f32::INFINITY,
            predecessor: None,
            closed: false,
        }
    }
}

struct Search<'a, P: ?Sized> {
    grid: &'a DynamicGrid,
    policy: &'a P,
    time: f32,
    pending: &'a [WallSegment],
    records: Vec<Record>,
    open: OpenSet,
}

/// Search directional half edges using the original length estimate and
/// clearance penalty. Touching shared vertices requires switching faces
/// across edges the policy accepts, even though the position does not change.
///
/// The path cursor starts at the first reconstructed waypoint; the start
/// point is omitted, and the last waypoint is the goal with zero offset.
/// Edge waypoints retain their exact vertex and an inward offset. Callers
/// use the offset to choose a point inside the waypoint's triangle rather
/// than steering exactly through a mesh vertex. For literal wall-checked
/// straight segments use the separate point navigation API.
pub fn find_edge_path(
    grid: &DynamicGrid,
    start: Coord,
    goal: Coord,
    policy: &(impl EdgePathPolicy + ?Sized),
) -> Option<WaypointPath> {
    let source = grid.locate_face(start)?;
    let target = grid.locate_face(goal)?;
    find_edge_path_in_faces(grid, (start, source), (goal, target), policy)
}

/// Search with the object's known start and goal faces, as in the original
/// engine. This distinguishes two sides of a wall at the same coordinates.
/// Callers supply faces from the current mesh revision containing each point.
pub fn find_edge_path_in_faces(
    grid: &DynamicGrid,
    (start, source): (Coord, usize),
    (goal, target): (Coord, usize),
    policy: &(impl EdgePathPolicy + ?Sized),
) -> Option<WaypointPath> {
    if source >= grid.faces().len()
        || target >= grid.faces().len()
        || ![start.x, start.y, goal.x, goal.y]
            .into_iter()
            .all(f32::is_finite)
    {
        return None;
    }
    let mut search = Search::new(grid, policy)?;

    for index in 0..3 {
        let edge = Edge {
            face: source,
            index,
        };
        let position = search.position(edge);
        search.offer(
            edge,
            distance(position, start) + distance(position, goal),
            None,
        );
    }

    while let Some((edge, length)) = search.open.pop() {
        let record = &mut search.records[edge.slot()];
        record.closed = true;
        if edge.face == target {
            return search.reconstruct(edge, source, goal);
        }
        search.extend(edge, length, goal);
    }
    None
}

impl<'a, P: EdgePathPolicy + ?Sized> Search<'a, P> {
    fn new(grid: &'a DynamicGrid, policy: &'a P) -> Option<Self> {
        let edge_count = grid.faces().len().checked_mul(3)?;
        Some(Self {
            grid,
            policy,
            time: policy.last_time(),
            pending: policy.pending_walls(),
            records: vec![Record::default(); edge_count],
            open: OpenSet::new(edge_count),
        })
    }

    fn position(&self, edge: Edge) -> Coord {
        self.grid.faces()[edge.face].vertices[edge.index]
    }

    fn twin(&self, edge: Edge) -> Option<Edge> {
        self.grid
            .edge_neighbor(edge.face, edge.index)
            .map(|(face, index)| Edge { face, index })
    }

    fn offer(&mut self, edge: Edge, length: f32, predecessor: Option<Edge>) {
        let record = &mut self.records[edge.slot()];
        if length.is_finite() && !record.closed && length < record.length {
            *record = Record {
                length,
                predecessor,
                closed: false,
            };
            self.open.offer(edge, length);
        }
    }

    fn extend(&mut self, edge: Edge, length: f32, goal: Coord) {
        let next = edge.next();
        let prev = edge.prev();
        let origin = self.position(edge);
        let next_position = self.position(next);
        let prev_position = self.position(prev);
        let penalty = self.penalty(origin, next_position);
        let modifier = self.policy.pathfinding_modifier(self.modifier_wall(edge));
        let remaining = distance(origin, goal);

        if !self.crosses_pending(origin, next_position) {
            let closer = remaining - distance(next_position, goal);
            let way = distance(origin, next_position) * modifier;
            self.offer(next, length + way - closer + penalty, Some(edge));
        }
        if !self.crosses_pending(prev_position, origin) {
            let closer = remaining - distance(prev_position, goal);
            let way = distance(prev_position, origin) * modifier;
            self.offer(prev, length + way - closer + penalty, Some(edge));
        }

        // Both destination states start at the same vertex as the current
        // edge. Only the face changes, so there is no distance or heuristic
        // difference. The source uses this tiny positive transition cost.
        let corner_length = length + penalty + 0.000_001;
        if let Some(twin) = self.twin(edge)
            && self.can_pass(edge)
        {
            self.offer(twin.next(), corner_length, Some(edge));
        }
        if let Some(twin) = self.twin(prev)
            && self.can_pass(prev)
        {
            self.offer(twin, corner_length, Some(edge));
        }
    }

    fn reconstruct(&self, mut edge: Edge, source: usize, goal: Coord) -> Option<WaypointPath> {
        let mut path = WaypointPath::new();
        path.add_goal(goal);
        while edge.face != source {
            path.add_edge(
                self.position(edge),
                self.position(edge.next()),
                self.position(edge.prev()),
            );
            edge = self.records[edge.slot()].predecessor?;
        }
        Some(path)
    }

    fn installed_wall(&self, index: usize) -> Option<PathWall<'a>> {
        self.grid.wall_at_index(index).map(|segment| PathWall {
            index,
            id: self.grid.wall_id_at_index(index),
            segment,
            pending: false,
        })
    }

    fn edge_walls(&self, edge: Edge) -> impl Iterator<Item = PathWall<'a>> + '_ {
        self.grid
            .edge_walls(edge.face, edge.index)
            .iter()
            .copied()
            .filter_map(|index| self.installed_wall(index))
    }

    fn modifier_wall(&self, edge: Edge) -> Option<PathWall<'a>> {
        // Preserve the source's preference for a wall on the directed edge
        // over one on its twin. Overlaps are ordered by collision index.
        let direction = delta(self.position(edge.next()), self.position(edge));
        let mut walls = self.edge_walls(edge);
        let first = walls.next()?;
        std::iter::once(first)
            .chain(walls)
            .find(|wall| dot(direction, delta(wall.segment.end, wall.segment.start)) > 0.0)
            .or(Some(first))
    }

    fn can_pass(&self, edge: Edge) -> bool {
        let mut walls = self.edge_walls(edge).peekable();
        if walls.peek().is_none() {
            return !self.policy.edge_is_dangerous(None, self.time, 0.5);
        }
        let midpoint = midpoint(self.position(edge), self.position(edge.next()));
        // Unlike a single source eWall, multiple editable walls can share a
        // constrained piece in this mesh. Each must be passable.
        walls.all(|wall| {
            !self.policy.edge_is_dangerous(
                Some(wall),
                self.time,
                wall_ratio(wall.segment, midpoint),
            )
        })
    }

    fn crosses_pending(&self, from: Coord, to: Coord) -> bool {
        self.pending
            .iter()
            .any(|wall| intersection(point(from), point(to), wall).is_some())
    }

    fn penalty(&self, start: Coord, end: Coord) -> f32 {
        let direction = end - start;
        let normal = Coord::new(-direction.y, direction.x);
        let length = normal.norm();
        if length == 0.0 || !length.is_finite() {
            return 0.0;
        }
        // Form the actual one-unit sensor ray with the original REAL (f32)
        // rounding before locating any crossed wall.
        let origin = start + direction * 0.5 + normal * 0.0001;
        let tip = origin + normal * (1.0 / length);
        let candidates = self.grid.candidates(origin, tip);
        let installed = candidates
            .into_iter()
            .filter_map(|index| self.installed_wall(index));
        let pending = self
            .pending
            .iter()
            .enumerate()
            .map(|(index, segment)| PathWall {
                index,
                id: None,
                segment,
                pending: true,
            });
        let mut hit = 1.0f32;
        for wall in installed.chain(pending) {
            if let Some((distance, ratio)) = intersection(point(origin), point(tip), wall.segment)
                && (distance as f32) < hit
                && self.policy.wall_is_massive(wall)
                && self
                    .policy
                    .edge_is_dangerous(Some(wall), self.time, ratio as f32)
            {
                hit = distance as f32;
            }
        }
        (100.0 * (1.0 / (f64::from(hit) + 0.1) - 1.0 / 1.1)) as f32
    }
}

type Point = [f64; 2];

fn point(coord: Coord) -> Point {
    [f64::from(coord.x), f64::from(coord.y)]
}

#[cfg(test)]
fn coord([x, y]: Point) -> Coord {
    Coord::new(x as f32, y as f32)
}

fn difference(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn delta(a: Coord, b: Coord) -> Point {
    difference(point(a), point(b))
}

fn midpoint(a: Coord, b: Coord) -> Point {
    let [x, y] = point(a);
    let [dx, dy] = delta(b, a);
    [x + dx * 0.5, y + dy * 0.5]
}

fn distance(a: Coord, b: Coord) -> f32 {
    (a - b).norm()
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn wall_ratio(wall: &WallSegment, position: Point) -> f32 {
    let direction = delta(wall.end, wall.start);
    let offset = difference(position, point(wall.start));
    (dot(offset, direction) / dot(direction, direction)).clamp(0.0, 1.0) as f32
}

/// Like the temporary-wall intersection in the source, accept endpoint
/// crossings but leave parallel or collinear spans out of this test.
fn intersection(from: Point, to: Point, wall: &WallSegment) -> Option<(f64, f64)> {
    let direction = difference(to, from);
    let wall_direction = delta(wall.end, wall.start);
    let offset = difference(point(wall.start), from);
    let divisor = cross(direction, wall_direction);
    if divisor == 0.0 || !divisor.is_finite() {
        return None;
    }
    let along = cross(offset, wall_direction) / divisor;
    let wall_ratio = cross(offset, direction) / divisor;
    ((0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&wall_ratio))
        .then_some((along, wall_ratio))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(start: Coord, end: Coord) -> WallSegment {
        WallSegment {
            start,
            end,
            height: 1.0,
            obstacle: true,
        }
    }

    #[test]
    fn pending_crossing_removes_only_the_intersected_transition() {
        struct Pending([WallSegment; 1]);

        impl EdgePathPolicy for Pending {
            fn pending_walls(&self) -> &[WallSegment] {
                &self.0
            }

            fn edge_is_dangerous(&self, wall: Option<PathWall<'_>>, _: f32, _: f32) -> bool {
                wall.is_some_and(|wall| !wall.pending)
            }
        }

        let grid = DynamicGrid::new(Coord::ZERO, Coord::new(8.0, 8.0)).unwrap();
        let edge = Edge { face: 0, index: 0 };
        let mut empty = Search::new(&grid, &DefaultEdgePathPolicy).unwrap();
        let start = empty.position(edge);
        let end = empty.position(edge.next());
        let [x, y] = midpoint(start, end);
        let [dx, dy] = delta(end, start);
        let pending = Pending([segment(
            coord([x + dy * 0.1, y - dx * 0.1]),
            coord([x - dy * 0.1, y + dx * 0.1]),
        )]);
        let goal = Coord::new(7.0, 7.0);
        empty.extend(edge, 10.0, goal);
        let mut blocked = Search::new(&grid, &pending).unwrap();
        blocked.extend(edge, 10.0, goal);
        assert!(empty.records[edge.next().slot()].length.is_finite());
        assert!(blocked.records[edge.next().slot()].length.is_infinite());
        assert_eq!(
            blocked.records[edge.prev().slot()].length,
            empty.records[edge.prev().slot()].length,
        );
    }

    #[test]
    fn clearance_uses_the_first_dangerous_wall_at_the_objects_last_time() {
        struct Ignore(WallId);

        impl EdgePathPolicy for Ignore {
            fn last_time(&self) -> f32 {
                7.0
            }

            fn edge_is_dangerous(&self, wall: Option<PathWall<'_>>, time: f32, ratio: f32) -> bool {
                assert_eq!(time, self.last_time());
                assert!((ratio - 0.5).abs() < 1.0e-6);
                wall.is_some_and(|wall| wall.id != Some(self.0))
            }
        }

        let mut grid = DynamicGrid::new(Coord::ZERO, Coord::new(8.0, 8.0)).unwrap();
        let near = grid
            .insert_wall(segment(Coord::new(1.0, 2.25), Coord::new(3.0, 2.25)))
            .unwrap();
        grid.insert_wall(segment(Coord::new(1.0, 2.75), Coord::new(3.0, 2.75)))
            .unwrap();
        let start = Coord::new(1.0, 2.0);
        let end = Coord::new(3.0, 2.0);
        let expected = |hit: f32| 100.0 * (1.0 / (hit - 0.0002 + 0.1) - 1.0 / 1.1);
        let default = Search::new(&grid, &DefaultEdgePathPolicy).unwrap();
        let policy = Ignore(near);
        let ignore = Search::new(&grid, &policy).unwrap();
        assert!((default.penalty(start, end) - expected(0.25)).abs() < 0.001);
        assert!((ignore.penalty(start, end) - expected(0.75)).abs() < 0.001);
    }

    #[test]
    fn checked_pending_intersection_keeps_near_parallel_crossings() {
        let wall = segment(Coord::new(1.0, -1.0e-9), Coord::new(9.0, 1.0e-9));
        assert_eq!(
            intersection([0.0, 0.0], [10.0, 0.0], &wall),
            Some((0.5, 0.5))
        );
        let collinear = segment(Coord::new(1.0, 0.0), Coord::new(9.0, 0.0));
        assert!(intersection([0.0, 0.0], [10.0, 0.0], &collinear).is_none());
    }

    #[test]
    fn explicit_face_selects_which_side_of_a_wall_the_object_occupies() {
        let mut grid = DynamicGrid::new(Coord::ZERO, Coord::new(8.0, 8.0)).unwrap();
        grid.insert_wall(segment(Coord::new(4.0, 0.0), Coord::new(4.0, 8.0)))
            .unwrap();
        let start = Coord::new(4.0, 3.0);
        let left = grid.locate_face(Coord::new(3.99, 3.0)).unwrap();
        let right = grid.locate_face(Coord::new(4.01, 3.0)).unwrap();
        let goal = Coord::new(6.0, 3.0);
        let target = (goal, grid.locate_face(goal).unwrap());
        let policy = &DefaultEdgePathPolicy;
        assert!(find_edge_path_in_faces(&grid, (start, left), target, policy).is_none());
        assert!(find_edge_path_in_faces(&grid, (start, right), target, policy).is_some());
    }

    #[test]
    fn nonmassive_walls_block_crossing_but_do_not_trigger_the_clearance_sensor() {
        struct Nonmassive;
        impl EdgePathPolicy for Nonmassive {
            fn wall_is_massive(&self, _: PathWall<'_>) -> bool {
                false
            }
        }
        let mut grid = DynamicGrid::new(Coord::ZERO, Coord::new(8.0, 8.0)).unwrap();
        grid.insert_wall(segment(Coord::new(0.0, 2.5), Coord::new(8.0, 2.5)))
            .unwrap();
        let from = Coord::new(2.0, 2.0);
        let goal = Coord::new(2.0, 3.0);
        let search = Search::new(&grid, &Nonmassive).unwrap();
        assert_eq!(search.penalty(from, Coord::new(3.0, 2.0)), 0.0);
        assert!(find_edge_path(&grid, from, goal, &Nonmassive).is_none());
    }
}
