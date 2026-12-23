//! Benchmarks, determinism checks and settings parity test. So far, it measures
//! entity storage and the job system:
//!
//!     cargo run --release -p harness

use std::time::Instant;

use bevy_ecs::prelude::*;
use ecs::WorldPosition;
use jobs::Pool;
use sim::{HeightMap, Hills, Simulation};

const ENTITIES: i32 = 100_000;
/// Ten seconds of game time.
const TICKS: usize = 600;

const HILLS: Hills = Hills {
    widest_log2: 12,
    strength: 500,
    roughness: 50,
    octaves: 8,
};

#[derive(Component)]
struct Speed([f32; 3]);

fn go(mut moving: Query<(&mut WorldPosition, &Speed)>) {
    for (mut position, speed) in &mut moving {
        *position = position.translated(speed.0);
    }
}

/// Milliseconds per tick with this many moving entities: the average, and what
/// 99 of every 100 ticks stay under.
fn entities(count: i32) -> [f32; 2] {
    let mut simulation = Simulation::default();
    simulation.add_systems(go);
    for i in 0..count {
        let position = WorldPosition::from_metres(i % 300 * 50, 0.0, i / 300 * 40);
        let speed = Speed([0.05, 0.0, (i % 10) as f32 * 0.01]);
        simulation.world.spawn((position, speed));
    }
    let mut times: Vec<f32> = (0..TICKS)
        .map(|_| {
            let start = Instant::now();
            simulation.tick();
            start.elapsed().as_secs_f32() * 1000.0
        })
        .collect();
    times.sort_by(f32::total_cmp);
    let average = times.iter().sum::<f32>() / TICKS as f32;
    [average, times[TICKS * 99 / 100]]
}

/// Seconds to make a world of noise on this many threads: the fastest of three.
fn noise(threads: usize) -> f32 {
    let pool = Pool::new("measure", threads);
    let time = || {
        let start = Instant::now();
        std::hint::black_box(HeightMap::generate(1, &HILLS, 59, &pool));
        start.elapsed().as_secs_f32()
    };
    (0..3).map(|_| time()).fold(f32::INFINITY, f32::min)
}

fn main() {
    println!("Entities moved every tick, on one core:");
    for count in [1000, 10_000, ENTITIES] {
        let [average, most] = entities(count);
        println!("{count:7}: {average:.3} ms on average, 99th % {most:.3} ms");
    }
    println!("Job system, making 14 million heights:");
    let one = noise(1);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    for threads in [1, 2, 4, 8, 16].into_iter().filter(|n| *n <= cores) {
        let seconds = noise(threads);
        let faster = one / seconds;
        println!("{threads:7} threads: {seconds:.2} s, {faster:.1} times as fast");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_every_tick() {
        let [average, most] = entities(10);
        assert!(average > 0.0 && most > 0.0);
    }
}
