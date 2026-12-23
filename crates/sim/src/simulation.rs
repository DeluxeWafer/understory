//! The fixed-step loop: the simulated world moves in ticks of 1/60 s, however
//! many frames are drawn. That way the same input gives the same result on slow
//! and fast machines.

use bevy_ecs::{prelude::*, schedule::IntoScheduleConfigs, system::ScheduleSystem};
use ecs::Systems;

pub const TICKS_PER_SECOND: u32 = 60;

/// The most ticks in one frame. If the machine can't keep up, the game slows
/// down. Trying to catch up would make every frame slower still.
const MOST_TICKS: u32 = 5;

/// How many real minutes a day in the game takes.
pub const DAY_MINUTES: u32 = 45;
const DAY_TICKS: u64 = (DAY_MINUTES * 60 * TICKS_PER_SECOND) as u64;

/// The time in the game.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// Since midnight at the start of day 1.
    ticks: u64,
}

impl Clock {
    /// Eight in the morning on day 1.
    const START: Self = Self {
        ticks: DAY_TICKS * 8 / 24,
    };

    /// The day, from 1, with the hour and minute.
    pub fn time(&self) -> (u64, u64, u64) {
        let minutes = self.ticks % DAY_TICKS * (24 * 60) / DAY_TICKS;
        (self.ticks / DAY_TICKS + 1, minutes / 60, minutes % 60)
    }
}

/// Runs once per tick.
pub fn move_clock(mut clock: ResMut<Clock>) {
    clock.ticks += 1;
}

/// Everything that is simulated, and the systems that move it along.
pub struct Simulation {
    pub world: World,
    systems: Systems,
    /// Real seconds that have passed but haven't been simulated.
    waiting: f64,
}

impl Default for Simulation {
    fn default() -> Self {
        let mut world = World::new();
        world.insert_resource(Clock::START);
        let mut systems = Systems::default();
        systems.add(move_clock);
        Self {
            world,
            systems,
            waiting: 0.0,
        }
    }
}

impl Simulation {
    /// Adds systems that run once per tick. Those that use the [`Clock`] must
    /// say whether they run before or after [`move_clock`].
    pub fn add_systems<M>(&mut self, systems: impl IntoScheduleConfigs<ScheduleSystem, M>) {
        self.systems.add(systems);
    }

    /// Simulates the ticks that fit into `seconds`, the real time since the last
    /// call. What is left over counts next time. Returns the number of ticks.
    pub fn advance(&mut self, seconds: f32) -> u32 {
        const TICK: f64 = 1.0 / TICKS_PER_SECOND as f64;
        self.waiting += f64::from(seconds);
        let due = (self.waiting / TICK) as u32;
        let ticks = due.min(MOST_TICKS);
        for _ in 0..ticks {
            self.tick();
        }
        self.waiting -= f64::from(due) * TICK;
        ticks
    }

    /// Simulates one tick, without looking at the time.
    pub fn tick(&mut self) {
        self.systems.run(&mut self.world);
    }

    pub fn clock(&self) -> Clock {
        *self.world.resource::<Clock>()
    }
}

#[cfg(test)]
mod tests {
    use ecs::WorldPosition;

    use super::*;

    #[derive(Component)]
    struct Speed([f32; 3]);

    fn wander(mut moving: Query<(&mut WorldPosition, &mut Speed)>) {
        for (mut position, mut speed) in &mut moving {
            *position = position.translated(speed.0);
            let [x, y, z] = speed.0;
            speed.0 = [x * 0.999 - z * 0.01, y, z * 0.999 + x * 0.01];
        }
    }

    /// Runs 10 seconds at a steady frame rate. Returns where everything is.
    fn after_10_seconds(frames_per_second: u32) -> Vec<WorldPosition> {
        let mut simulation = Simulation::default();
        simulation.add_systems(wander);
        for i in 0..100 {
            let start = WorldPosition::from_metres(i * 150, 0.0, 7000);
            let speed = Speed([0.1, 0.0, i as f32 * 0.01]);
            simulation.world.spawn((start, speed));
        }
        // A little more, so that rounding can't leave out the last tick.
        let mut ticks = simulation.advance(0.001);
        for _ in 0..10 * frames_per_second {
            ticks += simulation.advance(1.0 / frames_per_second as f32);
        }
        assert_eq!(ticks, 600);
        let mut positions = simulation.world.query::<&WorldPosition>();
        positions.iter(&simulation.world).copied().collect()
    }

    #[test]
    fn the_frame_rate_does_not_change_the_result() {
        let at_60 = after_10_seconds(60);
        assert_eq!(at_60.len(), 100);
        for frames_per_second in [24, 30, 144, 1000] {
            assert_eq!(after_10_seconds(frames_per_second), at_60);
        }
    }

    #[test]
    fn a_long_pause_is_not_caught_up() {
        let mut simulation = Simulation::default();
        assert_eq!(simulation.advance(60.0), MOST_TICKS);
        assert_eq!(simulation.advance(0.001), 0);
    }

    #[test]
    fn a_day_takes_45_real_minutes() {
        assert_eq!(Clock::START.time(), (1, 8, 0));
        let later = |minutes: u64| Clock {
            ticks: Clock::START.ticks + minutes * 60 * 60,
        };
        assert_eq!(later(15).time(), (1, 16, 0));
        assert_eq!(later(30).time(), (2, 0, 0));
        assert_eq!(later(45).time(), (2, 8, 0));
    }
}
