//! `#rgb`, `#rrggbb`, `#rrggbbaa` colour parsing for manifests.

use egui::Color32;
use serde::Deserialize;

/// A colour written as a hex string in `theme.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct HexColor(pub Color32);

impl HexColor {
    pub fn parse(s: &str) -> Result<Color32, String> {
        let h = s.trim().trim_start_matches('#');
        let bad = || format!("`{s}` is not a colour (use #rgb, #rrggbb or #rrggbbaa)");
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map_err(|_| bad());
        match h.len() {
            3 => {
                let d = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).map(|x| x * 17);
                let (r, g, b) = (
                    d(0).map_err(|_| bad())?,
                    d(1).map_err(|_| bad())?,
                    d(2).map_err(|_| bad())?,
                );
                Ok(Color32::from_rgb(r, g, b))
            }
            6 => Ok(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
            8 => Ok(Color32::from_rgba_unmultiplied(v(0)?, v(2)?, v(4)?, v(6)?)),
            _ => Err(bad()),
        }
    }
}

impl TryFrom<String> for HexColor {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        HexColor::parse(&s).map(HexColor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(HexColor::parse("#fff").unwrap(), Color32::WHITE);
        assert_eq!(
            HexColor::parse("#102030").unwrap(),
            Color32::from_rgb(16, 32, 48)
        );
        assert_eq!(
            HexColor::parse("00000080").unwrap(),
            Color32::from_rgba_unmultiplied(0, 0, 0, 128)
        );
        assert!(HexColor::parse("#12").is_err());
        assert!(HexColor::parse("#gggggg").is_err());
    }
}
