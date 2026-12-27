//! @trace REQ-PURE-014 — swash outline rasterization candidate.

use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;
use swash::FontRef;

use crate::bitmap::{Bitmap, RenderedGlyph};

pub struct SwashEngine {
    bytes: Vec<u8>,
}

impl SwashEngine {
    pub fn new(bytes: Vec<u8>) -> Result<Self, String> {
        // Validate now: swash parses the table directory only, but a bad file
        // must fail here rather than at the first render.
        FontRef::from_index(&bytes, 0).ok_or_else(|| "swash cannot parse the font".to_string())?;
        Ok(SwashEngine { bytes })
    }

    pub fn font_len(&self) -> usize {
        self.bytes.len()
    }

    /// Renders one glyph with an alpha mask. `hint` selects skrifa's hinted
    /// outline instance; swash renders with zeno's bottom-left origin, so
    /// `placement.top` is the baseline-to-top distance used by FreeType's
    /// `bitmap_top`.
    pub fn render(&mut self, ch: char, ppem: u16, hint: bool) -> Result<RenderedGlyph, String> {
        let font = FontRef::from_index(&self.bytes, 0)
            .ok_or_else(|| "swash cannot parse the font".to_string())?;
        let glyph_id = font.charmap().map(ch);
        if glyph_id == 0 {
            return Err(format!(
                "character U+{:04X} has no glyph in the swash charmap",
                ch as u32
            ));
        }
        let mut context = ScaleContext::new();
        let mut scaler = context.builder(font).size(ppem as f32).hint(hint).build();
        const SOURCES: &[Source] = &[Source::Outline];
        let mut render = Render::new(SOURCES);
        render.format(Format::Alpha);
        let image = render
            .render(&mut scaler, glyph_id)
            .ok_or_else(|| format!("swash produced no outline image for U+{:04X}", ch as u32))?;
        let width = image.placement.width as usize;
        let height = image.placement.height as usize;
        if image.data.len() != width.saturating_mul(height) {
            return Err(format!(
                "swash mask shape {width}x{height} does not match {} bytes",
                image.data.len()
            ));
        }
        let bitmap = Bitmap::new(
            image.placement.left,
            image.placement.top,
            width,
            height,
            image.data,
        )?;
        Ok(RenderedGlyph {
            glyph_id: glyph_id as u32,
            bitmap,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bytes_that_are_not_a_font() {
        assert!(SwashEngine::new(vec![0u8; 8]).is_err());
    }
}
