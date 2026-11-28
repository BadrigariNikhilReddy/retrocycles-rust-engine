//! Half-edge topology for planar wall segments.
//!
//! Segments that meet must share endpoints. This representation does not
//! subdivide segments at intersections.

use crate::coord::Coord;
use crate::geometry::WallSegment;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct VertexKey(i64, i64);

fn key(point: Coord) -> VertexKey {
    // The source grid merges coordinates using a floating tolerance. The map
    // parser already uses f32, so a 1e-5 bucket gives deterministic matching
    // without relying on hashable floating point values.
    VertexKey(
        (point.x * 100_000.0).round() as i64,
        (point.y * 100_000.0).round() as i64,
    )
}

#[derive(Clone, Debug)]
pub struct Vertex {
    pub position: Coord,
    pub outgoing: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct HalfEdge {
    pub start: usize,
    pub end: usize,
    pub segment: usize,
    pub twin: Option<usize>,
    pub next: Option<usize>,
    pub previous: Option<usize>,
    pub obstacle: bool,
    pub face: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub boundary: Vec<usize>,
    /// Signed area. Positive faces lie to the left of their boundary walk.
    pub signed_area: f32,
}

impl HalfEdge {
    pub fn vector(&self, vertices: &[Vertex]) -> Coord {
        vertices[self.end].position - vertices[self.start].position
    }
}

#[derive(Clone, Debug, Default)]
pub struct GridTopology {
    pub vertices: Vec<Vertex>,
    pub edges: Vec<HalfEdge>,
    pub faces: Vec<Face>,
}

impl GridTopology {
    pub fn from_segments(segments: &[WallSegment]) -> Self {
        let mut topology = Self::default();
        let mut vertices = HashMap::<VertexKey, usize>::new();
        for (segment, wall) in segments.iter().enumerate() {
            let start = vertex(&mut topology.vertices, &mut vertices, wall.start);
            let end = vertex(&mut topology.vertices, &mut vertices, wall.end);
            let forward = topology.edges.len();
            let reverse = forward + 1;
            topology.edges.push(HalfEdge {
                start,
                end,
                segment,
                twin: Some(reverse),
                next: None,
                previous: None,
                obstacle: wall.obstacle,
                face: None,
            });
            topology.edges.push(HalfEdge {
                start: end,
                end: start,
                segment,
                twin: Some(forward),
                next: None,
                previous: None,
                obstacle: wall.obstacle,
                face: None,
            });
            topology.vertices[start].outgoing.push(forward);
            topology.vertices[end].outgoing.push(reverse);
        }
        topology.link_vertex_rings();
        topology.build_faces();
        topology
    }

    /// Follow boundary links, stopping before repeating an edge or visiting an
    /// invalid index.
    pub fn face_walk(&self, first: usize, limit: usize) -> Vec<usize> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut current = first;
        for _ in 0..limit {
            let Some(edge) = self.edges.get(current) else {
                break;
            };
            if !seen.insert(current) {
                break;
            }
            result.push(current);
            let Some(next) = edge.next else {
                break;
            };
            current = next;
        }
        result
    }

    /// Locate the smallest bounded face whose boundary contains the point.
    pub fn containing_face(&self, point: Coord) -> Option<usize> {
        self.faces
            .iter()
            .enumerate()
            .filter(|(_, face)| face.signed_area > 0.0 && self.face_contains(face, point))
            .min_by(|(_, left), (_, right)| left.signed_area.total_cmp(&right.signed_area))
            .map(|(index, _)| index)
    }

    fn face_contains(&self, face: &Face, point: Coord) -> bool {
        let mut inside = false;
        for edge_index in &face.boundary {
            let edge = &self.edges[*edge_index];
            let a = self.vertices[edge.start].position;
            let b = self.vertices[edge.end].position;
            if (a.y > point.y) != (b.y > point.y) {
                let x = (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x;
                if point.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    fn link_vertex_rings(&mut self) {
        for vertex_index in 0..self.vertices.len() {
            let origin = self.vertices[vertex_index].position;
            let mut outgoing = std::mem::take(&mut self.vertices[vertex_index].outgoing);
            outgoing.sort_by(|a, b| {
                let va = self.edges[*a].end;
                let vb = self.edges[*b].end;
                let pa = self.vertices[va].position - origin;
                let pb = self.vertices[vb].position - origin;
                pa.y.atan2(pa.x).total_cmp(&pb.y.atan2(pb.x))
            });
            self.vertices[vertex_index].outgoing = outgoing;
        }
        // Each outgoing edge's twin enters this vertex. The edge immediately
        // clockwise continues its face, doubling back at a dead end.
        for vertex in &self.vertices {
            let outgoing = &vertex.outgoing;
            let Some(&last) = outgoing.last() else {
                continue;
            };
            let mut clockwise = last;
            for &edge in outgoing {
                if let Some(incoming) = self.edges[edge].twin {
                    self.edges[incoming].next = Some(clockwise);
                    self.edges[clockwise].previous = Some(incoming);
                }
                clockwise = edge;
            }
        }
    }

    fn build_faces(&mut self) {
        let mut visited = vec![false; self.edges.len()];
        for first in 0..self.edges.len() {
            if visited[first] {
                continue;
            }
            let mut boundary = Vec::new();
            let mut current = Some(first);
            let mut area = 0.0;
            while let Some(index) = current {
                if visited[index] {
                    break;
                }
                visited[index] = true;
                boundary.push(index);
                let edge = &self.edges[index];
                let a = self.vertices[edge.start].position;
                let b = self.vertices[edge.end].position;
                area += f64::from(a.x) * f64::from(b.y) - f64::from(a.y) * f64::from(b.x);
                current = edge.next;
            }
            let area = (area * 0.5) as f32;
            if current != Some(first)
                || boundary.len() < 3
                || !area.is_finite()
                || area.abs() <= 1.0e-7
            {
                continue;
            }
            let index = self.faces.len();
            for edge in &boundary {
                self.edges[*edge].face = Some(index);
            }
            self.faces.push(Face {
                boundary,
                signed_area: area,
            });
        }
    }
}

fn vertex(
    vertices: &mut Vec<Vertex>,
    lookup: &mut HashMap<VertexKey, usize>,
    position: Coord,
) -> usize {
    let position_key = key(position);
    if let Some(index) = lookup.get(&position_key) {
        return *index;
    }
    let index = vertices.len();
    vertices.push(Vertex {
        position,
        outgoing: Vec::new(),
    });
    lookup.insert(position_key, index);
    index
}
