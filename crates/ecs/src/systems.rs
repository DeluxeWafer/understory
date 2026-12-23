//! The code that runs on the world, in a fixed order.

use bevy_ecs::{
    schedule::{IntoScheduleConfigs, LogLevel, Schedule, ScheduleBuildSettings},
    system::ScheduleSystem,
    world::World,
};

/// A list of systems. A system is a function that works on every entity with
/// certain components.
///
/// They run one after the other. If the order of two systems could change the
/// result, it has to be given with `.chain()`, `.before()` or `.after()`:
/// without it, [`Systems::run`] panics the first time. Otherwise the same world
/// could turn out differently after a harmless change to the code.
pub struct Systems(Schedule);

impl Default for Systems {
    fn default() -> Self {
        let mut schedule = Schedule::default();
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
        Self(schedule)
    }
}

impl Systems {
    pub fn add<M>(&mut self, systems: impl IntoScheduleConfigs<ScheduleSystem, M>) {
        self.0.add_systems(systems);
    }

    /// Runs every system once.
    pub fn run(&mut self, world: &mut World) {
        self.0.run(world);
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::prelude::*;

    use super::*;
    use crate::WorldPosition;

    #[derive(Component)]
    struct Speed([f32; 3]);

    #[derive(Component)]
    struct Counter(i32);

    fn go(mut moving: Query<(&mut WorldPosition, &Speed)>) {
        for (mut position, speed) in &mut moving {
            *position = position.translated(speed.0);
        }
    }

    fn add_one(mut counters: Query<&mut Counter>) {
        counters.iter_mut().for_each(|mut counter| counter.0 += 1);
    }

    fn double(mut counters: Query<&mut Counter>) {
        counters.iter_mut().for_each(|mut counter| counter.0 *= 2);
    }

    #[test]
    fn systems_change_only_entities_with_their_components() {
        let mut world = World::new();
        let start = WorldPosition::from_metres(255, 0.0, 10);
        let moving = world.spawn((start, Speed([2.0, 0.0, 0.0]))).id();
        let still = world.spawn(start).id();
        let mut systems = Systems::default();
        systems.add(go);
        systems.run(&mut world);
        // Into the next tile.
        let moved = world.get::<WorldPosition>(moving).unwrap();
        assert_eq!((moved.tile(), moved.local()[0]), ([1, 0], 1.0));
        assert_eq!(*world.get::<WorldPosition>(still).unwrap(), start);
    }

    #[test]
    fn systems_run_in_the_given_order() {
        let mut world = World::new();
        let entity = world.spawn(Counter(1)).id();
        let mut systems = Systems::default();
        systems.add((add_one, double).chain());
        systems.run(&mut world);
        assert_eq!(world.get::<Counter>(entity).unwrap().0, 4);
    }

    #[test]
    #[should_panic]
    fn an_order_that_matters_must_be_given() {
        let mut systems = Systems::default();
        systems.add((add_one, double));
        systems.run(&mut World::new());
    }
}
