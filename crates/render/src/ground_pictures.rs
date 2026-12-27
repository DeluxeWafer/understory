//! Pictures of the ground for close up: see ground.wgsl. The game makes them.

use jobs::Pool;

use crate::{
    compress::Blocks,
    forest_data::Images,
    trees::{send_image, texture},
};

/// How many metres of ground a picture covers. The pattern of the ground repeats after 1024 m,
/// so this has to fit into that a whole number of times. Must match `PICTURE` in ground.wgsl.
pub const GROUND_PICTURE: f32 = 1.6;

/// The brightest that a pixel can be, compared to the average of its picture. Must match
/// `BRIGHTEST` in ground.wgsl.
const BRIGHTEST: f32 = 4.0;
/// The steepest slope that a picture can hold. Must match `STEEPEST` in ground.wgsl.
const STEEPEST: f32 = 2.0;

/// The ground from above.
#[derive(Debug, PartialEq)]
pub struct GroundImage {
    /// The square root of how bright it is compared to the average, for red, green and blue.
    /// Then how high it is, where 128 is the average.
    colors: Vec<[u8; 4]>,
    /// How steeply it rises along x and z, where 128 is level.
    slopes: Vec<[u8; 4]>,
}

fn byte(part: f32) -> u8 {
    (part * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

impl GroundImage {
    /// `colors` are linear light. Only how they differ from their average matters, because
    /// the shader has its own averages, for the ground further away. `heights` can have any
    /// unit, but `slopes` are metres per metre.
    pub fn new(colors: &[[f32; 3]], heights: &[f32], slopes: &[[f32; 2]]) -> Self {
        let count = colors.len() as f64;
        let average =
            |number: &dyn Fn(usize) -> f64| (0..colors.len()).map(number).sum::<f64>() / count;
        let mean = [0, 1, 2].map(|part| average(&|at| f64::from(colors[at][part])) as f32);
        let middle = average(&|at| f64::from(heights[at]));
        let spread = average(&|at| (f64::from(heights[at]) - middle).powi(2)).sqrt();
        // Nearly all heights are within two of these from the middle.
        let scale = 0.25 / spread.max(1e-6) as f32;
        let middle = middle as f32;
        Self {
            colors: (colors.iter().zip(heights))
                .map(|(color, height)| {
                    let [r, g, b] = [0, 1, 2]
                        .map(|part| byte((color[part] / mean[part].max(1e-6) / BRIGHTEST).sqrt()));
                    [r, g, b, byte(0.5 + (height - middle) * scale)]
                })
                .collect(),
            slopes: (slopes.iter())
                .map(|slope| {
                    let [x, z] = slope.map(|part| (part / STEEPEST * 127.0 + 128.5) as u8);
                    [x.max(1), z.max(1), 128, 255]
                })
                .collect(),
        }
    }
}

/// Smaller and smaller averages, starting with the image itself. Those of `lights` are of
/// light and not of its square roots, or the ground would get darker with the distance.
fn levels(image: &[[u8; 4]], side: usize, lights: usize) -> Vec<Vec<[u8; 4]>> {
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

/// Everything that ground.wgsl shows close to the camera, as the GPU wants it.
pub struct GroundPictures {
    /// Colours with heights, and slopes.
    images: [Images; 2],
}

impl GroundPictures {
    /// `images` are needles, soil and low plants, with `side` pixels along each side: a power
    /// of two. Takes a while, so do it on another thread.
    pub fn new(images: &[GroundImage], side: usize, pool: &Pool) -> Self {
        assert_eq!(images.len(), KINDS, "one picture for every kind of ground");
        let make = |blocks: Blocks, lights, choose: fn(&GroundImage) -> &[[u8; 4]]| {
            let mut layers = vec![Vec::new(); images.len()];
            pool.for_each_chunk(&mut layers, 1, |number, layer| {
                layer[0] = (levels(choose(&images[number]), side, lights)
                    .iter()
                    .enumerate())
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
                make(Blocks::Bc3, 3, |image| &image.colors),
                make(Blocks::Bc1, 0, |image| &image.slopes),
            ],
        }
    }

    /// Without the finest level: a quarter of the memory.
    #[must_use]
    fn halved(&self) -> Self {
        let halved = |images: &Images| Images {
            size: images.size.map(|side| side / 2),
            blocks: images.blocks,
            layers: (images.layers.iter())
                .map(|layer| layer[1..].to_vec())
                .collect(),
        };
        Self {
            images: self.images.each_ref().map(halved),
        }
    }
}

/// How many kinds of ground have a picture: as many as ground.wgsl looks up.
const KINDS: usize = 3;

/// The pictures on the GPU.
pub(crate) struct GroundTextures {
    pub layout: wgpu::BindGroupLayout,
    samplers: [wgpu::Sampler; 2],
    /// What `bind_group` shows, and the map of how well low plants grow.
    shown: [wgpu::Texture; 2],
    growth: wgpu::Texture,
    has_growth: bool,
    /// Shows nothing special until all pictures are there.
    bind_group: wgpu::BindGroup,
    loading: Loading,
}

enum Loading {
    Waiting,
    /// The textures, and how many images have been sent. If the GPU can't read blocks, also
    /// smaller pictures to send instead.
    Sending([wgpu::Texture; 2], usize, Option<GroundPictures>),
    Done,
}

impl GroundTextures {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let texture_type = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let sampler_type = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let map_type = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let mut binding = 0..;
        let entries = [
            texture_type,
            texture_type,
            sampler_type,
            map_type,
            sampler_type,
        ]
        .map(|ty| wgpu::BindGroupLayoutEntry {
            binding: binding.next().unwrap_or(0),
            // The terrain looks at the map for every corner.
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pictures of the ground"),
            entries: &entries,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pictures of the ground"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            // Must match `STRETCHED` in ground.wgsl.
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let edges = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("growth of low plants"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let samplers = [sampler, edges];
        let growth = growth_map(device, queue, &[]);
        // Average colours, and level.
        let half = byte((1.0 / BRIGHTEST).sqrt());
        let plain = [[half, half, half, 128], [128, 128, 128, 255]].map(|pixel| {
            let blocks = Blocks::Bc1;
            let images = Images {
                size: [4; 2],
                blocks,
                layers: vec![vec![blocks.compress(&[pixel; 16], 4)]; KINDS],
            };
            let texture = texture(device, "ground pictures", &images);
            for layer in 0..KINDS {
                send_image(queue, &texture, &images, layer, 0);
            }
            texture
        });
        Self {
            bind_group: bind(device, &layout, &samplers, &plain, &growth),
            layout,
            samplers,
            shown: plain,
            growth,
            has_growth: false,
            loading: Loading::Waiting,
        }
    }

    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// Sends the map of [`Ground::growth`] to the GPU, once. It has less than 1 MB.
    ///
    /// [`Ground::growth`]: crate::Ground::growth
    pub fn load_growth(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, growth: &[u8]) {
        if self.has_growth || growth.is_empty() {
            return;
        }
        self.has_growth = true;
        self.growth = growth_map(device, queue, growth);
        self.bind_group = bind(
            device,
            &self.layout,
            &self.samplers,
            &self.shown,
            &self.growth,
        );
    }

    /// Sends the next image to the GPU, until all are there. The largest has 4 MB. The
    /// pictures can't be replaced by others afterwards.
    pub fn load(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pictures: Option<&GroundPictures>,
    ) {
        let Some(pictures) = pictures else { return };
        if matches!(self.loading, Loading::Waiting) {
            // Without blocks, every pixel takes at least four times as much memory.
            let can_read = (device.features()).contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
            let smaller = (!can_read).then(|| pictures.halved());
            let images = &smaller.as_ref().unwrap_or(pictures).images;
            let textures = images
                .each_ref()
                .map(|images| texture(device, "ground pictures", images));
            self.loading = Loading::Sending(textures, 0, smaller);
        }
        let Loading::Sending(textures, sent, smaller) = &mut self.loading else {
            return;
        };
        let _zone = profiler::zone!("send pictures of the ground");
        let images = &smaller.as_ref().unwrap_or(pictures).images;
        let count = images[0].layers[0].len();
        let [kind, layer, level] = [
            *sent / (KINDS * count),
            *sent / count % KINDS,
            *sent % count,
        ];
        send_image(queue, &textures[kind], &images[kind], layer, level);
        *sent += 1;
        if *sent == images.len() * KINDS * count {
            self.shown = textures.clone();
            self.bind_group = bind(
                device,
                &self.layout,
                &self.samplers,
                &self.shown,
                &self.growth,
            );
            self.loading = Loading::Done;
        }
    }
}

/// One pixel for each patch. Without any, a single one that says "as usual".
fn growth_map(device: &wgpu::Device, queue: &wgpu::Queue, growth: &[u8]) -> wgpu::Texture {
    let growth = if growth.is_empty() { &[128] } else { growth };
    let side = growth.len().isqrt() as u32;
    let size = wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("growth of low plants"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(side),
        rows_per_image: None,
    };
    queue.write_texture(texture.as_image_copy(), growth, layout, size);
    texture
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    samplers: &[wgpu::Sampler; 2],
    textures: &[wgpu::Texture; 2],
    growth: &wgpu::Texture,
) -> wgpu::BindGroup {
    let views = textures.each_ref().map(|texture| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    });
    let growth = growth.create_view(&Default::default());
    let resources = [
        wgpu::BindingResource::TextureView(&views[0]),
        wgpu::BindingResource::TextureView(&views[1]),
        wgpu::BindingResource::Sampler(&samplers[0]),
        wgpu::BindingResource::TextureView(&growth),
        wgpu::BindingResource::Sampler(&samplers[1]),
    ];
    let mut binding = 0..;
    let entries = resources.map(|resource| wgpu::BindGroupEntry {
        binding: binding.next().unwrap_or(0),
        resource,
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pictures of the ground"),
        layout,
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something with all kinds of colours, heights and slopes.
    fn image(side: usize) -> GroundImage {
        let part = |index: usize, by: usize| (index * by % 97) as f32 / 97.0;
        let all = || 0..side * side;
        GroundImage::new(
            &all()
                .map(|at| [part(at, 31), 0.01 * part(at, 57), 3.0 + part(at, 7)])
                .collect::<Vec<_>>(),
            &all().map(|at| 40.0 * part(at, 13)).collect::<Vec<_>>(),
            &all()
                .map(|at| [part(at, 5) - 0.5, 9.0 * part(at, 3)])
                .collect::<Vec<_>>(),
        )
    }

    /// What the shader gets back from a colour.
    fn light(pixels: &[[u8; 4]], part: usize) -> f32 {
        let light = |pixel: &[u8; 4]| (f32::from(pixel[part]) / 255.0).powi(2) * BRIGHTEST;
        pixels.iter().map(light).sum::<f32>() / pixels.len() as f32
    }

    #[test]
    fn a_picture_is_as_bright_as_the_colours_for_far_away_at_every_level() {
        let image = image(64);
        for level in levels(&image.colors, 64, 3) {
            for part in 0..3 {
                let light = light(&level, part);
                assert!((light - 1.0).abs() < 0.02, "{light}");
            }
        }
    }

    #[test]
    fn slopes_and_heights_have_their_middle_where_the_shader_expects_it() {
        let slopes = [[0.0, 0.0], [STEEPEST, -STEEPEST], [99.0, -99.0]];
        let image = GroundImage::new(&[[1.0; 3]; 3], &[1.0, 2.0, 3.0], &slopes);
        let level = image.slopes.iter().map(|[x, z, ..]| [*x, *z]);
        assert_eq!(level.collect::<Vec<_>>(), [[128, 128], [255, 1], [255, 1]]);
        assert_eq!(image.colors[1][3], 128);
    }

    #[test]
    fn pictures_repeat_with_the_pattern_of_the_ground() {
        // 1024 m, as in ground.wgsl.
        let times = 1024.0 / GROUND_PICTURE;
        assert!((times - times.round()).abs() < 1e-3, "{times}");
    }

    #[test]
    fn all_pictures_fit_into_32_mb() {
        let images = [(); KINDS].map(|()| image(64));
        let pictures = GroundPictures::new(&images, 64, jobs::background());
        let bytes = |pictures: &GroundPictures| {
            let layers = pictures.images.iter().flat_map(|images| &images.layers);
            layers.flatten().map(Vec::len).sum::<usize>()
        };
        // The game's have 2048 pixels along each side.
        assert!(bytes(&pictures) * (2048 / 64) * (2048 / 64) < 32 << 20);
        assert!(bytes(&pictures.halved()) * 3 < bytes(&pictures));
    }
}
