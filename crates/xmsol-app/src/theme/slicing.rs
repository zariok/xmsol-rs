//! Pure geometry: how sheets and strips are cut into cards and cells.
//!
//! The rules reproduce the original C++ (`xmsol.cpp`):
//!
//! * `loadCards`: `setBmpCards(b, dc, w/13, h/4)` - card size is the sheet size divided by
//!   13 columns and 4 rows with integer division; leftover pixels at the right/bottom are unused.
//! * `paintCardClip`: source x = `(CARD_RANK-1) * cardW`, source y = `CARD_SUIT * cardH`
//!   with `HEART=0, DIAMOND=1, CLUB=2, SPADE=3` (`xmsol.h`), i.e. Ace first, suits as rows.
//! * `stretchCards`: the whole cell strip is stretched to `cardW*16 x cardH`, so every slot
//!   is exactly `strip_width / 16` wide and the full image height.
//! * `paintBoard`: slot `rank-1` = rank-restricted cell, 13 = free cell, 14 = blocked, 15 = redeal.
//! * `calcCardW`: card size on screen follows the window (base 71x96 at 792x518) keeping the
//!   sheet card aspect.

use egui::{Rect, Vec2, pos2, vec2};

use super::card::{CardFace, Suit};
use super::manifest::RankOrder;

/// Geometry of a card sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetLayout {
    pub sheet: [u32; 2],
    pub columns: u32,
    pub rows: u32,
    /// Card size in sheet pixels.
    pub card: [u32; 2],
    pub rank_order: RankOrder,
    /// Suit held by each sheet row, top to bottom.
    pub suit_order: [Suit; 4],
}

impl SheetLayout {
    /// The C++ rule: 13x4 grid, size = sheet / grid (integer division), Ace first.
    pub fn classic(sheet: [u32; 2]) -> SheetLayout {
        SheetLayout {
            sheet,
            columns: 13,
            rows: 4,
            card: [sheet[0] / 13, sheet[1] / 4],
            rank_order: RankOrder::AceLow,
            suit_order: Suit::ALL,
        }
    }

    pub fn column_of(&self, rank: u8) -> u32 {
        let r = u32::from(rank.clamp(1, 13));
        match self.rank_order {
            RankOrder::AceLow => r - 1,
            RankOrder::AceHigh => {
                if r == 1 {
                    12
                } else {
                    r - 2
                }
            }
        }
    }

    pub fn row_of(&self, suit: Suit) -> u32 {
        self.suit_order
            .iter()
            .position(|&s| s == suit)
            .unwrap_or(suit as usize) as u32
    }

    /// Card rectangle in sheet pixels.
    pub fn card_rect_px(&self, card: CardFace) -> Rect {
        let x = self.column_of(card.rank) * self.card[0];
        let y = self.row_of(card.suit) * self.card[1];
        Rect::from_min_size(
            pos2(x as f32, y as f32),
            vec2(self.card[0] as f32, self.card[1] as f32),
        )
    }

    /// Card rectangle as texture coordinates, inset by half a texel so that
    /// linear filtering does not bleed in the neighbouring card.
    pub fn card_uv(&self, card: CardFace) -> Rect {
        uv_from_px(self.card_rect_px(card), self.sheet, 0.5)
    }

    /// Width / height of one card.
    pub fn aspect(&self) -> f32 {
        self.card[0] as f32 / self.card[1] as f32
    }

    /// Pixel position sampled for the outline colour (`GetPixel(dcCards, cardW/2, 0)`).
    pub fn outline_sample_px(&self) -> [u32; 2] {
        [self.card[0] / 2, 0]
    }
}

/// Convert a pixel rect to UVs, shrinking it by `inset_px` on every side.
pub fn uv_from_px(r: Rect, size: [u32; 2], inset_px: f32) -> Rect {
    let (w, h) = (size[0] as f32, size[1] as f32);
    Rect::from_min_max(
        pos2((r.min.x + inset_px) / w, (r.min.y + inset_px) / h),
        pos2((r.max.x - inset_px) / w, (r.max.y - inset_px) / h),
    )
}

/// Geometry of a cell strip.
#[derive(Clone, Debug, PartialEq)]
pub struct CellStrip {
    pub strip: [u32; 2],
    pub slots: u32,
    pub free: u32,
    pub blocked: u32,
    pub redeal: u32,
}

impl CellStrip {
    pub fn classic(strip: [u32; 2]) -> CellStrip {
        CellStrip {
            strip,
            slots: 16,
            free: 13,
            blocked: 14,
            redeal: 15,
        }
    }

    /// Slot rectangle in strip pixels. Width is fractional like the C++ stretch.
    pub fn slot_rect_px(&self, slot: u32) -> Rect {
        let sw = self.strip[0] as f32 / self.slots as f32;
        Rect::from_min_size(pos2(sw * slot as f32, 0.0), vec2(sw, self.strip[1] as f32))
    }

    pub fn slot_uv(&self, slot: u32) -> Rect {
        uv_from_px(self.slot_rect_px(slot), self.strip, 0.0)
    }

    pub fn slot_for(&self, kind: super::card::CellKind) -> u32 {
        use super::card::CellKind::*;
        let s = match kind {
            Rank(r) if (1..=13).contains(&r) => u32::from(r) - 1,
            Blocked => self.blocked,
            Redeal => self.redeal,
            _ => self.free,
        };
        s.min(self.slots - 1)
    }

    pub fn aspect(&self) -> f32 {
        (self.strip[0] as f32 / self.slots as f32) / self.strip[1] as f32
    }
}

/// Card size on screen for a window/area, as `calcCardW` in the C++:
/// base card 71x96 at 792x518, preserving the sheet's aspect ratio.
pub fn fit_card_size(area: Vec2, card_aspect: f32) -> Vec2 {
    let w = 71.0 * area.x / 792.0;
    let h = 96.0 * area.y / 518.0;
    let h1 = w / card_aspect;
    let w1 = h * card_aspect;
    if w > w1 { vec2(w1, h) } else { vec2(w, h1) }
}

/// Corner radius in points for the "corners" percentage (C++: diameter = (w+h)*corners/200).
pub fn corner_radius_for(size: Vec2, percent: f32) -> f32 {
    (size.x + size.y) * percent / 400.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_sheet_matches_cpp() {
        // modern.png is 1920x920: w/13 = 147 (integer), h/4 = 230.
        let l = SheetLayout::classic([1920, 920]);
        assert_eq!(l.card, [147, 230]);
        // Ace of hearts: top-left.
        let r = l.card_rect_px(CardFace::new(1, Suit::Heart));
        assert_eq!(
            (r.min.x, r.min.y, r.width(), r.height()),
            (0.0, 0.0, 147.0, 230.0)
        );
        // King of spades: x = 12*147, y = 3*230.
        let r = l.card_rect_px(CardFace::new(13, Suit::Spade));
        assert_eq!((r.min.x, r.min.y), (1764.0, 690.0));
        // Seven of clubs: x = 6*147, y = 2*230.
        let r = l.card_rect_px(CardFace::new(7, Suit::Club));
        assert_eq!((r.min.x, r.min.y), (882.0, 460.0));
        // Ten of diamonds.
        let r = l.card_rect_px(CardFace::new(10, Suit::Diamond));
        assert_eq!((r.min.x, r.min.y), (1323.0, 230.0));
    }

    #[test]
    fn small_sheet_is_71x96() {
        let l = SheetLayout::classic([923, 384]);
        assert_eq!(l.card, [71, 96]);
        let r = l.card_rect_px(CardFace::new(2, Suit::Diamond));
        assert_eq!((r.min.x, r.min.y), (71.0, 96.0));
        assert_eq!(l.outline_sample_px(), [35, 0]);
    }

    #[test]
    fn ace_high_order() {
        let mut l = SheetLayout::classic([1300, 400]);
        l.rank_order = RankOrder::AceHigh;
        assert_eq!(l.column_of(1), 12);
        assert_eq!(l.column_of(2), 0);
        assert_eq!(l.column_of(13), 11);
    }

    #[test]
    fn cell_strip_slots() {
        let c = CellStrip::classic([4800, 400]);
        let r = c.slot_rect_px(13);
        assert_eq!((r.min.x, r.width(), r.height()), (3900.0, 300.0, 400.0));
        use super::super::card::CellKind::*;
        assert_eq!(c.slot_for(Rank(1)), 0);
        assert_eq!(c.slot_for(Rank(13)), 12);
        assert_eq!(c.slot_for(Empty), 13);
        assert_eq!(c.slot_for(Suit(super::super::card::Suit::Spade)), 13);
        assert_eq!(c.slot_for(Blocked), 14);
        assert_eq!(c.slot_for(Redeal), 15);
        let small = CellStrip::classic([1136, 96]);
        assert_eq!(small.slot_rect_px(15).min.x, 1065.0);
        assert!((small.aspect() - 71.0 / 96.0).abs() < 1e-6);
    }

    #[test]
    fn fit_card_size_like_cpp() {
        // At the base window the card is exactly 71x96.
        let s = fit_card_size(vec2(792.0, 518.0), 71.0 / 96.0);
        assert!((s.x - 71.0).abs() < 0.01 && (s.y - 96.0).abs() < 0.01);
        // Narrow window: width limited.
        let s = fit_card_size(vec2(396.0, 518.0), 71.0 / 96.0);
        assert!((s.x - 35.5).abs() < 0.01);
        assert!((s.y - 48.0).abs() < 0.01);
    }

    #[test]
    fn corner_radius_default() {
        // cornersW (diameter) = (71+96)*15/200 = 12; radius 6 (C++ integer math gives 12).
        let r = corner_radius_for(vec2(71.0, 96.0), 15.0);
        assert!((r - 6.2625).abs() < 1e-3);
    }
}
