//! A persistent pixel layer ("trails") that cards are stamped onto, uploaded incrementally.

use egui::{Color32, ColorImage, Context, TextureHandle, TextureId, TextureOptions};

use super::card_bitmap::CardBitmap;

pub struct TrailCanvas {
    image: ColorImage,
    /// Areas changed since the last upload: `[x0, y0, x1, y1)`. Cards far apart keep an area
    /// each, so that the board between them is not sent again.
    dirty: Vec<[usize; 4]>,
    tex: Option<TextureHandle>,
    /// Pixels uploaded in the last [`TrailCanvas::upload`] (for measurements).
    pub last_upload_px: usize,
}

impl TrailCanvas {
    pub fn new(size: [usize; 2]) -> TrailCanvas {
        TrailCanvas {
            image: ColorImage::filled(size, Color32::TRANSPARENT),
            dirty: Vec::new(),
            tex: None,
            last_upload_px: 0,
        }
    }

    pub fn size(&self) -> [usize; 2] {
        self.image.resolution()
    }

    pub fn pixel(&self, x: usize, y: usize) -> Color32 {
        self.image.pixels()[y * self.image.resolution()[0] + x]
    }

    /// Alpha-blend (premultiplied "over") `bmp` with its top-left at `(x, y)`; parts outside the
    /// canvas are clipped.
    pub fn stamp(&mut self, bmp: &CardBitmap, x: i32, y: i32) {
        let [cw, ch] = self.image.resolution();
        let [bw, bh] = bmp.size();
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + bw as i32).clamp(0, cw as i32) as usize;
        let y1 = (y + bh as i32).clamp(0, ch as i32) as usize;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for cy in y0..y1 {
            let by = (cy as i32 - y) as usize;
            let src = &bmp.image.pixels()[by * bw + (x0 as i32 - x) as usize..][..x1 - x0];
            let dst = &mut self.image.pixels_mut()[cy * cw + x0..cy * cw + x1];
            for (d, s) in dst.iter_mut().zip(src) {
                *d = over(*s, *d);
            }
        }
        let near = |d: &&mut [usize; 4]| x0 <= d[2] && d[0] <= x1 && y0 <= d[3] && d[1] <= y1;
        match self.dirty.iter_mut().find(near) {
            Some(d) => *d = [d[0].min(x0), d[1].min(y0), d[2].max(x1), d[3].max(y1)],
            None => self.dirty.push([x0, y0, x1, y1]),
        }
    }

    /// Send what changed to the GPU and return the texture.
    pub fn upload(&mut self, ctx: &Context) -> TextureId {
        let opts = TextureOptions::NEAREST;
        self.last_upload_px = 0;
        match &mut self.tex {
            None => {
                let t = ctx.load_texture("xmsol-win-trail", self.image.clone(), opts);
                self.last_upload_px = self.image.pixels().len();
                self.dirty.clear();
                let id = t.id();
                self.tex = Some(t);
                id
            }
            Some(t) => {
                for [x0, y0, x1, y1] in self.dirty.drain(..) {
                    let w = self.image.resolution()[0];
                    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
                    for y in y0..y1 {
                        pixels.extend_from_slice(&self.image.pixels()[y * w + x0..y * w + x1]);
                    }
                    self.last_upload_px += pixels.len();
                    t.set_partial([x0, y0], ColorImage::new([x1 - x0, y1 - y0], pixels), opts);
                }
                t.id()
            }
        }
    }
}

#[inline]
fn over(s: Color32, d: Color32) -> Color32 {
    match s.a() {
        0 => d,
        255 => s,
        a => {
            let inv = 255 - a as u32;
            let f = |s: u8, d: u8| (s as u32 + (d as u32 * inv + 127) / 255).min(255) as u8;
            Color32::from_rgba_premultiplied(
                f(s.r(), d.r()),
                f(s.g(), d.g()),
                f(s.b(), d.b()),
                f(s.a(), d.a()),
            )
        }
    }
}
