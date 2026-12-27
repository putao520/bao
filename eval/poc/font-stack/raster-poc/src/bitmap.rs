//! @trace REQ-PURE-014 — canonical glyph bitmap and ABGR byte carrier.
//!
//! Every engine result is normalized to the same shape before comparison:
//! - `left`: horizontal distance from the pen origin to the bitmap's left edge.
//! - `top`: vertical distance from the baseline up to the bitmap's top edge
//!   (the same convention as FreeType's `bitmap_top`).
//! - `coverage`: one byte per pixel, rows top-to-bottom, tightly packed.
//!
//! FreeType stores `pitch` bytes per row and may use a negative pitch; the
//! normalization copies row by row so the canonical buffer is always tightly
//! packed with row 0 at the top. The ABGR carrier is the canonical byte
//! sequence used for hashing and byte-level diff; PNG output uses the RGBA
//! channel order required by the PNG encoder.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedGlyph {
    pub glyph_id: u32,
    pub bitmap: Bitmap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub coverage: Vec<u8>,
    /// Original FreeType pitch when the bitmap came from that engine; the
    /// sign is kept so up-flow (negative pitch) is provenance, not silently
    /// flipped. Other engines store `None` (tightly packed output).
    pub source_pitch: Option<i32>,
    /// `down` for positive pitch, `up` for negative pitch, `tight-packed`
    /// for engines whose output has no pitch concept.
    pub source_flow: &'static str,
}

impl Bitmap {
    pub fn new(
        left: i32,
        top: i32,
        width: usize,
        height: usize,
        coverage: Vec<u8>,
    ) -> Result<Self, String> {
        let Some(area) = width.checked_mul(height) else {
            return Err("bitmap dimensions overflow".to_string());
        };
        if coverage.len() != area {
            return Err(format!(
                "bitmap shape {width}x{height} does not match {} coverage bytes",
                coverage.len()
            ));
        }
        Ok(Bitmap {
            left,
            top,
            width,
            height,
            coverage,
            source_pitch: None,
            source_flow: "tight-packed",
        })
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Records the source pitch and its flow direction without altering the
    /// normalized top-down coverage buffer.
    pub fn with_source_pitch(mut self, pitch: i32) -> Self {
        self.source_pitch = Some(pitch);
        self.source_flow = if pitch < 0 { "up" } else { "down" };
        self
    }

    /// Canonical ABGR8888 buffer: pixel bytes are `[a, b, g, r]`, and the
    /// coverage mask is carried in every channel so that a byte diff is
    /// exactly a coverage diff.
    pub fn abgr(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.coverage.len() * 4);
        for &coverage in &self.coverage {
            out.extend_from_slice(&[coverage, coverage, coverage, coverage]);
        }
        out
    }

    /// RGBA8888 buffer for the PNG encoder. The PNG encoder consumes the
    /// channels in R,G,B,A order; the coverage mask is written to R, G and B
    /// with A fixed at 255 so the exported image is the coverage mask.
    pub fn rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.coverage.len() * 4);
        for &coverage in &self.coverage {
            out.extend_from_slice(&[coverage, coverage, coverage, 255]);
        }
        out
    }

    pub fn sha256(&self) -> String {
        sha256_hex(&self.abgr())
    }

    pub fn write_png(&self, path: &Path) -> Result<(), String> {
        if self.is_empty() {
            return Err("empty bitmap has no PNG representation".to_string());
        }
        let file = File::create(path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
        let writer = BufWriter::new(file);
        let mut encoder = png::Encoder::new(writer, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("PNG header for {}: {error}", path.display()))?;
        writer
            .write_image_data(&self.rgba())
            .map_err(|error| format!("PNG data for {}: {error}", path.display()))?;
        Ok(())
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Fixed canvas into which engine bitmaps are blitted by their baseline
/// placement. Two bitmaps can only be compared after this alignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    pub origin_left: i32,
    pub origin_top: i32,
    pub width: usize,
    pub height: usize,
    pub coverage: Vec<u8>,
}

impl Canvas {
    pub fn from_bitmap(bitmap: &Bitmap) -> Self {
        Canvas {
            origin_left: bitmap.left,
            origin_top: bitmap.top,
            width: bitmap.width,
            height: bitmap.height,
            coverage: bitmap.coverage.clone(),
        }
    }

    pub fn union(bitmaps: &[&Bitmap]) -> Canvas {
        let mut min_left = 0;
        let mut max_top = 0;
        let mut max_right = 0;
        let mut min_bottom = 0;
        let mut first = true;
        for bitmap in bitmaps {
            let right = bitmap.left + bitmap.width as i32;
            let bottom = bitmap.top - bitmap.height as i32;
            if first {
                min_left = bitmap.left;
                max_top = bitmap.top;
                max_right = right;
                min_bottom = bottom;
                first = false;
            } else {
                min_left = min_left.min(bitmap.left);
                max_top = max_top.max(bitmap.top);
                max_right = max_right.max(right);
                min_bottom = min_bottom.min(bottom);
            }
        }
        let width = (max_right - min_left).max(0) as usize;
        let height = (max_top - min_bottom).max(0) as usize;
        Canvas {
            origin_left: min_left,
            origin_top: max_top,
            width,
            height,
            coverage: vec![0; width.saturating_mul(height)],
        }
    }

    pub fn blit(&mut self, bitmap: &Bitmap) -> Result<(), String> {
        if bitmap.is_empty() {
            return Ok(());
        }
        let x0 = (bitmap.left - self.origin_left) as usize;
        let y0 = (self.origin_top - bitmap.top) as usize;
        if x0 + bitmap.width > self.width || y0 + bitmap.height > self.height {
            return Err("bitmap does not fit the aligned canvas".to_string());
        }
        for row in 0..bitmap.height {
            let src_start = row * bitmap.width;
            let dst_start = (y0 + row) * self.width + x0;
            self.coverage[dst_start..dst_start + bitmap.width]
                .copy_from_slice(&bitmap.coverage[src_start..src_start + bitmap.width]);
        }
        Ok(())
    }

    pub fn abgr(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.coverage.len() * 4);
        for &coverage in &self.coverage {
            out.extend_from_slice(&[coverage, coverage, coverage, coverage]);
        }
        out
    }

    pub fn sha256(&self) -> String {
        sha256_hex(&self.abgr())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PixelDiff {
    pub differing_bytes: usize,
    pub total_bytes: usize,
    pub max_channel_delta: u8,
    pub differing_pixels: usize,
    /// Index of the first differing pixel in row-major order, so a registered
    /// difference can be located without shipping the whole buffer.
    pub first_differing_pixel: Option<usize>,
}

pub fn compare_canvases(oracle: &Canvas, candidate: &Canvas) -> Result<Option<PixelDiff>, String> {
    if oracle.width != candidate.width
        || oracle.height != candidate.height
        || oracle.origin_left != candidate.origin_left
        || oracle.origin_top != candidate.origin_top
    {
        return Err("canvases do not share the same extent and baseline origin".to_string());
    }
    let expected = oracle
        .width
        .checked_mul(oracle.height)
        .ok_or_else(|| "canvas dimensions overflow".to_string())?;
    if oracle.coverage.len() != expected || candidate.coverage.len() != expected {
        return Err("canvas byte length does not match dimensions".to_string());
    }
    let oracle_abgr = oracle.abgr();
    let candidate_abgr = candidate.abgr();
    let mut differing_bytes = 0usize;
    let mut differing_pixels = 0usize;
    let mut max_channel_delta = 0u8;
    let mut first_differing_pixel = None;
    for (pixel_index, (left, right)) in oracle_abgr
        .chunks_exact(4)
        .zip(candidate_abgr.chunks_exact(4))
        .enumerate()
    {
        let mut changed = false;
        for (&a, &b) in left.iter().zip(right) {
            if a != b {
                changed = true;
                differing_bytes += 1;
                max_channel_delta = max_channel_delta.max(a.abs_diff(b));
            }
        }
        if changed {
            differing_pixels += 1;
            if first_differing_pixel.is_none() {
                first_differing_pixel = Some(pixel_index);
            }
        }
    }
    if differing_bytes == 0 {
        Ok(None)
    } else {
        Ok(Some(PixelDiff {
            differing_bytes,
            total_bytes: oracle_abgr.len(),
            max_channel_delta,
            differing_pixels,
            first_differing_pixel,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Bitmap {
        Bitmap::new(1, 10, 2, 2, vec![0, 255, 255, 0]).expect("sample bitmap")
    }

    #[test]
    fn single_byte_mutation_is_detected() {
        let reference = Canvas::from_bitmap(&sample());
        let mut mutated = sample();
        mutated.coverage[0] = 1;
        let mutated = Canvas::from_bitmap(&mutated);
        let diff = compare_canvases(&reference, &mutated)
            .expect("same shape")
            .expect("difference");
        assert_eq!(diff.differing_pixels, 1);
        assert!(diff.differing_bytes >= 1);
        assert_eq!(diff.max_channel_delta, 1);
    }

    #[test]
    fn placement_shift_is_detected() {
        let reference = Canvas::from_bitmap(&sample());
        let mut shifted = sample();
        shifted.left += 1;
        let shifted = Canvas::from_bitmap(&shifted);
        assert!(compare_canvases(&reference, &shifted).is_err());
    }

    #[test]
    fn shape_mismatch_is_an_error_not_an_equality() {
        let reference = Canvas::from_bitmap(&sample());
        let other = Bitmap::new(1, 10, 3, 2, vec![0; 6]).expect("other bitmap");
        assert!(compare_canvases(&reference, &Canvas::from_bitmap(&other)).is_err());
    }

    #[test]
    fn bitmap_rejects_inconsistent_coverage_length() {
        assert!(Bitmap::new(0, 0, 2, 2, vec![0, 1]).is_err());
    }
}
