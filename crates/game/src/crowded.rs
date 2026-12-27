//! How crowded every tree stands. In a dense stand there are many branches close to the
//! camera, and they hide each other. So trees show less detail there.

use jobs::Pool;
use render::Tree;

/// Trees up to this many metres away count, the more the closer they are.
const REACH: f32 = 12.0;
/// This many trees on 100 m² are as crowded as it gets. In the forest, only one tree in a
/// hundred stands denser. Open old forest has about 1.
const MOST: f32 = 7.0;
/// Up to the first part of that, trees keep all their detail, and from the second on they
/// have the least. In between it changes slowly, then quickly, and then slowly again.
const CHANGE: [f32; 2] = [0.1, 0.6];
/// How many trees a thread takes at once.
const CHUNK: usize = 1 << 14;

/// How much of its detail a tree loses, from 0 to 1.
pub fn share(density: f32) -> f32 {
    let [start, end] = CHANGE;
    let part = ((density / MOST - start) / (end - start)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How many trees there are on 100 m² around each of these, with itself. Always the same
/// for the same trees.
pub fn density(trees: &[Tree], pool: &Pool) -> Vec<f32> {
    let cell = |tree: &Tree| tree.at.map(|at| (at / REACH).floor() as i32);
    let mut order: Vec<([i32; 2], u32)> = (trees.iter().enumerate())
        .map(|(number, tree)| (cell(tree), number as u32))
        .collect();
    order.sort_unstable();
    // Squares along z follow each other, so three of them are one piece of the list.
    let three = |x: i32, z: i32| {
        let start = order.partition_point(|(cell, _)| *cell < [x, z - 1]);
        let end = order.partition_point(|(cell, _)| *cell < [x, z + 2]);
        &order[start..end]
    };
    // What all weights of a level plane add up to: they fall from 1 to 0.
    let area = std::f32::consts::PI * REACH * REACH / 2.0;
    let mut found = vec![0.0; trees.len()];
    pool.for_each_chunk(&mut found, CHUNK, |chunk, found| {
        let mut around = None;
        for (found, (own, number)) in found.iter_mut().zip(&order[chunk * CHUNK..]) {
            let [x, z] = *own;
            let (_, near) = match around {
                Some(all @ (cell, _)) if cell == *own => all,
                _ => *around.insert((*own, [x - 1, x, x + 1].map(|x| three(x, z)))),
            };
            let at = trees[*number as usize].at;
            let weights = near.iter().copied().flatten().map(|(_, other)| {
                let other = trees[*other as usize].at;
                let away = (at[0] - other[0]).powi(2) + (at[1] - other[1]).powi(2);
                (1.0 - away / (REACH * REACH)).max(0.0)
            });
            *found = weights.sum::<f32>() * 100.0 / area;
        }
    });
    let mut all = vec![0.0; trees.len()];
    for (found, (_, number)) in found.iter().zip(&order) {
        all[*number as usize] = *found;
    }
    all
}

#[cfg(test)]
mod tests {
    use render::Foot;

    use super::*;

    /// Trees on a square grid, starting with the middle one.
    fn grid(spacing: f32) -> Vec<Tree> {
        let mut trees = Vec::new();
        for x in -20..=20 {
            for z in -20..=20 {
                let at = [x, z].map(|part| part as f32 * spacing);
                trees.push(Tree {
                    at,
                    ground: 0.0,
                    turn: 0,
                    size: 128,
                    tint: 0,
                    model: 0,
                    pull: [0; 2],
                    foot: Foot::default(),
                });
            }
        }
        let middle = trees.len() / 2;
        trees.swap(0, middle);
        trees
    }

    #[test]
    fn density_is_trees_per_100_square_metres() {
        for spacing in [2.0, 4.0, 5.0f32] {
            let trees = grid(spacing);
            let all = density(&trees, jobs::background());
            let right = 100.0 / (spacing * spacing);
            assert!(
                (all[0] / right - 1.0).abs() < 0.05,
                "{} at {spacing} m",
                all[0]
            );
            // The last one is at a corner, with nothing on two sides.
            assert!(all[trees.len() - 1] < all[0] * 0.6);
            assert_eq!(all, density(&trees, jobs::background()));
        }
    }

    #[test]
    fn detail_only_goes_where_trees_are_crowded() {
        // Least at full density, close to it at half, and all of it where forest is open.
        assert_eq!(share(MOST), 1.0);
        assert!(share(MOST / 2.0) > 0.85);
        assert!(share(MOST / 4.0) < 0.3);
        assert_eq!(share(MOST / 10.0), 0.0);
        let all: Vec<f32> = (0..100).map(|part| share(part as f32 / 10.0)).collect();
        assert!(all.is_sorted());
    }
}
