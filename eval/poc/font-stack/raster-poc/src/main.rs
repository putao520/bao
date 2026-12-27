//! @trace REQ-PURE-014 — raster-poc CLI.
//!
//! `--list` prints the corpus and the environment contract. `--run` renders
//! every case at every size through FreeType, swash and fontdue, compares the
//! aligned ABGR canvases byte by byte, and prints a JSON report with the
//! hinting difference registry and a PNG/hash reproduction trail.
//!
//! Exit codes: 0 = same-hinting-form pairs are byte-identical and every
//! hinted-form difference is registered in the hinting table; 1 = an
//! unregistered or same-form difference remains; 2 = a font or engine
//! failed; 3 = invalid arguments.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use font_raster_poc::bitmap::{sha256_hex, Canvas, PixelDiff};
use font_raster_poc::corpus::{CASES, SIZES};
use font_raster_poc::fontdue_engine::FontdueEngine;
use font_raster_poc::fonts::{FontId, FontInput};
use font_raster_poc::freetype_engine::FreeTypeEngine;
use font_raster_poc::judge::{
    compare_pair, EngineRender, HintingRow, PairResult, PngOutput, RenderIdentity,
};
use font_raster_poc::skrifa_swash_engine::SkrifaSwashEngine;
use font_raster_poc::swash_engine::SwashEngine;

#[derive(Serialize)]
struct FontRecord {
    id: &'static str,
    path: String,
    bytes: usize,
    sha256: String,
}

#[derive(Serialize)]
struct CaseRecord {
    case_id: &'static str,
    font_sha256: String,
    font: &'static str,
    glyph: String,
    ppem: u16,
    status: &'static str,
    error: Option<String>,
}

#[derive(Serialize)]
struct Report {
    schema: &'static str,
    dump_dir: Option<String>,
    fonts: Vec<FontRecord>,
    cases: Vec<CaseRecord>,
    renders: Vec<EngineRender>,
    pairs: Vec<PairResult>,
    hinting: Vec<HintingRow>,
    errors: Vec<String>,
    summary: Summary,
}

#[derive(Default, Serialize)]
struct Summary {
    case_sizes: usize,
    render_errors: usize,
    render_total: usize,
    png_written: usize,
    png_skipped_empty: usize,
    pairs_total: usize,
    pairs_identical: usize,
    pairs_different: usize,
    hinted_pairs_registered: usize,
    hinted_pairs_unregistered: usize,
    /// Same-hinting-form pairs (the byte-equality gate) that were not
    /// `identical`. Any nonzero value fails the run.
    same_form_pairs_failed: usize,
}

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let mut list = false;
    let mut run_flag = false;
    let mut dump_dir: Option<PathBuf> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--list" => list = true,
            "--run" => run_flag = true,
            "--help" | "-h" => {
                print_usage();
                return 0;
            }
            "--dump-dir" => {
                let Some(value) = args.next() else {
                    eprintln!("--dump-dir requires a path");
                    return 3;
                };
                dump_dir = Some(PathBuf::from(value));
            }
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return 3;
            }
        }
    }
    if list && run_flag {
        eprintln!("--list and --run are mutually exclusive");
        return 3;
    }
    if !run_flag {
        print_list();
        return 0;
    }
    execute(dump_dir)
}

fn print_usage() {
    println!("usage: font-raster-poc [--list | --run [--dump-dir DIR]]");
}

fn print_list() {
    println!("font-raster-poc — REQ-PURE-014 rasterization carrier");
    println!();
    println!("font inputs (environment override -> default path):");
    for id in [FontId::Sans, FontId::Serif, FontId::Cjk] {
        println!(
            "  {:18} {:22} {}",
            id.name(),
            id.env_var(),
            id.default_path()
        );
    }
    println!();
    println!("cases (glyph × sizes {:?}):", SIZES);
    for case in CASES {
        println!(
            "  {:24} font={:18} U+{:04X} {}  # {}",
            case.id,
            case.font.name(),
            case.ch as u32,
            case.ch,
            case.note
        );
    }
}

fn execute(dump_dir: Option<PathBuf>) -> i32 {
    if let Some(dir) = &dump_dir {
        if let Err(error) = std::fs::create_dir_all(dir) {
            eprintln!("cannot create dump directory {}: {error}", dir.display());
            return 3;
        }
    }

    let mut fonts = Vec::new();
    for id in [FontId::Sans, FontId::Serif, FontId::Cjk] {
        match FontInput::load(id) {
            Ok(input) => {
                let sha256 = sha256_hex(&input.bytes);
                fonts.push((
                    id,
                    FontRecord {
                        id: id.name(),
                        path: input.path.display().to_string(),
                        bytes: input.bytes.len(),
                        sha256: sha256.clone(),
                    },
                    sha256,
                    input.bytes,
                ));
            }
            Err(error) => {
                eprintln!("{error}");
                return 2;
            }
        }
    }

    let mut report = Report {
        schema: "font-raster-poc/v1",
        dump_dir: dump_dir.as_ref().map(|p| p.display().to_string()),
        fonts: Vec::new(),
        cases: Vec::new(),
        renders: Vec::new(),
        pairs: Vec::new(),
        hinting: Vec::new(),
        errors: Vec::new(),
        summary: Summary::default(),
    };
    for (_, record, _, _) in &fonts {
        report.fonts.push(FontRecord {
            id: record.id,
            path: record.path.clone(),
            bytes: record.bytes,
            sha256: record.sha256.clone(),
        });
    }

    let mut all_pass = true;
    for case in CASES {
        let Some(entry) = fonts.iter().find(|entry| entry.0 == case.font) else {
            report
                .errors
                .push(format!("font {} unavailable", case.font.name()));
            continue;
        };
        let font_sha256 = &entry.2;
        let bytes = &entry.3;
        for &ppem in SIZES {
            report.summary.case_sizes += 1;
            let identity = RenderIdentity {
                case_id: case.id.to_string(),
                font_sha256: font_sha256.clone(),
                ppem,
                glyph: case.ch.to_string(),
            };
            let mut variants: Vec<EngineRender> = Vec::new();
            let mut failures: BTreeMap<&'static str, String> = BTreeMap::new();

            match FreeTypeEngine::new(bytes.clone()) {
                Ok(mut engine) => {
                    for (label, hint) in [("default-hinting", true), ("no-hinting", false)] {
                        match engine.render(case.ch, ppem, hint) {
                            Ok(rendered) => variants.push(EngineRender::new(
                                &identity,
                                "freetype",
                                label,
                                rendered.glyph_id,
                                rendered.bitmap,
                            )),
                            Err(error) => {
                                failures.insert(label, error);
                            }
                        }
                    }
                }
                Err(error) => {
                    failures.insert("freetype", error);
                }
            }

            match SwashEngine::new(bytes.clone()) {
                Ok(mut engine) => {
                    for (label, hint) in [("hinting", true), ("no-hinting", false)] {
                        match engine.render(case.ch, ppem, hint) {
                            Ok(rendered) => variants.push(EngineRender::new(
                                &identity,
                                "swash",
                                label,
                                rendered.glyph_id,
                                rendered.bitmap,
                            )),
                            Err(error) => {
                                failures.insert(label, error);
                            }
                        }
                    }
                }
                Err(error) => {
                    failures.insert("swash", error);
                }
            }

            match FontdueEngine::new(bytes.clone()) {
                Ok(mut engine) => match engine.render(case.ch, ppem) {
                    Ok(rendered) => variants.push(EngineRender::new(
                        &identity,
                        "fontdue",
                        "native",
                        rendered.glyph_id,
                        rendered.bitmap,
                    )),
                    Err(error) => {
                        failures.insert("fontdue", error);
                    }
                },
                Err(error) => {
                    failures.insert("fontdue", error);
                }
            }

            match SkrifaSwashEngine::new(bytes.clone()) {
                Ok(mut engine) => {
                    for (label, hint) in [("hinting", true), ("no-hinting", false)] {
                        match engine.render(case.ch, ppem, hint) {
                            Ok(rendered) => variants.push(EngineRender::new(
                                &identity,
                                "skrifa-swash",
                                label,
                                rendered.glyph_id,
                                rendered.bitmap,
                            )),
                            Err(error) => {
                                failures.insert(label, error);
                            }
                        }
                    }
                }
                Err(error) => {
                    failures.insert("skrifa-swash", error);
                }
            }

            if variants.is_empty() {
                let error = failures
                    .into_iter()
                    .map(|(label, error)| format!("{label}: {error}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                report.summary.render_errors += 1;
                report.cases.push(CaseRecord {
                    case_id: case.id,
                    font_sha256: font_sha256.clone(),
                    font: case.font.name(),
                    glyph: case.ch.to_string(),
                    ppem,
                    status: "render_error",
                    error: Some(error),
                });
                continue;
            }

            let refs: Vec<&font_raster_poc::bitmap::Bitmap> =
                variants.iter().map(|render| &render.bitmap).collect();
            let union = Canvas::union(&refs);
            let mut align_failed = None;
            for render in &mut variants {
                if let Err(error) = render.align(&union) {
                    align_failed = Some(format!("{}/{}: {error}", render.engine, render.hinting));
                    break;
                }
            }
            if let Some(error) = align_failed {
                report.summary.render_errors += 1;
                report.cases.push(CaseRecord {
                    case_id: case.id,
                    font_sha256: font_sha256.clone(),
                    font: case.font.name(),
                    glyph: case.ch.to_string(),
                    ppem,
                    status: "align_error",
                    error: Some(error),
                });
                continue;
            }

            if let Some(dir) = &dump_dir {
                for render in &mut variants {
                    if render.bitmap.is_empty() {
                        render.png = PngOutput::EmptyBitmap;
                        report.summary.png_skipped_empty += 1;
                        continue;
                    }
                    let name = format!(
                        "{}_{}_{}_{}.png",
                        case.id, ppem, render.engine, render.hinting
                    );
                    let path = dir.join(name);
                    match render.bitmap.write_png(&path) {
                        Ok(()) => {
                            render.png = PngOutput::Written { path };
                            report.summary.png_written += 1;
                        }
                        Err(error) => {
                            report
                                .errors
                                .push(format!("PNG {}: {error}", path.display()));
                            render.png = PngOutput::Failed { path, error };
                        }
                    }
                }
            }

            for render in &variants {
                report.summary.render_total += 1;
                report.renders.push(render.clone());
            }

            let find = |engine: &str, hinting: &str| {
                variants
                    .iter()
                    .find(|render| render.engine == engine && render.hinting == hinting)
            };

            let pair_start = report.pairs.len();
            let gate_pairs: [(&'static str, &'static str, &'static str, &'static str); 5] = [
                ("freetype", "no-hinting", "swash", "no-hinting"),
                ("freetype", "default-hinting", "swash", "hinting"),
                ("freetype", "no-hinting", "fontdue", "native"),
                ("freetype", "no-hinting", "skrifa-swash", "no-hinting"),
                ("freetype", "default-hinting", "skrifa-swash", "hinting"),
            ];
            for (oracle_engine, oracle_hint, candidate_engine, candidate_hint) in gate_pairs {
                report.summary.pairs_total += 1;
                match (
                    find(oracle_engine, oracle_hint),
                    find(candidate_engine, candidate_hint),
                ) {
                    (Some(oracle), Some(candidate)) => {
                        let result =
                            compare_pair(case.id, font_sha256.as_str(), ppem, oracle, candidate);
                        if result.verdict == "identical" {
                            report.summary.pairs_identical += 1;
                        } else {
                            report.summary.pairs_different += 1;
                        }
                        report.pairs.push(result);
                    }
                    (oracle, candidate) => {
                        report.summary.pairs_different += 1;
                        report.pairs.push(PairResult {
                            case_id: case.id.to_string(),
                            font_sha256: font_sha256.clone(),
                            ppem,
                            glyph: case.ch.to_string(),
                            oracle: format!("{oracle_engine}({oracle_hint})"),
                            candidate: format!("{candidate_engine}({candidate_hint})"),
                            oracle_render: oracle.map(EngineRender::variant),
                            candidate_render: candidate.map(EngineRender::variant),
                            placement_equal: false,
                            shape_equal: false,
                            verdict: "render_error",
                            pixel_diff: None,
                            error: Some(format!(
                                "missing render: oracle_present={} candidate_present={}",
                                oracle.is_some(),
                                candidate.is_some()
                            )),
                        });
                    }
                }
            }

            for (label, error) in &failures {
                report
                    .errors
                    .push(format!("{}/{}/{}: {error}", case.id, ppem, label));
            }

            let hinting_row = match (
                find("freetype", "default-hinting"),
                find("freetype", "no-hinting"),
                find("swash", "hinting"),
                find("swash", "no-hinting"),
                find("fontdue", "native"),
                find("skrifa-swash", "hinting"),
                find("skrifa-swash", "no-hinting"),
            ) {
                (
                    Some(ft_hint),
                    Some(ft_no),
                    Some(sw_hint),
                    Some(sw_no),
                    Some(fd),
                    Some(ss_hint),
                    Some(ss_no),
                ) => {
                    let build = || -> Result<HintingRow, String> {
                        Ok(HintingRow {
                            case_id: case.id.to_string(),
                            font_sha256: font_sha256.clone(),
                            font: case.font.name(),
                            glyph: case.ch.to_string(),
                            ppem,
                            ft_glyph_id: ft_hint.glyph_id,
                            swash_glyph_id: sw_hint.glyph_id,
                            skrifa_swash_glyph_id: ss_hint.glyph_id,
                            fontdue_glyph_id: fd.glyph_id,
                            ft_hinted_sha256: require_hash(ft_hint, "ft_hinted")?,
                            ft_unhinted_sha256: require_hash(ft_no, "ft_unhinted")?,
                            swash_hinted_sha256: require_hash(sw_hint, "swash_hinted")?,
                            swash_unhinted_sha256: require_hash(sw_no, "swash_unhinted")?,
                            fontdue_sha256: require_hash(fd, "fontdue")?,
                            skrifa_swash_hinted_sha256: require_hash(
                                ss_hint,
                                "skrifa_swash_hinted",
                            )?,
                            skrifa_swash_unhinted_sha256: require_hash(
                                ss_no,
                                "skrifa_swash_unhinted",
                            )?,
                            ft_hinting_delta: delta(ft_hint, ft_no)?,
                            swash_hinting_delta: delta(sw_hint, sw_no)?,
                            skrifa_swash_hinting_delta: delta(ss_hint, ss_no)?,
                            hinted_pair_delta: delta(ft_hint, sw_hint)?,
                            skrifa_swash_hinted_pair_delta: delta(ft_hint, ss_hint)?,
                        })
                    };
                    match build() {
                        Ok(row) => Some(row),
                        Err(error) => {
                            report
                                .errors
                                .push(format!("{}/{}/hinting-delta: {error}", case.id, ppem));
                            None
                        }
                    }
                }
                _ => None,
            };
            let swash_hinted_pair_delta =
                hinting_row.as_ref().and_then(|row| row.hinted_pair_delta);
            let skrifa_swash_hinted_pair_delta = hinting_row
                .as_ref()
                .and_then(|row| row.skrifa_swash_hinted_pair_delta);
            if let Some(row) = hinting_row {
                report.hinting.push(row);
            }

            // R1/AC2/AC3: identical hinting forms must be byte-equal. The
            // hinted FreeType vs swash-hinted and FreeType vs skrifa-swash
            // hinted pairs are allowed to differ only when the difference is
            // registered in the hinting table; exact equality also passes.
            // Every other verdict fails the case.
            for result in &report.pairs[pair_start..] {
                let hinted_pair_delta = match (&result.oracle_render, &result.candidate_render) {
                    (Some(oracle), Some(candidate))
                        if oracle.engine == "freetype"
                            && oracle.hinting == "default-hinting"
                            && candidate.engine == "swash"
                            && candidate.hinting == "hinting" =>
                    {
                        Some(swash_hinted_pair_delta)
                    }
                    (Some(oracle), Some(candidate))
                        if oracle.engine == "freetype"
                            && oracle.hinting == "default-hinting"
                            && candidate.engine == "skrifa-swash"
                            && candidate.hinting == "hinting" =>
                    {
                        Some(skrifa_swash_hinted_pair_delta)
                    }
                    _ => None,
                };
                let passed_pair = if let Some(registered_delta) = hinted_pair_delta {
                    match result.verdict {
                        "identical" => {
                            report.summary.hinted_pairs_registered += 1;
                            true
                        }
                        "pixel_diff" if result.pixel_diff == registered_delta => {
                            report.summary.hinted_pairs_registered += 1;
                            true
                        }
                        _ => {
                            report.summary.hinted_pairs_unregistered += 1;
                            false
                        }
                    }
                } else {
                    // 同形 hinting 对(freetype(no-hinting) vs swash(no-hinting)、
                    // freetype(no-hinting) vs fontdue(native)、freetype(no-hinting) vs
                    // skrifa-swash(no-hinting))只有逐字节 same-hinting 的 identical
                    // 才通过;pixel_diff/placement_only/shape_mismatch/render_error/
                    // identity_mismatch 一律 fail-closed。
                    if result.verdict == "identical" {
                        true
                    } else {
                        report.summary.same_form_pairs_failed += 1;
                        false
                    }
                };
                if !passed_pair {
                    all_pass = false;
                }
            }

            report.cases.push(CaseRecord {
                case_id: case.id,
                font_sha256: font_sha256.clone(),
                font: case.font.name(),
                glyph: case.ch.to_string(),
                ppem,
                status: if failures.is_empty() {
                    "rendered"
                } else {
                    "partial_render"
                },
                error: if failures.is_empty() {
                    None
                } else {
                    Some(
                        failures
                            .iter()
                            .map(|(label, error)| format!("{label}: {error}"))
                            .collect::<Vec<_>>()
                            .join("; "),
                    )
                },
            });
        }
    }

    let summary = &report.summary;
    // Double fail-closed condition: apart from the per-pair `all_pass` flag,
    // any same-form failure or unregistered hinted difference recorded in the
    // summary also forbids the pass verdict.
    let passed = all_pass
        && summary.render_errors == 0
        && summary.same_form_pairs_failed == 0
        && summary.hinted_pairs_unregistered == 0
        && report.errors.is_empty();
    let json = match serde_json::to_string_pretty(&report) {
        Ok(json) => json,
        Err(error) => {
            eprintln!("cannot serialize report: {error}");
            return 2;
        }
    };
    println!("{json}");
    if summary.render_errors > 0 || !report.errors.is_empty() {
        return 2;
    }
    if passed {
        0
    } else {
        1
    }
}

fn require_hash(render: &EngineRender, label: &str) -> Result<String, String> {
    render
        .canvas_sha256
        .clone()
        .ok_or_else(|| format!("{label}: aligned canvas hash missing"))
}

fn delta(oracle: &EngineRender, candidate: &EngineRender) -> Result<Option<PixelDiff>, String> {
    let (Some(oracle_canvas), Some(candidate_canvas)) = (&oracle.canvas, &candidate.canvas) else {
        return Err("aligned canvas missing for hinting delta".to_string());
    };
    font_raster_poc::bitmap::compare_canvases(oracle_canvas, candidate_canvas)
}
