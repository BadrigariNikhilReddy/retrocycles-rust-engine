//! Point navigation across the open edges of a constrained arena mesh.

use crate::collision::WallProvider;
use crate::coord::Coord;
use crate::dynamic_grid::DynamicGrid;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

type Point = [f64; 2];

#[derive(Clone, Copy)]
struct Visit {
    face: usize,
    cost: f64,
    estimate: f64,
}

impl Ord for Visit {
    fn cmp(&self, other: &Self) -> Ordering {
        // BinaryHeap is a max heap. Prefer lower estimates, then stable IDs.
        other
            .estimate
            .total_cmp(&self.estimate)
            .then_with(|| other.face.cmp(&self.face))
            .then_with(|| other.cost.total_cmp(&self.cost))
    }
}

impl PartialOrd for Visit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Visit {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Visit {}

#[derive(Clone, Copy)]
struct Portal {
    left: Point,
    right: Point,
}

impl Portal {
    fn point(point: Point) -> Self {
        Self {
            left: point,
            right: point,
        }
    }
}

/// Find an inclusive route for a point inside the arena.
///
/// Endpoints on a wall or outside the arena are rejected. A* selects a face
/// corridor using distances between triangle centers. The funnel shortens
/// that corridor; this does not guarantee a globally shortest route. Open
/// portals are inset by one thousandth of their length at each end, preventing
/// a route from cutting through a wall vertex. The rounded result is checked
/// against the actual walls. An extremely narrow route that cannot be safely
/// represented by `Coord` may be rejected. This point query does not account
/// for the radius of a moving object.
pub fn find_path(grid: &DynamicGrid, start: Coord, goal: Coord) -> Option<Vec<Coord>> {
    if ![start.x, start.y, goal.x, goal.y]
        .into_iter()
        .all(f32::is_finite)
        || grid.is_on_wall(start)
        || grid.is_on_wall(goal)
    {
        return None;
    }
    let source = grid.locate_face(start)?;
    let target = grid.locate_face(goal)?;
    if point(start) == point(goal) {
        return Some(vec![start]);
    }
    if clear_segment(grid, start, goal) {
        return Some(vec![start, goal]);
    }

    let portals = corridor(grid, source, target, start, goal)?;
    let path = round_route(funnel(&portals));
    if clear_route(grid, &path) {
        return Some(path);
    }

    // Rounding a funnel corner can put it on a wall when a portal is tiny.
    // Consecutive portal midpoints lie on the boundary of one shared triangle.
    let path = round_route(
        portals
            .iter()
            .map(|portal| mix(portal.left, portal.right, 0.5)),
    );
    clear_route(grid, &path).then_some(path)
}

fn corridor(
    grid: &DynamicGrid,
    source: usize,
    target: usize,
    start: Coord,
    goal: Coord,
) -> Option<Vec<Portal>> {
    let faces = grid.faces();
    let centers: Vec<_> = faces
        .iter()
        .map(|face| {
            let [a, b, c] = face.vertices.map(point);
            [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]
        })
        .collect();
    let goal_center = *centers.get(target)?;
    let mut costs = vec![f64::INFINITY; faces.len()];
    let mut prior = vec![None; faces.len()];
    let mut queue = BinaryHeap::new();
    *costs.get_mut(source)? = 0.0;
    queue.push(Visit {
        face: source,
        cost: 0.0,
        estimate: distance(centers[source], goal_center),
    });

    while let Some(visit) = queue.pop() {
        if visit.cost > costs[visit.face] {
            continue;
        }
        if visit.face == target {
            break;
        }
        for (edge, &neighbor) in faces[visit.face].neighbors.iter().enumerate() {
            let Some(neighbor) = neighbor else {
                continue;
            };
            let cost = visit.cost + distance(centers[visit.face], centers[neighbor]);
            if cost >= costs[neighbor] {
                continue;
            }
            costs[neighbor] = cost;
            prior[neighbor] = Some((visit.face, edge));
            queue.push(Visit {
                face: neighbor,
                cost,
                estimate: cost + distance(centers[neighbor], goal_center),
            });
        }
    }

    const INSET: f64 = 0.001;
    let mut portals = vec![Portal::point(point(goal))];
    let mut face = target;
    while face != source {
        let (parent, edge) = prior[face]?;
        let vertices = faces[parent].vertices;
        let a = point(vertices[edge]);
        let b = point(vertices[(edge + 1) % 3]);
        // The parent triangle is CCW. Traversal crosses to the right of AB,
        // so B is on the left of the direction of travel and A on the right.
        portals.push(Portal {
            left: mix(b, a, INSET),
            right: mix(a, b, INSET),
        });
        face = parent;
    }
    portals.push(Portal::point(point(start)));
    portals.reverse();
    Some(portals)
}

fn funnel(portals: &[Portal]) -> Vec<Point> {
    let origin = portals[0].left;
    let mut route = vec![origin];
    let mut apex = origin;
    let (mut left, mut right) = (origin, origin);
    let (mut left_index, mut right_index) = (0, 0);
    let mut index = 1;
    while index < portals.len() {
        let portal = portals[index];
        if orientation(apex, right, portal.right) >= 0.0 {
            if apex == right || orientation(apex, left, portal.right) < 0.0 {
                right = portal.right;
                right_index = index;
            } else {
                // A portal tightened past the left boundary. Fix that corner
                // and reprocess later portals from the newly visible apex.
                apex = left;
                route.push(apex);
                index = left_index + 1;
                right_index = left_index;
                left = apex;
                right = apex;
                continue;
            }
        }
        if orientation(apex, left, portal.left) <= 0.0 {
            if apex == left || orientation(apex, right, portal.left) > 0.0 {
                left = portal.left;
                left_index = index;
            } else {
                apex = right;
                route.push(apex);
                index = right_index + 1;
                left_index = right_index;
                left = apex;
                right = apex;
                continue;
            }
        }
        index += 1;
    }
    route.push(portals.last().expect("goal portal exists").left);
    route
}

fn round_route(points: impl IntoIterator<Item = Point>) -> Vec<Coord> {
    let mut route: Vec<_> = points
        .into_iter()
        .map(|[x, y]| Coord::new(x as f32, y as f32))
        .collect();
    route.dedup_by(|a, b| point(*a) == point(*b));
    route
}

fn clear_route(grid: &DynamicGrid, path: &[Coord]) -> bool {
    !path.iter().any(|&point| grid.is_on_wall(point))
        && path
            .windows(2)
            .all(|pair| clear_segment(grid, pair[0], pair[1]))
}

fn clear_segment(grid: &DynamicGrid, start: Coord, end: Coord) -> bool {
    // Movement sweeps intentionally ignore near-start and parallel contacts.
    // Navigation instead refuses every contact with a closed wall segment.
    !grid.candidates(start, end).into_iter().any(|index| {
        grid.wall_at_index(index).is_some_and(|wall| {
            intersects(point(start), point(end), point(wall.start), point(wall.end))
        })
    })
}

fn intersects(a: Point, b: Point, c: Point, d: Point) -> bool {
    let overlaps = (0..2).all(|axis| {
        a[axis].min(b[axis]) <= c[axis].max(d[axis]) && c[axis].min(d[axis]) <= a[axis].max(b[axis])
    });
    let straddles = |x: f64, y: f64| (x <= 0.0 && y >= 0.0) || (y <= 0.0 && x >= 0.0);
    overlaps
        && straddles(orientation(a, b, c), orientation(a, b, d))
        && straddles(orientation(c, d, a), orientation(c, d, b))
}

fn orientation(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn point(coord: Coord) -> Point {
    [f64::from(coord.x), f64::from(coord.y)]
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn mix(from: Point, to: Point, ratio: f64) -> Point {
    [
        from[0] + (to[0] - from[0]) * ratio,
        from[1] + (to[1] - from[1]) * ratio,
    ]
}
