//! Brings the pictures onto the window over the whole screen.

#[cfg(any(target_os = "linux", test))]
mod crop;
#[cfg(target_os = "linux")]
mod patches;
#[cfg(not(target_os = "linux"))]
mod surface;

#[cfg(any(target_os = "linux", test))]
pub use crop::Crop;
#[cfg(target_os = "linux")]
pub use patches::Glass;
#[cfg(not(target_os = "linux"))]
pub use surface::Glass;
use wgpu::PowerPreference;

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
