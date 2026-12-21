//! Soft shadows of folded paper: the outline only, however many layers cast it.
//!
//! All shadows of a frame are drawn into one coarse mask that keeps the darkest value, so
//! overlapping layers do not add up and no fold shows. The mask is blurred and laid on the
//! board as a single picture.

use egui::{Color32, ColorImage, Mesh, Painter, Rect, Shape, TextureHandle, TextureOptions, vec2};

use super::PaintEnv;

/// Blur radius of each of the two passes, in cells of the mask.
const BLUR: usize = 2;
/// Clear cells around the board, so the blur has room.
const PAD: usize = 2 * BLUR + 1;

#[derive(Default)]
pub struct SoftShadow {
    cell: f32,
    canvas: [f32; 2],
    size: [usize; 2],
    mask: Vec<f32>,
    spare: Vec<f32>,
    tex: Option<TextureHandle>,
}

impl SoftShadow {
    /// Clear the mask for a board of `canvas` pixels. `cell` is the size of one cell of the
    /// mask; the shadows fade over about four of them.
    pub fn begin(&mut self, canvas: [f32; 2], cell: f32) {
        self.cell = cell.max(2.0);
        self.canvas = canvas;
        self.size = canvas.map(|c| (c / self.cell).ceil().max(1.0) as usize + 2 * PAD);
        self.mask.clear();
        self.mask.resize(self.size[0] * self.size[1], 0.0);
    }

    /// Add a triangle (board pixels) of darkness `dark` (0 to 1).
    pub fn triangle(&mut self, t: [[f32; 2]; 3], dark: f32) {
        if !t.iter().flatten().all(|v| v.is_finite()) {
            return;
        }
        let p = t.map(|q| q.map(|v| v / self.cell + PAD as f32 - 0.5));
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-6 {
            return;
        }
        let range = |a: usize| {
            let lo = p.iter().map(|q| q[a]).fold(f32::MAX, f32::min);
            let hi = p.iter().map(|q| q[a]).fold(f32::MIN, f32::max);
            let end = (hi.floor() + 1.0).clamp(0.0, self.size[a] as f32) as usize;
            (lo.ceil().max(0.0) as usize)..end
        };
        let (xs, ys) = (range(0), range(1));
        for y in ys {
            for x in xs.clone() {
                let c = [x as f32, y as f32];
                // inside or on the edge, so that neighbours leave no gap
                let inside = (0..3).all(|k| {
                    let (a, b) = (p[k], p[(k + 1) % 3]);
                    let e = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    e * area.signum() >= -1e-3
                });
                if inside {
                    let m = &mut self.mask[y * self.size[0] + x];
                    *m = m.max(dark);
                }
            }
        }
    }

    fn blur(&mut self) {
        let [w, h] = self.size;
        self.spare.clear();
        self.spare.resize(w * h, 0.0);
        for _ in 0..2 {
            // each pass averages along the rows and swaps rows with columns
            average(&self.mask, &mut self.spare, w, h);
            average(&self.spare, &mut self.mask, h, w);
        }
    }

    pub fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        painter.add(self.shape(env));
    }

    /// The shadows as one shape, to be put under what casts them.
    pub fn shape(&mut self, env: &PaintEnv<'_>) -> Shape {
        if self.mask.iter().all(|&m| m == 0.0) {
            return Shape::Noop;
        }
        self.blur();
        let pixels = self
            .mask
            .iter()
            .map(|&m| Color32::from_black_alpha((m * 255.0).round() as u8))
            .collect();
        let image = ColorImage::new(self.size, pixels);
        let tex = match &mut self.tex {
            Some(t) => {
                t.set(image, TextureOptions::LINEAR);
                t
            }
            none => none.insert(env.ctx.load_texture(
                "xmsol-win-shadow",
                image,
                TextureOptions::LINEAR,
            )),
        };
        let uv = |a: usize, v: f32| (v / self.cell + PAD as f32) / self.size[a] as f32;
        let mut mesh = Mesh::with_texture(tex.id());
        mesh.add_rect_with_uv(
            Rect::from_min_size(env.origin, vec2(self.canvas[0], self.canvas[1]) / env.ppp),
            Rect::from_min_max(
                egui::pos2(uv(0, 0.0), uv(1, 0.0)),
                egui::pos2(uv(0, self.canvas[0]), uv(1, self.canvas[1])),
            ),
            Color32::WHITE,
        );
        Shape::mesh(mesh)
    }
}

/// Running average along the rows of `src` (`w` wide); `dst` gets it with rows and columns
/// swapped.
fn average(src: &[f32], dst: &mut [f32], w: usize, h: usize) {
    let k = 1.0 / (2 * BLUR + 1) as f32;
    for (y, row) in src.chunks_exact(w).enumerate() {
        if row.iter().all(|&v| v == 0.0) {
            for x in 0..w {
                dst[x * h + y] = 0.0;
            }
            continue;
        }
        let mut sum: f32 = row[..BLUR].iter().sum();
        for x in 0..w {
            if x + BLUR < w {
                sum += row[x + BLUR];
            }
            if x > BLUR {
                sum -= row[x - BLUR - 1];
            }
            dst[x * h + y] = (sum * k).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [f32; 2] = [100.0, 60.0];
    const B: [f32; 2] = [220.0, 60.0];
    const C: [f32; 2] = [220.0, 180.0];
    const D: [f32; 2] = [100.0, 180.0];

    fn blurred(tris: &[[[f32; 2]; 3]]) -> SoftShadow {
        let mut s = SoftShadow::default();
        s.begin([400.0, 240.0], 4.0);
        for t in tris {
            s.triangle(*t, 0.4);
        }
        s.blur();
        s
    }

    #[test]
    fn layers_and_folds_do_not_show() {
        let one = blurred(&[[A, B, C], [A, C, D]]);
        // the same square again, folded the other way, and a flap lying on it
        let many = blurred(&[
            [A, B, C],
            [A, C, D],
            [B, D, A],
            [D, B, C],
            [A, B, [160.0, 120.0]],
        ]);
        assert_eq!(one.mask, many.mask);
        let at = |x: f32, y: f32| {
            let c = |v: f32| (v / 4.0) as usize + PAD;
            one.mask[c(y) * one.size[0] + c(x)]
        };
        // even inside, along the diagonal too; gone outside; soft between
        for p in [[160.0, 120.0], [130.0, 90.0], [190.0, 100.0]] {
            assert!((at(p[0], p[1]) - 0.4).abs() < 1e-4);
        }
        assert!(at(60.0, 120.0) < 1e-4 && at(300.0, 200.0) < 1e-4);
        assert!((0.1..0.3).contains(&at(100.0, 120.0)));
    }

    #[test]
    fn shapes_off_the_board_and_broken_ones_are_harmless() {
        let s = blurred(&[
            [[-900.0, -900.0], [-800.0, -900.0], [-800.0, -700.0]],
            [[f32::NAN, 0.0], [1.0, 1.0], [2.0, 5.0]],
            [A, A, A],
        ]);
        assert!(s.mask.iter().all(|&m| m.abs() < 1e-6));
    }
}
