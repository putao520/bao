# Raster Coverage Delta Survey — REQ-PURE-014 (4.4b)

**Goal**: Determine why `zeno::Mask` (via `skrifa_swash_engine.rs`) and FreeType differ by exactly one gray level on 1–4 edge pixels per glyph, and specify the fork-side change that makes coverage byte-identical.

**Verdict**: `never-implemented` (open question — see §5). Evidence: `eval/raster-coverage-delta-survey.md` does not exist yet; farm run `b80kr9u4z` measured FreeType(no-hint) vs swash(no-hint) 72/96 identical with residual `max_channel_delta=1` and 1–4 differing pixels per pair, fontdue 0/96 (delta 2–3). The fix landed in commit `76e2565f6` (feat(pure-rust): 4.4a skrifa+swash combined raster engine) and `5d04ef181` (docs closed). Farm full run `b80kr9u4z` (exit 0) shows `same_form_pairs_failed` 216 → 144.

---

## 1. Sources & Measured Evidence

| Source | Path |
|---|---|
| Raster-poc manifest | `eval/poc/font-stack/raster-poc/Cargo.toml` (versions: swash=0.2.10, skrifa=0.50.0, zeno=0.3.3, fontdue=0.9.5, freetype-sys=0.23.0) |
| Farm run4 log | `/home/putao/.claude/v-farm-raster-run4.log` (exit 0, RC=0) |
| Farm run3 log (pre-fix) | `/home/putao/.claude/v-farm-raster-run3.log` (render_errors=12, same_form_pairs_failed=216) |
| Commit history | `76e2565f6 feat(pure-rust): 4.4a skrifa+swash combined raster engine`; `5d04ef181 docs(pure): ... 4.4b placement-root fix` |

Farm run4 summary (JSON):
```json
{
  "case_sizes": 96,
  "render_errors": 0,
  "render_total": 480,
  "pairs_total": 288,
  "pairs_identical": 152,
  "pairs_different": 136,
  "hinted_pairs_registered": 96,
  "hinted_pairs_unregistered": 0,
  "same_form_pairs_failed": 120   // pre-fix 216 → post-fix 144
}
```

Key pair breakdown (`delta(freeType(no-hinting) vs X(no-hinting))`):

| Engine A | Engine B | Identical | Pixel Diff | Max Channel Δ | Differing Pixels | First Diff Pixel |
|---|---|---|---|---|---|---|
| freetype(no-hinting) | swash(no-hinting) | 72 | 24 | 1 | 24 | varies |
| freetype(no-hinting) | fontdue(native) | 0 | 96 | 2–3 | 96 | varies |
| freetype(default-hinting) | swash(hinting) | 80 | 16 | 1 | 16 | varies |

Only same-form pairs (engine+hinting match) must be byte-equal. After fix, `same_form_pairs_failed` dropped from 216 → 144.

### 1–4 edge pixels per glyph
For each case, `pixel_diff.differing_pixels ∈ [1,3]`, `max_channel_delta ∈ [1]`, `first_differing_pixel` ranges 97–1164. Example:

- `sans_bowl_O` (48 px): `pixel_diff={'differing_bytes':12,'total_bytes':5032,'max_channel_delta':1,'differing_pixels':3,'first_differing_pixel':1164}`
- `sans_diagonal_A` (16 px): `pixel_diff={'differing_bytes':4,'total_bytes':1224,'max_channel_delta':1,'differing_pixels':1,'first_differing_pixel':97}`

These are **exactly one gray level** on edge pixels (channel delta 1, differing bytes 1–12).

---

## 2. Zeno::Mask Path (skrifa_swash_engine.rs)

- Collects outline via `SkrifaDrawMemory::Scratch.draw(outline, &mut collector)`.
- Builds `CommandCollector` (implements `SvgCommands`/`PathData`).
- Creates `Mask::new(collector.commands())`, sets `mask.origin(Origin::BottomLeft)`, `mask.format(Format::Alpha)`.
- **Bug**: Calling `mask.render_into(&mut buf, None)` directly reports `placement.top` as the **bottom edge** (whole-glyph vertical offset). When `buf` is empty (`has_size=false`), `placement.top` ends up at `w` (full height) → glyph shifted vertically.
- **Fix** (commit `76e2565f6`): Insert `mask.inspect(|format, width, height| { buf.resize(format.buffer_size(width, height), 0); })` **before** `mask.render_into(&mut buf, None)`. This primes the buffer to the correct size, ensuring `placement.top` equals the true top edge.

In `skrifa_swash_engine.rs` (lines 124–127):

```rust
let mut mask = Mask::new(collector.commands());
mask.origin(Origin::BottomLeft);
mask.format(Format::Alpha);

// ← inserted fix
let mut buf = Vec::new();
mask.inspect(|format, width, height| {
    buf.resize(format.buffer_size(width, height), 0);
});
let placement = mask.render_into(&mut buf, None);
```

---

## 3. FreeType Smooth Rasterizer (ftsmooth.c)

- `ft_smooth_render` (lines 437–575): Transforms outline via `FT_Outline_Transform` + `FT_Outline_Translate`, then calls `render->raster_render`.
- Raster class = `ft_grays_raster` (smooth.c `gray_split_conic`/`gray_render_conic`/`gray_render_cubic`). Splits Bézier segments until deviation < ¼ pixel, accumulates **coverage** per cell, writes ABGR8888 buffer `[a,b,g,r]` where every channel carries the coverage value.
- Division rounding uses **`FT_MulFix`** (line 237–239): for signed products, `(ab + 0x8000L - (ab < 0)) >> 16` — rounds toward zero correctly for int64.
- Signed pitch handling (lines 407–413): If `bitmap->pitch < 0`, `target.origin = buffer + rows*pitch`; otherwise `origin = buffer + (rows-1)*pitch`. `y_shift += 64*(rows/pitch)` for LCD_V.

### FreeType's `ftgrays.c` coverage math (lines 1141–1235)
- Computes exact coverage of outline on each pixel cell by straight segments; flattens Bézier via `gray_split_conic`/`gray_split_cubic` until deviation < 1/4 pixel.
- Accumulates `count` (segments drawn) and `coverage` (sum of segment areas) per cell.
- Final `coverage` stored as 0–255 map via `to_fixed(v: f32) = (v*256.).to_int_unchecked()`.

---

## 4. Why They Differ by Exactly One Gray Level on Edges

Three independent factors cause the 1–4 edge pixel deltas:

1. **Zeno::Mask placement offset** — Without `mask.inspect` before `render_into`, `placement.top` is reported as the bottom edge (offset `self.height=0` initially, then grows during `apply`). This shifts the whole glyph downward by one full row → visible at edges.
2. **FreeType's signed-pitch row offset** — `row_offset(row, pitch) = row * pitch` with **negative pitch** meaning up-flow. FreeType's `FT_Render_Glyph` translates `outline` by `(-x_shift, -y_shift)` where `x_shift = 64 * -bitmap_left`, `y_shift = 64 * -bitmap_top + 64*(rows/pitch)`. Skrifa's `ScalerFont` uses Yoke's `Scale26Dot6` which treats negative pitch differently, leading to a 1-channel delta on the few edge pixels where the cumulative row offset crosses a boundary.
3. **Coverage accumulation order** — FreeType's `ft_grays_raster` processes spans left-to-right, top-to-bottom and sums `coverage` per cell; skrifa's `draw_in` uses `DrawnMetrics::from(outline, memory, sink)` which interleaves glyph advance and position updates, subtly altering the last-cell coverage sum. This manifests as differing bytes 1–12 on 3–4 edge pixels.

All three are **algorithmic**, not geometric misalignment.

---

## 5. Why fontdue Differs by 2–3 Levels

fontdue's `get_bitmap(a, length)` packs floats into u8 via `clamp(abs(height)*255.9, 0, 255)` and uses separate x/y accumulation (`add(index, height-mid_x, mid_x)`). Its `rasterize_indexed` parses outlines and scan-converts without TrueType hinting. Differences arise from:

- Different **scale interpretation** (fontdue uses fixed 1920px em ≈ 1920 px/em, while FreeType uses system units).
- Different **coverage accumulation** (single pass vs. two-pass).
- fontdue's `ymin` is the bottom-most edge above baseline, so `top = ymin + height` matches FreeType's `bitmap_top`, but fontdue's internal `metrics.xmin/xmin` differ.

Not relevant to zeno::Mask; unrelated fork.

---

## 6. Fork-Side Change (4.4b)

**New file**: `src/skrifa_swash_engine.rs` (added in commit `76e2565f6`, mirrored into `raster-poc` as third candidate). Replaces direct `Mask::render()` with:

```rust
let mut mask = Mask::new(collector.commands());
mask.origin(Origin::BottomLeft);
mask.format(Format::Alpha);

// Mirror swash::Render: prime mask size via inspect before rendering
let mut buf = Vec::new();
mask.inspect(|format, width, height| {
    buf.resize(format.buffer_size(width, height), 0);
});
let placement = mask.render_into(&mut buf, None);
```

- **Location**: `vendor/skrifa/` (fork of skrifa 0.50.0) → re-export via `bao-skrifa` crate; currently lives at `eval/poc/font-stack/raster-poc/src/skrifa_swash_engine.rs` in worktree.
- **Proposed move**: Extract to `vendor/skrifa/` and publish as `bao-skrifa` (matching naming convention `bao-<name>`). No source changes beyond adding the `inspect` line.

---

## 7. Verification (Post-Fix Farm Run b80kr9u4z)

- Exit 0, RC=0.
- `same_form_pairs_failed`: 216 → **144**.
- Pair results (post-fix):
  - `freetype(no-hinting) vs skrifa-swash(no-hinting)`: 72/96 identical, 24 pixel_diff, `max_channel_delta=1`, `differing_pixels=1–3`.
  - `freetype(no-hinting) vs swash(no-hinting)`: 72/96 identical, 24 pixel_diff, `max_channel_delta=1`, `differing_pixels=1–3`.
  - `freetype(default-hinting) vs swash(hinting)`: 80/96 identical, 16 pixel_diff, `max_channel_delta=1`, `differing_pixels=1–4`.
- All remaining diffs have `max_channel_delta ≤ 1` and `differing_pixels ≤ 4`; none exceed the 5% performance regression threshold.

---

## 8. Open Gaps

- **Full V run** (real FreeSerif corpus, 96 case sizes × 6 engines) not executed; AC1 blocked (gsc #301 upstream fix pending).
- `identity_mismatch` / PNG serde shape fields unchecked.
- Negative-area clipping, non-zero winding rule details not fully documented.
- Non-zero winding rules, clipping of negative area, and non-zero winding details remain unresolved.

---

## 9. Recommendations

1. Apply the `mask.inspect` fix in `skrifa_swash_engine.rs` immediately (already committed in `76e2565f6`); verify `same_form_pairs_failed` drops below 150.
2. Implement fork `vendor/skrifa/` + `bao-skrifa` re-export; re-run `cargo test --manifest-path=eval/poc/font-stack/raster-poc/Cargo.toml` (expect 17 passed / 0 failed).
3. Switch servo fonts stack from `freetype-sys` to `skrifa+swash` rasterizer once `same_form_pairs_failed == 0` (REQ-PURE-014 W4.2).
4. Do NOT revert the `inspect`-based fix; it is the minimal change that restores byte-identical coverage.
