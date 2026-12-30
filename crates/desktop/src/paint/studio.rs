use std::rc::Rc;

use glifo::{FontEmbolden, Glyph};
use goose_core::kurbo::{Affine, Diagonal2, Point, Rect, Shape, Size, Stroke, Vec2};
use goose_core::peniko::{BlendMode, Brush, Color, Compose, ImageQuality, Mix};
use goose_core::{Block, Picture, Tint};
use parley::{Layout, PositionedLayoutItem};
use vello_common::geometry::RectU16;
use vello_hybrid::{RenderSize, RenderTargetConfig, Renderer, Resources, SampleRect, Scene};

use super::album::{Album, Pixels};
use super::letters::Letters;
use super::sketch::{Bounds, Mark, Sketch};
use crate::files::Files;

/// How much thicker letters get where a typeface has no bold, as a part of their size.
const BOLD: f64 = 1. / 48.;

/// Turns sketches into pictures.
pub struct Studio {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    resources: Resources,
    scene: Scene,
    letters: Letters,
    album: Album,
}

impl Studio {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, letters: Letters, files: Files) -> Self {
        let target = RenderTargetConfig { format, width: 1, height: 1 };
        let (renderer, resources) = Renderer::new(&device, &target);
        let album = Album::new(device.clone(), queue.clone(), files);
        Self { device, queue, renderer, resources, scene: Scene::new(1, 1), letters, album }
    }

    pub fn own(&mut self, files: Vec<Vec<u8>>) {
        self.album.own(files);
    }

    pub fn screen(&mut self, pixels: impl Into<Rc<Pixels>>) {
        self.album.screen(pixels);
    }

    pub fn take_screen(&mut self) -> Option<Rc<Pixels>> {
        self.album.take_screen()
    }

    /// Paints the sketch, `scale` pixels to each of its units, with the pixel at `from` in the upper left corner.
    pub fn paint(&mut self, sketch: &Sketch, scale: f64, from: Point, target: &wgpu::Texture) {
        let (width, height) = (target.width(), target.height());
        self.scene.reset_and_resize(width as u16, height as u16);
        self.album.turn_page();
        self.replay(sketch, Affine::translate(-from.to_vec2()) * Affine::scale(scale));

        let mut orders = self.device.create_command_encoder(&Default::default());
        let view = target.create_view(&Default::default());
        let size = RenderSize { width, height };
        let bindings = self.album.bindings();
        self.renderer
            .render(&self.scene, &mut self.resources, &self.device, &self.queue, &mut orders, &size, &view, bindings)
            .expect("the scene fits onto the screen");
        self.queue.submit([orders.finish()]);
    }

    fn replay(&mut self, sketch: &Sketch, start: Affine) {
        let mut now = start;
        let mut open = vec![];
        for mark in &sketch.marks {
            self.scene.set_transform(now);
            match mark {
                Mark::Begin { bounds, apart } => {
                    open.push((now, bounds, *apart));
                    if let Bounds::Move(by) = bounds {
                        now *= *by;
                    }
                    self.begin(bounds, *apart);
                }
                Mark::End => {
                    let (before, bounds, apart) = open.pop().expect("a group that began");
                    now = before;
                    self.end(bounds, apart);
                }
                Mark::Fill { path, brush } => {
                    self.dip(brush);
                    self.scene.fill_path(path);
                }
                Mark::Line { path, brush, stroke } => {
                    self.dip(brush);
                    self.scene.set_stroke(stroke.clone());
                    self.scene.stroke_path(path);
                }
                Mark::Shadow { rect, radius, blur, color } => {
                    self.scene.set_paint(*color);
                    // The style sheets give twice the deviation of the blur.
                    self.scene.fill_blurred_rounded_rect(rect, *radius as f32, (*blur / 2.) as f32, false);
                }
                Mark::Picture { picture, part, into, tint } => self.picture(picture, *part, *into, *tint, now),
                Mark::Text { block, at, fill, edge } => self.text(block, *at, fill, *edge, now),
            }
        }
    }

    fn begin(&mut self, bounds: &Bounds, apart: bool) {
        match bounds {
            Bounds::Fade(alpha) => return self.scene.push_opacity_layer(*alpha as f32),
            Bounds::Erase => return self.scene.push_blend_layer(BlendMode::new(Mix::Normal, Compose::DestOut)),
            Bounds::Clip(path) => self.scene.push_clip_path(path),
            Bounds::Move(_) => {}
        }
        if apart {
            self.scene.push_opacity_layer(1.);
        }
    }

    fn end(&mut self, bounds: &Bounds, apart: bool) {
        if apart || matches!(bounds, Bounds::Fade(_) | Bounds::Erase) {
            self.scene.pop_layer();
        }
        if matches!(bounds, Bounds::Clip(_)) {
            self.scene.pop_clip_path();
        }
    }

    fn dip(&mut self, brush: &Brush) {
        match brush {
            Brush::Solid(color) => self.scene.set_paint(*color),
            Brush::Gradient(gradient) => self.scene.set_paint(gradient.clone()),
            Brush::Image(_) => unimplemented!("pictures have a mark of their own"),
        }
    }

    fn picture(&mut self, picture: &Picture, part: Rect, into: Rect, tint: Tint, now: Affine) {
        let [a, b, c, d, ..] = now.as_coeffs();
        let stretch = Size::new(a.hypot(b) * into.width() / part.width(), c.hypot(d) * into.height() / part.height());
        let Some(print) = self.album.print(picture, tint, stretch) else { return };
        let (width, height) = (f64::from(print.width), f64::from(print.height));
        let wanted = Rect::new(part.x0 * width, part.y0 * height, part.x1 * width, part.y1 * height);
        // Only whole pixels can be taken out of a picture, so the rest is cut off on the screen.
        let whole = Rect::new((wanted.x0 + 0.01).floor(), (wanted.y0 + 0.01).floor(), (wanted.x1 - 0.01).ceil(), (wanted.y1 - 0.01).ceil());
        let (kx, ky) = (into.width() / wanted.width(), into.height() / wanted.height());
        let corner = into.origin() + Vec2::new((whole.x0 - wanted.x0) * kx, (whole.y0 - wanted.y0) * ky);
        let transform = Affine::translate(corner.to_vec2()) * Affine::scale_non_uniform(kx, ky);
        let [x0, y0, x1, y1] = [whole.x0, whole.y0, whole.x1, whole.y1].map(|v| v as u16);
        let sample = SampleRect { source_region: RectU16::new(x0, y0, x1, y1), transform };
        let over = [wanted.x0 - whole.x0, wanted.y0 - whole.y0, whole.x1 - wanted.x1, whole.y1 - wanted.y1];
        let cut = over.iter().any(|over| *over > 0.01);
        if cut {
            self.scene.push_clip_path(&into.to_path(0.1));
        }
        self.scene.draw_texture_rects(print.id, ImageQuality::Medium, [sample]);
        if cut {
            self.scene.pop_clip_path();
        }
    }

    fn text(&mut self, block: &Block, at: Point, fill: &Brush, edge: Option<(Color, f64)>, now: Affine) {
        let layout = self.letters.layout(block);
        let to = at.to_vec2();
        self.scene.set_transform(now * Affine::translate(to));
        // A gradient belongs to the group and not to the letters.
        self.scene.set_paint_transform(Affine::translate(-to));
        if let Some((color, width)) = edge {
            self.scene.set_paint(color);
            self.scene.set_stroke(Stroke::new(width));
            self.letters_of(&layout, true);
        }
        self.dip(fill);
        self.letters_of(&layout, false);
        self.scene.reset_paint_transform();
    }

    fn letters_of(&mut self, layout: &Layout<()>, edge: bool) {
        for item in layout.lines().flat_map(|line| line.items()) {
            let PositionedLayoutItem::GlyphRun(glyphs) = item else { continue };
            let run = glyphs.run();
            let coords: Vec<i16> = run.normalized_coords().iter().map(|coord| coord.to_bits()).collect();
            let mut brush = self.scene.glyph_run(&mut self.resources, run.font()).font_size(run.font_size()).normalized_coords(&coords);
            if run.synthesis().embolden() {
                let more = f64::from(run.font_size()) * BOLD;
                brush = brush.font_embolden(FontEmbolden::new(Diagonal2::new(more, more)));
            }
            let glyphs = glyphs.positioned_glyphs().map(|g| Glyph { id: g.id, x: g.x, y: g.y });
            if edge {
                brush.stroke_glyphs(glyphs);
            } else {
                brush.fill_glyphs(glyphs);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use goose_core::kurbo::{BezPath, Circle, Join, RoundedRect};
    use goose_core::peniko::Gradient;
    use goose_core::{Align, Canvas, Face, Font, Group, Ink, Typesetter};

    use super::super::glass::{Crop, card};
    use super::*;
    use crate::files::on_disk;

    const INK: Color = Color::from_rgb8(0x23, 0x21, 0x1d);
    const RED: Color = Color::from_rgb8(209, 52, 43);
    const GREEN: Color = Color::from_rgb8(47, 158, 68);
    const WHOLE: Rect = Rect::new(0., 0., 1., 1.);

    /// One card for all tests, because opening several at once crashes the Vulkan loader on Linux.
    static CARD: LazyLock<(wgpu::Device, wgpu::Queue)> = LazyLock::new(|| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let (_, device, queue) = pollster::block_on(card(&instance, None)).unwrap();
        (device, queue)
    });

    /// Paints onto a texture nobody sees.
    struct Bench {
        device: wgpu::Device,
        queue: wgpu::Queue,
        letters: Letters,
        studio: Studio,
    }

    struct Shot {
        width: u32,
        pixels: Vec<u8>,
    }

    impl Shot {
        fn at(&self, x: u32, y: u32) -> [u8; 4] {
            let i = ((y * self.width + x) * 4) as usize;
            self.pixels[i..i + 4].try_into().unwrap()
        }

        fn save(&self, name: &str) {
            let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/paints");
            std::fs::create_dir_all(&folder).unwrap();
            let mut colors = self.pixels.clone();
            for color in colors.as_chunks_mut::<4>().0 {
                let alpha = u32::from(color[3]).max(1);
                for c in &mut color[..3] {
                    *c = (u32::from(*c) * 255 / alpha).min(255) as u8;
                }
            }
            let height = colors.len() as u32 / 4 / self.width;
            image::save_buffer(folder.join(name), &colors, self.width, height, image::ColorType::Rgba8).unwrap();
        }
    }

    impl Bench {
        fn new() -> Self {
            let (device, queue) = CARD.clone();
            let letters = Letters::new(&on_disk());
            let studio = Studio::new(device.clone(), queue.clone(), wgpu::TextureFormat::Rgba8Unorm, letters.clone(), on_disk());
            Self { device, queue, letters, studio }
        }

        fn shoot(&mut self, size: (u32, u32), scale: f64, draw: impl FnOnce(&mut Sketch, &mut Letters)) -> Shot {
            let mut sketch = Sketch::default();
            draw(&mut sketch, &mut self.letters.clone());
            let (width, height) = ((f64::from(size.0) * scale) as u32, (f64::from(size.1) * scale) as u32);
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            self.studio.paint(&sketch, scale, Point::ZERO, &texture);
            let row = (width * 4).next_multiple_of(256);
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(row * height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
            let mut orders = self.device.create_command_encoder(&Default::default());
            orders.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, size);
            self.queue.submit([orders.finish()]);
            buffer.slice(..).map_async(wgpu::MapMode::Read, Result::unwrap);
            self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let bytes = buffer.slice(..).get_mapped_range();
            let pixels = bytes.chunks(row as usize).flat_map(|line| &line[..width as usize * 4]).copied().collect();
            let shot = Shot { width, pixels };
            let tiles = sketch.tiles(scale, Size::new(f64::from(width), f64::from(height))).boxes();
            let missed = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).find(|&(x, y)| {
                let middle = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                shot.at(x, y)[3] > 0 && !tiles.iter().any(|tile| tile.contains(middle))
            });
            assert_eq!(missed, None, "a pixel beside the tiles of the sketch");
            shot
        }
    }

    fn square(x: f64, y: f64, side: f64) -> BezPath {
        Rect::new(x, y, x + side, y + side).to_path(0.1)
    }

    #[test]
    fn a_crop_shows_the_same_as_the_whole_picture_there() {
        let mut bench = Bench::new();
        let draw = |c: &mut Sketch| {
            c.fill(&square(150., 140., 90.), &RED.into());
            c.shadow(Rect::new(290., 150., 340., 200.), 8., 10., INK);
            c.fill(&square(400., 300., 20.), &GREEN.into());
        };
        let whole = bench.shoot((512, 384), 1., |c, _| draw(c));
        let mut sketch = Sketch::default();
        draw(&mut sketch);
        let boxes = sketch.tiles(1., Size::new(512., 384.)).boxes();
        let mut crop = Crop::new(bench.device.clone(), bench.queue.clone(), wgpu::TextureFormat::Rgba8Unorm);
        for _ in 0..2 {
            let expected: Vec<u8> = boxes
                .iter()
                .flat_map(|area| (area.y0 as u32..area.y1 as u32).flat_map(|y| (area.x0 as u32..area.x1 as u32).map(move |x| (x, y))))
                .flat_map(|(x, y)| whole.at(x, y))
                .collect();
            let shown = crop.paint(&mut bench.studio, &sketch, 1., &boxes, <[u8]>::to_vec).unwrap();
            assert!(shown == expected);
        }
        let (_, lower) = boxes.split_at(1);
        let shown = crop.paint(&mut bench.studio, &sketch, 1., lower, <[u8]>::len).unwrap();
        assert_eq!(shown as f64, lower.iter().map(|area| area.area() * 4.).sum::<f64>());
    }

    #[test]
    fn a_cut_opens_only_the_group_around_it() {
        let shot = Bench::new().shoot((100, 100), 1., |c, _| {
            c.fill(&square(0., 0., 100.), &RED.into());
            c.begin(Group::Fade(1.));
            c.fill(&square(20., 20., 60.), &GREEN.into());
            c.begin(Group::Erase);
            c.fill(&square(40., 40., 20.), &INK.into());
            c.end();
            c.end();
        });
        assert_eq!(shot.at(30, 30), [47, 158, 68, 255]);
        assert_eq!(shot.at(50, 50), [209, 52, 43, 255]);
    }

    #[test]
    fn the_picture_of_the_screen_moves_on_to_the_next_studio() {
        let [mut lost, mut next] = [Bench::new(), Bench::new()];
        lost.studio.screen(Pixels { width: 1, height: 1, colors: vec![[209, 52, 43, 255]] });
        next.studio.screen(lost.studio.take_screen().unwrap());
        let whole = Rect::new(0., 0., 20., 20.);
        let shot = next.shoot((20, 20), 1., |c, _| c.picture(&Picture::Screen, WHOLE, whole, Tint::None));
        assert_eq!(shot.at(10, 10), [209, 52, 43, 255]);
    }

    #[test]
    fn a_group_fades_as_one() {
        let shot = Bench::new().shoot((100, 100), 1., |c, _| {
            c.begin(Group::Fade(0.5));
            c.fill(&square(0., 0., 60.), &RED.into());
            c.fill(&square(40., 40., 60.), &GREEN.into());
            c.end();
        });
        let [r, g, _, a] = shot.at(50, 50);
        assert!(g > r && (127..=128).contains(&a), "{r} {g} {a}");
        assert_eq!(shot.at(90, 10), [0; 4]);
    }

    #[test]
    fn a_clip_moves_with_its_group() {
        let shot = Bench::new().shoot((100, 100), 1., |c, _| {
            c.begin(Group::Move(Affine::translate((50., 0.))));
            c.begin(Group::Clip(square(0., 0., 20.)));
            c.fill(&square(0., 0., 100.), &RED.into());
            c.end();
            c.fill(&square(0., 50., 10.), &GREEN.into());
            c.end();
            c.fill(&square(0., 50., 10.), &INK.into());
        });
        assert_eq!(shot.at(60, 10)[3], 255);
        assert_eq!(shot.at(80, 10), [0; 4]);
        assert_eq!(shot.at(55, 55), [47, 158, 68, 255]);
        assert_eq!(shot.at(5, 55), [35, 33, 29, 255]);
    }

    #[test]
    fn a_part_of_a_picture_brings_nothing_of_its_neighbours() {
        let mut bench = Bench::new();
        let colors = (0..16).map(|i| if i % 4 < 2 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        bench.studio.screen(Pixels { width: 4, height: 4, colors });
        let shot = bench.shoot((100, 100), 1., |c, _| {
            c.picture(&Picture::Screen, Rect::new(0., 0., 0.4, 1.), Rect::new(10., 10., 90., 90.), Tint::None);
        });
        assert_eq!(shot.at(80, 50), [255, 0, 0, 255]);
        assert_eq!((shot.at(5, 50)[3], shot.at(95, 50)[3]), (0, 0));
    }

    /// Everything a canvas can do, to look at.
    #[test]
    fn the_whole_box_of_paints() {
        let mut bench = Bench::new();
        for scale in [1., 1.5] {
            let shot = bench.shoot((900, 620), scale, demo);
            shot.save(&format!("paints-{scale}.png"));
            let seen = shot.pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
            assert!(seen > shot.pixels.len() / 16);
        }
    }

    fn goose(column: f64, row: f64) -> Rect {
        Rect::new(column / 8., row / 10., (column + 1.) / 8., (row + 1.) / 10.)
    }

    fn demo(c: &mut Sketch, letters: &mut Letters) {
        c.fill(&Rect::new(0., 0., 900., 620.).to_path(0.1), &Color::from_rgb8(0x6d, 0x8f, 0xa6).into());
        let sheet = Picture::of("goose");
        for (i, tint) in [Tint::None, Tint::Muddy, Tint::Furious, Tint::Black].into_iter().enumerate() {
            let x = 20. + 150. * i as f64;
            c.picture(&sheet, goose(0., 2.), Rect::new(x, 20., x + 138., 170.), tint);
        }
        c.begin(Group::Fade(0.3));
        c.picture(&sheet, goose(0., 2.), Rect::new(620., 170., 712., 270.), Tint::Red);
        c.end();
        c.begin(Group::Move(Affine::translate((770., 20.)) * Affine::scale_non_uniform(-1., 1.)));
        c.picture(&sheet, goose(3., 0.), Rect::new(0., 0., 138., 150.), Tint::None);
        c.end();
        c.begin(Group::Move(Affine::translate((840., 95.)) * Affine::rotate(0.4)));
        c.picture(&Picture::of("booh/idle"), WHOLE, Rect::new(-40., -56., 40., 56.), Tint::None);
        c.end();

        let font = Font::new(Face::Sans, 17., 700, 1.3);
        let words = "Honk! I have taken your pointer and will not give it back before dinner.";
        let size = letters.measure(words, font, 280., true);
        let card = Rect::new(20., 200., 56. + size.width, 225. + size.height);
        c.shadow(card + Vec2::new(0., 4.), 22., 8., Color::from_rgba8(40, 32, 20, 71));
        let bubble = RoundedRect::from_rect(card, 22.).to_path(0.1);
        c.fill(&bubble, &Color::WHITE.into());
        c.stroke(&bubble, &INK.into(), &Stroke::new(2.5).with_join(Join::Round));
        let block = Block { text: words.into(), font, align: Align::Middle, balance: true, size };
        c.text(&block, Point::new(38., 212.), &Ink::plain(INK));

        let faces = [
            (Face::Hand, 22., 400, "Buy bread. Not for you."),
            (Face::Serif, 22., 800, "The Daily Honk"),
            (Face::Mono, 14., 400, "goose-work/list.txt"),
            (Face::Eerie, 48., 400, "Booh booh"),
            (Face::Sans, 15., 400, "Gęś, гуси, χήνα, ngỗng, 鵞鳥, إوزة 🪿"),
        ];
        let mut y = 200.;
        for (face, size, weight, text) in faces {
            let font = Font::new(face, size, weight, 1.3);
            let size = letters.measure(text, font, 400., false);
            let block = Block { text: text.into(), font, align: Align::Start, balance: false, size };
            c.text(&block, Point::new(340., y), &Ink::plain(Color::WHITE));
            y += size.height + 4.;
        }

        let sky = Gradient::new_linear((20., 320.), (20., 480.))
            .with_stops([Color::from_rgb8(0x8f, 0xc3, 0xd8), Color::from_rgb8(0xcf, 0xe3, 0xc0)]);
        c.begin(Group::Clip(RoundedRect::new(20., 320., 260., 480., 16.).to_path(0.1)));
        c.fill(&Rect::new(20., 320., 260., 480.).to_path(0.1), &sky.into());
        c.picture(&Picture::of("scenes/goose-brain"), WHOLE, Rect::new(80., 330., 185., 510.), Tint::None);
        c.end();

        c.begin(Group::Fade(0.8));
        c.fill(&Rect::new(290., 420., 560., 600.).to_path(0.1), &Color::from_rgb8(0xe8, 0xf0, 0xf2).into());
        c.begin(Group::Erase);
        let font = Font::new(Face::Hand, 60., 400, 1.2);
        let size = letters.measure("Hello", font, 260., false);
        c.text(&Block { text: "Hello".into(), font, align: Align::Middle, balance: false, size }, Point::new(330., 440.), &Ink::plain(INK));
        c.fill(&Circle::new((530., 570.), 24.).to_path(0.1), &INK.into());
        c.end();
        c.end();

        let font = Font::new(Face::Spray, 90., 400, 1.);
        let size = letters.measure("HONK", font, 400., false);
        let spray = Ink {
            fill: Gradient::new_linear((590., 0.), (850., 0.))
                .with_stops([Color::from_rgb8(0xe8, 0x31, 0x2a), Color::from_rgb8(0xfc, 0xc4, 0x19)])
                .into(),
            edge: Some((Color::from_rgb8(0x2a, 0x0a, 0x08), 6.)),
        };
        c.text(&Block { text: "HONK".into(), font, align: Align::Start, balance: false, size }, Point::new(590., 440.), &spray);
        c.stroke(
            &BezPath::from_svg("M590 580Q640 540 690 580T790 580").unwrap(),
            &RED.with_alpha(0.85).into(),
            &Stroke::new(7.).with_dashes(0., [24., 14.]),
        );
    }
}
