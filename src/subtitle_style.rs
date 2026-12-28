//! The viewer's subtitle style: how it is saved on this device, and the style videox draws text
//! subtitles with.

use serde::{Deserialize, Deserializer, Serialize};
use std::sync::OnceLock;
use videox::{SubtitleAlign, SubtitleColor, SubtitleEdge, SubtitlePosition, SubtitleStyle};

/// How text subtitles look, kept in `config.toml`. Colours are `#RRGGBBAA`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubtitleLook {
    /// Font family, `None` for the one the file asks for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    pub bold: bool,
    /// Letter size against the file's own, `1.0` to keep it.
    pub size: f32,
    pub color: String,
    /// `outline`, `shadow` or `none`.
    pub edge: String,
    pub edge_color: String,
    /// Outline width or shadow depth, as a fraction of the picture's height.
    pub edge_width: f32,
    /// The box behind each line; fully transparent for none.
    pub background: String,
    /// Space under the bottom line, as a fraction of the picture's height.
    pub position: f32,
    /// The centre of each line across the picture, as a fraction of its width.
    pub center: f32,
}

impl Default for SubtitleLook {
    fn default() -> Self {
        Self {
            font: None,
            bold: false,
            size: 1.0,
            color: "#FFFFFFFF".into(),
            edge: "outline".into(),
            edge_color: "#000000FF".into(),
            edge_width: 0.005,
            background: "#00000000".into(),
            position: 0.045,
            center: 0.5,
        }
    }
}

pub const SIZE_RANGE: (f32, f32) = (0.5, 3.0);
pub const EDGE_WIDTH_MAX: f32 = 0.015;
pub const POSITION_MAX: f32 = 0.9;
pub const CENTER_RANGE: (f32, f32) = (0.1, 0.9);

pub const EDGES: [(&str, &str); 3] = [("outline", "Outline"), ("shadow", "Shadow"), ("none", "None")];

/// `#RRGGBB` or `#RRGGBBAA` as `0xRRGGBBAA`.
pub fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.trim().trim_start_matches('#');
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        6 => u32::from_str_radix(hex, 16).ok().map(|rgb| (rgb << 8) | 0xFF),
        8 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

/// `0xRRGGBBAA` as `#RRGGBBAA`.
pub fn hex(rgba: u32) -> String {
    format!("#{rgba:08X}")
}

/// `0xRRGGBBAA` as a CSS colour.
pub fn css(rgba: u32) -> String {
    format!(
        "rgba({}, {}, {}, {:.3})",
        rgba >> 24,
        (rgba >> 16) & 0xFF,
        (rgba >> 8) & 0xFF,
        f64::from(rgba & 0xFF) / 255.0
    )
}

impl SubtitleLook {
    pub fn text_rgba(&self) -> u32 {
        parse_hex(&self.color).unwrap_or(0xFFFF_FFFF)
    }

    pub fn edge_rgba(&self) -> u32 {
        parse_hex(&self.edge_color).unwrap_or(0x0000_00FF)
    }

    pub fn background_rgba(&self) -> u32 {
        parse_hex(&self.background).unwrap_or(0)
    }

    pub fn size(&self) -> f32 {
        if self.size.is_finite() { self.size.clamp(SIZE_RANGE.0, SIZE_RANGE.1) } else { 1.0 }
    }

    pub fn edge_width(&self) -> f32 {
        if self.edge_width.is_finite() { self.edge_width.clamp(0.0, EDGE_WIDTH_MAX) } else { 0.005 }
    }

    pub fn position(&self) -> f32 {
        if self.position.is_finite() { self.position.clamp(0.0, POSITION_MAX) } else { 0.045 }
    }

    pub fn center(&self) -> f32 {
        if self.center.is_finite() {
            self.center.clamp(CENTER_RANGE.0, CENTER_RANGE.1)
        } else {
            0.5
        }
    }

    pub fn edge_kind(&self) -> &'static str {
        EDGES.iter().find(|(v, _)| *v == self.edge).map_or("outline", |(v, _)| *v)
    }

    /// The style videox draws text subtitles with.
    pub fn style(&self) -> SubtitleStyle {
        let pos = self.position();
        let position = if pos > 0.5 {
            // In the upper half anchor to the top so multi-line cues grow downward into the frame.
            SubtitlePosition::Top((1.0 - pos - (16.0 / 288.0) * self.size()).max(0.0))
        } else {
            SubtitlePosition::Bottom(pos)
        };
        SubtitleStyle::default()
            .with_scale(self.size())
            .with_text(SubtitleColor::from_rgba_u32(self.text_rgba()))
            .with_edge(match self.edge_kind() {
                "shadow" => SubtitleEdge::Shadow,
                "none" => SubtitleEdge::None,
                _ => SubtitleEdge::Outline,
            })
            .with_edge_color(SubtitleColor::from_rgba_u32(self.edge_rgba()))
            .with_edge_width(self.edge_width())
            .with_background(SubtitleColor::from_rgba_u32(self.background_rgba()))
            .with_position(Some(position))
            .with_font(self.font.clone().filter(|f| !f.trim().is_empty()))
            .with_bold(self.bold)
            .with_align(SubtitleAlign::CenterAt(self.center()))
    }

    /// A short summary for the player's Style row, as `Inter, 120%`.
    pub fn summary(&self) -> String {
        let font = self.font.as_deref().unwrap_or("File's font");
        format!("{font}, {:.0}%", self.size() * 100.0)
    }
}

/// Reads a saved style, and an invalid one as the default, so a mistake in it never costs the rest
/// of `config.toml`.
pub fn lenient<'de, D: Deserializer<'de>>(de: D) -> Result<SubtitleLook, D::Error> {
    let value = toml::Value::deserialize(de)?;
    Ok(value.try_into().unwrap_or_default())
}

/// The font families installed on this computer, sorted, read once.
pub fn families() -> &'static [String] {
    static FAMILIES: OnceLock<Vec<String>> = OnceLock::new();
    FAMILIES.get_or_init(|| {
        let mut collection = fontique::Collection::new(fontique::CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        let mut names: Vec<String> = collection
            .family_names()
            .filter(|n| !n.starts_with('.'))
            .map(str::to_owned)
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        names
    })
}

/// Hue (0..360), saturation and value (0..1) of `0xRRGGBBAA`, alpha left out.
pub fn to_hsv(rgba: u32) -> (f32, f32, f32) {
    let r = ((rgba >> 24) & 0xFF) as f32 / 255.0;
    let g = ((rgba >> 16) & 0xFF) as f32 / 255.0;
    let b = ((rgba >> 8) & 0xFF) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

/// `0xRRGGBBAA` from hue, saturation, value and an alpha byte.
pub fn from_hsv(h: f32, s: f32, v: f32, alpha: u32) -> u32 {
    let c = v * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let byte = |f: f32| (((f + m) * 255.0).round().clamp(0.0, 255.0)) as u32;
    (byte(r) << 24) | (byte(g) << 16) | (byte(b) << 8) | (alpha & 0xFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colours_and_falls_back_on_an_invalid_style() {
        assert_eq!(parse_hex("#ffe14b"), Some(0xFFE1_4BFF));
        assert_eq!(parse_hex("00000080"), Some(0x0000_0080));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(hex(0xFFE1_4BFF), "#FFE14BFF");
        assert_eq!(css(0x0000_00A6), "rgba(0, 0, 0, 0.651)");

        #[derive(Deserialize)]
        struct Holder {
            #[serde(deserialize_with = "lenient")]
            subtitles: SubtitleLook,
        }
        let invalid: Holder = toml::from_str("[subtitles]\nsize = \"large\"").unwrap();
        assert_eq!(invalid.subtitles, SubtitleLook::default());
        let valid: Holder = toml::from_str("[subtitles]\nsize = 1.5\nfont = \"Inter\"").unwrap();
        assert_eq!(valid.subtitles.size(), 1.5);
        assert_eq!(valid.subtitles.font.as_deref(), Some("Inter"));
    }

    #[test]
    fn round_trips_through_hsv() {
        for rgba in [0xFFE1_4BFF, 0x7FE7_F0FF, 0x0000_00FF, 0xFFFF_FFFF, 0x3366_99FF] {
            let (h, s, v) = to_hsv(rgba);
            assert_eq!(from_hsv(h, s, v, 0xFF), rgba);
        }
    }
}
