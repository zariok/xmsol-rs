//! `CardPainter`: draws cards, backs, cells and the table from a [`ResolvedTheme`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use resvg::usvg;

use egui::epaint::{CornerRadius, Mesh, RectShape, Shadow, Stroke, StrokeKind};
use egui::{
    Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureId, TextureOptions, Vec2,
    pos2, vec2,
};

use super::card::{CardFace, CellKind};
use super::items::{BackSpec, BackgroundSpec, CellSpec, FacesKind, FacesSpec, ImageMode, Outline};
use super::library::ResolvedTheme;
use super::slicing::{corner_radius_for, fit_card_size};
use super::source::ImageSource;
use super::svg::{self, SvgDeck};
use super::vector;

/// What a highlight means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightKind {
    /// A pile that would accept the dragged cards.
    DropTarget,
    /// The card or pile the player picked.
    Selected,
    /// A suggested move.
    Hint,
}

struct Loaded {
    tex: TextureHandle,
    /// Outline colour sampled from the sheet (faces only).
    outline: Option<Color32>,
}

enum Slot {
    Unloaded,
    Ready(Loaded),
    /// Decoding failed; the part is drawn with built-in vector art instead.
    Failed,
}

/// Time per frame spent redrawing SVG faces at a new size; the rest wait for later frames
/// (and are drawn from their old texture meanwhile), so resizing stays smooth.
const SVG_BUDGET: Duration = Duration::from_millis(12);
/// Textures of SVG faces unused for this many frames are dropped.
const SVG_KEEP_PASSES: u64 = 600;

/// SVG faces: parsed files, and textures per card and pixel size.
#[derive(Default)]
struct SvgCache {
    trees: HashMap<u8, Option<Arc<usvg::Tree>>>,
    /// `(card, size)` -> texture and the frame it was last drawn in
    tex: HashMap<(u8, [u32; 2]), (TextureHandle, u64)>,
    pass: u64,
    spent: Duration,
}

/// Draws the board. Textures are created lazily, on first use, in the [`Context`] it was
/// built with. Create a new painter (or call [`CardPainter::update`]) when the selection changes.
pub struct CardPainter {
    ctx: Context,
    resolved: ResolvedTheme,
    faces: RefCell<Slot>,
    back: RefCell<Slot>,
    cell: RefCell<Slot>,
    background: RefCell<Slot>,
    svg: RefCell<SvgCache>,
    /// Errors met while loading images (shown once; useful for a log window).
    errors: RefCell<Vec<String>>,
}

impl CardPainter {
    pub fn new(ctx: &Context, resolved: ResolvedTheme) -> CardPainter {
        CardPainter {
            ctx: ctx.clone(),
            resolved,
            faces: RefCell::new(Slot::Unloaded),
            back: RefCell::new(Slot::Unloaded),
            cell: RefCell::new(Slot::Unloaded),
            background: RefCell::new(Slot::Unloaded),
            svg: RefCell::new(SvgCache::default()),
            errors: RefCell::new(Vec::new()),
        }
    }

    /// Switch to another resolved theme, keeping textures of parts that did not change.
    pub fn update(&mut self, resolved: ResolvedTheme) {
        if resolved.faces.id != self.resolved.faces.id {
            *self.faces.get_mut() = Slot::Unloaded;
            *self.svg.get_mut() = SvgCache::default();
        }
        if resolved.back.id != self.resolved.back.id {
            *self.back.get_mut() = Slot::Unloaded;
        }
        if resolved.cell.id != self.resolved.cell.id {
            *self.cell.get_mut() = Slot::Unloaded;
        }
        if resolved.background.id != self.resolved.background.id {
            *self.background.get_mut() = Slot::Unloaded;
        }
        self.resolved = resolved;
    }

    pub fn resolved(&self) -> &ResolvedTheme {
        &self.resolved
    }

    /// Image decoding problems encountered so far.
    pub fn errors(&self) -> Vec<String> {
        self.errors.borrow().clone()
    }

    fn dark(&self) -> bool {
        self.ctx.theme() == egui::Theme::Dark
    }

    /// Width / height of a card in this theme.
    pub fn card_aspect(&self) -> f32 {
        self.resolved.faces.spec.aspect()
    }

    /// Card size to use for a board area, following the original's `calcCardW`.
    pub fn card_size_for(&self, board: Vec2) -> Vec2 {
        fit_card_size(board, self.card_aspect())
    }

    /// Corner radius (points) for a card drawn into `rect`.
    pub fn corner_radius(&self, rect: Rect) -> f32 {
        corner_radius_for(rect.size(), self.resolved.faces.spec.corner_percent)
    }

    fn cr(&self, rect: Rect) -> CornerRadius {
        CornerRadius::from(self.corner_radius(rect).round().clamp(0.0, 200.0) as u8)
    }

    // ---- textures ------------------------------------------------------------------

    fn load_texture(
        &self,
        src: &ImageSource,
        opts: TextureOptions,
    ) -> Option<(TextureHandle, [u32; 2], image::RgbaImage)> {
        let img = match src.decode() {
            Ok(i) => i,
            Err(e) => {
                self.errors.borrow_mut().push(e.to_string());
                return None;
            }
        };
        let max = self.ctx.input(|i| i.max_texture_side).max(512) as u32;
        let (w, h) = img.dimensions();
        let upload = if w > max || h > max {
            let k = (max as f32 / w.max(h) as f32).min(1.0);
            let nw = ((w as f32 * k) as u32).max(1);
            let nh = ((h as f32 * k) as u32).max(1);
            image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
        } else {
            img.clone()
        };
        let ci = ColorImage::from_rgba_unmultiplied(
            [upload.width() as usize, upload.height() as usize],
            upload.as_raw(),
        );
        let tex = self
            .ctx
            .load_texture(format!("xmsol:{}:{}", src.owner, src.path), ci, opts);
        Some((tex, [w, h], img))
    }

    fn opts() -> TextureOptions {
        TextureOptions {
            mipmap_mode: Some(egui::TextureFilter::Linear),
            ..TextureOptions::LINEAR
        }
    }

    fn ensure<F>(&self, slot: &RefCell<Slot>, load: F) -> Option<(TextureId, Option<Color32>)>
    where
        F: FnOnce() -> Option<Loaded>,
    {
        let mut s = slot.borrow_mut();
        if matches!(*s, Slot::Unloaded) {
            *s = match load() {
                Some(l) => Slot::Ready(l),
                None => Slot::Failed,
            };
        }
        match &*s {
            Slot::Ready(l) => Some((l.tex.id(), l.outline)),
            _ => None,
        }
    }

    /// Texture of an SVG face for `rect`: drawn at its exact pixel size, or (while that waits
    /// for frame time) the same card at another size.
    fn svg_tex(&self, deck: &SvgDeck, card: CardFace, rect: Rect) -> Option<TextureId> {
        let ppp = self.ctx.pixels_per_point();
        let px = [
            (rect.width() * ppp).round().clamp(1.0, 4096.0) as u32,
            (rect.height() * ppp).round().clamp(1.0, 4096.0) as u32,
        ];
        let key = card.to_byte();
        let pass = self.ctx.cumulative_pass_nr();
        let mut c = self.svg.borrow_mut();
        if c.pass != pass {
            c.pass = pass;
            c.spent = Duration::ZERO;
            if pass.is_multiple_of(64) {
                c.tex
                    .retain(|_, (_, used)| pass.saturating_sub(*used) < SVG_KEEP_PASSES);
            }
        }
        if let Some((t, used)) = c.tex.get_mut(&(key, px)) {
            *used = pass;
            return Some(t.id());
        }
        let other = c
            .tex
            .iter()
            .filter(|((k, _), _)| *k == key)
            .max_by_key(|(_, (_, used))| *used)
            .map(|(_, (t, _))| t.id());
        if other.is_some() && c.spent >= SVG_BUDGET {
            self.ctx.request_repaint();
            return other;
        }
        let start = Instant::now();
        let tree = match c.trees.get(&key) {
            Some(t) => t.clone(),
            None => {
                let t = match deck.tree(card) {
                    Ok(t) => Some(Arc::new(t)),
                    Err(e) => {
                        self.errors.borrow_mut().push(e);
                        None
                    }
                };
                c.trees.insert(key, t.clone());
                t
            }
        };
        let Some(tree) = tree else {
            return other;
        };
        let img = svg::rasterize(&tree, px);
        let tex = self.ctx.load_texture(
            format!("xmsol:svg:{}:{key}:{}x{}", deck.owner, px[0], px[1]),
            img,
            TextureOptions::LINEAR,
        );
        let id = tex.id();
        c.tex.insert((key, px), (tex, pass));
        c.spent += start.elapsed();
        Some(id)
    }

    fn faces_tex(&self) -> Option<(TextureId, Option<Color32>)> {
        let FacesKind::Image {
            src,
            layout,
            outline,
        } = &self.resolved.faces.spec.kind
        else {
            return None;
        };
        self.ensure(&self.faces, || {
            let (tex, _, img) = self.load_texture(src, Self::opts())?;
            let outline = match outline {
                Outline::None => None,
                Outline::Color(c) => Some(*c),
                Outline::Auto => {
                    let [x, y] = layout.outline_sample_px();
                    let px = img
                        .get_pixel(x.min(img.width() - 1), y.min(img.height() - 1))
                        .0;
                    Some(Color32::from_rgba_unmultiplied(px[0], px[1], px[2], 255))
                }
            };
            Some(Loaded { tex, outline })
        })
    }

    // ---- public drawing API ----------------------------------------------------------

    /// Drop shadow below a card at `rect` (if the theme enables it).
    pub fn paint_shadow(&self, painter: &Painter, rect: Rect) {
        let a = &self.resolved.theme.anim;
        if !a.shadow {
            return;
        }
        let color = a
            .shadow_color
            .map(|c| c.0)
            .unwrap_or_else(|| Color32::from_rgba_unmultiplied(0, 0, 0, 90));
        let sh = Shadow {
            offset: a.shadow_offset,
            blur: a.shadow_blur,
            spread: 0,
            color,
        };
        painter.add(sh.as_shape(rect, self.cr(rect)));
    }

    /// A face-up card.
    pub fn paint_face(&self, painter: &Painter, rect: Rect, card: CardFace) {
        let spec: &FacesSpec = &self.resolved.faces.spec;
        match &spec.kind {
            FacesKind::Image { layout, .. } => {
                if let Some((tex, outline)) = self.faces_tex() {
                    let r = self.cr(rect);
                    painter.add(
                        RectShape::filled(rect, r, Color32::WHITE)
                            .with_texture(tex, layout.card_uv(card)),
                    );
                    if let Some(c) = outline {
                        painter.rect_stroke(rect, r, Stroke::new(1.0, c), StrokeKind::Inside);
                    }
                    return;
                }
                let v = super::items::VectorStyle::defaults(self.dark());
                vector::draw_face(painter, rect, card, &v, self.corner_radius(rect));
            }
            FacesKind::Vector(v) => {
                vector::draw_face(painter, rect, card, v, self.corner_radius(rect));
            }
            FacesKind::Svg(deck) => {
                // the art brings its own corners and border
                if let Some(tex) = self.svg_tex(deck, card, rect) {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(tex, rect, uv, Color32::WHITE);
                    return;
                }
                let v = super::items::VectorStyle::defaults(self.dark());
                vector::draw_face(painter, rect, card, &v, self.corner_radius(rect));
            }
        }
    }

    /// A face-down card.
    pub fn paint_back(&self, painter: &Painter, rect: Rect) {
        let radius = self.corner_radius(rect);
        match &self.resolved.back.spec {
            BackSpec::Image(src) => {
                let tex = self.ensure(&self.back, || {
                    self.load_texture(src, Self::opts())
                        .map(|(tex, _, _)| Loaded { tex, outline: None })
                });
                if let Some((tex, _)) = tex {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.add(
                        RectShape::filled(rect, self.cr(rect), Color32::WHITE)
                            .with_texture(tex, uv),
                    );
                    painter.rect_stroke(
                        rect,
                        self.cr(rect),
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 100)),
                        StrokeKind::Inside,
                    );
                } else {
                    vector::draw_back(
                        painter,
                        rect,
                        &super::items::VectorBack::defaults(self.dark()),
                        radius,
                    );
                }
            }
            BackSpec::Vector(v) => vector::draw_back(painter, rect, v, radius),
        }
    }

    /// An empty pile placeholder.
    pub fn paint_cell(&self, painter: &Painter, rect: Rect, kind: CellKind) {
        match &self.resolved.cell.spec {
            CellSpec::Image { src, strip } => {
                let tex = self.ensure(&self.cell, || {
                    self.load_texture(src, Self::opts())
                        .map(|(tex, _, _)| Loaded { tex, outline: None })
                });
                if let Some((tex, _)) = tex {
                    painter.image(
                        tex,
                        rect,
                        strip.slot_uv(strip.slot_for(kind)),
                        Color32::WHITE,
                    );
                } else {
                    let c = Color32::from_rgba_unmultiplied(0, 0, 0, 80);
                    vector::draw_cell(painter, rect, kind, c, self.corner_radius(rect));
                }
            }
            CellSpec::Vector { color } => {
                vector::draw_cell(painter, rect, kind, *color, self.corner_radius(rect));
            }
        }
    }

    /// The table, filling `rect`.
    pub fn paint_background(&self, painter: &Painter, rect: Rect) {
        match &self.resolved.background.spec {
            BackgroundSpec::Solid(c) => {
                painter.rect_filled(rect, 0.0, *c);
            }
            BackgroundSpec::Gradient { top, bottom } => {
                let mut m = Mesh::default();
                m.colored_vertex(rect.left_top(), *top);
                m.colored_vertex(rect.right_top(), *top);
                m.colored_vertex(rect.right_bottom(), *bottom);
                m.colored_vertex(rect.left_bottom(), *bottom);
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                painter.add(m);
            }
            BackgroundSpec::Image { src, mode, scale } => {
                let tex = self.ensure(&self.background, || {
                    let opts = TextureOptions {
                        mipmap_mode: None,
                        ..TextureOptions::LINEAR_REPEAT
                    };
                    self.load_texture(src, opts)
                        .map(|(tex, _, _)| Loaded { tex, outline: None })
                });
                let Some((tex, _)) = tex else {
                    painter.rect_filled(rect, 0.0, Color32::from_rgb(0x1b, 0x6b, 0x3a));
                    return;
                };
                let [iw, ih] = src.size;
                let uv = match mode {
                    ImageMode::Tile => {
                        // One image pixel = one screen pixel at scale 1 (C++ pattern brush).
                        let ppp = painter.ctx().pixels_per_point();
                        let tile = vec2(iw as f32, ih as f32) * *scale / ppp;
                        Rect::from_min_max(
                            pos2(0.0, 0.0),
                            pos2(rect.width() / tile.x, rect.height() / tile.y),
                        )
                    }
                    ImageMode::Stretch => Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    ImageMode::Cover => {
                        let ia = iw as f32 / ih as f32;
                        let ra = rect.width() / rect.height().max(1.0);
                        if ra > ia {
                            let v = ia / ra;
                            Rect::from_min_max(
                                pos2(0.0, (1.0 - v) / 2.0),
                                pos2(1.0, (1.0 + v) / 2.0),
                            )
                        } else {
                            let u = ra / ia;
                            Rect::from_min_max(
                                pos2((1.0 - u) / 2.0, 0.0),
                                pos2((1.0 + u) / 2.0, 1.0),
                            )
                        }
                    }
                };
                painter.image(tex, rect, uv, Color32::WHITE);
            }
        }
    }

    /// The theme's highlight colour (`[anim] highlight`, then the UI accent, then gold).
    fn highlight_color(&self, kind: HighlightKind) -> Color32 {
        let t = &self.resolved.theme;
        let ui = t.ui.colors(self.dark());
        let anim = t.anim.highlight.map(|c| c.0);
        match kind {
            HighlightKind::DropTarget => ui.drop_highlight.map(|c| c.0).or(anim),
            HighlightKind::Selected | HighlightKind::Hint => anim.or(ui.accent.map(|c| c.0)),
        }
        .unwrap_or(Color32::from_rgb(0xff, 0xd5, 0x4a))
    }

    /// Pulse around a card that autoplay is about to move: a glowing border, a ring that
    /// spreads out and sparkles thrown off its edge. `t` runs 0..=1 over the pulse; `seed`
    /// varies the sparkles from card to card.
    pub fn paint_pulse(&self, painter: &Painter, rect: Rect, t: f32, seed: u32) {
        use std::f32::consts::{PI, TAU};
        let base = self.highlight_color(HighlightKind::Selected);
        let spark = lerp_color(base, Color32::WHITE, 0.55);
        let t = t.clamp(0.0, 1.0);
        let out = 1.0 - (1.0 - t) * (1.0 - t); // ease out
        let beat = (PI * t).sin().clamp(0.0, 1.0);
        let size = rect.width().min(rect.height());
        let r = self.cr(rect);

        // glow and border on the card
        painter.rect_filled(rect, r, base.gamma_multiply(0.22 * beat));
        painter.rect_stroke(
            rect,
            r,
            Stroke::new(2.0 + 2.0 * beat, base.gamma_multiply(beat.sqrt())),
            StrokeKind::Inside,
        );

        // ring spreading out from the edge
        let spread = size * 0.18 * out;
        let ring = rect.expand(spread);
        let ring_r = CornerRadius::from((r.nw as f32 + spread).min(255.0) as u8);
        painter.rect_stroke(
            ring,
            ring_r,
            Stroke::new(1.5 + 3.0 * (1.0 - t), base.gamma_multiply(1.0 - t)),
            StrokeKind::Middle,
        );

        // sparkles leave the ring's edge and fly outwards
        const SPARKS: u32 = 18;
        let center = rect.center();
        let (hw, hh) = (ring.width() / 2.0, ring.height() / 2.0);
        for i in 0..SPARKS {
            let h = |k: u32| hash01(seed.wrapping_mul(0x9e37_79b9) ^ (i * 4 + k));
            let ang = (i as f32 + h(0) * 0.8) / SPARKS as f32 * TAU;
            let dir = vec2(ang.cos(), ang.sin());
            // where the ray from the centre leaves the ring
            let edge = (hw / dir.x.abs().max(1e-3)).min(hh / dir.y.abs().max(1e-3));
            let travel = size * (0.2 + 0.4 * h(1)) * out;
            let p = center + dir * (edge + travel);
            let fade = 1.0 - t * t;
            let len = size * (0.07 + 0.07 * h(2)) * (1.0 - 0.5 * t);
            if fade <= 0.0 || len < 0.5 {
                continue;
            }
            let c = spark.gamma_multiply(fade);
            let spin = ang + t * PI * (h(3) - 0.5) * 2.0;
            let w = (len * 0.22).max(1.2);
            for a in [spin, spin + PI / 2.0] {
                let d = vec2(a.cos(), a.sin()) * len;
                painter.line_segment([p - d, p + d], Stroke::new(w, c));
            }
            painter.circle_filled(p, w * 1.3, Color32::WHITE.gamma_multiply(fade));
        }
    }

    /// Highlight around a card or pile.
    pub fn paint_highlight(&self, painter: &Painter, rect: Rect, kind: HighlightKind) {
        let base = self.highlight_color(kind);
        let r = self.cr(rect);
        let width = if kind == HighlightKind::Hint {
            2.0
        } else {
            3.0
        };
        painter.rect_filled(rect, r, base.gamma_multiply(0.18));
        painter.rect_stroke(rect, r, Stroke::new(width, base), StrokeKind::Inside);
    }
}

fn lerp_color(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Cheap integer hash to `0..1`, for repeatable sparkle scatter.
fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}
