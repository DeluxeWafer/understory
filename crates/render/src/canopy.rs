//! Shade from the crowns of a whole forest. Shadow maps draw every tree anew, and only near
//! the camera. This knows for every 4 m of the world how tall and how dense the trees are,
//! and a compute shader works out from that how much sun and sky gets through. It is too
//! coarse for the shadow of one branch, but it also dims the light of the sky, and costs
//! nothing while the camera stays in the same area.

use profiler::{Profiler, Stage};

use crate::{
    camera::Camera,
    shadows::TO_SUN,
    terrain::{LEVELS, View},
    trees::{MAX_MODELS, Tree},
};

/// Metres along each side of a square. Must match canopy.wgsl.
const CELL: f32 = 4.0;
/// What the largest stored height stands for, in metres. Must match canopy.wgsl.
const TALLEST: f32 = 127.5;

/// The result has this many squares along each side: 2 km.
const SIDE: u32 = 512;
/// Rows that are worked out per frame. All of them take half a second.
const ROWS: u32 = 16;
/// How far the camera may get away from the middle of the result, in squares.
const MOVED: i32 = 48;
/// Must match `Work` in canopy.wgsl.
const WORK_BYTES: usize = 64;
/// How much of the map of crowns to send per frame.
const BYTES_PER_FRAME: usize = 1 << 20;

/// How tall and how dense the trees are, for every 4 m.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Canopy {
    /// Its first square, counted from the corner of the world.
    first: [i32; 2],
    size: [u32; 2],
    /// Height, and how much light is lost per metre, if that is spread evenly from the
    /// ground to the top.
    cells: Vec<[u8; 2]>,
}

impl Canopy {
    /// `measures` are the height and radius of every model, and `covers` how much of its
    /// picture is tree.
    pub fn new(trees: &[Tree], measures: &[[f32; 2]], covers: &[f32]) -> Self {
        let cell = |metres: f32| (metres / CELL).floor() as i32;
        let (mut low, mut high) = ([i32::MAX; 2], [i32::MIN; 2]);
        for tree in trees {
            for axis in [0, 1] {
                low[axis] = low[axis].min(cell(tree.at[axis]) - 4);
                high[axis] = high[axis].max(cell(tree.at[axis]) + 5);
            }
        }
        if trees.is_empty() {
            (low, high) = ([0; 2], [1; 2]);
        }
        let size = [0, 1].map(|axis| (high[axis] - low[axis]) as u32);
        let [width, depth] = size.map(|side| side as usize);
        // The highest top, and all that is in the way.
        let mut sums = vec![[0.0f32; 2]; width * depth];
        for tree in trees {
            let model = usize::from(tree.model);
            // See `size` in tree_data.wgsl.
            let scale = 0.5 + f32::from(tree.size) / 255.0;
            let [height, radius] = measures[model].map(|part| part * scale);
            // Light that crosses a crown gets through where its picture shows no tree.
            // On average, a way through it is 1.57 times its radius long.
            let radius = radius.max(0.2);
            let per_metre = -(1.0 - covers[model].min(0.95)).ln() / (radius * 1.57);
            let all = per_metre * std::f32::consts::PI * radius * radius / (CELL * CELL);
            // At least one middle of a square is this close.
            let reach = radius + CELL * 0.75;
            let squares = |axis: usize| {
                cell(tree.at[axis] - reach).max(low[axis])
                    ..=cell(tree.at[axis] + reach).min(high[axis] - 1)
            };
            // More for squares that are closer to the trunk.
            let share = |x: i32, z: i32| {
                let [x, z] = [(x, 0), (z, 1)]
                    .map(|(number, axis)| (number as f32 + 0.5) * CELL - tree.at[axis]);
                (reach - x.hypot(z)).clamp(0.0, CELL)
            };
            let places = || squares(1).flat_map(|z| squares(0).map(move |x| (x, z)));
            // The outermost twigs don't make a square tall.
            let most = places().map(|(x, z)| share(x, z)).fold(0.0, f32::max);
            let places = || places().filter(|(x, z)| share(*x, *z) >= most * 0.25);
            let shares = places().map(|(x, z)| share(x, z)).sum::<f32>().max(1e-3);
            for (x, z) in places() {
                let index = (z - low[1]) as usize * width + (x - low[0]) as usize;
                let [top, sum] = &mut sums[index];
                *top = top.max(height);
                *sum += all * height * share(x, z) / shares;
            }
        }
        let cells = sums.iter().map(|[top, sum]| {
            let part = |number: f32| (number * 255.0).round().clamp(0.0, 255.0) as u8;
            [part(top / TALLEST), part(sum / top.max(1.0))]
        });
        Self {
            first: low,
            size,
            cells: cells.collect(),
        }
    }
}

/// The part of the world a result is for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Window {
    first: [i32; 2],
    /// The height others count from.
    base: f32,
}

impl Window {
    fn around(camera: &Camera) -> Self {
        let [x, y, z] = camera.position.metres();
        Self {
            first: [x, z].map(|place| (place / f64::from(CELL)).floor() as i32 - SIDE as i32 / 2),
            base: y as f32,
        }
    }

    fn is_near(&self, other: &Self) -> bool {
        (self.first.iter().zip(other.first)).all(|(a, b)| (a - b).abs() <= MOVED)
    }

    /// What to multiply metres from the camera with, and what to add along x and z, to get
    /// places in the result from 0 to 1. Last, the camera's height.
    fn look_up(&self, camera: &Camera) -> [f32; 4] {
        let [x, y, z] = camera.position.metres();
        let wide = f64::from(CELL) * f64::from(SIDE);
        let shift = |place: f64, first: i32| ((place - f64::from(first) * 4.0) / wide) as f32;
        [
            (1.0 / wide) as f32,
            shift(x, self.first[0]),
            shift(z, self.first[1]),
            (y - f64::from(self.base)) as f32,
        ]
    }
}

/// The map of crowns on the GPU.
struct Planted {
    /// The forest's.
    version: u32,
    crowns: wgpu::Texture,
    rows_sent: u32,
    /// One for each of the results.
    bind_groups: [wgpu::BindGroup; 2],
}

/// Works out the light below the crowns. There are two results: one to look at, and one
/// to work on.
pub(crate) struct CanopyLight {
    pipeline: wgpu::ComputePipeline,
    work: wgpu::Buffer,
    results: [wgpu::TextureView; 2],
    planted: Option<Planted>,
    /// What the finished result is for, and which of the two it is.
    ready: Option<(Window, usize)>,
    /// What is being worked on, and how many rows are done.
    begun: Option<(Window, u32)>,
}

impl CanopyLight {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("canopy.wgsl"));
        let results = [(); 2].map(|()| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("light below crowns"),
                size: wgpu::Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: 2,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        });
        Self {
            pipeline: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("light below crowns"),
                layout: None,
                module: &shader,
                entry_point: Some("let_light_through"),
                compilation_options: Default::default(),
                cache: None,
            }),
            work: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("light below crowns"),
                size: WORK_BYTES as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            results,
            planted: None,
            ready: None,
            begun: None,
        }
    }

    pub fn results(&self) -> &[wgpu::TextureView; 2] {
        &self.results
    }

    /// Which result to look at, and how: see `Window::look_up`. `None` before the first
    /// one is done.
    pub fn look_up(&self, camera: &Camera) -> Option<(usize, [f32; 4])> {
        (self.ready).map(|(window, number)| (number, window.look_up(camera)))
    }

    /// Works out the next few rows, if there is something to do. `canopy` comes with the
    /// version of its forest.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        canopy: Option<(&Canopy, u32)>,
        (heights, ground_side): (&wgpu::TextureView, usize),
        view: &View,
        camera: &Camera,
        profiler: &mut Profiler,
    ) {
        let Some((canopy, version)) = canopy else {
            (self.planted, self.ready, self.begun) = (None, None, None);
            return;
        };
        if self
            .planted
            .as_ref()
            .is_none_or(|old| old.version != version)
        {
            self.planted = Some(self.plant(device, canopy, version, heights));
            (self.ready, self.begun) = (None, None);
        }
        let Some(planted) = &mut self.planted else {
            return;
        };
        if planted.rows_sent < canopy.size[1] {
            planted.send(queue, canopy);
            return;
        }
        let here = Window::around(camera);
        let is_good = |window: &Window| window.is_near(&here);
        if self.begun.is_none() && !self.ready.is_some_and(|(window, _)| is_good(&window)) {
            self.begun = Some((here, 0));
        }
        let Some((window, done)) = self.begun else {
            return;
        };
        let target = self.ready.map_or(0, |(_, number)| 1 - number);
        let mut bytes = [0; WORK_BYTES];
        let [x, z] = window.first.map(i32::to_le_bytes);
        let [crowns_x, crowns_z] = canopy.first.map(i32::to_le_bytes);
        let [wide, deep] = canopy.size.map(u32::to_le_bytes);
        let [sun_x, sun_y, sun_z] = TO_SUN.map(f32::to_le_bytes);
        let numbers = [
            [x, z, done.to_le_bytes(), ROWS.to_le_bytes()],
            [crowns_x, crowns_z, wide, deep],
            [sun_x, sun_y, sun_z, (view.spacing() as f32).to_le_bytes()],
            [
                window.base.to_le_bytes(),
                (ground_side as i32 - 1).to_le_bytes(),
                (LEVELS - 1).to_le_bytes(),
                [0; 4],
            ],
        ];
        bytes.copy_from_slice(numbers.as_flattened().as_flattened());
        queue.write_buffer(&self.work, 0, &bytes);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("light below crowns"),
            timestamp_writes: profiler.time_compute_pass(Stage::Shadows),
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &planted.bind_groups[target], &[]);
        pass.dispatch_workgroups(SIDE / 8, ROWS / 8, 1);
        drop(pass);
        self.begun = Some((window, done + ROWS));
        if done + ROWS == SIDE {
            self.begun = None;
            self.ready = Some((window, target));
        }
    }

    fn plant(
        &self,
        device: &wgpu::Device,
        canopy: &Canopy,
        version: u32,
        heights: &wgpu::TextureView,
    ) -> Planted {
        let crowns = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crowns"),
            size: wgpu::Extent3d {
                width: canopy.size[0],
                height: canopy.size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = crowns.create_view(&Default::default());
        let bind_groups = self.results.each_ref().map(|result| {
            let resources = [
                self.work.as_entire_binding(),
                wgpu::BindingResource::TextureView(heights),
                wgpu::BindingResource::TextureView(&view),
                wgpu::BindingResource::TextureView(result),
            ];
            let mut binding = 0..;
            let entries = resources.map(|resource| wgpu::BindGroupEntry {
                binding: binding.next().unwrap_or(0),
                resource,
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("light below crowns"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        });
        Planted {
            version,
            crowns,
            rows_sent: 0,
            bind_groups,
        }
    }
}

impl Planted {
    fn send(&mut self, queue: &wgpu::Queue, canopy: &Canopy) {
        let [width, depth] = canopy.size;
        let rows = (BYTES_PER_FRAME as u32 / (width * 2)).clamp(1, depth - self.rows_sent);
        let slice = |row: u32| (row * width) as usize;
        let cells = &canopy.cells[slice(self.rows_sent)..slice(self.rows_sent + rows)];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.crowns,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: self.rows_sent,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            cells.as_flattened(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 2),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
        self.rows_sent += rows;
    }
}

/// How much of every model's picture is tree, from 0 to 1.
pub(crate) fn covers(models: &[crate::TreeModel]) -> [f32; MAX_MODELS] {
    let mut covers = [0.0; MAX_MODELS];
    for (cover, model) in covers.iter_mut().zip(models) {
        let picture = &model.pictures.colors[0];
        let solid = picture.iter().filter(|pixel| pixel[3] > 127).count();
        *cover = solid as f32 / picture.len().max(1) as f32;
    }
    covers
}

#[cfg(test)]
mod tests {
    use ecs::WorldPosition;

    use super::*;
    use crate::trees::Foot;

    fn tree(at: [f32; 2], model: u8) -> Tree {
        Tree {
            at,
            ground: 300.0,
            turn: 0,
            // As large as the model.
            size: 128,
            tint: 0,
            model,
            pull: [0; 2],
            foot: Foot::default(),
        }
    }

    const MEASURES: [[f32; 2]; 2] = [[40.0, 4.0], [10.0, 1.0]];

    fn at(canopy: &Canopy, place: [f32; 2]) -> [f32; 2] {
        let [x, z] = [0, 1].map(|axis| (place[axis] / CELL) as i32 - canopy.first[axis]);
        let cell = canopy.cells[z as usize * canopy.size[0] as usize + x as usize];
        [f32::from(cell[0]) / 2.0, f32::from(cell[1]) / 255.0]
    }

    #[test]
    fn crowns_are_where_trees_are() {
        let trees = [tree([5000.0, 90.0], 0), tree([5060.0, 90.0], 1)];
        let canopy = Canopy::new(&trees, &MEASURES, &[0.6, 0.6]);
        assert!((at(&canopy, [5000.0, 90.0])[0] - 40.0).abs() < 0.6);
        assert!((at(&canopy, [5060.0, 90.0])[0] - 10.0).abs() < 0.6);
        assert_eq!(at(&canopy, [5030.0, 90.0]), [0.0; 2]);
        // Just a bare trunk lets more light through.
        let bare = Canopy::new(&trees, &MEASURES, &[0.1, 0.1]);
        let [leafy, bare] = [&canopy, &bare].map(|canopy| at(canopy, [5000.0, 90.0])[1]);
        assert!(bare < leafy * 0.3, "{bare} {leafy}");
        assert_eq!(Canopy::new(&[], &MEASURES, &[0.6; 2]).cells, [[0; 2]]);
    }

    #[test]
    fn what_is_in_the_way_does_not_depend_on_the_place_in_a_square() {
        let sum = |x: f32| {
            let canopy = Canopy::new(&[tree([x, 90.0], 0)], &MEASURES, &[0.6, 0.6]);
            let cells = canopy.cells.iter().map(|cell| cell.map(f32::from));
            cells.map(|[top, lost]| top * lost).sum::<f32>()
        };
        let [middle, edge] = [sum(5002.0), sum(5004.0)];
        assert!((middle / edge - 1.0).abs() < 0.1, "{middle} {edge}");
    }

    #[test]
    fn places_are_found_after_the_camera_has_moved() {
        let camera = |x: f32| Camera {
            position: WorldPosition::from_metres(9000, 700.0, 4000).translated([x, 0.0, -x]),
            yaw: 0.0,
            pitch: 0.0,
            vertical_fov: 1.0,
        };
        let window = Window::around(&camera(0.0));
        // The same stone, 10 m to the right at first.
        let place = |moved: f32| {
            let [scale, x, z, _] = window.look_up(&camera(moved));
            [(10.0 - moved) * scale + x, moved * scale + z]
        };
        let ([a, b], [c, d]) = (place(0.0), place(130.0));
        assert!(
            (a - c).abs() < 1e-5 && (b - d).abs() < 1e-5,
            "{a} {b} {c} {d}"
        );
        assert!((a - 0.5).abs() < 0.01);
        assert!(window.is_near(&Window::around(&camera(100.0))));
        assert!(!window.is_near(&Window::around(&camera(300.0))));
        // Everything up to 800 m away is on it, even just before the next one is ready.
        assert!((SIDE as i32 / 2 - MOVED) as f32 * CELL > 800.0);
    }

    #[test]
    fn a_result_is_done_after_whole_steps() {
        assert_eq!(SIDE % ROWS, 0);
        assert_eq!(ROWS % 8, 0);
    }
}
