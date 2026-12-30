//! What ground.wgsl looks up: the pictures of the blanket of litter, once they are there.

use crate::mosaic::{Mosaic, MosaicTextures};

/// How many times longer than wide the piece of ground in a pixel can be before it gets
/// blurred. 4 is what flat ground needs up to 7 m away.
const STRETCHED: u16 = 4;

/// The pictures on the GPU.
pub(crate) struct GroundTextures {
    pub layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Shows nothing special until all pictures are there.
    bind_group: wgpu::BindGroup,
    no_mosaic: MosaicTextures,
    mosaic: Option<MosaicTextures>,
    shows_mosaic: bool,
}

impl GroundTextures {
    pub fn new(device: &wgpu::Device) -> Self {
        let many = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let types = [
            many,
            many,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ];
        let mut binding = 0..;
        let entries = types.map(|ty| wgpu::BindGroupLayoutEntry {
            binding: binding.next().unwrap_or(0),
            visibility: wgpu::ShaderStages::FRAGMENT,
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
            anisotropy_clamp: STRETCHED,
            ..Default::default()
        });
        let no_mosaic = MosaicTextures::none(device);
        Self {
            bind_group: bind(device, &layout, &sampler, &no_mosaic),
            layout,
            sampler,
            no_mosaic,
            mosaic: None,
            shows_mosaic: false,
        }
    }

    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// Shows a mosaic as soon as all of it is on the GPU, or none. Its pictures stay there, so
    /// that changing between both is quick.
    pub fn show_mosaic(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mosaic: Option<Mosaic>,
    ) {
        let is_ready = mosaic.is_some_and(|mosaic| {
            (self.mosaic)
                .get_or_insert_with(|| MosaicTextures::new(device, &mosaic))
                .load(queue, &mosaic)
        });
        if is_ready != self.shows_mosaic {
            self.shows_mosaic = is_ready;
            let mosaic = self.mosaic.as_ref().filter(|_| is_ready);
            let mosaic = mosaic.unwrap_or(&self.no_mosaic);
            self.bind_group = bind(device, &self.layout, &self.sampler, mosaic);
        }
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    mosaic: &MosaicTextures,
) -> wgpu::BindGroup {
    let [colors, slopes, cells] = mosaic.textures();
    let view = |texture: &wgpu::Texture, dimension| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(dimension),
            ..Default::default()
        })
    };
    let [colors, slopes] =
        [colors, slopes].map(|texture| view(texture, wgpu::TextureViewDimension::D2Array));
    let cells = view(cells, wgpu::TextureViewDimension::D2);
    let resources = [
        wgpu::BindingResource::TextureView(&colors),
        wgpu::BindingResource::TextureView(&slopes),
        wgpu::BindingResource::Sampler(sampler),
        wgpu::BindingResource::TextureView(&cells),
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
