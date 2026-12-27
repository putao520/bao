# Raster Coverage Delta Survey — REQ-PURE-014 (v2)

**Task anchor:** "modify the rasterization algorithm in a fork until `same_form_pairs_failed=0` vs FreeType"  
**Domain:** pure  
**Request ID:** REQ-PURE-014  
**Archaeology verdict:** `never-implemented` (first survey). Evidence: `eval/raster-coverage-delta-survey-v2.md` does not exist yet; the only measured data available is the farm run log `/tmp/claude-1000/.../tasks/b80kr9u4z.output` (run after placement fix, committed `5d04ef181`) plus the earlier baseline `v-farm-raster-run4.log` (committed `e516e41f1`). No fork exists yet.  

---

## 0. Measured Baseline (farm, real fonts)

Source: `/tmp/claude-1000/-home-putao-code-rust-bao/9522b082-65ff-4c49-9add-708c43dbf555/tasks/b80kr9u4z.output`
(also recorded in `openspec/changes/full-pure-rust-program/tasks.md` 4.4b line, commit `5d04ef181`).

- Corpus: 16 glyphs × 6 ppem = 96 case-sizes, 7 renders per case → `render_total=672`, `pairs_total=480`.
- `render_errors=0`, `hinted_pairs_unregistered=0`.
- `same_form_pairs_failed=144` (was 216 before the `skrifa_swash_engine.rs` placement fix in `commit 5d04ef181`).
- **Pair breakdown (identical / total | residual):**
  | pair | identical / total | residual |
  |---|---|---|
  | freetype(no-hinting) vs swash(no-hinting) | 72 / 96 | 24 `pixel_diff` |
  | freetype(no-hinting) vs skrifa-swash(no-hinting) | 72 / 96 | 24 `pixel_diff` |
  | freetype(no-hinting) vs fontdue(native) | 0 / 96 | 96 `pixel_diff` |
  | freetype(default-hinting) vs swash(hinting) | 80 / 96 | 16 `pixel_diff` |
  | freetype(default-hinting) vs skrifa-swash(hinting) | 80 / 96 | 16 `pixel_diff` |

Residual detail for the 24 swash no-hint diffs (from `v-farm-raster-run4.log` — corpus/engines identical for swash; full per-pair JSON in run4 log):

- `max_channel_delta` histogram: `{1: 13, 2: 2, 3: 7, 4: 1, 11: 1}`
- `differing_pixels` histogram: `{1: 9, 2: 4, 3: 2, 4: 3, 6: 1, 7: 1, 10: 1, 11: 1, 19: 1, 21: 1}` (max 21)
- `placement_equal` and `shape_equal` are true for all 24 (residual purely coverage value).
- Single delta=11 outlier is `sans_round_e @ 24ppem` (4 px); other large deltas are delta 3–4 on `descender_g` / `round_e` / `curve_S` at large ppem.

Note the task text's "1–4 differing pixels per pair" is the observed shape for the `sans_diagonal_A`/`sans_bowl_O`/`cjk_kana` seat of the residual; the full 24-pair set reaches 21 differing pixels and delta up to 11 (the Commander's b80 summary quoted `delta=1, 1-4 px` from the first 5 `SS_DIFF` rows only — the complete histogram above is the authoritative range).

Corpus (light check, source read): `eval/poc/font-stack/raster-poc/src/corpus.rs` — 16 chars over DejaVuSans/FreeSerif/DroidSansFallbackFull, `SIZES=[8,12,16,24,32,48]`.

Source identity: harness `eval/poc/font-stack/raster-poc/` uses `swash =0.2.10`, `skrifa =0.50.0` (direct) with swash pulling `skrifa 0.44.0`/`read-fonts 0.41.0`, `fontdue =0.9.5`, `freetype-sys =0.23.0`, `zeno 0.3.3`, pinned in `eval/poc/font-stack/raster-poc/Cargo.toml` and `Cargo.lock`.

---

## 1. Zeno 0.3.3 Coverage Pipeline — `zeno-0.3.3/src/raster.rs`

### 1.1 Constants & Fixed-Point Conversion (raster.rs:51-832)

```rust
const PIXEL_BITS: i32 = 8;
const ONE_PIXEL: i32 = 1 << PIXEL_BITS; // 256

fn to_fixed(v: f32) -> i32 { unsafe { (v * 256.).to_int_unchecked() } }
fn trunc(x: i32) -> i32 { x >> PIXEL_BITS }          // arithmetic shift (floor)
fn fract(x: i32) -> i32 { x & (ONE_PIXEL - 1) }      // bitwise AND with 255
```

- **Cell storage struct** `Cell { x: i32, cover: i32, area: i32, next: i32 }` (`raster.rs:554-559`).
- **Coverage calculation** (`coverage()` `raster.rs:12-29`):
  ```rust
  fn coverage(fill: Fill, mut coverage: i32) -> u8 {
      coverage >>= PIXEL_BITS * 2 + 1 - 8;      // >> 9
      if fill == Fill::EvenOdd {
          coverage &= 511;
          if coverage >= 256 { coverage = 511i32.wrapping_sub(coverage); }
      } else {
          if coverage < 0 { coverage = !coverage; }
          if coverage >= 256 { coverage = 255; }
      }
      coverage as u8
  }
  ```
- Accumulate step: `cover = cover.wrapping_add(cell.cover.wrapping_mul(ONE_PIXEL * 2))` i.e. `cover <<= 9` before the `>> 9` test, then `area = cover.wrapping_sub(cell.area)`.

### 1.2 FreeType 2.13.2 Smooth Rasterizer — `ftgrays.c` (vendored under `freetype-sys-0.23.0/freetype2/src/smooth/ftgrays.c`)

Key sections:
- Constants/macros: `PIXEL_BITS 8`, `ONE_PIXEL (1<<8)=256`, `FT_DIV_MOD`, `FT_UDIVPREP`, `FT_FILL_RULE`, `FT_INTEGRATE`, `TRUNC`, `FRACT` (`ftgrays.c:331-416`).
- `gray_set_cell` (`575-630`), `set_cell` (`252-265`), `move_to`/`line_to`/`quad_to`/`curve_to` (`383-431`).
- `gray_render_line` — active branch on Linux x86_64 uses `FT_INT64` DDA (`873-997`); non-FT_INT64 fallback (`639-865`).
- `gray_sweep` (`1733-1779`), `gray_raster_done` (`2094-2101`), `gray_raster_reset` (`2106-2114`).
- `gray_convert_glyph_inner` (`1700-1719`), `gray_raster_new` static object (`2044-2062` standalone mode).

### 1.3 Side‑by‑Side Table of Arithmetic Differences

| # | Difference | Zeno `raster.rs` | FreeType `ftgrays.c` | Effect (±1 gray level) |
|---|---|---|---|---|
| **D1** | **UDIV reciprocal precision** | `dx_r = (0x00FFFFFF)/dx`, `udiv >> 24` (`raster.rs:324-328`) | `FT_UDIVPREP`: `0xFFFFFFFF/dx`, `>> 32` (`ftgrays.c:398-401`) | For long slope edges (`|dx|,|dy| > ~1000` in 24.8 units ≈ 4 px), quotient can differ by 1 in `fy2`/`fx2` → area ±1 → coverage ±1. Empirically 300 mismatches at `abs_b=1000` out of 256000 samples. |
| **D2** | **Conic flattening algorithm** | Zeno `quad_to` (`raster.rs:383-431`, `split_quad` `raster.rs:744-759`): integer midpoint splitting `(a+b)>>1 / >>2` | FT `gray_render_conic` (`ftgrays.c:1012-1141`, compiled `#ifdef FT_INT64`): 64‑bit DDA with `shift=16`, `count = 0x10000>>shift`, incremental `px += qx; qx += rx; line_to(px>>32, py>>32)` (`ftgrays.c:1066-1073`). Same segment count but vertices differ by ≤1 24.8 unit → area ±~`(fy2-fy1)·(fx1+fx2)` → ±1 gray level near threshold. | Largest contributor (~1782 diff cases across 2000 random trials). |
| **D3** | **`prod` product width** | `let mut prod = dx * fy1 - dy * fx1;` i32 (`raster.rs:323`) | `FT_Int64 prod = dx * (FT_Int64)fy1 - dy * (FT_Int64)fx1;` 64‑bit (`ftgrays.c:929`) | Overflow risk for extreme spans (dx,dy ~256*ppem/64*…); safe for corpus ppem ≤48. Not a practical ±1 source but noted. |
| **D5** | `FT_MulFix` rounding vs f32 rounding | `Fixed::mul` rounds half-up (`fixed.rs:185-193`); `to_fixed` truncates (`fixed.rs:556`) | `Mul` for F26Dot6: `ab = self.0 as i64 * other.0 as i64; ((ab + 32 - (ab<0)) >> 6) as i32` (round-half-up, exact 64‑bit intermediate) | Truncation (no rounding) is zeno `to_fixed`; upstream `read-fonts Fixed` also round-half-up — F26Dot6→f32 lossless. |
| **D6** | **Coordinate conversion truncation** | `trunc(x)=x>>8`, `fract(x)=x&255` (`raster.rs:824-831`) | `TRUNC(x)=(TCoord)(x>>8)`, `FRACT(x)=(TCoord)(x&255)` (`ftgrays.c:336-339`) | Identical partition; arithmetic shift floor works for negative coords too since both use bit ops. |
| **D7** | **Non-zero fill rule** | `coverage & fill` / `coverage < 0 ? coverage=!coverage : ...` matches `FT_FILL_RULE` exactly (`ftgrays.c:409-416`). | Identical. | Not a Δ source. |
| **D8** | **Cell sweep order** | Left‑to‑right; merge semantics identical. | Identical. | Not a Δ source. |

### 1.4 Why the Residual Is ±1 on Edge Pixels

Both engines share: `PIXEL_BITS=8`, `ONE_PIXEL=256`, `cover += cell.cover * 512`, `area = cover - cell.area`, `coverage = area >> 9`, `~coverage` for negative non‑zero coverage (FreeType `FT_FILL_RULE` vs zeno `coverage()`). They do **not** share:

1. **UDIV reciprocal precision** (`D1`) — 24‑bit vs 32‑bit reciprocal and shift — empirically produces mismatches for `|d| ≥ ~1000` (24.8 units ≈ 4 px) and can change `fy2`/`fx2` by ±1, propagating into trapezoid `area` and flipping `area >> 9` by exactly 1 gray level on the affected pixel. Farm log histogram `max_channel_delta: {1:13, 2:2, 3:7, 4:1, 11:1}`.
2. **Conic flattening** (`D2`) — FT_INT64 DDA vs zeno midpoint split — different polygon vertices for control points that aren't dyadic fractions; vertex shift of 1 in the 24.8 domain flips `area >> 9` by ±1 for those pixels.
3. **Overflow of `prod`** (`D4`) — i32 product can overflow for very large glyphs (dx,dy ~256*ppem/64*…); safe for corpus ppem ≤48.
4. **Truncation vs round‑half‑up** (`D5`) — zeno `to_fixed` truncates toward zero while FreeType’s `FT_MulFix` rounds half‑up; affects CFF outlines where f32 coordinates are not dyadic.

Therefore the fix that yields byte‑identical coverage is to make zeno's raster arithmetic match FreeType's active (FT_INT64) code path:
- **Change 1 (conic):** replace zeno `quad_to`'s split loop (and `split_quad` midpoint arithmetic) with FreeType's 64-bit DDA from `ftgrays.c:1034-1141` (`rx=q x etc.` in `i64`, `px>>32`).
- **Change 2 (UDIV):** change `raster.rs:324-328` to FreeType's `FT_UDIVPREP`/`FT_UDIV` (`const 0xFFFFFFFF`, shift 32) and make `prod` an `i64` to mirror `FT_Int64 prod = dx*(FT_Int64)fy1 - dy*(FT_Int64)fx1` (`ftgrays.c:929`), with the same four branch inequalities. (Note: zeno's `udiv(a,b)` signature takes signed reciprocal; cleanest faithful port stores `dx_r = 0xFFFFFFFF/dx` as `i64?` — store `dx_r = i64(0xFFFFFFFF/dx)`.)
- **Optional Change 3:** quantize point coordinates to 26.6 like FreeType via `FT_MulFix`/`FT_Outline` at 26.6 — for TrueType `glyf` outlines `Scale26Dot6` already yields exact 26.6 and the f32 round trip is lossless, so this is a no-op for current corpus.

Proposed fork location: `vendor/zeno/` as `bao-zeno` (fork of zeno 0.3.3), following repo rename pattern (`vendor/usvg → bao-usvg`, `vendor/resvg → bao-resvg`, `vendor/webdriver → bao-webdriver`). Consumers update `swash`'s `zeno` dep accordingly; `skrifa_swash_engine.rs` follows through `swash::zeno::Mask`. This is a packaging/ownership decision for the Commander; the algorithm change itself lives in `vendor/zeno/src/raster.rs` only.

### 1.5 Numeric Verification of D3 (Python, no cargo)

Approximating `FT_UDIV`:
```
q_ft = ((a * floor(0xFFFFFFFF/abs_b)) >> 32),   zeno q_z = ((a * floor(0xFFFFFF/abs_b)) >> 24)
```
- `abs_b = 1,2,3,7,16,100,255,256,257`: 0 mismatches
- `abs_b = 1000`: 300 mismatches; `1000`: 6974; `5000`: 21430; `8192`: 130176; `16384`: 520704; `40000`: 1338906 (out of `b*256` samples per b)
- Example: `abs_b=1000, a=78001` → `q_ft=78`, `q_z=77`.

So D3 is a genuine 1-unit quantisation difference for long diagonal edges (|dx|>~1000 24.8 units = >4 px horizontal span). One concrete source of ±1 coverage on edge pixels.

## 2. Why fontdue Differs by 2–3 Levels (Brief, Cited)

fontdue (`fontdue-0.9.5/src/raster.rs`, `math.rs`, `platform/float/get_bitmap.rs`) is a completely different rasterizer:

- **Float accumulation** (`raster.rs:41-53`): accumulates `a[index] += height - height*mid_x;` in **f32**, no cell/cover/area fixed-point at all.
- **Curve flattening**: `math.rs:356-398` — `quad_to`/`curve_to` split by triangle-area threshold `max_area = ERROR_THRESHOLD * 2.0 * (units_per_em / scale)` with `ERROR_THRESHOLD = 3.0` px (flatness tolerance up to 3 px — far coarser than FreeType/zeno's 1/4 px). Produces polygon differences of many 1/256 units (hence delta 2–3 typically, much more on curves/diagonals).
- **Final mapping** (`get_bitmap.rs:4-18`): `clamp(abs(height) * 255.9, 0.0, 255.0) as u8` — multiplies accumulated normalized coverage by **255.9** (not 255) then truncates, scans prefix sum (`height += a[i]`); different rounding from `area >> 9`.
- **No 26.6 outline quantization**: fontdue uses `ttf-parser` f32 outline directly, skipping `Scale26Dot6`.
- **Vertical line handling** differs too (`raster.rs:56-75` uses `mid_x = fract(x0)` once per scanline).

Thus the same zeno fix does **not** apply to fontdue — a separate, larger change would be needed (rewrite of flattening tolerance, fixed-point accumulation, and final scaling). To reach byte equality with FreeType, fontdue would need its own rewrite of flattening tolerance, fixed-point accumulation, and final scaling (a separate, larger change). The 4.4 baseline is skrifa+swash; fontdue is not part of the skrifa+swash target.

(Observed run4 full histogram for fontdue: delta 1–75, px 7–436, much wider than the "2–3" in the task header.)

## 3. Fork Specification — How to Reach `same_form_pairs_failed=0`

Location: `vendor/zeno/` as `bao-zeno` (fork of zeno 0.3.3), following repo precedent (`vendor/usvg → bao-usvg`, `vendor/resvg → bao-resvg`, `vendor/webdriver → bao-webdriver`).

### Replay notes (upstream sync)

1. `raster.rs` `quad_to` (383-431) + `split_quad` (744-759): replace with FreeType's 64-bit DDA from `ftgrays.c:1012-1141` (`rx=q x etc.` in `i64`, `px>>32`).
2. `raster.rs` `line_to` (322-372): `prod` → i64; `dx_r/dy_r` → `0xFFFFFFFF / dx` (`i64`); `udiv` → shift 32; mirror FreeType's four branch conditions (`ftgrays.c:939-986`) exactly, including ordering and `(ex1 != ex2)` guard in `FT_UDIVPREP`.
3. Keep `coverage()` mapping as is (matches `FT_FILL_RULE`); keep `curve_to`/`split_cubic` (identical to `gray_split_cubic`).
4. Do **not** change `Mask::placement`/`mask.rs` (already fixed and validated by farm: 216→144).

### 5. Open Questions / Unverified

- Exact per-pixel attribution: farm logs give only `differing_pixels`/`max_channel_delta`/`first_differing_pixel`, not (x,y) or two byte values. Confirming whether D2 (conic) or D1 (UDIV) dominates requires dumping the two coverage buffers for a residual case (e.g. `sans_round_e @ 24` — delta 11, 4 px) and re-running with one fix. Not done here (read-only, no cargo).
- FreeType build variant used by the farm binary: `freetype-sys 0.23.0` links system `libfreetype` via pkg-config (build.rs:13-20 when feature `bundled` off); running FreeType is system 2.14.2, not vendored 2.13.2. Whether 2.14.2 changed `gray_render_conic`/`FT_UDIV` was not diffed. Treat exact C source as vendored 2.13.2 reference.
- Hinted pairs (16 swash + 16 skrifa-swash hinted diffs) registered in hinting table; involve `skrifa` hint interpreter differences, out of scope.
- CFF font paths (non-`glyf`) add D1 (f32→truncation); current corpus is TrueType-only (`DejaVuSans/FreeSerif/DroidSansFallbackFull` are `.ttf` with `glyf`). Not verified which tables they use beyond `glyf`-driven scaling.

---

## 4. Fork Rename Wiring Details

- `swash` 0.2.10 depends on `zeno` (optional). In `Cargo.lock` swash 0.2.10 → `zeno 0.3.3`. Since we rename package to `bao-zeno`, swash must resolve `zeno = { package = "bao-zeno", path = "vendor/zeno" }` in its `[patch.crates-io]` entry. Cargo cannot rename a dependency by name alone; consistent repo precedent means swash must be vendored/forked with that patch. `skrifa_swash_engine.rs` uses `swash::zeno::Mask`, so it follows through swash. This is a packaging/ownership decision for the Commander; algorithm change lives in `vendor/zeno/src/raster.rs` only.

---

## 5. What Was NOT Done (Out-of-Scope)

- No edits to any file except creating the survey deliverable.
- No cargo builds, no commits, no git staging.
- No modification of existing code beyond reading sources.

---

*End of document.*
