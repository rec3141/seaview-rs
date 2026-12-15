//! Residue palettes affect display only, independently of the consensus calling mode.
use crate::{
    chrome::{Palette, rgb},
    grid::swatch,
    settings::Preferences,
};
use eframe::egui::*;
use seaview::consensus::SYMBOLS;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scheme {
    #[default]
    Modern,
    Classic,
    Spectrum,
    Blends,
    Contrast,
}
impl Scheme {
    pub const ALL: [Self; 5] = [
        Self::Modern,
        Self::Classic,
        Self::Spectrum,
        Self::Blends,
        Self::Contrast,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Modern => "Modern / custom",
            Self::Classic => "SeaView 5.1",
            Self::Spectrum => "IUPAC spectrum",
            Self::Blends => "IUPAC blends",
            Self::Contrast => "IUPAC contrast",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Modern => "Modern",
            Self::Classic => "SeaView 5.1",
            Self::Spectrum => "Spectrum",
            Self::Blends => "Blends",
            Self::Contrast => "Contrast",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Modern => "Customize the four nucleotide colors below.",
            Self::Classic => {
                "Original SeaView DNA, RNA and protein colors. Ambiguity codes are neutral."
            }
            Self::Spectrum => "IUPAC spectrum gives each ambiguity code its own hue.",
            Self::Blends => "IUPAC blends average the SeaView colors of the possible bases.",
            Self::Contrast => {
                "IUPAC contrast uses blue, orange, green and pink for the four bases."
            }
        }
    }
    fn dna(self, b: u8) -> Option<Color32> {
        let b = if b == b'U' { b'T' } else { b };
        let mask = SYMBOLS.iter().position(|&c| c == b)?;
        if mask == 0 {
            return None;
        }
        // SeaView 5.1 seaview.cxx, dnacolors and get_color_for_base.
        const CLASSIC: [u32; 4] = [0xff0000, 0x00ff00, 0xffff00, 0x0000ff];
        match self {
            Self::Modern => None,
            Self::Classic => mask
                .is_power_of_two()
                .then(|| rgb(CLASSIC[mask.trailing_zeros() as usize])),
            Self::Blends => {
                let mut sum = [0u16; 3];
                for (bit, base) in CLASSIC.into_iter().enumerate() {
                    if mask & (1 << bit) != 0 {
                        for (total, channel) in sum.iter_mut().zip(rgb(base).to_array()) {
                            *total += channel as u16;
                        }
                    }
                }
                let [r, g, b] = sum.map(|x| x.div_ceil(mask.count_ones() as u16) as u8);
                Some(Color32::from_rgb(r, g, b))
            }
            // Entries follow the four-bit IUPAC set order in consensus::SYMBOLS.
            Self::Spectrum => Some(rgb([
                0, 0x45ce91, 0x5496f7, 0x12adbd, 0xffc745, 0x9cd152, 0x6d77ef, 0x90d4e9, 0xfa7188,
                0xe883ba, 0xb484eb, 0xf0afd2, 0xf89146, 0xe3cd94, 0xb6a6d9, 0xb4bfcb,
            ][mask])),
            Self::Contrast => Some(rgb([
                0, 0x0072b2, 0xe69f00, 0x9572b5, 0x009e73, 0x56b4e9, 0xf0e442, 0xa4e3c3, 0xcc79a7,
                0x684882, 0xd55e00, 0xffcf94, 0x144c58, 0x8ea6ce, 0x976332, 0xd0d3d5,
            ][mask])),
        }
    }
}

// SeaView 5.1 seaview.cxx, def_stdcolorgroups and def_protcolors_rgb.
fn protein_color(b: u8) -> Option<Color32> {
    Some(rgb(match b {
        b'K' | b'R' => 0xe63319,
        b'A' | b'F' | b'I' | b'L' | b'M' | b'V' | b'W' => 0x1980e6,
        b'N' | b'Q' | b'S' | b'T' => 0x19cc19,
        b'H' | b'Y' => 0x19b3b3,
        b'C' => 0xe68080,
        b'D' | b'E' => 0xcc4dcc,
        b'P' => 0xcccc00,
        b'G' => 0xe6994d,
        _ => return None,
    }))
}

fn luminance(c: Color32) -> f32 {
    let [r, g, b, _] = Rgba::from(c).to_array();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn ink(color: Color32, surface: Color32) -> Color32 {
    let bg = luminance(surface) + 0.05;
    let mut c = color;
    for _ in 0..12 {
        let ratio = (luminance(c) + 0.05) / bg;
        if ratio.max(1. / ratio) >= 4.5 {
            break;
        }
        let [r, g, b, _] = c
            .to_array()
            .map(|x| ((x as u16 * 4 + if bg < 0.23 { 255 } else { 0 }) / 5) as u8);
        c = Color32::from_rgb(r, g, b)
    }
    c
}

type Pair = (Color32, Color32);
fn colors(b: u8, protein: bool, p: &Palette, prefs: &Preferences) -> Pair {
    let scheme = prefs.scheme;
    let hue = if protein {
        (scheme == Scheme::Classic)
            .then(|| protein_color(b))
            .flatten()
    } else {
        scheme.dna(b)
    };
    if let Some(color) = hue {
        if !prefs.tiles {
            return (p.surface, ink(color, p.surface));
        }
        return (
            color,
            if luminance(color) > 0.179 {
                Color32::BLACK
            } else {
                Color32::WHITE
            },
        );
    }
    let index = if protein && scheme != Scheme::Classic {
        match b {
            b'K' | b'R' => 1,
            b'D' | b'E' => 3,
            b'G' | b'P' => 2,
            b'S' | b'T' | b'N' | b'Q' => 0,
            b'A' | b'F' | b'I' | b'L' | b'M' | b'V' => 4,
            b'H' | b'Y' | b'W' | b'C' => 5,
            _ => 6,
        }
    } else if !protein && scheme == Scheme::Modern {
        match b {
            b'A' => prefs.palette[0],
            b'C' => prefs.palette[1],
            b'G' => prefs.palette[2],
            b'T' | b'U' => prefs.palette[3],
            _ => 6,
        }
    } else {
        6
    };
    let (bg, fg) = swatch(index, p);
    if prefs.tiles {
        (bg, fg)
    } else {
        (p.surface, fg)
    }
}

/// Cache color conversion and contrast calculations once per alphabet per frame.
pub struct Table {
    letters: [Pair; 26],
    other: Pair,
}
impl Table {
    pub fn new(protein: bool, p: &Palette, prefs: &Preferences) -> Self {
        Self {
            letters: std::array::from_fn(|i| colors(b'A' + i as u8, protein, p, prefs)),
            other: (p.bg, p.muted),
        }
    }
    pub fn get(&self, b: u8) -> Pair {
        self.letters
            .get(b.to_ascii_uppercase().wrapping_sub(b'A') as usize)
            .copied()
            .unwrap_or(self.other)
    }
}
pub fn inspector(b: u8, p: &Palette, prefs: &Preferences) -> Color32 {
    prefs
        .scheme
        .dna(b)
        .map(|c| ink(c, p.bg))
        .unwrap_or_else(|| colors(b, false, p, prefs).1)
}

pub fn legend(ui: &mut Ui, p: &Palette, prefs: &Preferences, protein: bool) {
    let letters: &[u8] = if protein {
        b"KR AFILMVW NQST HY C DE P G"
    } else {
        b"ACGTURYSWKMBDHVN"
    };
    let table = Table::new(protein, p, prefs);
    let width = (ui.available_width() / letters.len() as f32).min(30.);
    let (area, _) = ui.allocate_exact_size(vec2(width * letters.len() as f32, 28.), Sense::hover());
    for (i, &letter) in letters.iter().enumerate() {
        if letter == b' ' {
            continue;
        }
        let rect =
            Rect::from_min_size(area.min + vec2(width * i as f32, 0.), vec2(width - 2., 28.));
        let (bg, fg) = table.get(letter);
        ui.painter().rect_filled(rect, 4, bg);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            letter as char,
            FontId::monospace(15.),
            fg,
        );
        if !protein {
            let mask = if letter == b'U' {
                8
            } else {
                SYMBOLS.iter().position(|&c| c == letter).unwrap()
            };
            let bases: String = "ACGT"
                .chars()
                .enumerate()
                .filter_map(|(j, c)| (mask & (1 << j) != 0).then_some(c))
                .collect();
            ui.interact(rect, ui.id().with(letter), Sense::hover())
                .on_hover_text(format!("{} = {}", letter as char, bases));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::palette;

    #[test]
    fn classic_matches_seaview_nucleotides_and_protein_groups() {
        for (b, value) in b"ACGTU"
            .iter()
            .zip([0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0x0000ff])
        {
            assert_eq!(Scheme::Classic.dna(*b), Some(rgb(value)));
        }
        for b in b"-RYSWKMBDHVN?" {
            assert!(Scheme::Classic.dna(*b).is_none())
        }
        for (letters, c) in [
            ("KR", 0xe63319),
            ("AFILMVW", 0x1980e6),
            ("NQST", 0x19cc19),
            ("HY", 0x19b3b3),
            ("C", 0xe68080),
            ("DE", 0xcc4dcc),
            ("P", 0xcccc00),
            ("G", 0xe6994d),
        ] {
            for b in letters.bytes() {
                assert_eq!(protein_color(b), Some(rgb(c)))
            }
        }
        assert_eq!(Scheme::Blends.dna(b'R'), Some(rgb(0xff8000)));
        assert_eq!(Scheme::Blends.dna(b'Y'), Some(rgb(0x008080)));
    }

    #[test]
    fn iupac_palettes_cover_all_codes_with_legible_text() {
        for scheme in [Scheme::Blends, Scheme::Contrast, Scheme::Spectrum] {
            let unique: std::collections::HashSet<_> = SYMBOLS[1..]
                .iter()
                .map(|&b| scheme.dna(b).unwrap())
                .collect();
            assert_eq!(unique.len(), 15);
            for dark in [true, false] {
                for tiles in [true, false] {
                    let p = palette(dark);
                    let prefs = Preferences {
                        scheme,
                        tiles,
                        ..Default::default()
                    };
                    let table = Table::new(false, &p, &prefs);
                    assert_eq!(table.get(b'u'), table.get(b'T'));
                    for &b in &SYMBOLS[1..] {
                        let (bg, fg) = table.get(b);
                        assert_eq!(table.get(b.to_ascii_lowercase()), (bg, fg));
                        let ratio = (luminance(fg) + 0.05) / (luminance(bg) + 0.05);
                        assert!(ratio.max(1. / ratio) >= 4.5, "{scheme:?} {}", b as char);
                    }
                }
            }
        }
    }
}
