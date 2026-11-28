use arena_engine::coord::Coord;
use arena_engine::dynamic_grid::DynamicGrid;
use arena_engine::edge_path::{DefaultEdgePathPolicy, EdgePathPolicy, PathWall, find_edge_path};
use arena_engine::geometry::WallSegment;

fn arena() -> DynamicGrid {
    DynamicGrid::new(Coord::ZERO, Coord::new(10.0, 10.0)).unwrap()
}

fn barrier(top: f32, height: f32) -> WallSegment {
    WallSegment {
        start: Coord::new(5.0, 0.0),
        end: Coord::new(5.0, top),
        height,
        obstacle: true,
    }
}

fn center([a, b, c]: [Coord; 3]) -> Coord {
    (a + b + c) * (1.0 / 3.0)
}

#[test]
fn same_face_route_contains_only_the_exact_goal() {
    let grid = arena();
    let vertices = grid.faces()[0].vertices;
    let start = center(vertices);
    let goal = (start + vertices[0]) * 0.5;
    let mut path = find_edge_path(&grid, start, goal, &DefaultEdgePathPolicy).unwrap();
    assert_eq!(path.current_position(), Some(goal));
    assert_eq!(path.current_offset(), Some(Coord::ZERO));
    assert!(!path.proceed());
    assert!(!path.go_back());
}

#[test]
fn entering_an_adjacent_face_uses_the_near_vertex_and_its_inward_offset() {
    let grid = arena();
    let face = &grid.faces()[0];
    let (edge, adjacent) = face
        .neighbors
        .iter()
        .enumerate()
        .find_map(|(edge, &neighbor)| neighbor.map(|neighbor| (edge, neighbor)))
        .unwrap();
    let target_face = &grid.faces()[adjacent];
    let near = face.vertices[edge];
    let start = near * 0.875 + center(face.vertices) * 0.125;
    let goal = near * 0.875 + center(target_face.vertices) * 0.125;
    let mut path = find_edge_path(&grid, start, goal, &DefaultEdgePathPolicy).unwrap();

    // The original records the entry vertex in the destination face and
    // offsets it toward that face's opposite edge, capped at one unit.
    let mut inward = center(target_face.vertices) - near;
    inward.normalize();
    let waypoint = path.current().unwrap();
    assert_eq!(waypoint.position, near);
    assert!((waypoint.offset - inward).norm() < 1e-5);
    assert!(path.proceed());
    assert_eq!(path.current_position(), Some(goal));
    assert!(!path.proceed());
    assert!(path.go_back());
    assert_eq!(path.current_position(), Some(near));
}

#[test]
fn detour_uses_mesh_waypoints_at_or_above_the_free_end() {
    let mut grid = arena();
    grid.insert_wall(barrier(7.0, 2.0)).unwrap();
    let left = Coord::new(1.0, 1.5);
    let right = Coord::new(9.0, 1.5);

    for (start, goal) in [(left, right), (right, left)] {
        let mut path = find_edge_path(&grid, start, goal, &DefaultEdgePathPolicy).unwrap();
        let mut highest_vertex = 0.0_f32;
        while path.current_position() != Some(goal) {
            let corner = path.current().unwrap();
            assert!(
                grid.faces()
                    .iter()
                    .any(|face| face.vertices.contains(&corner.position))
            );
            assert!(corner.offset.norm() <= 1.000_001);
            highest_vertex = highest_vertex.max(corner.position.y);
            assert!(path.proceed(), "route ended before reaching the goal");
        }
        assert!(highest_vertex >= 7.0);
        assert_eq!(path.current_offset(), Some(Coord::ZERO));
        assert!(!path.proceed());
    }
}

#[test]
fn narrow_gap_uses_the_original_single_precision_clearance_route() {
    let mut grid = arena();
    grid.insert_walls([
        barrier(7.0, 1.0),
        WallSegment {
            start: Coord::new(5.55, 7.2),
            end: Coord::new(5.55, 10.0),
            ..barrier(7.0, 1.0)
        },
    ])
    .unwrap();
    let goal = Coord::new(8.3, 6.0);
    let mut path =
        find_edge_path(&grid, Coord::new(1.4, 2.5), goal, &DefaultEdgePathPolicy).unwrap();
    let lower_tip = Coord::new(5.0, 7.0);
    let upper_tip = Coord::new(5.55, 7.2);
    // Compared to the original ePath.cpp compiled with SSE on the same mesh.
    let expected = [
        lower_tip, lower_tip, upper_tip, upper_tip, upper_tip, upper_tip, goal,
    ];
    for (index, point) in expected.into_iter().enumerate() {
        assert_eq!(path.current_position(), Some(point));
        assert_eq!(path.proceed(), index + 1 < expected.len());
    }
}

// A gate that is safe for this object at the current simulation time.
struct GatePolicy;

impl EdgePathPolicy for GatePolicy {
    fn last_time(&self) -> f32 {
        3.5
    }

    fn edge_is_dangerous(&self, wall: Option<PathWall<'_>>, time: f32, wall_ratio: f32) -> bool {
        wall.is_some_and(|wall| wall.segment.height != 2.0 || time != 3.5 || wall_ratio != 0.5)
    }
}

#[test]
fn object_policy_can_open_a_gate_but_an_overlapping_dangerous_wall_still_blocks_it() {
    let mut grid = arena();
    grid.insert_wall(barrier(10.0, 2.0)).unwrap();
    let left = Coord::new(1.0, 2.0);
    let right = Coord::new(9.0, 2.0);
    for (start, goal) in [(left, right), (right, left)] {
        assert!(find_edge_path(&grid, start, goal, &DefaultEdgePathPolicy).is_none());
        assert!(find_edge_path(&grid, start, goal, &GatePolicy).is_some());
    }

    let solid = grid.insert_wall(barrier(10.0, 4.0)).unwrap();
    assert!(find_edge_path(&grid, left, right, &GatePolicy).is_none());
    assert!(grid.remove_wall(solid).unwrap());
    assert!(find_edge_path(&grid, left, right, &GatePolicy).is_some());
}

#[test]
fn split_edges_keep_their_wall_policy_at_an_oblique_junction() {
    struct SplitGatePolicy;
    impl EdgePathPolicy for SplitGatePolicy {
        fn edge_is_dangerous(
            &self,
            wall: Option<PathWall<'_>>,
            _time: f32,
            wall_ratio: f32,
        ) -> bool {
            // The crossing divides the gate at 4/9 of its original length.
            // The midpoint of each mesh piece maps back to the registered wall.
            let gate_midpoint = [2.0 / 9.0, 13.0 / 18.0]
                .into_iter()
                .any(|expected| (wall_ratio - expected).abs() < 1e-5);
            wall.is_some_and(|wall| wall.segment.height != 2.0 || !gate_midpoint)
        }
    }
    let mut grid = arena();
    // The crossing lies between representable f32 points. All four half-wall
    // segments must keep the policy of the wall that generated them.
    grid.insert_walls([
        WallSegment {
            start: Coord::new(2.0, 0.0),
            end: Coord::new(9.0, 10.0),
            ..barrier(10.0, 2.0)
        },
        WallSegment {
            start: Coord::new(0.0, 7.0),
            end: Coord::new(10.0, 2.0),
            ..barrier(10.0, 4.0)
        },
    ])
    .unwrap();
    let lower_left = Coord::new(1.0, 1.0);
    let lower_right = Coord::new(9.0, 1.0);
    let upper_left = Coord::new(1.0, 9.0);
    let upper_right = Coord::new(9.0, 9.0);
    for (left, right) in [(lower_left, lower_right), (upper_left, upper_right)] {
        assert!(find_edge_path(&grid, left, right, &DefaultEdgePathPolicy).is_none());
        assert!(find_edge_path(&grid, left, right, &SplitGatePolicy).is_some());
    }
    for (lower, upper) in [(lower_left, upper_left), (lower_right, upper_right)] {
        assert!(find_edge_path(&grid, lower, upper, &SplitGatePolicy).is_none());
    }
}

struct PreferWallEdges;

impl EdgePathPolicy for PreferWallEdges {
    fn pathfinding_modifier(&self, wall: Option<PathWall<'_>>) -> f32 {
        if wall.is_some() { 1.0 } else { 100.0 }
    }
}

#[test]
fn the_pathfinding_modifier_changes_the_route_around_a_square() {
    let mut grid = DynamicGrid::new(Coord::ZERO, Coord::new(100.0, 100.0)).unwrap();
    let corners = [
        Coord::new(40.0, 40.0),
        Coord::new(60.0, 40.0),
        Coord::new(60.0, 60.0),
        Coord::new(40.0, 60.0),
    ];
    grid.insert_walls((0..4).map(|i| WallSegment {
        start: corners[i],
        end: corners[(i + 1) % 4],
        height: 2.0,
        obstacle: true,
    }))
    .unwrap();
    let start = Coord::new(10.0, 47.0);
    let goal = Coord::new(90.0, 47.0);
    let visits_upper_side = |policy: &dyn EdgePathPolicy| {
        let mut path = find_edge_path(&grid, start, goal, policy).unwrap();
        let mut upper = false;
        while let Some(waypoint) = path.current() {
            upper |= waypoint.position.y >= 60.0;
            if !path.proceed() {
                assert_eq!(waypoint.position, goal);
                break;
            }
        }
        upper
    };
    assert!(!visits_upper_side(&DefaultEdgePathPolicy));
    assert!(visits_upper_side(&PreferWallEdges));
}
