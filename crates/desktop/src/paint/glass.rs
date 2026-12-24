use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wgpu::{CompositeAlphaMode, CurrentSurfaceTexture, PowerPreference};
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use super::{Letters, Sketch, Studio};
use crate::files::Files;

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

pub async fn card(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Outcome<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    let wanted = wgpu::RequestAdapterOptions {
        power_preference: PowerPreference::LowPower,
        force_fallback_adapter: false,
        compatible_surface: surface,
    };
    let adapter = instance.request_adapter(&wanted).await?;
    let device = wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    };
    let (device, queue) = adapter.request_device(&device).await?;
    Ok((adapter, device, queue))
}

/// The see-through window over the whole screen.
pub struct Glass {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    lost: Arc<AtomicBool>,
    studio: Studio,
}

impl Glass {
    pub fn new(window: Arc<Window>, display: OwnedDisplayHandle, letters: Letters, files: Files) -> Outcome<Self> {
        let mut wanted = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display));
        // Of all ways to a window on Windows only this one keeps it see-through.
        wanted.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(wanted);
        let surface = instance.create_surface(window.clone())?;
        let (adapter, device, queue) = pollster::block_on(card(&instance, Some(&surface)))?;

        let size = window.inner_size();
        let able = surface.get_capabilities(&adapter);
        let mut config =
            surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("this card cannot draw on the screen")?;
        // Colours are blended the way the style sheets do it, without a detour over linear light.
        if let Some(format) = able.formats.iter().find(|format| !format.is_srgb()) {
            config.format = *format;
        }
        let see_through = [CompositeAlphaMode::PreMultiplied, CompositeAlphaMode::PostMultiplied, CompositeAlphaMode::Inherit];
        if let Some(mode) = see_through.into_iter().find(|mode| able.alpha_modes.contains(mode)) {
            config.alpha_mode = mode;
        }
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);

        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));
        let studio = Studio::new(device.clone(), queue, config.format, letters, files);
        Ok(Self { window, surface, config, device, lost, studio })
    }

    pub fn studio(&mut self) -> &mut Studio {
        &mut self.studio
    }

    /// The driver was updated or gave up, and everything has to be built once more.
    pub fn is_broken(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Shows the sketch, unless the window is not ready for it.
    pub fn show(&mut self, sketch: &Sketch, scale: f64) -> bool {
        let size = self.window.inner_size();
        if (size.width, size.height) != (self.config.width, self.config.height) && size.width > 0 && size.height > 0 {
            (self.config.width, self.config.height) = (size.width, size.height);
            self.surface.configure(&self.device, &self.config);
        }
        let frame = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => frame,
            CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            CurrentSurfaceTexture::Lost => {
                self.lost.store(true, Ordering::Relaxed);
                return false;
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded | CurrentSurfaceTexture::Validation => return false,
        };
        self.studio.paint(sketch, scale, &frame.texture);
        self.window.pre_present_notify();
        frame.present();
        true
    }
}
