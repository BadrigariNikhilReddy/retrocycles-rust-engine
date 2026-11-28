//! Editable arena walls backed by a constrained Delaunay triangulation.
//!
//! Each successful edit rebuilds the triangle and collision views together.
//! Wall handles survive unrelated edits. Triangle and collision indices are
//! valid until the next successful edit.

use crate::collision::{WallGrid, WallProvider};
use crate::coord::Coord;
use crate::geometry::WallSegment;
use spade::handles::{FixedDirectedEdgeHandle, FixedVertexHandle};
use spade::{
    ConstrainedDelaunayTriangulation, InsertionError, Point2, PositionInTriangulation,
    Triangulation,
};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_GRID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq, Ord, PartialOrd)]
pub struct WallId {
    grid: u64,
    serial: u64,
}

#[derive(Debug, Eq, PartialEq)]
pub enum GridError {
    InvalidBounds,
    InvalidWall,
    WallOutsideBounds,
    Triangulation(InsertionError),
    UnrepresentableMesh,
    HandleSpaceExhausted,
    RevisionSpaceExhausted,
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBounds => f.write_str("arena bounds must be finite with positive width and height"),
            Self::InvalidWall => f.write_str("wall must have finite coordinates and height, nonzero length, and nonnegative height"),
            Self::WallOutsideBounds => f.write_str("wall endpoints must lie within the arena bounds"),
            Self::Triangulation(error) => write!(f, "triangulation rejected a coordinate: {error}"),
            Self::UnrepresentableMesh => f.write_str("wall arrangement cannot be represented in the arena mesh"),
            Self::HandleSpaceExhausted => f.write_str("arena wall handle space exhausted"),
            Self::RevisionSpaceExhausted => f.write_str("arena revision space exhausted"),
        }
    }
}

impl std::error::Error for GridError {}

impl From<InsertionError> for GridError {
    fn from(error: InsertionError) -> Self {
        Self::Triangulation(error)
    }
}

/// A counterclockwise interior triangle. Neighbor `i` is across the edge from
/// vertex `i` to vertex `(i + 1) % 3`. A wall or arena edge has no neighbor.
#[derive(Clone, Copy, Debug)]
pub struct NavFace {
    pub vertices: [Coord; 3],
    pub neighbors: [Option<usize>; 3],
}

type Triangulation64 = ConstrainedDelaunayTriangulation<Point2<f64>>;

#[derive(Clone, Copy)]
struct FaceEdge {
    neighbor: Option<(usize, usize)>,
    piece: usize,
}

struct Snapshot {
    triangulation: Triangulation64,
    face_indices: Vec<Option<usize>>,
    faces: Vec<NavFace>,
    face_edges: Vec<[FaceEdge; 3]>,
    piece_walls: Vec<Vec<usize>>,
    wall_ids: Vec<WallId>,
    collision: WallGrid,
    segments: Vec<WallSegment>,
}

/// A rectangular arena with stable identities for its editable walls.
///
/// Registered walls block collision sweeps and open-edge routing regardless
/// of presentation flags. The directed-edge search can apply object-specific
/// rules to interior walls. The implicit boundary encloses the entire mesh.
pub struct DynamicGrid {
    min: Coord,
    max: Coord,
    grid_id: u64,
    next_wall_id: u64,
    revision: u64,
    walls: BTreeMap<WallId, WallSegment>,
    snapshot: Snapshot,
}

impl DynamicGrid {
    pub fn new(min: Coord, max: Coord) -> Result<Self, GridError> {
        if !finite(min) || !finite(max) || min.x >= max.x || min.y >= max.y {
            return Err(GridError::InvalidBounds);
        }
        let walls = BTreeMap::new();
        let snapshot = Snapshot::build(min, max, &walls)?;
        let grid_id = NEXT_GRID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| GridError::HandleSpaceExhausted)?;
        Ok(Self {
            min,
            max,
            grid_id,
            next_wall_id: 0,
            revision: 0,
            walls,
            snapshot,
        })
    }

    pub fn bounds(&self) -> (Coord, Coord) {
        (self.min, self.max)
    }

    pub fn faces(&self) -> &[NavFace] {
        &self.snapshot.faces
    }

    /// Opposite face and local edge, including across an interior wall.
    /// The perimeter has no opposite face.
    pub fn edge_neighbor(&self, face: usize, edge: usize) -> Option<(usize, usize)> {
        self.snapshot.face_edges.get(face)?.get(edge)?.neighbor
    }

    /// Current collision segment indices covering this piece of a mesh edge.
    /// Overlapping walls appear in insertion order. Open edges have no walls.
    pub fn edge_walls(&self, face: usize, edge: usize) -> &[usize] {
        self.snapshot
            .face_edges
            .get(face)
            .and_then(|edges| edges.get(edge))
            .map_or(&[], |edge| &self.snapshot.piece_walls[edge.piece])
    }

    /// Look up the stable handle for an editable collision segment.
    /// The first four segments form the perimeter and have no editable handle.
    pub fn wall_id_at_index(&self, index: usize) -> Option<WallId> {
        self.snapshot.wall_ids.get(index.checked_sub(4)?).copied()
    }

    /// Number of committed edits. A batch counts as one edit, and unsuccessful
    /// edits and unchanged replacements leave the revision unchanged.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Editable walls, excluding the four implicit boundary segments.
    pub fn walls(&self) -> impl Iterator<Item = (WallId, &WallSegment)> {
        self.walls.iter().map(|(&id, wall)| (id, wall))
    }

    pub fn wall(&self, id: WallId) -> Option<&WallSegment> {
        self.walls.get(&id)
    }

    pub fn insert_wall(&mut self, wall: WallSegment) -> Result<WallId, GridError> {
        let mut ids = self.insert_walls([wall])?;
        Ok(ids.pop().expect("one wall was inserted"))
    }

    /// Insert multiple walls with one rebuild. If any wall is invalid, all
    /// walls and their triangle and collision views remain unchanged.
    pub fn insert_walls(
        &mut self,
        walls: impl IntoIterator<Item = WallSegment>,
    ) -> Result<Vec<WallId>, GridError> {
        let mut trial = self.walls.clone();
        let mut next = self.next_wall_id;
        let mut ids = Vec::new();
        for wall in walls {
            self.validate(wall)?;
            let id = WallId {
                grid: self.grid_id,
                serial: next,
            };
            next = next.checked_add(1).ok_or(GridError::HandleSpaceExhausted)?;
            trial.insert(id, wall);
            ids.push(id);
        }
        if !ids.is_empty() {
            self.commit(trial)?;
            self.next_wall_id = next;
        }
        Ok(ids)
    }

    /// Replace a registered wall in place, retaining its handle.
    pub fn replace_wall(&mut self, id: WallId, wall: WallSegment) -> Result<bool, GridError> {
        let Some(previous) = self.wall(id) else {
            return Ok(false);
        };
        if same_wall(*previous, wall) {
            return Ok(true);
        }
        self.validate(wall)?;
        let mut trial = self.walls.clone();
        trial.insert(id, wall);
        self.commit(trial)?;
        Ok(true)
    }

    pub fn remove_wall(&mut self, id: WallId) -> Result<bool, GridError> {
        if !self.walls.contains_key(&id) {
            return Ok(false);
        }
        let mut trial = self.walls.clone();
        trial.remove(&id);
        self.commit(trial)?;
        Ok(true)
    }

    /// Find a containing triangle. On shared edges or vertices, choose the
    /// smallest adjacent face index. Points outside the arena have no face.
    pub fn locate_face(&self, pos: Coord) -> Option<usize> {
        if !self.contains(pos) {
            return None;
        }
        let mesh = &self.snapshot.triangulation;
        let face_index = |index| self.snapshot.face_indices[index];
        match mesh.locate(point(pos)) {
            PositionInTriangulation::OnFace(face) => face_index(face.index()),
            PositionInTriangulation::OnEdge(handle) => {
                let edge = mesh.directed_edge(handle);
                [edge.face(), edge.rev().face()]
                    .into_iter()
                    .filter_map(|face| face_index(face.index()))
                    .min()
            }
            PositionInTriangulation::OnVertex(handle) => mesh
                .vertex(handle)
                .out_edges()
                .filter_map(|edge| face_index(edge.face().index()))
                .min(),
            _ => None,
        }
    }

    /// Test a point against the original collision walls and the arena edge.
    pub fn is_on_wall(&self, pos: Coord) -> bool {
        self.contains(pos)
            && self
                .snapshot
                .collision
                .candidates(pos, pos)
                .into_iter()
                .any(|index| {
                    let wall = self.snapshot.segments[index];
                    inside_box(pos, wall.start, wall.end)
                        && oriented_area(wall.start, wall.end, pos) == 0.0
                })
    }

    fn validate(&self, wall: WallSegment) -> Result<(), GridError> {
        if !finite(wall.start)
            || !finite(wall.end)
            || !wall.height.is_finite()
            || wall.height < 0.0
            || (wall.start.x == wall.end.x && wall.start.y == wall.end.y)
        {
            return Err(GridError::InvalidWall);
        }
        if !self.contains(wall.start) || !self.contains(wall.end) {
            return Err(GridError::WallOutsideBounds);
        }
        Ok(())
    }

    fn contains(&self, pos: Coord) -> bool {
        finite(pos) && inside_box(pos, self.min, self.max)
    }

    fn commit(&mut self, walls: BTreeMap<WallId, WallSegment>) -> Result<(), GridError> {
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(GridError::RevisionSpaceExhausted)?;
        let snapshot = Snapshot::build(self.min, self.max, &walls)?;
        self.walls = walls;
        self.snapshot = snapshot;
        self.revision = revision;
        Ok(())
    }
}

impl WallProvider for DynamicGrid {
    fn wall_at_index(&self, index: usize) -> Option<&WallSegment> {
        self.snapshot.segments.get(index)
    }

    fn candidates(&self, start: Coord, end: Coord) -> Vec<usize> {
        self.snapshot.collision.candidates(start, end)
    }
}

impl Snapshot {
    fn build(
        min: Coord,
        max: Coord,
        walls: &BTreeMap<WallId, WallSegment>,
    ) -> Result<Self, GridError> {
        let corners = [min, Coord::new(max.x, min.y), max, Coord::new(min.x, max.y)];
        let segments: Vec<_> = corners
            .into_iter()
            .enumerate()
            .map(|(index, start)| WallSegment {
                start,
                end: corners[(index + 1) % corners.len()],
                height: 0.0,
                obstacle: true,
            })
            .chain(walls.values().copied())
            .collect();
        let mut triangulation = Triangulation64::new();
        let mut collision = WallGrid::default();
        // Seed every original endpoint first. Subsequent splits are intersections
        // with existing constraints, including pieces shared by multiple walls.
        let mut endpoints = Vec::with_capacity(segments.len());
        for (index, wall) in segments.iter().enumerate() {
            let from = triangulation.insert(point(wall.start))?;
            let to = triangulation.insert(point(wall.end))?;
            endpoints.push((from, to));
            collision.insert(index, wall);
        }
        let mut owners = PieceOwners::new();
        for (index, (from, to)) in endpoints.into_iter().enumerate() {
            let edges = triangulation.add_constraint_and_split(from, to, |position| position);
            if edges.is_empty() {
                return Err(GridError::UnrepresentableMesh);
            }
            record_constraint(&triangulation, &mut owners, &edges, index);
        }
        let mut piece_walls = vec![Vec::new(); triangulation.num_undirected_edges()];
        for edge in triangulation
            .undirected_edges()
            .filter(|edge| edge.is_constraint_edge())
        {
            let [a, b] = edge.vertices().map(|v| v.fix());
            piece_walls[edge.index()] = owners
                .remove(&piece_key(a, b))
                .ok_or(GridError::UnrepresentableMesh)?;
        }
        if !owners.is_empty() {
            return Err(GridError::UnrepresentableMesh);
        }
        let mut face_indices = vec![None; triangulation.num_all_faces()];
        for (index, face) in triangulation.inner_faces().enumerate() {
            face_indices[face.index()] = Some(index);
        }
        let face_edges = triangulation
            .inner_faces()
            .map(|face| {
                face.adjacent_edges().map(|edge| {
                    let other = edge.rev();
                    let neighbor = other.face().as_inner().and_then(|face| {
                        let index = face_indices[face.index()]?;
                        let slot = face
                            .adjacent_edges()
                            .iter()
                            .position(|e| e.fix() == other.fix())?;
                        Some((index, slot))
                    });
                    FaceEdge {
                        neighbor,
                        piece: edge.as_undirected().index(),
                    }
                })
            })
            .collect();
        let faces = triangulation
            .inner_faces()
            .map(|face| {
                let vertices = face.positions().map(|p| Coord::new(p.x as f32, p.y as f32));
                if oriented_area(vertices[0], vertices[1], vertices[2]) <= 0.0 {
                    // Public vertices use f32. Avoid publishing a collapsed
                    // portal or triangle after rounding a split intersection.
                    return Err(GridError::UnrepresentableMesh);
                }
                let neighbors = face.adjacent_edges().map(|edge| {
                    if edge.as_undirected().is_constraint_edge() {
                        None
                    } else {
                        face_indices[edge.rev().face().index()]
                    }
                });
                Ok(NavFace {
                    vertices,
                    neighbors,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            triangulation,
            face_indices,
            faces,
            face_edges,
            piece_walls,
            wall_ids: walls.keys().copied().collect(),
            collision,
            segments,
        })
    }
}

type PieceOwners = BTreeMap<(FixedVertexHandle, FixedVertexHandle), Vec<usize>>;

fn piece_key(a: FixedVertexHandle, b: FixedVertexHandle) -> (FixedVertexHandle, FixedVertexHandle) {
    (a.min(b), a.max(b))
}

// An intersection subdivides an existing constrained edge at a vertex of the
// new chain. Transfer all its wall identities to both children using mesh
// connectivity. Comparing rounded positions would confuse close parallel walls.
fn record_constraint(
    mesh: &Triangulation64,
    owners: &mut PieceOwners,
    chain: &[FixedDirectedEdgeHandle],
    wall: usize,
) {
    for &handle in &chain[1..] {
        let vertex = mesh.directed_edge(handle).from();
        let neighbors: Vec<_> = vertex
            .out_edges()
            .filter(|e| e.is_constraint_edge())
            .map(|e| e.to().fix())
            .collect();
        for (i, &a) in neighbors.iter().enumerate() {
            for &b in &neighbors[i + 1..] {
                let key = piece_key(a, b);
                if !owners.contains_key(&key)
                    || mesh
                        .get_edge_from_neighbors(a, b)
                        .is_some_and(|e| e.is_constraint_edge())
                {
                    continue;
                }
                if let Some(previous) = owners.remove(&key) {
                    for endpoint in [a, b] {
                        owners
                            .entry(piece_key(endpoint, vertex.fix()))
                            .or_default()
                            .extend_from_slice(&previous);
                    }
                }
            }
        }
    }
    for &handle in chain {
        let edge = mesh.directed_edge(handle);
        owners
            .entry(piece_key(edge.from().fix(), edge.to().fix()))
            .or_default()
            .push(wall);
    }
}

fn point(pos: Coord) -> Point2<f64> {
    Point2::new(f64::from(pos.x), f64::from(pos.y))
}

fn finite(pos: Coord) -> bool {
    pos.x.is_finite() && pos.y.is_finite()
}

fn same_wall(a: WallSegment, b: WallSegment) -> bool {
    // Coord equality is approximate. Even a small endpoint edit can change
    // the constraints, so only skip rebuilding for exactly matching metadata.
    a.start.x == b.start.x
        && a.start.y == b.start.y
        && a.end.x == b.end.x
        && a.end.y == b.end.y
        && a.height == b.height
        && a.obstacle == b.obstacle
}

fn inside_box(pos: Coord, a: Coord, b: Coord) -> bool {
    (a.x.min(b.x)..=a.x.max(b.x)).contains(&pos.x) && (a.y.min(b.y)..=a.y.max(b.y)).contains(&pos.y)
}

fn oriented_area(a: Coord, b: Coord, c: Coord) -> f64 {
    let [a, b, c] = [a, b, c].map(point);
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::first_wall_intersection;

    fn wall(start: [f32; 2], end: [f32; 2]) -> WallSegment {
        WallSegment {
            start: Coord::new(start[0], start[1]),
            end: Coord::new(end[0], end[1]),
            height: 1.0,
            obstacle: false,
        }
    }

    fn grid() -> DynamicGrid {
        DynamicGrid::new(Coord::ZERO, Coord::new(10.0, 10.0)).unwrap()
    }

    #[test]
    fn crossing_constraints_split_and_keep_neighbor_edges_reciprocal() {
        let mut grid = grid();
        grid.insert_walls([wall([0.0, 5.0], [10.0, 5.0]), wall([5.0, 0.0], [5.0, 10.0])])
            .unwrap();
        assert_eq!(grid.faces().len(), 8);
        assert_eq!(grid.revision(), 1);
        assert!(
            grid.faces()
                .iter()
                .flat_map(|face| &face.vertices)
                .any(|vertex| *vertex == Coord::new(5.0, 5.0))
        );
        for (index, face) in grid.faces().iter().enumerate() {
            assert!(oriented_area(face.vertices[0], face.vertices[1], face.vertices[2]) > 0.0);
            for (edge_index, neighbor) in face.neighbors.iter().enumerate() {
                let Some(neighbor) = neighbor else { continue };
                let start = face.vertices[edge_index];
                let end = face.vertices[(edge_index + 1) % 3];
                assert!(!(start.x == 5.0 && end.x == 5.0));
                assert!(!(start.y == 5.0 && end.y == 5.0));
                let other = &grid.faces()[*neighbor];
                assert!((0..3).any(|edge_index| {
                    other.vertices[edge_index] == end
                        && other.vertices[(edge_index + 1) % 3] == start
                        && other.neighbors[edge_index] == Some(index)
                }));
            }
        }
        let inside = Coord::new(2.0, 3.0);
        let face = &grid.faces()[grid.locate_face(inside).unwrap()];
        assert!((0..3).all(|i| oriented_area(
            face.vertices[i],
            face.vertices[(i + 1) % 3],
            inside
        ) >= 0.0));
        assert_eq!(grid.locate_face(Coord::new(-1.0, 3.0)), None);
        assert!(grid.is_on_wall(Coord::new(5.0, 3.0)));
        assert!(grid.is_on_wall(Coord::new(0.0, 3.0)));
        assert!(!grid.is_on_wall(inside));
    }

    #[test]
    fn wall_handles_survive_edits_and_invalid_batches_are_atomic() {
        let mut grid = grid();
        assert_eq!(grid.revision(), 0);
        let id = grid.insert_wall(wall([2.0, 2.0], [2.0, 8.0])).unwrap();
        let foreign_id = self::grid()
            .insert_wall(wall([2.0, 2.0], [2.0, 8.0]))
            .unwrap();
        assert!(!grid.remove_wall(foreign_id).unwrap());
        assert_eq!(
            grid.insert_walls([
                wall([8.0, 2.0], [8.0, 8.0]),
                wall([11.0, 0.0], [11.0, 10.0]),
            ]),
            Err(GridError::WallOutsideBounds),
        );
        assert_eq!(grid.walls().count(), 1);
        assert_eq!(grid.wall(id).unwrap().start.x, 2.0);
        assert_eq!(grid.revision(), 1);
        assert!(grid.replace_wall(id, *grid.wall(id).unwrap()).unwrap());
        assert_eq!(grid.revision(), 1);
        let start = Coord::new(1.0, 5.0);
        let end = Coord::new(9.0, 5.0);
        assert_eq!(
            first_wall_intersection(&grid, start, end)
                .unwrap()
                .position
                .x,
            2.0
        );
        assert!(grid.replace_wall(id, wall([8.0, 2.0], [8.0, 8.0])).unwrap());
        assert_eq!(
            first_wall_intersection(&grid, start, end)
                .unwrap()
                .position
                .x,
            8.0
        );
        assert!(grid.remove_wall(id).unwrap());
        assert_eq!(grid.revision(), 3);
        assert!(first_wall_intersection(&grid, start, end).is_none());
        assert_eq!(
            first_wall_intersection(&grid, start, Coord::new(11.0, 5.0))
                .unwrap()
                .position
                .x,
            10.0,
        );
    }

    #[test]
    fn shared_and_overlapping_constraints_survive_removal_of_one_wall() {
        let mut grid = grid();
        let extending = grid.insert_wall(wall([2.0, 5.0], [8.0, 5.0])).unwrap();
        grid.insert_wall(wall([4.0, 5.0], [9.0, 5.0])).unwrap();
        grid.insert_wall(wall([9.0, 5.0], [9.0, 8.0])).unwrap();
        assert!(grid.is_on_wall(Coord::new(3.0, 5.0)));
        assert!(grid.remove_wall(extending).unwrap());
        assert!(!grid.is_on_wall(Coord::new(3.0, 5.0)));
        assert!(grid.is_on_wall(Coord::new(5.0, 5.0)));
        assert!(grid.is_on_wall(Coord::new(9.0, 7.0)));
    }

    #[test]
    fn split_mesh_edges_retain_all_original_wall_ids_on_both_sides() {
        let mut grid = grid();
        let ids = grid
            .insert_walls([
                wall([0.0, 5.0], [10.0, 5.0]),
                wall([8.0, 5.0], [2.0, 5.0]),
                wall([4.0, 0.0], [4.0, 10.0]),
                wall([6.0, 0.0], [6.0, 10.0]),
            ])
            .unwrap();
        let mut shared_pieces = 0;
        for (face, triangle) in grid.faces().iter().enumerate() {
            for edge in 0..3 {
                let owners = grid.edge_walls(face, edge);
                let Some((other, reverse)) = grid.edge_neighbor(face, edge) else {
                    assert!(owners.iter().any(|&index| index < 4));
                    continue;
                };
                assert_eq!(grid.edge_neighbor(other, reverse), Some((face, edge)));
                assert_eq!(grid.edge_walls(other, reverse), owners);
                let a = triangle.vertices[edge];
                let b = triangle.vertices[(edge + 1) % 3];
                if a.y == 5.0 && b.y == 5.0 && a.x.min(b.x) >= 2.0 && a.x.max(b.x) <= 8.0 {
                    let owners: Vec<_> = owners
                        .iter()
                        .map(|&index| grid.wall_id_at_index(index))
                        .collect();
                    assert_eq!(owners, [Some(ids[0]), Some(ids[1])]);
                    shared_pieces += 1;
                }
            }
        }
        assert_eq!(shared_pieces, 6);
        assert!(grid.remove_wall(ids[0]).unwrap());
        assert_eq!(grid.wall_id_at_index(4), Some(ids[1]));
    }
}
