//! What more than one renderer makes on the GPU: images with layers, and groups of buffers.

use jobs::Pool;

use crate::{
    compress::Blocks,
    pixels::{Cards, card_levels, mip_levels},
};

/// Images of the same size.
pub(crate) struct Images {
    pub size: [usize; 2],
    pub blocks: Blocks,
    /// Each with smaller and smaller versions of itself, compressed.
    pub layers: Vec<Vec<Vec<u8>>>,
}

impl Images {
    /// If `cut_out`, the last byte of a pixel says what is a hole. If not, it is
    /// left out.
    pub fn new(
        images: &[&[[u8; 4]]],
        size: [usize; 2],
        levels: u32,
        cut_out: bool,
        cards: Option<Cards>,
        pool: &Pool,
    ) -> Self {
        let blocks = if cut_out { Blocks::Bc3 } else { Blocks::Bc1 };
        let mut layers = vec![Vec::new(); images.len()];
        pool.for_each_chunk(&mut layers, 1, |number, layer| {
            let levels = match cards {
                Some(cards) => card_levels(images[number], size[0], levels, cards),
                None => mip_levels(images[number], size[0], levels, cut_out),
            };
            layer[0] = (levels.iter().enumerate())
                .map(|(level, image)| blocks.compress(image, size[0] >> level))
                .collect();
        });
        Self {
            size,
            blocks,
            layers,
        }
    }
}

/// Room for images with one or more layers, and smaller versions of each.
pub(crate) fn texture(device: &wgpu::Device, label: &str, images: &Images) -> wgpu::Texture {
    let [width, height] = images.size;
    let small = (device.features()).contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: images.layers.len() as u32,
        },
        mip_level_count: images.layers[0].len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if small {
            images.blocks.format()
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Fills one level of one layer of a [`texture`].
pub(crate) fn send_image(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    images: &Images,
    layer: usize,
    level: usize,
) {
    let image = &images.layers[layer][level];
    let size = images.size.map(|side| side >> level);
    let restored;
    let (bytes, row_bytes, size) = if texture.format().is_compressed() {
        // Only whole blocks.
        let row_bytes = size[0].div_ceil(4) * images.blocks.bytes();
        let size = size.map(|side| side.next_multiple_of(4));
        (image.as_slice(), row_bytes, size)
    } else {
        restored = images.blocks.restore(image, size);
        (restored.as_flattened(), size[0] * 4, size)
    };
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level as u32,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer as u32,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row_bytes as u32),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: size[0] as u32,
            height: size[1] as u32,
            depth_or_array_layers: 1,
        },
    );
}

/// The buffers that a compute shader uses, with their binding numbers.
pub(crate) fn buffers_group(
    device: &wgpu::Device,
    pipeline: &wgpu::ComputePipeline,
    buffers: &[(u32, &wgpu::Buffer)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (buffers.iter())
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("choose trees"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}
