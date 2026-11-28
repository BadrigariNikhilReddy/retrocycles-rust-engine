use arena_engine::collision::first_wall_intersection;
use arena_engine::coord::Coord;
use arena_engine::dynamic_grid::DynamicGrid;
use arena_engine::geometry::WallSegment;
use arena_engine::navigation::find_path;

fn point(x: f32, y: f32) -> Coord {
    Coord::new(x, y)
}

fn arena() -> DynamicGrid {
    DynamicGrid::new(point(0.0, 0.0), point(10.0, 10.0)).unwrap()
}

fn wall(start: Coord, end: Coord) -> WallSegment {
    WallSegment {
        start,
        end,
        height: 2.0,
        obstacle: true,
    }
}

fn vertical_wall(x: f32, top: f32) -> WallSegment {
    wall(point(x, 0.0), point(x, top))
}

#[test]
fn crossing_walls_form_a_shared_blocked_junction() {
    let mut grid = arena();
    grid.insert_wall(wall(point(2.0, 5.0), point(8.0, 5.0)))
        .unwrap();
    grid.insert_wall(wall(point(5.0, 2.0), point(5.0, 8.0)))
        .unwrap();

    let junction = point(5.0, 5.0);
    assert!(grid.is_on_wall(junction));
    for endpoint in [
        point(2.0, 5.0),
        point(8.0, 5.0),
        point(5.0, 2.0),
        point(5.0, 8.0),
    ] {
        // Both sides of each interior arm share the same junction and have
        // no navigable link through the wall.
        let mut incident_faces = 0;
        for face in grid.faces() {
            for (index, &a) in face.vertices.iter().enumerate() {
                let b = face.vertices[(index + 1) % 3];
                if (a == junction && b == endpoint) || (a == endpoint && b == junction) {
                    assert!(face.neighbors[index].is_none());
                    incident_faces += 1;
                }
            }
        }
        assert_eq!(incident_faces, 2, "missing split arm toward {endpoint:?}");
    }
}

#[test]
fn a_wall_between_arena_boundaries_disconnects_the_sides() {
    let mut grid = arena();
    grid.insert_wall(vertical_wall(5.0, 10.0)).unwrap();

    let start = point(2.0, 2.0);
    let goal = point(8.0, 2.0);
    assert!(grid.locate_face(start).is_some());
    assert!(grid.locate_face(goal).is_some());
    assert!(grid.is_on_wall(point(0.0, 2.0)));
    assert!(find_path(&grid, start, goal).is_none());
    assert!(find_path(&grid, goal, start).is_none());
}

#[test]
fn crossing_barriers_do_not_create_a_passage_at_the_junction() {
    let mut grid = arena();
    grid.insert_wall(wall(point(0.0, 0.0), point(10.0, 10.0)))
        .unwrap();
    grid.insert_wall(wall(point(0.0, 10.0), point(10.0, 0.0)))
        .unwrap();

    assert!(grid.is_on_wall(point(5.0, 5.0)));
    assert!(find_path(&grid, point(5.0, 2.0), point(5.0, 8.0)).is_none());
    assert!(find_path(&grid, point(2.0, 5.0), point(8.0, 5.0)).is_none());
}

#[test]
fn path_goes_around_the_free_end_of_a_wall() {
    let mut grid = arena();
    grid.insert_wall(vertical_wall(5.0, 7.0)).unwrap();

    let left = point(2.0, 2.0);
    let right = point(8.0, 2.0);
    for (start, goal) in [(left, right), (right, left)] {
        let path = find_path(&grid, start, goal).expect("the wall is open at its upper end");
        assert_eq!(path.first(), Some(&start));
        assert_eq!(path.last(), Some(&goal));
        assert!(path.len() > 2);

        // A point path may touch the free endpoint. No part of the path can
        // cross the blocked vertical span below that endpoint.
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.x == 5.0 && b.x == 5.0 {
                assert!(a.y.min(b.y) >= 7.0 - 1.0e-5);
            } else if (a.x.min(b.x)..=a.x.max(b.x)).contains(&5.0) {
                let fraction = (5.0 - a.x) / (b.x - a.x);
                let crossing_y = a.y + fraction * (b.y - a.y);
                assert!(
                    crossing_y >= 7.0 - 1.0e-5,
                    "route crosses the wall at y={crossing_y}: {path:?}"
                );
            }
        }
    }
}

#[test]
fn invalid_edits_leave_existing_geometry_and_routes_unchanged() {
    let mut grid = arena();
    let barrier = grid.insert_wall(vertical_wall(5.0, 10.0)).unwrap();
    let start = point(2.0, 2.0);
    let goal = point(8.0, 2.0);
    let old_faces = grid.faces().len();
    let old_left_face = grid.locate_face(start);

    assert!(
        grid.replace_wall(barrier, vertical_wall(5.0, 11.0))
            .is_err()
    );
    assert!(
        grid.replace_wall(barrier, wall(point(5.0, 5.0), point(5.0, 5.0)))
            .is_err()
    );
    assert!(
        grid.insert_wall(wall(point(f32::NAN, 2.0), point(6.0, 2.0)))
            .is_err()
    );
    assert_eq!(grid.faces().len(), old_faces);
    assert_eq!(grid.locate_face(start), old_left_face);
    assert!(find_path(&grid, start, goal).is_none());
    assert_eq!(
        first_wall_intersection(&grid, start, goal).map(|hit| hit.position),
        Some(point(5.0, 2.0))
    );
}

#[test]
fn wall_replacement_and_removal_refresh_collision_and_navigation() {
    let mut grid = arena();
    let start = point(2.0, 2.0);
    let goal = point(8.0, 2.0);
    let barrier = grid.insert_wall(vertical_wall(4.0, 10.0)).unwrap();
    assert_eq!(
        first_wall_intersection(&grid, start, goal).map(|hit| hit.position),
        Some(point(4.0, 2.0))
    );
    assert!(find_path(&grid, start, goal).is_none());

    assert!(
        grid.replace_wall(barrier, vertical_wall(7.0, 10.0))
            .unwrap()
    );
    assert!(!grid.is_on_wall(point(4.0, 2.0)));
    assert!(grid.is_on_wall(point(7.0, 2.0)));
    assert_eq!(
        first_wall_intersection(&grid, start, goal).map(|hit| hit.position),
        Some(point(7.0, 2.0))
    );
    assert!(find_path(&grid, start, goal).is_none());

    assert!(grid.remove_wall(barrier).unwrap());
    assert!(!grid.remove_wall(barrier).unwrap());
    assert!(first_wall_intersection(&grid, start, goal).is_none());
    assert_eq!(find_path(&grid, start, goal), Some(vec![start, goal]));
}
