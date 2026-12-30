use std::sync::mpsc;

use goose_core::kurbo::Rect;

use crate::paint::{Sketch, Studio};

/// Paints parts of a sketch where the processor can read them.
pub struct Crop {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    texture: Option<wgpu::Texture>,
    buffer: Option<wgpu::Buffer>,
}

impl Crop {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self { device, queue, format, texture: None, buffer: None }
    }

    /// Hands over the pixels of the boxes, one box after the other and each row by row. The boxes are the ones of
    /// tiles, which leaves no gaps between the rows. Gives nothing when the card is gone.
    pub fn paint<T>(
        &mut self,
        studio: &mut Studio,
        sketch: &Sketch,
        scale: f64,
        boxes: &[Rect],
        read: impl FnOnce(&[u8]) -> T,
    ) -> Option<T> {
        let whole = boxes.iter().copied().reduce(|a, b| a.union(b))?;
        let texture = self.texture(whole.width() as u32, whole.height() as u32);
        studio.paint(sketch, scale, whole.origin(), &texture);

        let length = boxes.iter().map(|area| area.area() as u64 * 4).sum();
        let buffer = self.buffer(length);
        let mut orders = self.device.create_command_encoder(&Default::default());
        let mut offset = 0;
        for area in boxes {
            let (at, size) = (area.origin() - whole.origin(), area.size());
            let source =
                wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: at.x as u32, y: at.y as u32, z: 0 }, ..texture.as_image_copy() };
            let layout = wgpu::TexelCopyBufferLayout { offset, bytes_per_row: Some(size.width as u32 * 4), rows_per_image: None };
            let size = wgpu::Extent3d { width: size.width as u32, height: size.height as u32, depth_or_array_layers: 1 };
            orders.copy_texture_to_buffer(source, wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, size);
            offset += area.area() as u64 * 4;
        }
        self.queue.submit([orders.finish()]);

        let pixels = buffer.slice(..length);
        let (tell, told) = mpsc::channel();
        pixels.map_async(wgpu::MapMode::Read, move |ready| {
            let _ = tell.send(ready);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        told.try_recv().ok()?.ok()?;
        let result = read(&pixels.get_mapped_range());
        buffer.unmap();
        Some(result)
    }

    /// A new one for every step she takes would be a waste, and so would one for the whole screen after she has drawn
    /// on all of it once.
    fn texture(&mut self, width: u32, height: u32) -> wgpu::Texture {
        let fits = |old: &wgpu::Texture| old.width() >= width && old.height() >= height && old.width() * old.height() <= 4 * width * height;
        if let Some(old) = self.texture.take_if(|old| !fits(old)) {
            old.destroy();
        }
        let format = self.format;
        let new = || {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        self.texture.get_or_insert_with(new).clone()
    }

    fn buffer(&mut self, size: u64) -> wgpu::Buffer {
        if let Some(old) = self.buffer.take_if(|old| old.size() < size || old.size() > 4 * size) {
            old.destroy();
        }
        let usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
        let new = || self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        self.buffer.get_or_insert_with(new).clone()
    }
}
