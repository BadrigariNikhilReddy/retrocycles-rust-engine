//! Owned object registry and tick dispatch for an arena.
//!
//! Active objects step and receive round events. Interesting objects are
//! interaction targets even when inactive. A finished object either leaves
//! the world or stays registered for reactivation, depending on its policy.

use crate::clock::{TICK_SECONDS, TICKS_PER_SECOND};
use crate::coord::Coord;
use crate::dynamic_grid::DynamicGrid;
use crate::topology::GridTopology;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_RETRIES: u8 = 11;
static NEXT_WORLD_ID: AtomicU64 = AtomicU64::new(1);

/// An opaque handle. An ID from a different world never resolves here.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ObjectId {
    world: u64,
    serial: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Activity {
    #[default]
    Active,
    Inactive,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FinishPolicy {
    #[default]
    Remove,
    Deactivate,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ObjectOptions {
    pub activity: Activity,
    pub interesting: bool,
    pub finish: FinishPolicy,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ObjectPose {
    pub position: Coord,
    pub direction: Coord,
    pub height: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ObjectInfo {
    pub id: ObjectId,
    pub activity: Activity,
    pub interesting: bool,
    pub pose: ObjectPose,
    pub last_step: Option<u64>,
    /// Face in the current grid revision. Inactive objects have no face.
    pub face: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StepAction {
    #[default]
    Continue,
    /// Run again at the same time with no elapsed time and no new interactions.
    Repeat,
    /// Apply the object's configured finish policy at the tick boundary.
    Finish,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleEvent {
    Inserted,
    Activated,
    Deactivated,
    Removed,
    RoundBegin,
    RoundEnd,
}

pub trait WorldObject: 'static {
    fn pose(&self) -> ObjectPose {
        ObjectPose::default()
    }

    fn step(&mut self, _context: &mut ObjectContext<'_>) -> StepAction {
        StepAction::Continue
    }

    fn interact(&mut self, _target: ObjectInfo, _context: &mut ObjectContext<'_>) {}

    fn on_lifecycle(&mut self, _event: LifecycleEvent, _info: ObjectInfo) {}
}

struct Entry {
    object: Box<dyn WorldObject>,
    options: ObjectOptions,
    last_step: Option<u64>,
}

enum SpatialGrid {
    Static(GridTopology),
    Dynamic(Box<DynamicGrid>),
}

impl SpatialGrid {
    fn locate_face(&self, position: Coord) -> Option<usize> {
        match self {
            Self::Static(topology) => topology.containing_face(position),
            Self::Dynamic(grid) => grid.locate_face(position),
        }
    }

    fn dynamic(&self) -> Option<&DynamicGrid> {
        match self {
            Self::Dynamic(grid) => Some(grid.as_ref()),
            Self::Static(_) => None,
        }
    }
}

impl Entry {
    fn info(&self, id: ObjectId, grid: Option<&SpatialGrid>) -> ObjectInfo {
        let pose = self.object.pose();
        let face = if self.options.activity == Activity::Active {
            grid.and_then(|grid| grid.locate_face(pose.position))
        } else {
            None
        };
        ObjectInfo {
            id,
            activity: self.options.activity,
            interesting: self.options.interesting,
            pose,
            last_step: self.last_step,
            face,
        }
    }
}

enum Change {
    Insert(ObjectId, Entry),
    SetActivity(ObjectId, Activity),
    SetInteresting(ObjectId, bool),
    Remove(ObjectId),
}

struct Ids {
    world: u64,
    next: u64,
}

impl Ids {
    fn reserve(&mut self) -> ObjectId {
        let serial = self.next;
        self.next = self.next.checked_add(1).expect("object ID space exhausted");
        ObjectId {
            world: self.world,
            serial,
        }
    }
}

/// Object callbacks read the same start-of-tick snapshot. Changes to the
/// registry take effect in the order requested once all objects have stepped.
pub struct ObjectContext<'a> {
    id: ObjectId,
    tick: u64,
    dt_seconds: f32,
    snapshot: &'a [ObjectInfo],
    grid: Option<&'a DynamicGrid>,
    ids: &'a mut Ids,
    changes: &'a mut Vec<Change>,
}

impl ObjectContext<'_> {
    pub fn id(&self) -> ObjectId {
        self.id
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn dt_seconds(&self) -> f32 {
        self.dt_seconds
    }

    pub fn objects(&self) -> &[ObjectInfo] {
        self.snapshot
    }

    /// The arena geometry is shared and immutable during object dispatch.
    pub fn dynamic_grid(&self) -> Option<&DynamicGrid> {
        self.grid
    }

    pub fn object(&self, id: ObjectId) -> Option<ObjectInfo> {
        self.snapshot
            .binary_search_by_key(&id, |entry| entry.id)
            .ok()
            .map(|index| self.snapshot[index])
    }

    /// Reserve an ID now. The object can be looked up after the tick commits.
    pub fn spawn(&mut self, object: impl WorldObject, options: ObjectOptions) -> ObjectId {
        let id = self.ids.reserve();
        self.changes
            .push(Change::Insert(id, entry(Box::new(object), options)));
        id
    }

    pub fn set_activity(&mut self, id: ObjectId, activity: Activity) {
        self.changes.push(Change::SetActivity(id, activity));
    }

    pub fn set_interesting(&mut self, id: ObjectId, interesting: bool) {
        self.changes.push(Change::SetInteresting(id, interesting));
    }

    pub fn remove(&mut self, id: ObjectId) {
        self.changes.push(Change::Remove(id));
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StepReport {
    pub updated_objects: usize,
    /// Objects still asking to run after the same-tick retry budget ran out.
    pub retry_limit_hits: usize,
}

/// Owns all registered objects, including inactive objects. IDs stay unique
/// across removals and rounds. The simulation advances only on explicit ticks.
pub struct World {
    entries: BTreeMap<ObjectId, Entry>,
    ids: Ids,
    tick: u64,
    round: Option<u64>,
    rounds_started: u64,
    interactions_enabled: bool,
    grid: Option<SpatialGrid>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        let world = NEXT_WORLD_ID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("world ID space exhausted");
        Self {
            entries: BTreeMap::new(),
            ids: Ids { world, next: 1 },
            tick: 0,
            round: None,
            rounds_started: 0,
            interactions_enabled: true,
            grid: None,
        }
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn elapsed_seconds(&self) -> f64 {
        self.tick as f64 / f64::from(TICKS_PER_SECOND)
    }

    pub fn round(&self) -> Option<u64> {
        self.round
    }

    /// Suppress interactions on a peer that does not own interaction decisions.
    pub fn set_interactions_enabled(&mut self, enabled: bool) {
        self.interactions_enabled = enabled;
    }

    pub fn set_topology(&mut self, topology: Option<GridTopology>) {
        self.grid = topology.map(SpatialGrid::Static);
    }

    /// Replace the world's spatial grid with an editable triangulation.
    pub fn set_dynamic_grid(&mut self, grid: Option<DynamicGrid>) {
        self.grid = grid.map(|grid| SpatialGrid::Dynamic(Box::new(grid)));
    }

    pub fn dynamic_grid(&self) -> Option<&DynamicGrid> {
        self.grid.as_ref().and_then(SpatialGrid::dynamic)
    }

    /// Edit the arena geometry between ticks. Face indices belong to the
    /// current revision and must be queried again after an edit.
    pub fn dynamic_grid_mut(&mut self) -> Option<&mut DynamicGrid> {
        match self.grid.as_mut() {
            Some(SpatialGrid::Dynamic(grid)) => Some(grid.as_mut()),
            _ => None,
        }
    }

    pub fn spawn(&mut self, object: impl WorldObject, options: ObjectOptions) -> ObjectId {
        self.spawn_boxed(Box::new(object), options)
    }

    /// Register an already boxed object, including one detached from a world.
    pub fn spawn_boxed(
        &mut self,
        object: Box<dyn WorldObject>,
        options: ObjectOptions,
    ) -> ObjectId {
        let id = self.ids.reserve();
        self.insert(id, entry(object, options));
        id
    }

    pub fn object(&self, id: ObjectId) -> Option<ObjectInfo> {
        self.entries
            .get(&id)
            .map(|entry| entry.info(id, self.grid.as_ref()))
    }

    pub fn objects(&self) -> impl Iterator<Item = ObjectInfo> + '_ {
        self.entries
            .iter()
            .map(|(&id, entry)| entry.info(id, self.grid.as_ref()))
    }

    /// Returns false for an unknown ID or when the activity already matches.
    pub fn set_activity(&mut self, id: ObjectId, activity: Activity) -> bool {
        let Some(entry) = self.entries.get_mut(&id) else {
            return false;
        };
        if entry.options.activity == activity {
            return false;
        }
        entry.options.activity = activity;
        let event = match activity {
            Activity::Active => LifecycleEvent::Activated,
            Activity::Inactive => LifecycleEvent::Deactivated,
        };
        let info = entry.info(id, self.grid.as_ref());
        entry.object.on_lifecycle(event, info);
        true
    }

    /// Interest is independent of activity.
    pub fn set_interesting(&mut self, id: ObjectId, interesting: bool) -> bool {
        let Some(entry) = self.entries.get_mut(&id) else {
            return false;
        };
        let changed = entry.options.interesting != interesting;
        entry.options.interesting = interesting;
        changed
    }

    pub fn remove(&mut self, id: ObjectId) -> bool {
        self.detach(id).is_some()
    }

    /// Invalidate the handle and return ownership after the removal callback.
    pub fn detach(&mut self, id: ObjectId) -> Option<Box<dyn WorldObject>> {
        let mut entry = self.entries.remove(&id)?;
        notify_removal(&mut entry, id);
        Some(entry.object)
    }

    /// Remove all objects, including inactive ones. The round and clock stay.
    /// Dropping a world instead of clearing it simply drops the owned objects.
    pub fn clear(&mut self) {
        for (id, mut entry) in std::mem::take(&mut self.entries) {
            notify_removal(&mut entry, id);
        }
    }

    pub fn begin_round(&mut self) -> bool {
        if self.round.is_some() {
            return false;
        }
        self.rounds_started = self
            .rounds_started
            .checked_add(1)
            .expect("round clock exhausted");
        self.round = Some(self.rounds_started);
        self.notify_active(LifecycleEvent::RoundBegin);
        true
    }

    pub fn end_round(&mut self) -> bool {
        if self.round.take().is_none() {
            return false;
        }
        self.notify_active(LifecycleEvent::RoundEnd);
        true
    }

    /// Update active objects in registration order. An object can ask for up to
    /// eleven extra calls at the same time to process urgent work.
    pub fn step(&mut self) -> StepReport {
        self.tick = self.tick.checked_add(1).expect("world clock exhausted");
        let snapshot: Vec<_> = self.objects().collect();
        let grid = self.grid.as_ref().and_then(SpatialGrid::dynamic);
        let mut changes = Vec::new();
        let mut report = StepReport::default();
        for info in snapshot
            .iter()
            .filter(|info| info.activity == Activity::Active)
        {
            let entry = self
                .entries
                .get_mut(&info.id)
                .expect("snapshot entry is registered");
            let mut context = ObjectContext {
                id: info.id,
                tick: self.tick,
                dt_seconds: TICK_SECONDS,
                snapshot: &snapshot,
                grid,
                ids: &mut self.ids,
                changes: &mut changes,
            };
            if self.interactions_enabled {
                for target in snapshot
                    .iter()
                    .filter(|target| target.interesting && target.id != info.id)
                {
                    entry.object.interact(*target, &mut context);
                }
            }
            let mut action = entry.object.step(&mut context);
            context.dt_seconds = 0.0;
            for _ in 0..MAX_RETRIES {
                if action != StepAction::Repeat {
                    break;
                }
                action = entry.object.step(&mut context);
            }
            entry.last_step = Some(self.tick);
            report.updated_objects += 1;
            match action {
                StepAction::Continue => {}
                StepAction::Repeat => report.retry_limit_hits += 1,
                StepAction::Finish => match entry.options.finish {
                    FinishPolicy::Remove => context.remove(info.id),
                    FinishPolicy::Deactivate => context.set_activity(info.id, Activity::Inactive),
                },
            }
        }
        for change in changes {
            match change {
                Change::Insert(id, entry) => self.insert(id, entry),
                Change::SetActivity(id, activity) => {
                    self.set_activity(id, activity);
                }
                Change::SetInteresting(id, interesting) => {
                    self.set_interesting(id, interesting);
                }
                Change::Remove(id) => {
                    self.remove(id);
                }
            }
        }
        report
    }

    fn insert(&mut self, id: ObjectId, mut entry: Entry) {
        let info = entry.info(id, self.grid.as_ref());
        entry.object.on_lifecycle(LifecycleEvent::Inserted, info);
        self.entries.insert(id, entry);
    }

    fn notify_active(&mut self, event: LifecycleEvent) {
        for (&id, entry) in &mut self.entries {
            if entry.options.activity == Activity::Active {
                let info = entry.info(id, self.grid.as_ref());
                entry.object.on_lifecycle(event, info);
            }
        }
    }
}

fn entry(object: Box<dyn WorldObject>, options: ObjectOptions) -> Entry {
    Entry {
        object,
        options,
        last_step: None,
    }
}

fn notify_removal(entry: &mut Entry, id: ObjectId) {
    entry.options.activity = Activity::Inactive;
    entry.options.interesting = false;
    let info = entry.info(id, None);
    entry.object.on_lifecycle(LifecycleEvent::Removed, info);
}
