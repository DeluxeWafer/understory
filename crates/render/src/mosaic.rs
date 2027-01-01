//! The blanket of litter shows a mosaic: a cell for about every square metre, each showing one of many
//! pictures, turned so that its lower side points downhill. Where two cells meet, whatever is
//! higher in the pictures lies on top. The game says which picture is where. A prototype.

use jobs::Pool;

use crate::{
    compress::{Blocks, levels},
    resources::{Images, send_image, texture},
    tree_file::Rest,
};

/// How many metres of ground a picture covers. Must match `MOSAIC_PICTURE` in ground.wgsl.
pub const MOSAIC_PICTURE: f32 = 2.0;
/// How many cells there are along each side of the square around the camera, each 1 m wide. A
/// power of two that fits into the 1024 m after which places repeat. Must match ground.wgsl.
pub const MOSAIC_SIDE: usize = 128;
/// Which picture shows bare soil, for where the blanket is thin. After all those that cells
/// show. Must match ground.wgsl.
pub const SOIL_PICTURE: usize = 15;
/// Fine red debris, for where the blanket says that it has gathered.
pub const DEBRIS_PICTURE: usize = 16;
/// From here on, pictures show loose pieces with gaps between them, which can lie on any cell. Must
/// match ground.wgsl.
pub const LOOSE_PICTURE: usize = 18;
/// How much of each of those the pieces cover. Must match ground.wgsl.
pub const LOOSE_COVERS: [f32; 3] = [0.862, 0.298, 0.121];
/// Moss, for where the blanket says how much of it there is. The last one. Must match ground.wgsl.
pub const MOSS_PICTURE: usize = LOOSE_PICTURE + LOOSE_COVERS.len();
/// How many pictures there are.
pub const MOSAIC_PICTURES: usize = MOSS_PICTURE + 1;
/// The steepest slope that a picture can hold. Must match `STEEPEST` in ground.wgsl.
const STEEPEST: f32 = 2.0;
/// The first bytes of a file, with a version at the end.
const START: &[u8; 8] = b"MOSAIC01";
/// At most about this much is sent to the GPU in one frame, unless one image is larger.
const FRAME_BYTES: usize = 1 << 20;

/// The ground from above.
pub struct MosaicImage {
    /// The square root of linear light for red, green and blue, and then how high it is, where
    /// 128 is the average.
    pub colors: Vec<[u8; 4]>,
    /// How steeply it rises along x and z, where 128 is level.
    slopes: Vec<[u8; 4]>,
}

impl MosaicImage {
    /// `colors` are linear light. `heights` can have any unit, but `slopes` are metres per metre.
    pub fn new(colors: &[[f32; 3]], heights: &[f32], slopes: &[[f32; 2]]) -> Self {
        let count = heights.len() as f64;
        let sum = |of: &dyn Fn(f64) -> f64| {
            (heights.iter())
                .map(|height| of(f64::from(*height)))
                .sum::<f64>()
        };
        let middle = sum(&|height| height) / count;
        let spread = (sum(&|height| (height - middle).powi(2)) / count).sqrt();
        // Nearly all heights are within two of these from the middle.
        let scale = 0.25 / spread.max(1e-6);
        let byte = |part: f32| (part * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        Self {
            colors: (colors.iter().zip(heights))
                .map(|(color, height)| {
                    let [r, g, b] = color.map(|part| byte(part.sqrt()));
                    let high = 0.5 + (f64::from(*height) - middle) * scale;
                    [r, g, b, byte(high as f32)]
                })
                .collect(),
            slopes: slope_bytes(slopes),
        }
    }

    /// Loose pieces with gaps. `ranks` has another number for every piece, and 0 between them: the
    /// more of them are wanted, the lower the ranks that show. Moss has no gaps: there, a rank says
    /// which part of the picture is higher.
    pub fn loose(colors: &[[f32; 3]], ranks: &[u8], slopes: &[[f32; 2]]) -> Self {
        let pieces = || {
            (colors.iter().zip(ranks))
                .filter(|(_, rank)| **rank > 0)
                .map(|(color, _)| color)
        };
        let count = pieces().count().max(1) as f64;
        // Gaps have the average colour of the pieces, because seen from far away they mix.
        let average = [0, 1, 2].map(|part| {
            let sum: f64 = pieces().map(|color| f64::from(color[part])).sum();
            (sum / count) as f32
        });
        Self {
            colors: (colors.iter().zip(ranks))
                .map(|(color, rank)| {
                    let color = if *rank > 0 { *color } else { average };
                    let [r, g, b] = color.map(|part| (part.sqrt() * 255.0 + 0.5).min(255.0) as u8);
                    // At least a tenth, so that even the last piece is clearly not a gap.
                    let high = if *rank > 0 {
                        26 + (u32::from(*rank) * 229 / 255) as u8
                    } else {
                        0
                    };
                    [r, g, b, high]
                })
                .collect(),
            slopes: slope_bytes(slopes),
        }
    }
}

fn slope_bytes(slopes: &[[f32; 2]]) -> Vec<[u8; 4]> {
    (slopes.iter())
        .map(|slope| {
            let [x, z] = slope.map(|part| (part / STEEPEST * 127.0 + 128.5) as u8);
            [x.max(1), z.max(1), 128, 255]
        })
        .collect()
}

/// All pictures of a mosaic, as the GPU wants them.
pub struct MosaicPictures {
    /// Colours with heights, and slopes.
    images: [Images; 2],
}

impl MosaicPictures {
    /// All have `side` pixels along each side: a power of two.
    pub fn new(pictures: &[MosaicImage], side: usize, pool: &Pool) -> Self {
        let make = |blocks: Blocks, lights, choose: fn(&MosaicImage) -> &[[u8; 4]]| {
            let mut layers = vec![Vec::new(); pictures.len()];
            pool.for_each_chunk(&mut layers, 1, |number, layer| {
                let levels = levels(choose(&pictures[number]), side, lights);
                layer[0] = (levels.iter().enumerate())
                    .map(|(level, image)| blocks.compress(image, side >> level))
                    .collect();
            });
            Images {
                size: [side; 2],
                blocks,
                layers,
            }
        };
        Self {
            images: [
                make(Blocks::Bc3, 3, |picture| &picture.colors),
                make(Blocks::Bc1, 0, |picture| &picture.slopes),
            ],
        }
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.images[0].layers.len()
    }

    /// The average colour of every picture, as the square root of linear light.
    pub fn averages(&self) -> Vec<[u8; 3]> {
        let [colors, _] = &self.images;
        (colors.layers.iter())
            .map(|levels| {
                // The smallest has 4 x 4 pixels.
                let pixels = colors.blocks.restore(&levels[levels.len() - 1], [4; 2]);
                [0, 1, 2].map(|part| {
                    let sum: f32 = pixels.iter().map(|p| f32::from(p[part]).powi(2)).sum();
                    ((sum / pixels.len() as f32).sqrt() + 0.5) as u8
                })
            })
            .collect()
    }

    pub fn write(&self) -> Vec<u8> {
        let mut bytes = START.to_vec();
        for number in [self.images[0].size[0], self.count()] {
            bytes.extend((number as u32).to_le_bytes());
        }
        for images in &self.images {
            for level in images.layers.iter().flatten() {
                bytes.extend(level);
            }
        }
        bytes
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut rest = Rest(bytes);
        if rest.take(START.len())? != START {
            return Err("not a mosaic of this version");
        }
        let [side, count] = rest.numbers()?;
        if !(4..=4096).contains(&side) || !side.is_power_of_two() || !(1..=256).contains(&count) {
            return Err("sizes that make no sense");
        }
        let mut image = |blocks: Blocks| -> Result<Images, &'static str> {
            let mut layers = Vec::new();
            for _ in 0..count {
                let sides = (0..side.ilog2() - 1).map(|level| side >> level);
                let levels: Result<Vec<_>, _> = sides
                    .map(|side| Ok(rest.take((side / 4).pow(2) * blocks.bytes())?.to_vec()))
                    .collect();
                layers.push(levels?);
            }
            Ok(Images {
                size: [side; 2],
                blocks,
                layers,
            })
        };
        let images = [image(Blocks::Bc3)?, image(Blocks::Bc1)?];
        if rest.0.is_empty() {
            Ok(Self { images })
        } else {
            Err("the file is too long")
        }
    }
}

/// What the ground around the camera shows.
#[derive(Clone, Copy)]
pub struct Mosaic<'a> {
    /// Always the same ones.
    pub pictures: &'a MosaicPictures,
    /// [`MOSAIC_SIDE`] rows of as many cells. The cell of a place is at its whole metres from the
    /// corner of the world, modulo that. [`cell`] makes them.
    pub cells: &'a [[u16; 4]],
    /// Another number for other cells.
    pub version: u32,
}

/// One cell: the number of its picture, which way is downhill (0 along x, 64 against z), and where
/// its middle is in its square metre. Then which loose pieces lie on it, from 0 for
/// [`LOOSE_PICTURE`], and how many of those in that picture, of 255.
pub fn cell(picture: u8, downhill: u8, middle: [u8; 2], [loose, many]: [u8; 2]) -> [u16; 4] {
    let both = |low: u8, high: u8| u16::from_le_bytes([low, high]);
    [
        picture.into(),
        downhill.into(),
        both(middle[0], middle[1]),
        both(loose, many),
    ]
}

/// A mosaic on the GPU.
pub(crate) struct MosaicTextures {
    pictures: [wgpu::Texture; 2],
    cells: wgpu::Texture,
    /// How many images have been sent.
    sent: usize,
    version: Option<u32>,
}

/// A texture with one level, filled right away if there is something for it.
fn flat(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    side: usize,
    label: &str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn fill(queue: &wgpu::Queue, texture: &wgpu::Texture, pixels: &[[u16; 4]]) {
    let bytes: Vec<u8> = (pixels.as_flattened().iter())
        .flat_map(|part| part.to_le_bytes())
        .collect();
    queue.write_texture(
        texture.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 8),
            rows_per_image: None,
        },
        texture.size(),
    );
}

impl MosaicTextures {
    /// For when there is no mosaic: the shader sees that from the size of the cells.
    pub fn none(device: &wgpu::Device) -> Self {
        let plain = |blocks: Blocks| Images {
            size: [4; 2],
            blocks,
            layers: vec![vec![blocks.compress(&[[128; 4]; 16], 4)]],
        };
        let pictures =
            [Blocks::Bc3, Blocks::Bc1].map(|blocks| texture(device, "no mosaic", &plain(blocks)));
        Self {
            pictures,
            cells: flat(device, wgpu::TextureFormat::Rgba16Uint, 1, "no mosaic"),
            sent: 0,
            version: None,
        }
    }

    pub fn new(device: &wgpu::Device, mosaic: &Mosaic) -> Self {
        let images = &mosaic.pictures.images;
        Self {
            pictures: images
                .each_ref()
                .map(|images| texture(device, "mosaic", images)),
            cells: flat(
                device,
                wgpu::TextureFormat::Rgba16Uint,
                MOSAIC_SIDE,
                "cells of the mosaic",
            ),
            sent: 0,
            version: None,
        }
    }

    /// Sends what is new. Returns true once everything is there.
    pub fn load(&mut self, queue: &wgpu::Queue, mosaic: &Mosaic) -> bool {
        if self.version != Some(mosaic.version) {
            assert_eq!(mosaic.cells.len(), MOSAIC_SIDE * MOSAIC_SIDE);
            fill(queue, &self.cells, mosaic.cells);
            self.version = Some(mosaic.version);
        }
        let images = &mosaic.pictures.images;
        let count = images[0].layers[0].len();
        let layers = mosaic.pictures.count();
        let mut bytes = 0;
        while self.sent < 2 * layers * count && bytes < FRAME_BYTES {
            let [kind, layer, level] = [
                self.sent / (layers * count),
                self.sent / count % layers,
                self.sent % count,
            ];
            send_image(queue, &self.pictures[kind], &images[kind], layer, level);
            bytes += images[kind].layers[layer][level].len();
            self.sent += 1;
        }
        self.sent == 2 * layers * count
    }

    /// In the order of ground.wgsl.
    pub fn textures(&self) -> [&wgpu::Texture; 3] {
        let [colors, slopes] = &self.pictures;
        [colors, slopes, &self.cells]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pictures() -> MosaicPictures {
        let make = |light: f32| {
            let colors = vec![[light, light * 0.5, 0.01]; 256];
            let heights: Vec<f32> = (0..256).map(|at| (at % 16) as f32).collect();
            MosaicImage::new(&colors, &heights, &vec![[0.5, 0.0]; 256])
        };
        MosaicPictures::new(&[make(0.04), make(0.25)], 16, &Pool::new("test", 1))
    }

    #[test]
    fn a_file_has_the_same_pictures_in_it() {
        let before = pictures();
        let bytes = before.write();
        let after = MosaicPictures::read(&bytes).expect("it was just written");
        assert_eq!(after.count(), 2);
        assert!((before.images.iter().zip(&after.images)).all(|(a, b)| a.layers == b.layers));
        assert!(MosaicPictures::read(&bytes[..bytes.len() - 1]).is_err());
        assert!(MosaicPictures::read(&[&bytes[..], &[0]].concat()).is_err());
        assert!(MosaicPictures::read(b"something else").is_err());
    }

    #[test]
    fn averages_are_those_of_the_light() {
        let averages = pictures().averages();
        for (average, light) in averages.iter().zip([0.04f32, 0.25]) {
            for (byte, light) in average.iter().zip([light, light * 0.5, 0.01]) {
                let seen = (f32::from(*byte) / 255.0).powi(2);
                // Blocks have 32 steps of red and blue, and here all pixels are off the same way.
                assert!((seen - light).abs() < 0.02, "{seen} instead of {light}");
            }
        }
    }

    #[test]
    fn gaps_between_loose_pieces_have_their_colour() {
        let colors: Vec<_> = (0..64).map(|at| [(at % 2) as f32 * 0.25; 3]).collect();
        let ranks: Vec<_> = (0..64).map(|at| (at % 2 * (at + 1)) as u8).collect();
        let image = MosaicImage::loose(&colors, &ranks, &[[0.0; 2]; 64]);
        assert!(image.colors.iter().all(|color| color[0] == 128));
        for (color, rank) in image.colors.iter().zip(ranks) {
            assert_eq!(color[3] > 25, rank > 0);
            assert_eq!(color[3] == 0, rank == 0);
        }
        assert_eq!(cell(3, 64, [1, 2], [2, 255]), [3, 64, 0x201, 0xff02]);
    }

    #[test]
    fn the_shader_has_the_same_sizes() {
        let number = |name| crate::tests::constant(include_str!("ground.wgsl"), name);
        assert_eq!(number("SOIL_PICTURE"), SOIL_PICTURE as f32);
        assert_eq!(number("DEBRIS_PICTURE"), DEBRIS_PICTURE as f32);
        assert_eq!(number("LOOSE_PICTURE"), LOOSE_PICTURE as f32);
        assert_eq!(number("MOSAIC_PICTURE"), MOSAIC_PICTURE);
        assert_eq!(number("MOSS_PICTURE"), MOSS_PICTURE as f32);
        let shader = include_str!("ground.wgsl");
        let [leaves, bark, cones] = LOOSE_COVERS;
        let line = format!("const LOOSE_COVERS = vec3f({leaves}, {bark}, {cones});");
        assert!(shader.contains(&line), "{line}");
        let line = format!("const MOSAIC_LAST = {};", MOSAIC_SIDE - 1);
        assert!(shader.contains(&line), "{line}");
        assert_eq!(number("STEEPEST"), STEEPEST);
        assert_eq!(1024 % MOSAIC_SIDE, 0);
    }
}
