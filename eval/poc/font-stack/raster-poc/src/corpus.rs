//! @trace REQ-PURE-014 — glyph rasterization corpus.
//!
//! One glyph per case at several pixel sizes. Characters are chosen so that
//! outline geometry differs in kind: stems, bowls, diagonals, counters,
//! descenders, composite contours and CJK strokes.

use crate::fonts::FontId;

pub struct RasterCase {
    pub id: &'static str,
    pub font: FontId,
    pub ch: char,
    pub note: &'static str,
}

pub static CASES: &[RasterCase] = &[
    RasterCase {
        id: "sans_stem_H",
        font: FontId::Sans,
        ch: 'H',
        note: "vertical stems and horizontal bar",
    },
    RasterCase {
        id: "sans_bowl_O",
        font: FontId::Sans,
        ch: 'O',
        note: "closed bowl: interior counter coverage",
    },
    RasterCase {
        id: "sans_diagonal_A",
        font: FontId::Sans,
        ch: 'A',
        note: "diagonals and apex",
    },
    RasterCase {
        id: "sans_round_e",
        font: FontId::Sans,
        ch: 'e',
        note: "small round shape with counter",
    },
    RasterCase {
        id: "sans_descender_g",
        font: FontId::Sans,
        ch: 'g',
        note: "descender below the baseline",
    },
    RasterCase {
        id: "sans_ascender_f",
        font: FontId::Sans,
        ch: 'f',
        note: "ascender and terminal",
    },
    RasterCase {
        id: "sans_thin_i",
        font: FontId::Sans,
        ch: 'i',
        note: "single thin stem: most hinting-sensitive",
    },
    RasterCase {
        id: "sans_serif_l",
        font: FontId::Sans,
        ch: 'l',
        note: "single stem without serifs",
    },
    RasterCase {
        id: "sans_curve_S",
        font: FontId::Sans,
        ch: 'S',
        note: "double curve without straight stems",
    },
    RasterCase {
        id: "sans_composite_Aacute",
        font: FontId::Sans,
        ch: '\u{00C1}',
        note: "precomposed accented glyph (composite contours)",
    },
    RasterCase {
        id: "serif_serifed_n",
        font: FontId::Serif,
        ch: 'n',
        note: "serifed stem and arch",
    },
    RasterCase {
        id: "serif_contrast_R",
        font: FontId::Serif,
        ch: 'R',
        note: "high stroke contrast",
    },
    RasterCase {
        id: "serif_hebrew_alef",
        font: FontId::Serif,
        ch: '\u{05D0}',
        note: "Hebrew letter with diagonal strokes",
    },
    RasterCase {
        id: "serif_arabic_beh",
        font: FontId::Serif,
        ch: '\u{0628}',
        note: "Arabic isolated form",
    },
    RasterCase {
        id: "cjk_kanji",
        font: FontId::Cjk,
        ch: '\u{6F22}',
        note: "dense CJK glyph",
    },
    RasterCase {
        id: "cjk_kana",
        font: FontId::Cjk,
        ch: '\u{304B}',
        note: "hiragana with curve and cross stroke",
    },
];

/// Pixel sizes (pixels per em) exercised for every case.
pub static SIZES: &[u16] = &[8, 12, 16, 24, 32, 48];
