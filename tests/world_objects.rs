use arena_engine::world::{
    Activity, FinishPolicy, LifecycleEvent, ObjectContext, ObjectId, ObjectInfo, ObjectOptions,
    StepAction, World, WorldObject,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Log = Rc<RefCell<Vec<Event>>>;

#[derive(Debug)]
enum Event {
    Stepped(ObjectId),
    Interaction {
        object: ObjectId,
        target: ObjectId,
        activity: Activity,
    },
    Lifecycle(ObjectId, LifecycleEvent),
}

struct Probe {
    log: Log,
    finish: bool,
}

impl WorldObject for Probe {
    fn step(&mut self, context: &mut ObjectContext<'_>) -> StepAction {
        self.log.borrow_mut().push(Event::Stepped(context.id()));
        if self.finish {
            StepAction::Finish
        } else {
            StepAction::Continue
        }
    }

    fn interact(&mut self, target: ObjectInfo, context: &mut ObjectContext<'_>) {
        self.log.borrow_mut().push(Event::Interaction {
            object: context.id(),
            target: target.id,
            activity: target.activity,
        });
    }

    fn on_lifecycle(&mut self, event: LifecycleEvent, info: ObjectInfo) {
        self.log.borrow_mut().push(Event::Lifecycle(info.id, event));
    }
}

fn probe(log: &Log) -> Probe {
    Probe {
        log: Rc::clone(log),
        finish: false,
    }
}

struct Mutator {
    target: Rc<Cell<Option<ObjectId>>>,
    child: Rc<Cell<Option<ObjectId>>>,
    log: Log,
}

impl WorldObject for Mutator {
    fn step(&mut self, context: &mut ObjectContext<'_>) -> StepAction {
        let target = self.target.get().expect("target assigned before stepping");
        assert!(matches!(
            context.object(target).unwrap().activity,
            Activity::Active
        ));
        context.remove(target);
        assert!(context.object(target).is_some(), "removal must be deferred");
        let child = context.spawn(
            probe(&self.log),
            ObjectOptions {
                activity: Activity::Inactive,
                ..ObjectOptions::default()
            },
        );
        context.set_activity(child, Activity::Active);
        assert!(context.object(child).is_none(), "spawn must be deferred");
        self.child.set(Some(child));
        StepAction::Finish
    }
}

#[test]
fn deferred_mutations_keep_the_step_population_stable() {
    let log = Log::default();
    let target = Rc::new(Cell::new(None));
    let child = Rc::new(Cell::new(None));
    let mut world = World::new();
    let mutator_id = world.spawn(
        Mutator {
            target: Rc::clone(&target),
            child: Rc::clone(&child),
            log: Rc::clone(&log),
        },
        ObjectOptions::default(),
    );
    let target_id = world.spawn(probe(&log), ObjectOptions::default());
    target.set(Some(target_id));

    world.step();

    assert!(world.object(target_id).is_none());
    assert!(world.object(mutator_id).is_none());
    let child_id = child.get().unwrap();
    let inserted_child = world.object(child_id).unwrap();
    assert!(matches!(inserted_child.activity, Activity::Active));
    assert!(inserted_child.last_step.is_none());
    let steps: Vec<_> = log
        .borrow()
        .iter()
        .filter_map(|event| match event {
            Event::Stepped(id) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(steps, [target_id]);

    world.step();
    assert_eq!(
        world.object(child_id).unwrap().last_step,
        Some(world.tick())
    );
    assert!(log.borrow().iter().any(|event| matches!(
        event,
        Event::Stepped(id) if *id == child_id
    )));
}

#[test]
fn finishing_can_deactivate_without_losing_interaction_membership() {
    let log = Log::default();
    let mut world = World::new();
    let target = world.spawn(
        Probe {
            finish: true,
            ..probe(&log)
        },
        ObjectOptions {
            interesting: true,
            finish: FinishPolicy::Deactivate,
            ..ObjectOptions::default()
        },
    );
    let observer = world.spawn(probe(&log), ObjectOptions::default());
    world.step();
    let last_step = world.object(target).unwrap().last_step;
    assert_eq!(last_step, Some(world.tick()));
    assert!(matches!(
        world.object(target).unwrap().activity,
        Activity::Inactive
    ));
    assert!(world.object(target).unwrap().interesting);

    log.borrow_mut().clear();
    world.step();
    assert_eq!(world.object(target).unwrap().last_step, last_step);
    assert!(log.borrow().iter().any(|event| matches!(
        event,
        Event::Interaction { object, target: id, activity: Activity::Inactive }
            if *object == observer && *id == target
    )));
    assert!(world.set_activity(target, Activity::Active));
    world.step();
    assert_eq!(world.object(target).unwrap().last_step, Some(world.tick()));
    assert!(world.set_interesting(target, false));
    assert!(!world.object(target).unwrap().interesting);
}

#[test]
fn round_hooks_use_active_objects_and_clear_removes_every_entry_once() {
    let log = Log::default();
    let mut world = World::new();
    let active = world.spawn(probe(&log), ObjectOptions::default());
    let inactive = world.spawn(
        probe(&log),
        ObjectOptions {
            activity: Activity::Inactive,
            interesting: true,
            ..ObjectOptions::default()
        },
    );

    assert!(world.begin_round());
    assert!(!world.begin_round());
    assert!(world.end_round());
    assert!(!world.end_round());
    world.clear();
    world.clear();

    assert!(world.object(active).is_none());
    assert!(world.object(inactive).is_none());
    assert!(!world.remove(active));
    assert!(!world.set_activity(inactive, Activity::Active));
    assert!(!world.set_interesting(inactive, false));
    let replacement = world.spawn(probe(&log), ObjectOptions::default());
    assert_ne!(replacement, active);
    assert_ne!(replacement, inactive);
    let events = log.borrow();
    let active_events: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Lifecycle(id, event) if *id == active => Some(event),
            _ => None,
        })
        .collect();
    assert!(matches!(
        active_events.as_slice(),
        [
            LifecycleEvent::Inserted,
            LifecycleEvent::RoundBegin,
            LifecycleEvent::RoundEnd,
            LifecycleEvent::Removed
        ]
    ));
    let inactive_events: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Lifecycle(id, event) if *id == inactive => Some(event),
            _ => None,
        })
        .collect();
    assert!(matches!(
        inactive_events.as_slice(),
        [LifecycleEvent::Inserted, LifecycleEvent::Removed]
    ));
}

#[test]
fn urgent_retries_are_bounded_and_do_not_repeat_interactions() {
    type Samples = Rc<RefCell<Vec<(u64, f32)>>>;

    struct Repeating {
        samples: Samples,
        interactions: Rc<Cell<u32>>,
    }

    impl WorldObject for Repeating {
        fn step(&mut self, context: &mut ObjectContext<'_>) -> StepAction {
            self.samples
                .borrow_mut()
                .push((context.tick(), context.dt_seconds()));
            StepAction::Repeat
        }

        fn interact(&mut self, _: ObjectInfo, _: &mut ObjectContext<'_>) {
            self.interactions.set(self.interactions.get() + 1);
        }
    }

    let mut world = World::new();
    let samples = Samples::default();
    let interactions = Rc::new(Cell::new(0));
    world.spawn(
        Repeating {
            samples: Rc::clone(&samples),
            interactions: Rc::clone(&interactions),
        },
        ObjectOptions::default(),
    );
    world.spawn(
        probe(&Log::default()),
        ObjectOptions {
            interesting: true,
            ..ObjectOptions::default()
        },
    );
    let report = world.step();

    let samples = samples.borrow();
    assert_eq!(samples.len(), 12);
    assert_eq!(report.retry_limit_hits, 1);
    assert!(samples.iter().all(|&(tick, _)| tick == world.tick()));
    assert!(samples[0].1 > 0.0);
    assert!(samples[1..].iter().all(|&(_, dt)| dt == 0.0));
    assert_eq!(interactions.get(), 1);
}

#[test]
fn detaching_transfers_ownership_and_never_reuses_a_foreign_id() {
    let log = Log::default();
    let mut source = World::new();
    let mut destination = World::new();
    let id = source.spawn(probe(&log), ObjectOptions::default());
    let destination_first = destination.spawn(probe(&log), ObjectOptions::default());
    assert_ne!(id, destination_first);
    assert!(destination.object(id).is_none());

    let detached = source.detach(id).unwrap();
    assert!(source.detach(id).is_none());
    assert!(source.object(id).is_none());
    let new_id = destination.spawn_boxed(detached, ObjectOptions::default());
    assert_ne!(new_id, id);
    destination.step();
    assert_eq!(destination.object(new_id).unwrap().last_step, Some(1));
    assert_eq!(
        log.borrow()
            .iter()
            .filter(|event| matches!(event, Event::Lifecycle(old, LifecycleEvent::Removed) if *old == id))
            .count(),
        1
    );
}

#[test]
fn face_membership_tracks_activity_and_interactions_can_be_disabled() {
    use arena_engine::{coord::Coord, geometry::WallSegment, topology::GridTopology};

    let mut world = World::new();
    let corners = [
        Coord::new(-1.0, -1.0),
        Coord::new(1.0, -1.0),
        Coord::new(1.0, 1.0),
        Coord::new(-1.0, 1.0),
    ];
    let walls = std::array::from_fn::<_, 4, _>(|index| WallSegment {
        start: corners[index],
        end: corners[(index + 1) % corners.len()],
        height: 1.0,
        obstacle: true,
    });
    world.set_topology(Some(GridTopology::from_segments(&walls)));
    let log = Log::default();
    let observer = world.spawn(probe(&log), ObjectOptions::default());
    let target = world.spawn(
        probe(&log),
        ObjectOptions {
            interesting: true,
            ..ObjectOptions::default()
        },
    );
    assert!(world.object(target).unwrap().face.is_some());
    assert!(world.set_activity(target, Activity::Inactive));
    assert!(world.object(target).unwrap().face.is_none());
    assert!(world.object(target).unwrap().interesting);
    world.set_interactions_enabled(false);
    assert_eq!(world.step().updated_objects, 1);
    assert!(!log.borrow().iter().any(|event| matches!(
        event,
        Event::Interaction { object, .. } if *object == observer
    )));
}
