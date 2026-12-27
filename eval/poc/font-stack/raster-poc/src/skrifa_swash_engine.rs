//! @trace REQ-PURE-014 — skrifa 0.50.0 + swash combined rasterization candidate.
//!
//! This engine combines skrifa's outline extraction with swash's internal
//! zeno::Mask rasterizer to produce alpha-bitmap glyph output.
//!
//! Honest boundary: swash::Render cannot accept external outline data, so this
//! engine collects the outline from skrifa 0.50.0 and rasterizes it via swash's
//! internal zeno::Mask — producing bitmap output consistent with swash Render while
//! allowing skrifa's hinting and scaling features.
//!
//! Dependency version note: swash = "=0.2.10" requires skrifa >= 0.31.1, <= 0.44,
//! while this crate directly depends on skrifa = "=0.50.0". Cargo will resolve both
//! versions in the lock (0.44 for swash's dependency, 0.50 for this crate).
//! The farm build regenerates Cargo.lock to accommodate both.

use skrifa::{DrawMemory, Font, HintOptions, PathSink, ScalerFont};
use swash::zeno::{Command, Format, Mask, Origin, Point};

use crate::bitmap::{Bitmap, RenderedGlyph};

/// Collects SVG path commands emitted by an outline drawn through skrifa.
struct CommandCollector(Vec<Command>);

impl CommandCollector {
    fn new() -> Self {
        CommandCollector(Vec::new())
    }

    fn commands(&self) -> &[Command] {
        &self.0
    }
}

impl PathSink for CommandCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Command::MoveTo(Point::new(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Command::LineTo(Point::new(x, y)));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0
            .push(Command::QuadTo(Point::new(cx0, cy0), Point::new(x, y)));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.push(Command::CurveTo(
            Point::new(cx0, cy0),
            Point::new(cx1, cy1),
            Point::new(x, y),
        ));
    }
    fn close(&mut self) {
        self.0.push(Command::Close);
    }
}

/// Rasterization engine combining skrifa outlines with swash zeno rasterization.
pub struct SkrifaSwashEngine {
    bytes: Vec<u8>,
}

impl SkrifaSwashEngine {
    /// Validates that the font bytes are a TrueType/OpenType font.
    pub fn new(bytes: Vec<u8>) -> Result<Self, String> {
        let _font = Font::new(bytes.clone(), 0)
            .ok_or_else(|| "skrifa cannot parse the font".to_string())?;
        Ok(SkrifaSwashEngine { bytes })
    }

    pub fn font_len(&self) -> usize {
        self.bytes.len()
    }

    /// Renders one glyph with an alpha mask.
    ///
    /// `hint` selects skrifa's hinted outline instance; swash renders with
    /// zeno's bottom-left origin, so `placement.top` is the baseline-to-top distance
    /// used by FreeType's `bitmap_top`.
    ///
    /// Honest boundary: swash::Render cannot accept external outline data. This
    /// engine collects the outline from skrifa 0.50.0 and rasterizes it via swash's
    /// internal zeno::Mask — producing output consistent with swash Render while
    /// allowing skrifa's hinting and scaling features.
    pub fn render(&mut self, ch: char, ppem: u16, hint: bool) -> Result<RenderedGlyph, String> {
        let font = Font::new(self.bytes.clone(), 0)
            .ok_or_else(|| "skrifa cannot parse the font".to_string())?;

        let glyph_id = font.charmap().map_unicode(ch).ok_or_else(|| {
            format!(
                "character U+{:04X} has no glyph in the skrifa charmap",
                ch as u32
            )
        })?;

        let scaler = if hint {
            ScalerFont::hinted(font, ppem as f32, HintOptions::interpreter())
        } else {
            ScalerFont::force_unhinted(font, Some(ppem as f32))
        };

        let outline = scaler.outline(glyph_id).ok_or_else(|| {
            format!(
                "skrifa produced no outline for glyph {} at ppem {}",
                glyph_id, ppem
            )
        })?;

        let mut collector = CommandCollector::new();
        outline
            .draw(DrawMemory::Scratch, &mut collector)
            .map_err(|e| format!("skrifa outline draw error for glyph {}: {}", glyph_id, e))?;

        // Rasterize collected commands using zeno::Mask (same rasterizer as Render).
        // Mirror swash::Render: prime the mask size through `inspect` before
        // filling the buffer. `Mask::placement` computes the bottom-left `top` as
        // `-offset.y + self.height`, and `self.height` stays zero until the size
        // is established (zeno 0.3.3 mask.rs:219-251); calling `Mask::render()`
        // directly reports `top` as the bottom edge instead of the top edge.
        let mut mask = Mask::new(collector.commands());
        mask.origin(Origin::BottomLeft);
        mask.format(Format::Alpha);

        let mut buf = Vec::new();
        mask.inspect(|format, width, height| {
            buf.resize(format.buffer_size(width, height), 0);
        });
        let placement = mask.render_into(&mut buf, None);

        let width = placement.width as usize;
        let height = placement.height as usize;
        if buf.len() != width * height {
            return Err(format!(
                "zeno mask shape {}x{} does not match {} bytes",
                width,
                height,
                buf.len()
            ));
        }
        let bitmap = Bitmap::new(
            placement.left,
            placement.top,
            width,
            height,
            buf,
        )?;
        Ok(RenderedGlyph {
            glyph_id: glyph_id.to_u32(),
            bitmap,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bytes_that_are_not_a_font() {
        assert!(SkrifaSwashEngine::new(vec![0u8; 8]).is_err());
    }

    #[test]
    fn rejects_non_sfnt_bytes() {
        assert!(SkrifaSwashEngine::new(b"not a font".to_vec()).is_err());
    }
}