//! Pictures as rows of pixels: averages, holes, and smaller versions for further away.

pub type Image = Vec<[u8; 4]>;

/// A colour and a normal.
pub type Seen = [[f32; 3]; 2];

/// The average, and the sum of the weights.
pub(crate) fn average(parts: impl Iterator<Item = (Seen, f32)>) -> (Seen, f32) {
    let mut sum = [[0.0; 3]; 2];
    let mut weights = 0.0;
    for (seen, weight) in parts {
        for (sum, part) in sum.as_flattened_mut().iter_mut().zip(seen.as_flattened()) {
            *sum += part * weight;
        }
        weights += weight;
    }
    if weights > 0.0 {
        sum = sum.map(|part| part.map(|part| part / weights));
    }
    (sum, weights)
}

/// Gives pixels where nothing is the average of what is around them. They are
/// cut out, but smaller versions and smooth edges mix them in. Any other
/// colour there makes trees change colour with distance.
pub fn fill_holes(image: &[(Seen, f32)], width: usize) -> Vec<Seen> {
    if width == 1 {
        return image.iter().map(|(seen, _)| *seen).collect();
    }
    if !width.is_multiple_of(2) {
        // It can't be halved any further.
        let (all, _) = average(image.iter().copied());
        let own = |(seen, cover): &(Seen, f32)| if *cover > 0.0 { *seen } else { all };
        return image.iter().map(own).collect();
    }
    let half = width / 2;
    let smaller: Vec<_> = (0..image.len() / 4)
        .map(|index| {
            let corner = index / half * 2 * width + index % half * 2;
            let four = [corner, corner + 1, corner + width, corner + width + 1];
            average(four.iter().map(|at| image[*at]))
        })
        .collect();
    let smaller = fill_holes(&smaller, half);
    (image.iter().enumerate())
        .map(|(index, (seen, cover))| {
            if *cover > 0.0 {
                *seen
            } else {
                smaller[index / width / 2 * half + index % width / 2]
            }
        })
        .collect()
}

/// Smaller and smaller averages of an image, starting with the image itself.
///
/// If `keep_cover`, the last byte says what is cut out: below 128 is a hole.
/// Averages of thin needles are all below that, and trees would get bald far
/// away. So it is raised until as much is covered as in the image itself.
pub(crate) fn mip_levels(
    image: &[[u8; 4]],
    width: usize,
    levels: u32,
    keep_cover: bool,
) -> Vec<Vec<[u8; 4]>> {
    let covered = |image: &[[u8; 4]], scale: f32| {
        let inside = image
            .iter()
            .filter(|pixel| f32::from(pixel[3]) * scale >= 127.5);
        inside.count() as f32 / image.len() as f32
    };
    let wanted = covered(image, 1.0);
    // The averages themselves, so that raising one level doesn't raise the next.
    let mut plain = image.to_vec();
    let mut result = vec![plain.clone()];
    for level in 1..levels {
        let wide = width >> (level - 1);
        let half = wide / 2;
        let rows = plain.len() / wide / 2;
        plain = (0..half * rows)
            .map(|index| {
                let corner = index / half * 2 * wide + index % half * 2;
                let four = [corner, corner + 1, corner + wide, corner + wide + 1];
                std::array::from_fn(|part| {
                    let sum: u32 = four.iter().map(|at| u32::from(plain[*at][part])).sum();
                    ((sum + 2) / 4) as u8
                })
            })
            .collect();
        let mut raised = plain.clone();
        if keep_cover {
            // Halving the range 10 times is precise to 1/1000 of it.
            let (mut low, mut high) = (1.0, 16.0);
            for _ in 0..10 {
                let middle = (low + high) / 2.0;
                if covered(&plain, middle) < wanted {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            for pixel in &mut raised {
                pixel[3] = (f32::from(pixel[3]) * low).min(255.0) as u8;
            }
        }
        result.push(raised);
    }
    result
}

/// What the pictures of shared branches are for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cards {
    /// One twig.
    Small,
    /// Several of them, or a whole branch.
    Large,
}

/// From which to which smaller version of a picture noise takes over from the solid
/// parts, for small and large cards. In the order of [`Cards`]. Must
/// match branches.wgsl.
const CARD_NOISE: [[f32; 2]; 2] = [[2.5, 5.0], [0.3, 2.5]];

/// The same for the cards of shared branches. Every version says how much of a pixel is
/// covered, so that far away as many pixels can be drawn as needles cover: see
/// `least_solid` in branches.wgsl.
///
/// Close up, the most solid pixels should be drawn, as many as in the image itself. So
/// all are moved up or down until those are above a half. The more noise there is
/// instead, the less that is.
pub(crate) fn card_levels(
    image: &[[u8; 4]],
    width: usize,
    levels: u32,
    cards: Cards,
) -> Vec<Vec<[u8; 4]>> {
    let [from, to] = CARD_NOISE[cards as usize];
    // Colours times how solid they are, or holes would mix into them.
    let mut plain: Vec<[f32; 4]> = (image.iter())
        .map(|pixel| {
            let [red, green, blue, solid] = pixel.map(|part| f32::from(part) / 255.0);
            [red * solid, green * solid, blue * solid, solid]
        })
        .collect();
    let sum = |part: usize| plain.iter().map(|pixel| pixel[part]).sum::<f32>();
    let all = [0, 1, 2, 3].map(sum);
    let mean = [0, 1, 2].map(|part| all[part] / all[3].max(1e-3));
    let wanted = if cards == Cards::Large {
        // Their pictures are small, so needles are thinner than a pixel there.
        all[3] / image.len() as f32
    } else {
        let solid = image.iter().filter(|pixel| pixel[3] >= 128);
        solid.count() as f32 / image.len() as f32
    };
    let mut result = Vec::new();
    for level in 0..levels {
        if level > 0 {
            let wide = width >> (level - 1);
            let half = wide / 2;
            plain = (0..plain.len() / 4)
                .map(|index| {
                    let corner = index / half * 2 * wide + index % half * 2;
                    let four = [corner, corner + 1, corner + wide, corner + wide + 1];
                    std::array::from_fn(|part| {
                        four.iter().map(|at| plain[*at][part]).sum::<f32>() / 4.0
                    })
                })
                .collect();
        }
        let mut solid: Vec<f32> = plain.iter().map(|pixel| pixel[3]).collect();
        solid.sort_by(|a, b| b.total_cmp(a));
        let last = ((wanted * solid.len() as f32).round() as usize).clamp(1, solid.len()) - 1;
        let cut = solid[last].clamp(0.04, 0.9);
        let noise = ((level as f32 - from) / (to - from)).clamp(0.0, 1.0);
        let noise = noise * noise * (3.0 - 2.0 * noise);
        let down = (1.0 - noise) * (cut - 0.5);
        let pixels = plain.iter().map(|[red, green, blue, solid]| {
            let color = if *solid > 1e-3 {
                [red, green, blue].map(|part| part / solid)
            } else {
                mean
            };
            let [red, green, blue] = color.map(|part| (part * 255.0).round() as u8);
            // What is empty stays empty.
            let solid = if *solid > 0.0 { solid - down } else { 0.0 };
            let solid = solid.clamp(0.0, 1.0);
            [red, green, blue, (solid * 255.0).round() as u8]
        });
        result.push(pixels.collect());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_versions_of_cards_cover_as_much() {
        // Needles a pixel wide, with three times as much room between them.
        const SIDE: usize = 128;
        let needles: Vec<_> = (0..SIDE * SIDE)
            .map(|at| {
                [
                    90,
                    120,
                    60,
                    if (at % SIDE).is_multiple_of(4) {
                        255
                    } else {
                        0
                    },
                ]
            })
            .collect();
        for cards in [Cards::Small, Cards::Large] {
            let levels = card_levels(&needles, SIDE, 8, cards);
            assert_eq!(levels.len(), 8);
            let solid = levels[0].iter().filter(|pixel| pixel[3] >= 128);
            assert_eq!(solid.count(), SIDE * SIDE / 4);
            for (level, image) in levels.iter().enumerate() {
                assert_eq!(image.len(), (SIDE >> level).pow(2));
                // Holes don't change the colour.
                assert!(image.iter().all(|pixel| pixel[1] == 120));
                // Where noise chooses the pixels, as many as needles cover.
                if level as f32 >= CARD_NOISE[cards as usize][1] {
                    assert!(image.iter().all(|pixel| pixel[3] == 64), "{level}");
                }
            }
        }
    }

    #[test]
    fn smaller_versions_stay_as_covered() {
        // One pixel in five, without a pattern.
        let image: Vec<[u8; 4]> = (0..64 * 64u32)
            .map(|i| {
                let covered = i.wrapping_mul(2_654_435_761).rotate_left(13) % 5 == 0;
                [255, 0, 0, if covered { 255 } else { 0 }]
            })
            .collect();
        let levels = mip_levels(&image, 64, 4, true);
        assert_eq!(levels[3].len(), 8 * 8);
        for level in &levels {
            let covered = level.iter().filter(|pixel| pixel[3] >= 128).count();
            let share = covered as f32 / level.len() as f32;
            assert!((0.1..0.4).contains(&share), "{share}");
            assert!(level.iter().all(|pixel| pixel[0] == 255));
        }
    }

    #[test]
    fn noise_begins_and_ends_as_in_the_shader() {
        let branches = include_str!("branches.wgsl");
        for (cards, name) in [(Cards::Small, "SMALL_NOISE"), (Cards::Large, "LARGE_NOISE")] {
            let [from, to] = CARD_NOISE[cards as usize];
            let line = format!("const {name} = vec2f({from:?}, {to:?});");
            assert!(branches.contains(&line), "{line}");
        }
    }
}
