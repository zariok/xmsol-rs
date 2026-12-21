//! One texture holding every card face of a win and the card back, for animations that draw
//! the cards as textured meshes.

use std::sync::Arc;

use egui::{
    Color32, ColorImage, Rect, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, pos2,
};

use super::WinSetup;
use super::card_bitmap::CardBitmap;

pub struct Atlas {
    pub tex: TextureHandle,
    /// UV rectangle of each card of the setup.
    pub cards: Vec<Rect>,
    pub back: Rect,
}

impl Atlas {
    /// Pack every card face of the setup and the back into one texture.
    pub fn build(ctx: &egui::Context, setup: &WinSetup, name: &str) -> Atlas {
        let [cw, ch] = [setup.card_px[0] as usize, setup.card_px[1] as usize];
        // one slot per distinct bitmap
        let mut uniq: Vec<Arc<CardBitmap>> = Vec::new();
        let mut slot_of = Vec::with_capacity(setup.cards.len());
        for c in &setup.cards {
            let i = match uniq.iter().position(|u| Arc::ptr_eq(u, &c.bitmap)) {
                Some(i) => i,
                None => {
                    uniq.push(c.bitmap.clone());
                    uniq.len() - 1
                }
            };
            slot_of.push(i);
        }
        uniq.push(setup.back.clone());
        let n = uniq.len();
        // room between the cards so the shrunk copies the GPU uses for small cards (mipmaps)
        // do not blend neighbours together: 16 px stays clear down to a sixteenth of the size
        let pad = 16;
        let max_side = ctx.input(|i| i.max_texture_side).max(2048);
        let (sw, sh) = (cw + pad, ch + pad);
        let mut cols = ((n as f32).sqrt().ceil() as usize).max(1);
        while cols > 1 && cols * sw > max_side {
            cols -= 1;
        }
        let rows = n.div_ceil(cols);
        let (aw, ah) = (cols * sw + pad, (rows * sh + pad).min(max_side));
        let mut px = vec![Color32::TRANSPARENT; aw * ah];
        let mut rects = Vec::with_capacity(n);
        for (i, b) in uniq.iter().enumerate() {
            let (x0, y0) = (pad + (i % cols) * sw, pad + (i / cols) * sh);
            let [bw, bh] = b.size();
            for y in 0..bh.min(ch) {
                if y0 + y >= ah {
                    break;
                }
                for x in 0..bw.min(cw) {
                    px[(y0 + y) * aw + x0 + x] = b.image.pixels()[y * bw + x];
                }
            }
            rects.push(Rect::from_min_max(
                pos2(x0 as f32 / aw as f32, y0 as f32 / ah as f32),
                pos2((x0 + cw) as f32 / aw as f32, (y0 + ch) as f32 / ah as f32),
            ));
        }
        let opts = TextureOptions {
            magnification: TextureFilter::Linear,
            minification: TextureFilter::Linear,
            wrap_mode: TextureWrapMode::ClampToEdge,
            mipmap_mode: Some(TextureFilter::Linear),
        };
        let tex = ctx.load_texture(name, ColorImage::new([aw, ah], px), opts);
        Atlas {
            tex,
            cards: slot_of.iter().map(|&i| rects[i]).collect(),
            back: rects[n - 1],
        }
    }
}
