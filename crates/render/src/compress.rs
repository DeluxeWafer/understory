//! Makes images smaller in a way that GPUs can read directly: every 4 x 4
//! pixels become 8 bytes, or 16 with transparency, instead of 64. Known as BC1
//! and BC3.
//!
//! Such a block stores two colours, and for each pixel one of four steps
//! between them. That fits most small pieces of an image well.

/// Smaller and smaller averages, starting with the image itself. Those of `lights` are of
/// light and not of its square roots, or the ground would get darker with the distance.
pub(crate) fn levels(image: &[[u8; 4]], side: usize, lights: usize) -> Vec<Vec<[u8; 4]>> {
    let mut result = vec![image.to_vec()];
    // The smallest is one block.
    for level in 1..side.ilog2() - 1 {
        let finer = &result[level as usize - 1];
        let wide = side >> (level - 1);
        let half = wide / 2;
        let average = |index: usize| {
            let corner = index / half * 2 * wide + index % half * 2;
            let four = [corner, corner + 1, corner + wide, corner + wide + 1];
            std::array::from_fn(|part| {
                let parts = four.map(|at| u32::from(finer[at][part]));
                if part < lights {
                    let sum: u32 = parts.iter().map(|part| part * part).sum();
                    ((sum as f32 / 4.0).sqrt() + 0.5) as u8
                } else {
                    ((parts.iter().sum::<u32>() + 2) / 4) as u8
                }
            })
        };
        result.push((0..half * half).map(average).collect());
    }
    result
}

/// How the pixels of an image are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blocks {
    /// Only colours.
    Bc1,
    /// Colours, and how transparent they are.
    Bc3,
}

impl Blocks {
    pub fn bytes(self) -> usize {
        match self {
            Self::Bc1 => 8,
            Self::Bc3 => 16,
        }
    }

    pub fn format(self) -> wgpu::TextureFormat {
        match self {
            Self::Bc1 => wgpu::TextureFormat::Bc1RgbaUnorm,
            Self::Bc3 => wgpu::TextureFormat::Bc3RgbaUnorm,
        }
    }

    pub fn compress(self, image: &[[u8; 4]], width: usize) -> Vec<u8> {
        let height = image.len() / width;
        let mut result = Vec::with_capacity(image.len().div_ceil(16) * self.bytes());
        for y in (0..height).step_by(4) {
            for x in (0..width).step_by(4) {
                // Images smaller than a block repeat their last pixels.
                let block = std::array::from_fn(|index| {
                    let [x, y] = [x + index % 4, y + index / 4];
                    image[y.min(height - 1) * width + x.min(width - 1)]
                });
                if self == Self::Bc3 {
                    result.extend(alpha_block(&block.map(|pixel| pixel[3])));
                }
                result.extend(color_block(&block));
            }
        }
        result
    }

    /// For GPUs that can't read blocks, such as those in most phones.
    pub fn restore(self, blocks: &[u8], [width, height]: [usize; 2]) -> Vec<[u8; 4]> {
        let mut image = vec![[255; 4]; width * height];
        for (number, block) in blocks.chunks_exact(self.bytes()).enumerate() {
            let across = width.div_ceil(4);
            let corner = [number % across * 4, number / across * 4];
            let (alpha, color) = block.split_at(self.bytes() - 8);
            let color: &[u8; 8] = color.try_into().expect("8 bytes are left");
            let ends = [0, 2].map(|at| u16::from_le_bytes([color[at], color[at + 1]]));
            let palette = palette(ends);
            let palette = palette.map(|color| color.map(|part| part.round() as u8));
            let steps = u32::from_le_bytes([color[4], color[5], color[6], color[7]]);
            let alpha = <&[u8; 8]>::try_from(alpha).ok();
            let alpha = alpha.map(|bytes| {
                (
                    alphas([bytes[0], bytes[1]]),
                    u64::from_le_bytes(*bytes) >> 16,
                )
            });
            for index in 0..16 {
                let [x, y] = [corner[0] + index % 4, corner[1] + index / 4];
                if x >= width || y >= height {
                    continue;
                }
                let pixel = &mut image[y * width + x];
                let color = palette[(steps >> (index * 2) & 3) as usize];
                pixel[..3].copy_from_slice(&color);
                if let Some((alphas, bits)) = alpha {
                    pixel[3] = alphas[(bits >> (index * 3) & 7) as usize];
                }
            }
        }
        image
    }
}

/// The eight steps between the largest and the smallest.
fn alphas([high, low]: [u8; 2]) -> [u8; 8] {
    std::array::from_fn(|step| match step {
        0 => high,
        1 => low,
        step => {
            let low_part = step as u32 - 1;
            ((u32::from(high) * (7 - low_part) + u32::from(low) * low_part + 3) / 7) as u8
        }
    })
}

fn alpha_block(values: &[u8; 16]) -> [u8; 8] {
    let high = values.iter().copied().max().unwrap_or(0);
    let low = values.iter().copied().min().unwrap_or(0);
    let mut bits = 0u64;
    // If they are all the same, the first step is right.
    if high > low {
        let alphas = alphas([high, low]);
        for (index, value) in values.iter().enumerate() {
            let away = |step: &usize| alphas[*step].abs_diff(*value);
            let step = (0..8).min_by_key(away).unwrap_or(0);
            bits |= (step as u64) << (index * 3);
        }
    }
    (bits << 16 | u64::from(low) << 8 | u64::from(high)).to_le_bytes()
}

/// 5, 6 and 5 bits for red, green and blue.
fn pack(color: [f32; 3]) -> u16 {
    let part = |value: f32, most: f32| (value / 255.0 * most).round().clamp(0.0, most) as u16;
    part(color[0], 31.0) << 11 | part(color[1], 63.0) << 5 | part(color[2], 31.0)
}

fn unpack(color: u16) -> [f32; 3] {
    let part = |shift: u16, most: u16| f32::from(color >> shift & most) / f32::from(most) * 255.0;
    [part(11, 31), part(5, 63), part(0, 31)]
}

/// The two ends, then a third and two thirds of the way from the first to the
/// second.
fn palette(ends: [u16; 2]) -> [[f32; 3]; 4] {
    let [a, b] = ends.map(unpack);
    let mix = |share: f32| [0, 1, 2].map(|part| a[part] + (b[part] - a[part]) * share);
    [a, b, mix(1.0 / 3.0), mix(2.0 / 3.0)]
}

/// The nearest step for each pixel, and how far off they are in total.
fn steps(pixels: &[[f32; 3]; 16], ends: [u16; 2]) -> ([u8; 16], f32) {
    let palette = palette(ends);
    let mut total = 0.0;
    let steps = pixels.map(|pixel| {
        let (mut best, mut least) = (0, f32::MAX);
        for (step, color) in palette.iter().enumerate() {
            let away = [0, 1, 2].map(|part| pixel[part] - color[part]);
            let away = dot(away, away);
            if away < least {
                (best, least) = (step as u8, away);
            }
        }
        total += least;
        best
    });
    (steps, total)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn color_block(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let pixels = block.map(|[r, g, b, _]| [r, g, b].map(f32::from));
    let ends = longest_line(&pixels).map(pack);
    let (mut best, mut least) = (ends, f32::MAX);
    let mut chosen = [0; 16];
    let mut next = Some(ends);
    // Then move the ends to where they fit those steps best, once.
    for _ in 0..2 {
        let Some(ends) = next else { break };
        let (steps, total) = steps(&pixels, ends);
        if total < least {
            (best, chosen, least) = (ends, steps, total);
        }
        next = fitted_ends(&pixels, &steps).map(|ends| ends.map(pack));
    }
    // With the smaller number first, steps would mean something else in BC1.
    if best[0] < best[1] {
        best.swap(0, 1);
        // 0 and 1 change places, and so do 2 and 3.
        chosen = chosen.map(|step| step ^ 1);
    } else if best[0] == best[1] {
        chosen = [0; 16];
    }
    let mut bits = 0u32;
    for (index, step) in chosen.iter().enumerate() {
        bits |= u32::from(*step) << (index * 2);
    }
    let [a, b] = best.map(u16::to_le_bytes);
    let [c, d, e, f] = bits.to_le_bytes();
    [a[0], a[1], b[0], b[1], c, d, e, f]
}

/// The ends of a line through the colours, in the direction in which they
/// differ the most.
fn longest_line(pixels: &[[f32; 3]; 16]) -> [[f32; 3]; 2] {
    let mean = [0, 1, 2].map(|part| pixels.iter().map(|pixel| pixel[part]).sum::<f32>() / 16.0);
    let away = pixels.map(|pixel| [0, 1, 2].map(|part| pixel[part] - mean[part]));
    // Every round turns it more towards that direction.
    let mut along = [1.0, 1.1, 0.9];
    for _ in 0..4 {
        let mut sum = [0.0; 3];
        for away in &away {
            let far = dot(*away, along);
            sum = [0, 1, 2].map(|part| sum[part] + away[part] * far);
        }
        let length = dot(sum, sum).sqrt();
        if length < 1e-3 {
            return [mean; 2];
        }
        along = sum.map(|part| part / length);
    }
    let far = away.map(|away| dot(away, along));
    let high = far.iter().copied().fold(f32::MIN, f32::max);
    let low = far.iter().copied().fold(f32::MAX, f32::min);
    [high, low].map(|far| [0, 1, 2].map(|part| mean[part] + along[part] * far))
}

/// The two ends with the smallest squared error for these steps, if there is
/// more than one step.
fn fitted_ends(pixels: &[[f32; 3]; 16], steps: &[u8; 16]) -> Option<[[f32; 3]; 2]> {
    // How much of the first end is in each step.
    let shares = [1.0, 0.0, 2.0 / 3.0, 1.0 / 3.0];
    let (mut aa, mut ab, mut bb) = (0.0f32, 0.0, 0.0);
    let (mut ap, mut bp) = ([0.0f32; 3], [0.0f32; 3]);
    for (pixel, step) in pixels.iter().zip(steps) {
        let a: f32 = shares[usize::from(*step)];
        let b = 1.0 - a;
        aa += a * a;
        ab += a * b;
        bb += b * b;
        ap = [0, 1, 2].map(|part| ap[part] + pixel[part] * a);
        bp = [0, 1, 2].map(|part| bp[part] + pixel[part] * b);
    }
    let size = aa * bb - ab * ab;
    if size < 1e-3 {
        return None;
    }
    let end = |x: [f32; 3], y: [f32; 3], own: f32| {
        [0, 1, 2].map(|part| ((x[part] * own - y[part] * ab) / size).clamp(0.0, 255.0))
    };
    Some([end(ap, bp, bb), end(bp, ap, aa)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The average distance between two images.
    fn error(a: &[[u8; 4]], b: &[[u8; 4]], parts: std::ops::Range<usize>) -> f32 {
        let pixels = a.iter().zip(b).flat_map(|(a, b)| {
            parts
                .clone()
                .map(|part| f32::from(a[part].abs_diff(b[part])))
        });
        pixels.sum::<f32>() / (a.len() * parts.len()) as f32
    }

    #[test]
    fn gradients_come_back_almost_the_same() {
        let image: Vec<_> = (0..64 * 32)
            .map(|index| {
                let (x, y) = (index % 64, index / 64);
                [x * 3, 60 + x * 2, 200 - x * 2, y * 8].map(|part| part as u8)
            })
            .collect();
        for blocks in [Blocks::Bc1, Blocks::Bc3] {
            let small = blocks.compress(&image, 64);
            assert_eq!(small.len(), 64 * 32 / 16 * blocks.bytes());
            let back = blocks.restore(&small, [64, 32]);
            let off = error(&image, &back, 0..3);
            assert!(off < 2.5, "{blocks:?} {off}");
            if blocks == Blocks::Bc3 {
                let off = error(&image, &back, 3..4);
                assert!(off < 1.5, "{off}");
            } else {
                assert!(back.iter().all(|pixel| pixel[3] == 255));
            }
        }
    }

    #[test]
    fn one_color_and_two_colors_survive() {
        // These can be written exactly with 5, 6 and 5 bits.
        let (white, black) = ([255; 4], [0, 0, 0, 0]);
        for image in [vec![white; 16], vec![black; 16], {
            (0..16).map(|at| [white, black][at % 2]).collect()
        }] {
            let back = Blocks::Bc3.restore(&Blocks::Bc3.compress(&image, 4), [4, 4]);
            assert_eq!(back, image);
        }
    }

    #[test]
    fn the_first_color_is_the_larger_number() {
        // Otherwise BC1 has three colours and a hole.
        for seed in 0..500u32 {
            let block = std::array::from_fn(|index| {
                let mixed = (seed * 16 + index as u32).wrapping_mul(2_654_435_761);
                (mixed ^ mixed >> 15).to_le_bytes()
            });
            let [a, b, c, d, steps @ ..] = color_block(&block);
            let [first, second] = [[a, b], [c, d]].map(u16::from_le_bytes);
            assert!(first > second || first == second && steps == [0; 4]);
        }
    }

    #[test]
    fn images_smaller_than_a_block_fill_one() {
        let image = [[8, 16, 24, 255], [248, 252, 248, 255]];
        let small = Blocks::Bc3.compress(&image, 2);
        assert_eq!(small.len(), 16);
        let back = Blocks::Bc3.restore(&small, [2, 1]);
        assert_eq!(back.len(), 2);
        assert!(error(&image, &back, 0..4) < 4.0);
    }
}
