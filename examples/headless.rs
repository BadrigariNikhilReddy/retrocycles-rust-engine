use arena_engine::clock::{TICKS_PER_SECOND, TickClock};
use arena_engine::collision::first_wall_intersection;
use arena_engine::coord::Coord;
use arena_engine::dynamic_grid::DynamicGrid;
use arena_engine::edge_path::{DefaultEdgePathPolicy, find_edge_path};
use arena_engine::geometry::WallSegment;
use arena_engine::navigation::find_path;
use arena_engine::world::{
    Activity, FinishPolicy, ObjectContext, ObjectOptions, ObjectPose, StepAction, World,
    WorldObject,
};

struct MovingObject {
    position: Coord,
}

impl WorldObject for MovingObject {
    fn pose(&self) -> ObjectPose {
        ObjectPose {
            position: self.position,
            direction: Coord::new(1.0, 0.0),
            height: 0.0,
        }
    }

    fn step(&mut self, context: &mut ObjectContext<'_>) -> StepAction {
        let end = self.position + self.pose().direction * (120.0 * context.dt_seconds());
        if let Some(hit) = context
            .dynamic_grid()
            .and_then(|grid| first_wall_intersection(grid, self.position, end))
        {
            self.position = hit.position;
            StepAction::Finish
        } else {
            self.position = end;
            StepAction::Continue
        }
    }
}

fn main() {
    let mut clock = TickClock::default();
    let ticks = clock.consume(1.0 / 60.0);
    assert_eq!(ticks, TICKS_PER_SECOND / 60);

    let start = Coord::ZERO;
    let goal = Coord::new(3.0, 0.0);
    let mut grid =
        DynamicGrid::new(Coord::new(-4.0, -4.0), Coord::new(4.0, 4.0)).expect("valid arena bounds");
    let barrier = grid
        .insert_wall(WallSegment {
            start: Coord::new(2.0, -4.0),
            end: Coord::new(2.0, 4.0),
            height: 1.0,
            obstacle: true,
        })
        .expect("valid wall");
    assert!(find_path(&grid, start, goal).is_none());
    assert!(find_edge_path(&grid, start, goal, &DefaultEdgePathPolicy).is_none());

    let mut world = World::new();
    world.set_dynamic_grid(Some(grid));
    let id = world.spawn(
        MovingObject { position: start },
        ObjectOptions {
            finish: FinishPolicy::Deactivate,
            ..ObjectOptions::default()
        },
    );
    world.begin_round();
    for _ in 0..ticks {
        world.step();
    }
    let object = world
        .object(id)
        .expect("inactive object remains registered");
    assert_eq!(object.activity, Activity::Inactive);
    assert_eq!(object.pose.position.x, 2.0);
    println!(
        "Object hit the wall at ({}, {}) and became inactive on tick {}",
        object.pose.position.x,
        object.pose.position.y,
        world.tick()
    );
    assert!(
        world
            .dynamic_grid_mut()
            .unwrap()
            .remove_wall(barrier)
            .unwrap()
    );
    let grid = world.dynamic_grid().unwrap();
    let path = find_path(grid, start, goal).expect("route is now open");
    assert_eq!(path, [start, goal]);
    let mut waypoints = find_edge_path(grid, start, goal, &DefaultEdgePathPolicy)
        .expect("the original engine's waypoint search can now reach the goal");
    while waypoints.proceed() {}
    assert_eq!(waypoints.current_position(), Some(goal));
    println!("Removing the wall opened a direct route across the arena");
    world.end_round();
    world.clear();
}
