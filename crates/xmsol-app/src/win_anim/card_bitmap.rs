//! Card faces as bitmaps at an exact pixel size, for every theme.
//!
//! Image themes: the face is cut out of the sheet, resampled and given the rounded corners
//! (and outline) the `CardPainter` draws. Vector themes: what `CardPainter` draws is captured
//! as shapes, tessellated and software-rasterised (vertex colours times the font atlas, which is
//! what the GPU shader does), so the bitmap matches the live card.
//!
//! Bitmaps are premultiplied RGBA ([`ColorImage`] convention).

use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::{
    ClippedPrimitive, ClippedShape, Mesh, Primitive, TessellationOptions, Tessellator,
};
use egui::layers::ShapeIdx;
use egui::{Color32, ColorImage, Context, Id, LayerId, Order, Painter, Rect, pos2, vec2};

use crate::theme::items::{BackSpec, FacesKind, Outline, VectorBack};
use crate::theme::{CardFace, CardPainter};

/// A card face at an exact pixel size.
#[derive(Debug)]
pub struct CardBitmap {
    /// Premultiplied RGBA, `size[0] x size[1]`.
    pub image: ColorImage,
}

impl CardBitmap {
    pub fn size(&self) -> [usize; 2] {
        self.image.resolution()
    }
}

#[derive(Hash, PartialEq, Eq)]
struct Key {
    faces: String,
    dark: bool,
    card: u8,
    size: [u32; 2],
    ppp_milli: u32,
}

/// Cache of card bitmaps per (theme faces, card, size).
#[derive(Default)]
pub struct CardBitmaps {
    map: HashMap<Key, Arc<CardBitmap>>,
    sheets: HashMap<String, Arc<image::RgbaImage>>,
}

impl CardBitmaps {
    pub fn new() -> CardBitmaps {
        CardBitmaps::default()
    }

    /// The face of `card` at `size_px` physical pixels. Must be called while a frame is being
    /// run (vector themes lay out text through the context's fonts).
    pub fn face(
        &mut self,
        ctx: &Context,
        cp: &CardPainter,
        card: CardFace,
        size_px: [u32; 2],
        ppp: f32,
    ) -> Arc<CardBitmap> {
        let faces = cp.resolved().faces.clone();
        let key = Key {
            faces: faces.id.clone(),
            dark: ctx.theme() == egui::Theme::Dark,
            card: card.to_byte(),
            size: size_px,
            ppp_milli: (ppp * 1000.0).round() as u32,
        };
        if let Some(b) = self.map.get(&key) {
            return b.clone();
        }
        let image = match &faces.spec.kind {
            FacesKind::Image {
                src,
                layout,
                outline,
            } => {
                let sheet = match self.sheets.get(&faces.id) {
                    Some(s) => Some(s.clone()),
                    None => src.decode().ok().map(|img| {
                        let a = Arc::new(img);
                        self.sheets.insert(faces.id.clone(), a.clone());
                        a
                    }),
                };
                match sheet {
                    Some(sheet) => {
                        let r = cp.corner_radius(Rect::from_min_size(
                            pos2(0.0, 0.0),
                            vec2(size_px[0] as f32, size_px[1] as f32) / ppp,
                        )) * ppp;
                        let o = match outline {
                            Outline::None => None,
                            Outline::Color(c) => Some(*c),
                            Outline::Auto => {
                                let [x, y] = layout.outline_sample_px();
                                let p = sheet
                                    .get_pixel(x.min(sheet.width() - 1), y.min(sheet.height() - 1))
                                    .0;
                                Some(Color32::from_rgb(p[0], p[1], p[2]))
                            }
                        };
                        let rc = layout.card_rect_px(card);
                        slice_face(&sheet, rc, size_px, r.round(), o)
                    }
                    None => rasterize_vector(ctx, cp, card, size_px, ppp),
                }
            }
            FacesKind::Vector(_) => rasterize_vector(ctx, cp, card, size_px, ppp),
            FacesKind::Svg(deck) => match deck.tree(card) {
                Ok(tree) => crate::theme::svg::rasterize(&tree, size_px),
                Err(_) => rasterize_vector(ctx, cp, card, size_px, ppp),
            },
        };
        let b = Arc::new(CardBitmap { image });
        self.map.insert(key, b.clone());
        b
    }
}

impl CardBitmaps {
    /// The card back at `size_px` physical pixels (what folded paper shows on its other side).
    /// Must be called while a frame is being run, like [`CardBitmaps::face`].
    pub fn back(
        &mut self,
        ctx: &Context,
        cp: &CardPainter,
        size_px: [u32; 2],
        ppp: f32,
    ) -> Arc<CardBitmap> {
        let back = cp.resolved().back.clone();
        let dark = ctx.theme() == egui::Theme::Dark;
        let key = Key {
            faces: format!("back:{}", back.id),
            dark,
            card: u8::MAX,
            size: size_px,
            ppp_milli: (ppp * 1000.0).round() as u32,
        };
        if let Some(b) = self.map.get(&key) {
            return b.clone();
        }
        let rect = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(size_px[0] as f32, size_px[1] as f32) / ppp,
        );
        let radius = cp.corner_radius(rect);
        let vector = |v: &VectorBack| {
            rasterize_with(ctx, size_px, ppp, |p| {
                crate::theme::vector::draw_back(p, rect, v, radius)
            })
        };
        let image = match &back.spec {
            BackSpec::Image(src) => match src.decode() {
                Ok(img) => {
                    let full = Rect::from_min_size(
                        pos2(0.0, 0.0),
                        vec2(img.width() as f32, img.height() as f32),
                    );
                    slice_face(
                        &img,
                        full,
                        size_px,
                        (radius * ppp).round(),
                        Some(Color32::from_rgb(70, 70, 70)),
                    )
                }
                Err(_) => vector(&VectorBack::defaults(dark)),
            },
            BackSpec::Vector(v) => vector(v),
        };
        let b = Arc::new(CardBitmap { image });
        self.map.insert(key, b.clone());
        b
    }
}

// ---- image themes ----------------------------------------------------------------------

/// Coverage of a rounded rectangle at a pixel centre, and the signed distance (negative inside).
fn rounded_sdf(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let qx = (x - cx).abs() - (cx - r);
    let qy = (y - cy).abs() - (cy - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

fn slice_face(
    sheet: &image::RgbaImage,
    rect_px: Rect,
    size: [u32; 2],
    radius_px: f32,
    outline: Option<Color32>,
) -> ColorImage {
    let x0 = (rect_px.min.x.round() as u32).min(sheet.width().saturating_sub(1));
    let y0 = (rect_px.min.y.round() as u32).min(sheet.height().saturating_sub(1));
    let w = (rect_px.width().round() as u32).clamp(1, sheet.width() - x0);
    let h = (rect_px.height().round() as u32).clamp(1, sheet.height() - y0);
    let crop = image::imageops::crop_imm(sheet, x0, y0, w, h).to_image();
    let scaled = if [w, h] == size {
        crop
    } else {
        image::imageops::resize(
            &crop,
            size[0],
            size[1],
            image::imageops::FilterType::Lanczos3,
        )
    };
    let (sw, sh) = (size[0] as usize, size[1] as usize);
    let mut pixels = Vec::with_capacity(sw * sh);
    for y in 0..sh {
        for x in 0..sw {
            let p = scaled.get_pixel(x as u32, y as u32).0;
            let d = rounded_sdf(
                x as f32 + 0.5,
                y as f32 + 0.5,
                sw as f32,
                sh as f32,
                radius_px,
            );
            let cov = (0.5 - d).clamp(0.0, 1.0);
            let mut c = [p[0] as f32, p[1] as f32, p[2] as f32];
            if let Some(o) = outline {
                let ring = (d + 1.5).clamp(0.0, 1.0);
                for (ch, oc) in c.iter_mut().zip([o.r(), o.g(), o.b()]) {
                    *ch += (oc as f32 - *ch) * ring;
                }
            }
            let a = cov * (p[3] as f32 / 255.0);
            pixels.push(Color32::from_rgba_premultiplied(
                (c[0] * a).round() as u8,
                (c[1] * a).round() as u8,
                (c[2] * a).round() as u8,
                (a * 255.0).round() as u8,
            ));
        }
    }
    ColorImage::new([sw, sh], pixels)
}

// ---- vector themes ---------------------------------------------------------------------

/// Draw the face through `CardPainter`, capture the shapes (they never reach the screen) and
/// rasterise them.
fn rasterize_vector(
    ctx: &Context,
    cp: &CardPainter,
    card: CardFace,
    size: [u32; 2],
    ppp: f32,
) -> ColorImage {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0] as f32, size[1] as f32) / ppp);
    rasterize_with(ctx, size, ppp, |p| cp.paint_face(p, rect, card))
}

/// Run `draw` on an off-screen painter (points, origin at the image's top-left), capture the
/// shapes and rasterise them.
fn rasterize_with(
    ctx: &Context,
    size: [u32; 2],
    ppp: f32,
    draw: impl FnOnce(&Painter),
) -> ColorImage {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0] as f32, size[1] as f32) / ppp);
    let layer = LayerId::new(Order::Background, Id::unique("xmsol-card-raster"));
    let clip = rect.expand(64.0);
    let painter = Painter::new(ctx.clone(), layer, clip);
    let start = ctx.graphics_mut(|g| g.entry(layer).next_idx().0);
    draw(&painter);
    let shapes: Vec<ClippedShape> = ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let shapes = list.all_entries().skip(start).cloned().collect();
        for i in start..list.next_idx().0 {
            list.reset_shape(ShapeIdx(i));
        }
        shapes
    });
    rasterize_shapes(ctx, shapes, size, ppp)
}

/// Software-rasterise `shapes` (in points, origin at the image's top-left).
pub fn rasterize_shapes(
    ctx: &Context,
    shapes: Vec<ClippedShape>,
    size: [u32; 2],
    ppp: f32,
) -> ColorImage {
    let (atlas, font_size) = ctx.fonts(|f| (f.image(), f.font_image_resolution()));
    let mut t = Tessellator::new(ppp, TessellationOptions::default(), font_size, Vec::new());
    let prims: Vec<ClippedPrimitive> = t.tessellate_shapes(shapes);
    let mut img = ColorImage::filled([size[0] as usize, size[1] as usize], Color32::TRANSPARENT);
    for p in &prims {
        if let Primitive::Mesh(m) = &p.primitive
            && m.texture_id == egui::TextureId::default()
        {
            raster_mesh(&mut img, m, &atlas, ppp);
        }
    }
    img
}

fn sample(atlas: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [w, h] = atlas.resolution();
    let x = ((u * w as f32).floor().max(0.0) as usize).min(w - 1);
    let y = ((v * h as f32).floor().max(0.0) as usize).min(h - 1);
    let c = atlas.pixels()[y * w + x];
    [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32]
}

fn raster_mesh(img: &mut ColorImage, mesh: &Mesh, atlas: &ColorImage, ppp: f32) {
    let [iw, ih] = img.resolution();
    for tri in mesh.indices.as_chunks::<3>().0 {
        let mut v = [
            mesh.vertices[tri[0] as usize],
            mesh.vertices[tri[1] as usize],
            mesh.vertices[tri[2] as usize],
        ];
        let p = |i: usize| (v[i].pos.x * ppp, v[i].pos.y * ppp);
        let area = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
            (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
        };
        let mut area2 = area(p(0), p(1), p(2));
        if area2.abs() < 1e-6 {
            continue;
        }
        if area2 < 0.0 {
            v.swap(1, 2);
            area2 = -area2;
        }
        let pts = [
            (v[0].pos.x * ppp, v[0].pos.y * ppp),
            (v[1].pos.x * ppp, v[1].pos.y * ppp),
            (v[2].pos.x * ppp, v[2].pos.y * ppp),
        ];
        let min_x = pts
            .iter()
            .map(|q| q.0)
            .fold(f32::MAX, f32::min)
            .floor()
            .max(0.0) as usize;
        let max_x = (pts
            .iter()
            .map(|q| q.0)
            .fold(f32::MIN, f32::max)
            .ceil()
            .max(0.0) as usize)
            .min(iw);
        let min_y = pts
            .iter()
            .map(|q| q.1)
            .fold(f32::MAX, f32::min)
            .floor()
            .max(0.0) as usize;
        let max_y = (pts
            .iter()
            .map(|q| q.1)
            .fold(f32::MIN, f32::max)
            .ceil()
            .max(0.0) as usize)
            .min(ih);
        // top-left rule so that shared edges are not blended twice
        let top_left = |a: (f32, f32), b: (f32, f32)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            dy < 0.0 || (dy == 0.0 && dx > 0.0)
        };
        let tl = [
            top_left(pts[1], pts[2]),
            top_left(pts[2], pts[0]),
            top_left(pts[0], pts[1]),
        ];
        for y in min_y..max_y {
            for x in min_x..max_x {
                let q = (x as f32 + 0.5, y as f32 + 0.5);
                let w = [
                    area(pts[1], pts[2], q),
                    area(pts[2], pts[0], q),
                    area(pts[0], pts[1], q),
                ];
                let inside = (0..3).all(|i| w[i] > 0.0 || (w[i] == 0.0 && tl[i]));
                if !inside {
                    continue;
                }
                let (b0, b1, b2) = (w[0] / area2, w[1] / area2, w[2] / area2);
                let mix = |f: &dyn Fn(usize) -> f32| b0 * f(0) + b1 * f(1) + b2 * f(2);
                let u = mix(&|i| v[i].uv.x);
                let vv = mix(&|i| v[i].uv.y);
                let t = sample(atlas, u, vv);
                let ch =
                    |sel: fn(Color32) -> u8, tv: f32| mix(&|i| sel(v[i].color) as f32) * tv / 255.0;
                let s = [
                    ch(|c| c.r(), t[0]),
                    ch(|c| c.g(), t[1]),
                    ch(|c| c.b(), t[2]),
                    ch(|c| c.a(), t[3]),
                ];
                let d = &mut img.pixels_mut()[y * iw + x];
                let inv = 1.0 - s[3] / 255.0;
                *d = Color32::from_rgba_premultiplied(
                    (s[0] + d.r() as f32 * inv).round().min(255.0) as u8,
                    (s[1] + d.g() as f32 * inv).round().min(255.0) as u8,
                    (s[2] + d.b() as f32 * inv).round().min(255.0) as u8,
                    (s[3] + d.a() as f32 * inv).round().min(255.0) as u8,
                );
            }
        }
    }
}
