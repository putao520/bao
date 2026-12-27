//! @trace REQ-PURE-014 — pixel and placement verdicts plus the hinting
//! difference registry.
//!
//! The judge never substitutes a missing engine value with zero or with a
//! presumed equality: a render failure is recorded as `render_error`, a shape
//! difference as `shape_mismatch`, and only byte-identical aligned canvases
//! with equal placement are reported as `identical`.

use std::path::PathBuf;

use serde::Serialize;

use crate::bitmap::{compare_canvases, Bitmap, Canvas, PixelDiff};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderIdentity {
    pub case_id: String,
    pub font_sha256: String,
    pub ppem: u16,
    pub glyph: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PngOutput {
    NotRequested,
    EmptyBitmap,
    Written { path: PathBuf },
    Failed { path: PathBuf, error: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct RenderVariant {
    pub engine: &'static str,
    pub hinting: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineRender {
    #[serde(flatten)]
    pub identity: RenderIdentity,
    pub engine: &'static str,
    pub hinting: &'static str,
    pub glyph_id: u32,
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub bitmap_sha256: String,
    pub source_pitch: Option<i32>,
    pub source_flow: &'static str,
    pub png: PngOutput,
    #[serde(skip)]
    pub bitmap: Bitmap,
    #[serde(skip)]
    pub canvas: Option<Canvas>,
    pub canvas_sha256: Option<String>,
}

impl EngineRender {
    pub fn new(
        identity: &RenderIdentity,
        engine: &'static str,
        hinting: &'static str,
        glyph_id: u32,
        bitmap: Bitmap,
    ) -> Self {
        let bitmap_sha256 = bitmap.sha256();
        let left = bitmap.left;
        let top = bitmap.top;
        let width = bitmap.width;
        let height = bitmap.height;
        let source_pitch = bitmap.source_pitch;
        let source_flow = bitmap.source_flow;
        EngineRender {
            identity: identity.clone(),
            engine,
            hinting,
            glyph_id,
            left,
            top,
            width,
            height,
            bitmap_sha256,
            source_pitch,
            source_flow,
            png: PngOutput::NotRequested,
            bitmap,
            canvas: None,
            canvas_sha256: None,
        }
    }

    pub fn variant(&self) -> RenderVariant {
        RenderVariant {
            engine: self.engine,
            hinting: self.hinting,
        }
    }

    /// Blits this bitmap into the shared aligned canvas. An empty glyph still
    /// receives an (empty) canvas so that the shape comparison is explicit.
    pub fn align(&mut self, union: &Canvas) -> Result<(), String> {
        let mut canvas = union.clone();
        canvas.blit(&self.bitmap)?;
        self.canvas_sha256 = Some(canvas.sha256());
        self.canvas = Some(canvas);
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PairResult {
    pub case_id: String,
    pub font_sha256: String,
    pub ppem: u16,
    pub glyph: String,
    pub oracle: String,
    pub candidate: String,
    /// `(case_id, font_sha256, ppem, glyph, engine, hinting)` identifies the
    /// corresponding report render exactly; None indicates a missing render.
    pub oracle_render: Option<RenderVariant>,
    pub candidate_render: Option<RenderVariant>,
    pub placement_equal: bool,
    pub shape_equal: bool,
    pub verdict: &'static str,
    pub pixel_diff: Option<PixelDiff>,
    pub error: Option<String>,
}

fn pair_name(render: &EngineRender) -> String {
    format!("{}({})", render.engine, render.hinting)
}

pub fn compare_pair(
    case_id: &str,
    font_sha256: &str,
    ppem: u16,
    oracle: &EngineRender,
    candidate: &EngineRender,
) -> PairResult {
    let mut result = PairResult {
        case_id: case_id.to_string(),
        font_sha256: font_sha256.to_string(),
        ppem,
        glyph: oracle.identity.glyph.clone(),
        oracle: pair_name(oracle),
        candidate: pair_name(candidate),
        oracle_render: Some(oracle.variant()),
        candidate_render: Some(candidate.variant()),
        placement_equal: oracle.left == candidate.left && oracle.top == candidate.top,
        shape_equal: oracle.width == candidate.width && oracle.height == candidate.height,
        verdict: "identical",
        pixel_diff: None,
        error: None,
    };
    // 配对两侧必须来自同一 case/font/ppem/glyph,且与调用方身份一致;
    // 否则哈希联表会把像素差异绑到错误的 case 上。
    let identity_consistent = oracle.identity.case_id == case_id
        && candidate.identity.case_id == case_id
        && oracle.identity.font_sha256 == font_sha256
        && candidate.identity.font_sha256 == font_sha256
        && oracle.identity.ppem == ppem
        && candidate.identity.ppem == ppem
        && oracle.identity.glyph == candidate.identity.glyph;
    if !identity_consistent {
        // The shared pair identity cannot safely identify either render.
        result.oracle_render = None;
        result.candidate_render = None;
        result.verdict = "identity_mismatch";
        result.error = Some(format!(
            "render identity mismatch: oracle {}/{}/{}/{} candidate {}/{}/{}/{} invocation {}/{}/{}",
            oracle.identity.case_id,
            oracle.identity.font_sha256,
            oracle.identity.ppem,
            oracle.identity.glyph,
            candidate.identity.case_id,
            candidate.identity.font_sha256,
            candidate.identity.ppem,
            candidate.identity.glyph,
            case_id,
            font_sha256,
            ppem
        ));
        return result;
    }
    let (Some(oracle_canvas), Some(candidate_canvas)) = (&oracle.canvas, &candidate.canvas) else {
        result.verdict = "render_error";
        result.error = Some("aligned canvas missing for one engine".to_string());
        return result;
    };
    match compare_canvases(oracle_canvas, candidate_canvas) {
        Ok(diff) => {
            result.pixel_diff = diff;
            result.verdict = if !result.shape_equal {
                "shape_mismatch"
            } else if result.pixel_diff.is_some() {
                "pixel_diff"
            } else if !result.placement_equal {
                "placement_only"
            } else {
                "identical"
            };
            if !result.shape_equal {
                result.error = Some(format!(
                    "bitmap shapes differ: {}x{} vs {}x{}",
                    oracle.width, oracle.height, candidate.width, candidate.height
                ));
            }
        }
        Err(error) => {
            result.verdict = "render_error";
            result.error = Some(error);
        }
    }
    result
}

/// The hinting difference registry: for each case and ppem it records the
/// aligned hash of every engine/hinting combination and the byte diffs that
/// hinting itself causes in the oracle and in the candidate.
#[derive(Debug, Clone, Serialize)]
pub struct HintingRow {
    pub case_id: String,
    pub font_sha256: String,
    pub font: &'static str,
    pub glyph: String,
    pub ppem: u16,
    pub ft_glyph_id: u32,
    pub swash_glyph_id: u32,
    pub fontdue_glyph_id: u32,
    pub skrifa_swash_glyph_id: u32,
    pub ft_hinted_sha256: String,
    pub ft_unhinted_sha256: String,
    pub swash_hinted_sha256: String,
    pub swash_unhinted_sha256: String,
    pub fontdue_sha256: String,
    pub skrifa_swash_hinted_sha256: String,
    pub skrifa_swash_unhinted_sha256: String,
    pub ft_hinting_delta: Option<PixelDiff>,
    pub swash_hinting_delta: Option<PixelDiff>,
    pub skrifa_swash_hinting_delta: Option<PixelDiff>,
    /// The exact hinted cross-engine difference for this glyph. The gate
    /// accepts a hinted-form pixel diff only when it is byte-identical to
    /// this registered value.
    pub hinted_pair_delta: Option<PixelDiff>,
    pub skrifa_swash_hinted_pair_delta: Option<PixelDiff>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aligned_pair(a: Bitmap, b: Bitmap) -> (EngineRender, EngineRender) {
        let union = Canvas::union(&[&a, &b]);
        let mut oracle = render("oracle", a);
        let mut candidate = render("candidate", b);
        oracle.align(&union).expect("align oracle");
        candidate.align(&union).expect("align candidate");
        (oracle, candidate)
    }

    fn identity() -> RenderIdentity {
        RenderIdentity {
            case_id: "case".to_string(),
            font_sha256: "font".to_string(),
            ppem: 16,
            glyph: "\u{00C1}".to_string(),
        }
    }

    fn render(engine: &'static str, bitmap: Bitmap) -> EngineRender {
        EngineRender::new(&identity(), engine, "native", 1, bitmap)
    }

    #[test]
    fn identical_bitmaps_are_identical() {
        let (a, b) = aligned_pair(
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
        );
        assert_eq!(
            compare_pair("case", "font", 16, &a, &b).verdict,
            "identical"
        );
    }

    #[test]
    fn shifted_placement_is_detected() {
        let (a, b) = aligned_pair(
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
            Bitmap::new(1, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
        );
        let result = compare_pair("case", "font", 16, &a, &b);
        assert!(!result.placement_equal);
        assert_eq!(result.verdict, "pixel_diff");
    }

    #[test]
    fn single_pixel_mutation_is_detected() {
        let (a, b) = aligned_pair(
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
            Bitmap::new(0, 8, 2, 2, vec![10, 21, 30, 40]).expect("bitmap"),
        );
        let result = compare_pair("case", "font", 16, &a, &b);
        assert_eq!(result.verdict, "pixel_diff");
        let diff = result.pixel_diff.expect("pixel diff");
        assert_eq!(diff.differing_pixels, 1);
        assert_eq!(diff.max_channel_delta, 1);
    }

    #[test]
    fn shape_mismatch_is_not_an_equality() {
        let (a, b) = aligned_pair(
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
            Bitmap::new(0, 8, 3, 2, vec![10, 20, 30, 40, 50, 60]).expect("bitmap"),
        );
        let result = compare_pair("case", "font", 16, &a, &b);
        assert_eq!(result.verdict, "shape_mismatch");
        // The aligned canvases still share the union extent, so the byte diff
        // is reported alongside the shape verdict instead of being skipped.
        assert!(result.pixel_diff.is_some());
    }

    #[test]
    fn pair_records_structured_render_variants() {
        let (a, b) = aligned_pair(
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
            Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap"),
        );
        let result = compare_pair("case", "font", 16, &a, &b);
        let oracle = result.oracle_render.expect("oracle variant");
        let candidate = result.candidate_render.expect("candidate variant");
        assert_eq!(oracle.engine, "oracle");
        assert_eq!(oracle.hinting, "native");
        assert_eq!(candidate.engine, "candidate");
        assert_eq!(candidate.hinting, "native");
    }

    #[test]
    fn identity_mismatch_is_not_compared() {
        let bitmap = Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap");
        let union = Canvas::union(&[&bitmap]);
        let mut oracle = render("oracle", bitmap.clone());
        oracle.align(&union).expect("align oracle");
        let mut other_identity = identity();
        other_identity.case_id = "other-case".to_string();
        let mut candidate = EngineRender::new(&other_identity, "candidate", "native", 1, bitmap);
        candidate.align(&union).expect("align candidate");
        let result = compare_pair("case", "font", 16, &oracle, &candidate);
        assert_eq!(result.verdict, "identity_mismatch");
        assert!(result.oracle_render.is_none());
        assert!(result.candidate_render.is_none());
        assert!(result.pixel_diff.is_none());
        assert!(result.error.is_some());
    }

    #[test]
    fn png_status_defaults_to_not_requested() {
        let bitmap = Bitmap::new(0, 8, 2, 2, vec![10, 20, 30, 40]).expect("bitmap");
        let render = render("oracle", bitmap);
        assert!(matches!(render.png, PngOutput::NotRequested));
        assert_eq!(render.identity.case_id, "case");
        assert_eq!(render.identity.ppem, 16);
    }
}
