//! The GPU device and the surface it draws to.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use winit::{dpi::PhysicalSize, window::Window};

use crate::{App, Error, FramePhase};

/// The longest step [`App::update`] is given. After a pause, such as a minimised
/// window, things carry on from where they were instead of leaping ahead.
const LONGEST_UPDATE: Duration = Duration::from_millis(100);

/// One frame being drawn. Passes record their work into `encoder` and draw to
/// `view`, the image that is about to appear in the window.
pub struct Frame<'gpu> {
    pub encoder: wgpu::CommandEncoder,
    pub view: wgpu::TextureView,
    /// The pixel format of `view`.
    pub format: wgpu::TextureFormat,
    /// The size of `view` in pixels.
    pub width: u32,
    pub height: u32,
    pub window: &'gpu Window,
    /// Which graphics card this is, and its driver.
    pub gpu: &'gpu wgpu::AdapterInfo,
    /// False if frames are shown without waiting for the monitor.
    pub vsync: bool,
    /// For creating GPU resources. Creating pipelines takes many milliseconds,
    /// so do that in [`App::prepare`] instead.
    pub device: &'gpu wgpu::Device,
    /// For sending data to the GPU.
    pub queue: &'gpu wgpu::Queue,
}

/// What there is to work with before the first frame. See [`App::prepare`].
pub struct Setup<'gpu> {
    pub window: &'gpu Window,
    /// Which graphics card this is, and its driver.
    pub gpu: &'gpu wgpu::AdapterInfo,
    pub device: &'gpu wgpu::Device,
    pub queue: &'gpu wgpu::Queue,
    /// The pixel format that frames will have.
    pub format: wgpu::TextureFormat,
}

/// What happened when a frame was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameOutcome {
    /// Drawn and sent to the screen.
    Presented,
    /// Nothing could be drawn right now, for example because the window is
    /// covered. Worth trying again shortly.
    Skipped,
}

/// The connection to the graphics card, plus the window surface it draws to.
pub(crate) struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    info: wgpu::AdapterInfo,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    window: Arc<Window>,
    last_update: Instant,
}

/// A graphics card that wgpu chose for a window.
struct Opened {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    info: wgpu::AdapterInfo,
    /// Whether wgpu checks what the GPU itself writes into draw calls.
    checks_calls: bool,
}

impl Opened {
    fn new(settings: wgpu::InstanceDescriptor, window: &Arc<Window>) -> Result<Self, Error> {
        let checks_calls = settings.flags.contains(CALL_CHECKS);
        let instance = wgpu::Instance::new(settings);
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            // The discrete card, on machines that also have an integrated one.
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        Ok(Self {
            info: adapter.get_info(),
            instance,
            surface,
            adapter,
            checks_calls,
        })
    }
}

impl Gpu {
    /// Picks a graphics card, opens it and prepares the window for drawing.
    pub(crate) fn new(window: Arc<Window>, vsync: bool) -> Result<Self, Error> {
        let mut opened = Opened::new(instance_settings().with_env(), &window)?;
        let skips = skips_call_checks(opened.info.backend, cfg!(debug_assertions));
        if skips && opened.checks_calls {
            // wgpu wants to know this before it can say which backend it chose, so open the same
            // GPU again.
            match Opened::new(unchecked_settings(), &window) {
                Ok(again) if again.info.name == opened.info.name => opened = again,
                _ => log::warn!("wgpu keeps checking draw calls: opening the GPU again failed"),
            }
        }
        let Opened {
            instance,
            surface,
            adapter,
            info,
            checks_calls,
        } = opened;
        log::info!(
            "GPU: {} ({:?}), backend: {}, driver: {} {}",
            info.name,
            info.device_type,
            info.backend,
            info.driver,
            info.driver_info
        );
        let checked = if checks_calls {
            "checked"
        } else {
            "not checked"
        };
        log::info!("indirect draw calls: {checked}");

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("main device"),
                // Lets the profiler time GPU work, and the renderer use small
                // images and draw many kinds of things with one call. Left out where the GPU can't do it, so that the game
                // still starts there.
                required_features: adapter.features()
                    & (wgpu::Features::TIMESTAMP_QUERY
                        | wgpu::Features::TEXTURE_COMPRESSION_BC
                        | wgpu::Features::INDIRECT_FIRST_INSTANCE),
                ..Default::default()
            }))?;

        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("this GPU cannot draw to the window")?;
        let capabilities = surface.get_capabilities(&adapter);
        config.present_mode = if vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            unlimited(&capabilities.present_modes)
        };
        // Prefer an sRGB format: the GPU then converts our linear colours to
        // what the screen expects.
        if let Some(srgb) = capabilities
            .formats
            .into_iter()
            .find(wgpu::TextureFormat::has_srgb_suffix)
        {
            config.format = srgb;
        }

        let mut gpu = Self {
            instance,
            adapter,
            info,
            device,
            queue,
            surface,
            config,
            window,
            last_update: Instant::now(),
        };
        gpu.resize(size);
        Ok(gpu)
    }

    /// Has `app` create what it needs, so that no frame has to wait for it.
    pub(crate) fn prepare(&mut self, app: &mut impl App) {
        let start = Instant::now();
        app.prepare(&Setup {
            window: &self.window,
            gpu: &self.info,
            device: &self.device,
            queue: &self.queue,
            format: self.config.format,
        });
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        log::debug!("prepared in {ms:.1} ms");
        // The time it took isn't part of the first frame.
        self.last_update = Instant::now();
    }

    /// Matches the surface to a new window size. Does nothing for a minimised
    /// window, which has no area to draw to.
    pub(crate) fn resize(&mut self, size: PhysicalSize<u32>) {
        let max = self.device.limits().max_texture_dimension_2d;
        if let Some(size) = drawable_size(size, max) {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Has `app` draw one frame and sends it to the screen.
    pub(crate) fn draw_frame(&mut self, app: &mut impl App) -> Result<FrameOutcome, Error> {
        use wgpu::CurrentSurfaceTexture as Current;

        app.phase(FramePhase::WaitForScreen);
        let texture = match self.surface.get_current_texture() {
            // Suboptimal still displays correctly. If the window really changed
            // size, a resize event follows and reconfigures the surface.
            Current::Success(texture) | Current::Suboptimal(texture) => texture,
            Current::Timeout | Current::Occluded => return Ok(FrameOutcome::Skipped),
            Current::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(FrameOutcome::Skipped);
            }
            Current::Lost => {
                log::warn!("window surface lost, recreating it");
                self.surface = self.instance.create_surface(self.window.clone())?;
                if !self.adapter.is_surface_supported(&self.surface) {
                    return Err("the GPU can no longer draw to the window".into());
                }
                self.surface.configure(&self.device, &self.config);
                return Ok(FrameOutcome::Skipped);
            }
            Current::Validation => return Err("wgpu rejected the window surface".into()),
        };

        // After the wait, so that the frame shows the latest input.
        app.phase(FramePhase::Update);
        let now = Instant::now();
        let elapsed = now - std::mem::replace(&mut self.last_update, now);
        app.update(elapsed.min(LONGEST_UPDATE).as_secs_f32());

        app.phase(FramePhase::Record);
        let mut frame = Frame {
            encoder: self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("frame"),
                }),
            view: texture.texture.create_view(&Default::default()),
            format: self.config.format,
            width: self.config.width,
            height: self.config.height,
            window: &self.window,
            gpu: &self.info,
            vsync: !matches!(
                self.config.present_mode,
                wgpu::PresentMode::Immediate | wgpu::PresentMode::Mailbox
            ),
            device: &self.device,
            queue: &self.queue,
        };
        app.draw(&mut frame);
        app.phase(FramePhase::Encode);
        let commands = frame.encoder.finish();
        app.phase(FramePhase::Submit);
        self.queue.submit([commands]);
        app.phase(FramePhase::Present);
        self.window.pre_present_notify();
        self.queue.present(texture);
        app.phase(FramePhase::Finished);
        Ok(FrameOutcome::Presented)
    }
}

/// The way of showing frames that waits least, out of the ones `supported`.
fn unlimited(supported: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox]
        .into_iter()
        .find(|mode| supported.contains(mode))
        // Waits for the monitor, but always works.
        .unwrap_or(wgpu::PresentMode::Fifo)
}

/// How wgpu should be set up. The caller applies wgpu's environment variables on
/// top, so for example `WGPU_BACKEND=dx12` or `WGPU_BACKEND=vulkan` forces a
/// backend. Without that, wgpu chooses.
fn instance_settings() -> wgpu::InstanceDescriptor {
    let mut settings = wgpu::InstanceDescriptor::new_without_display_handle();
    // Debug builds would load the graphics driver's validation layer, if one is
    // installed. The one in Vulkan SDK 1.3.290 crashes the program on its
    // second frame, so it is opt-in: set WGPU_VALIDATION=1. wgpu's own checks
    // are always on.
    settings.flags.remove(wgpu::InstanceFlags::VALIDATION);
    // The default takes any dxcompiler.dll it finds on the PATH, and an
    // unsuitable one stops DirectX 12 from starting. FXC is part of Windows.
    settings.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    settings
}

/// wgpu's checks of indirect draw calls, whose numbers the GPU writes itself.
const CALL_CHECKS: wgpu::InstanceFlags = wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL;

/// Whether to do without [`CALL_CHECKS`]. They cost the CPU 0.15 to 0.2 ms per frame, and with
/// them, a wrong draw call draws nothing instead of possibly crashing the driver. So debug
/// builds keep them. On DirectX 12, `instance_index` is wrong in shaders without them.
fn skips_call_checks(backend: wgpu::Backend, is_debug: bool) -> bool {
    backend == wgpu::Backend::Vulkan && !is_debug
}

/// As [`instance_settings`], for Vulkan without [`CALL_CHECKS`]. The environment variable
/// `WGPU_VALIDATION_INDIRECT_CALL=1` still turns them on.
fn unchecked_settings() -> wgpu::InstanceDescriptor {
    let mut settings = instance_settings();
    settings.flags.remove(CALL_CHECKS);
    let mut settings = settings.with_env();
    // Without the checks, no other backend may be chosen.
    settings.backends = wgpu::Backends::VULKAN;
    settings
}

/// The surface size to use for a window of `size`, or `None` if there is
/// nothing to draw to. wgpu panics on a zero size and rejects one above `max`.
fn drawable_size(size: PhysicalSize<u32>, max: u32) -> Option<PhysicalSize<u32>> {
    if size.width == 0 || size.height == 0 {
        return None;
    }
    Some(PhysicalSize::new(size.width.min(max), size.height.min(max)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_does_not_depend_on_installed_developer_tools() {
        let settings = instance_settings();
        assert!(!settings.flags.contains(wgpu::InstanceFlags::VALIDATION));
        assert_eq!(
            settings.backend_options.dx12.shader_compiler,
            wgpu::Dx12Compiler::Fxc
        );
    }

    #[test]
    fn only_vulkan_in_release_builds_skips_checks_of_draw_calls() {
        use wgpu::Backend::{Dx12, Gl, Metal, Vulkan};
        assert!(skips_call_checks(Vulkan, false));
        assert!(!skips_call_checks(Vulkan, true));
        for backend in [Dx12, Gl, Metal] {
            assert!(!skips_call_checks(backend, false));
        }
        // What is opened first keeps them, because it may be any backend.
        assert!(instance_settings().flags.contains(CALL_CHECKS));
        assert_eq!(unchecked_settings().backends, wgpu::Backends::VULKAN);
    }

    #[test]
    fn vsync_is_off_whenever_the_screen_allows_it() {
        use wgpu::PresentMode::{Fifo, Immediate, Mailbox};
        assert_eq!(unlimited(&[Fifo, Mailbox, Immediate]), Immediate);
        assert_eq!(unlimited(&[Fifo, Mailbox]), Mailbox);
        assert_eq!(unlimited(&[Fifo]), Fifo);
    }

    #[test]
    fn normal_size_is_used_as_is() {
        let size = PhysicalSize::new(1280, 720);
        assert_eq!(drawable_size(size, 8192), Some(size));
    }

    #[test]
    fn minimised_window_has_nothing_to_draw_to() {
        assert_eq!(drawable_size(PhysicalSize::new(0, 0), 8192), None);
        assert_eq!(drawable_size(PhysicalSize::new(1280, 0), 8192), None);
        assert_eq!(drawable_size(PhysicalSize::new(0, 720), 8192), None);
    }

    #[test]
    fn oversized_window_is_limited_to_what_the_gpu_supports() {
        assert_eq!(
            drawable_size(PhysicalSize::new(10_000, 720), 8192),
            Some(PhysicalSize::new(8192, 720))
        );
    }
}
