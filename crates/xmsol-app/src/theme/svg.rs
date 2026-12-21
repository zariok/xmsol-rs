//! SVG card art: one file per card (`[cards] kind = "svg"`), and SVG files anywhere a plain
//! image is accepted (backs, cells, tables). Drawn with resvg at the exact pixel size needed.
//! Gzip-compressed files (`.svgz`, and the bundled themes, which are embedded compressed)
//! are read transparently. Text is not drawn: convert it to paths (`tools/svg-cards` does).

use std::sync::Arc;

use egui::ColorImage;
use resvg::{tiny_skia, usvg};

use super::card::{CardFace, Suit};
use super::source::ThemeRoot;

/// Longest side, in pixels, of an SVG used as a plain image (back, cell strip, table).
pub const IMAGE_SIDE: f32 = 1536.0;

pub fn is_svg_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p.ends_with(".svg") || p.ends_with(".svgz")
}

pub fn parse(bytes: &[u8]) -> Result<usvg::Tree, String> {
    usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|e| e.to_string())
}

/// Draw `tree` stretched to exactly `size` pixels. Premultiplied RGBA.
pub fn rasterize(tree: &usvg::Tree, size: [u32; 2]) -> ColorImage {
    let [w, h] = [size[0].max(1), size[1].max(1)];
    let mut pm = tiny_skia::Pixmap::new(w, h).expect("non-empty pixmap");
    let s = tree.size();
    let t = tiny_skia::Transform::from_scale(w as f32 / s.width(), h as f32 / s.height());
    resvg::render(tree, t, &mut pm.as_mut());
    ColorImage::from_rgba_premultiplied([w as usize, h as usize], pm.data())
}

/// Pixel size to draw an SVG used as a plain image: its own proportions, longest side
/// [`IMAGE_SIDE`].
pub fn image_size(tree: &usvg::Tree) -> [u32; 2] {
    let s = tree.size();
    let k = IMAGE_SIDE / s.width().max(s.height());
    [
        (s.width() * k).round().max(1.0) as u32,
        (s.height() * k).round().max(1.0) as u32,
    ]
}

/// An SVG used as a plain image, drawn at [`image_size`], straight (not premultiplied) alpha.
pub fn decode_image(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    let tree = parse(bytes)?;
    let [w, h] = image_size(&tree);
    let ci = rasterize(&tree, [w, h]);
    let mut raw = Vec::with_capacity(ci.pixels().len() * 4);
    for p in ci.pixels() {
        raw.extend_from_slice(&p.to_srgba_unmultiplied());
    }
    image::RgbaImage::from_raw(w, h, raw).ok_or_else(|| "bad SVG raster".to_owned())
}

fn suit_name(s: Suit) -> &'static str {
    match s {
        Suit::Heart => "heart",
        Suit::Diamond => "diamond",
        Suit::Club => "club",
        Suit::Spade => "spade",
    }
}

/// File name of a card in an SVG deck: `heart-a.svg`, `club-10.svg`, `spade-k.svg`.
pub fn card_file(card: CardFace) -> String {
    const R: [&str; 13] = [
        "a", "2", "3", "4", "5", "6", "7", "8", "9", "10", "j", "q", "k",
    ];
    format!(
        "{}-{}.svg",
        suit_name(card.suit),
        R[(card.rank.clamp(1, 13) - 1) as usize]
    )
}

/// Every card of a deck, in a fixed order.
pub fn all_cards() -> impl Iterator<Item = CardFace> {
    Suit::ALL
        .into_iter()
        .flat_map(|s| (1..=13).map(move |r| CardFace::new(r, s)))
}

/// A deck of one SVG file per card.
#[derive(Debug)]
pub struct SvgDeck {
    pub root: Arc<ThemeRoot>,
    /// Folder inside the theme, `""` for the theme folder itself.
    pub folder: String,
    /// Theme id, for messages.
    pub owner: String,
    /// Width / height, from the Ace of spades.
    pub aspect: f32,
}

impl SvgDeck {
    fn path(&self, card: CardFace) -> String {
        let f = card_file(card);
        if self.folder.is_empty() {
            f
        } else {
            format!("{}/{f}", self.folder.trim_end_matches(['/', '\\']))
        }
    }

    /// Check that all 52 files are there and learn the card proportions.
    pub fn open(root: Arc<ThemeRoot>, folder: &str, owner: &str) -> Result<SvgDeck, String> {
        let mut deck = SvgDeck {
            root,
            folder: folder.to_owned(),
            owner: owner.to_owned(),
            aspect: 1.0,
        };
        let missing: Vec<String> = all_cards()
            .map(|c| deck.path(c))
            .filter(|p| deck.root.read(p).is_err())
            .collect();
        if !missing.is_empty() {
            let n = missing.len();
            let shown: Vec<_> = missing.into_iter().take(4).collect();
            return Err(format!(
                "[cards] {n} SVG card file(s) missing, e.g. {}",
                shown.join(", ")
            ));
        }
        let tree = deck.tree(CardFace::new(1, Suit::Spade))?;
        let s = tree.size();
        deck.aspect = s.width() / s.height();
        if !(0.2..3.0).contains(&deck.aspect) {
            return Err(format!(
                "[cards] SVG cards of {}x{} are not card-shaped",
                s.width(),
                s.height()
            ));
        }
        Ok(deck)
    }

    pub fn tree(&self, card: CardFace) -> Result<usvg::Tree, String> {
        let p = self.path(card);
        let bytes = self
            .root
            .read(&p)
            .map_err(|e| format!("{}: {p}: {e}", self.owner))?;
        parse(&bytes).map_err(|e| format!("{}: {p}: {e}", self.owner))
    }
}
