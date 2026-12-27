//! @trace REQ-PURE-014 — fontdue scan-conversion candidate.
//!
//! fontdue has a single rasterization path: `rasterize_indexed` parses the
//! outline and scan-converts it without a TrueType hinting program. That is a
//! property of this candidate, not an error; the judge records it in the
//! hinting registry and pairs fontdue with FreeType's `FT_LOAD_NO_HINTING`.

use fontdue::{Font, FontSettings};

use crate::bitmap::{Bitmap, RenderedGlyph};

pub struct FontdueEngine {
    bytes: Vec<u8>,
}

impl FontdueEngine {
    pub fn new(bytes: Vec<u8>) -> Result<Self, String> {
        // Validate the parse once. `scale` is chosen per render because it is
        // a FontSettings field frozen at construction time.
        Font::from_bytes(&bytes[..], font_settings(16.0))
            .map_err(|error| format!("fontdue cannot parse the font: {error}"))?;
        Ok(FontdueEngine { bytes })
    }

    pub fn font_len(&self) -> usize {
        self.bytes.len()
    }

    /// Renders one glyph with fontdue's coverage rasterizer.
    pub fn render(&mut self, ch: char, ppem: u16) -> Result<RenderedGlyph, String> {
        let font = Font::from_bytes(&self.bytes[..], font_settings(ppem as f32))
            .map_err(|error| format!("fontdue cannot parse the font: {error}"))?;
        let glyph_id = font.lookup_glyph_index(ch);
        if glyph_id == 0 {
            return Err(format!(
                "character U+{:04X} has no glyph in the fontdue charmap",
                ch as u32
            ));
        }
        let (metrics, coverage) = font.rasterize_indexed(glyph_id, ppem as f32);
        let width = metrics.width;
        let height = metrics.height;
        if coverage.len() != width.saturating_mul(height) {
            return Err(format!(
                "fontdue bitmap shape {width}x{height} does not match {} bytes",
                coverage.len()
            ));
        }
        // fontdue's `ymin` is the bottom-most edge above the baseline, so the
        // top edge is `ymin + height`, matching FreeType's `bitmap_top`.
        let top = metrics.ymin + height as i32;
        let bitmap = Bitmap::new(metrics.xmin, top, width, height, coverage)?;
        Ok(RenderedGlyph {
            glyph_id: glyph_id as u32,
            bitmap,
        })
    }
}

fn font_settings(scale: f32) -> FontSettings {
    FontSettings {
        collection_index: 0,
        scale,
        // Substitution glyphs are not needed for a single indexed glyph and
        // would make the glyph geometry depend on the GSUB table.
        load_substitutions: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bytes_that_are_not_a_font() {
        assert!(FontdueEngine::new(vec![0u8; 8]).is_err());
    }
}
