# Design

## Context

- Lock scan (2026-12-04): 1012 packages, **59 duplicate-name clusters**. Representative: `base64 0.22/0.23`, `phf 0.11/0.13/0.14`, `rand 0.8/0.9/0.10`, `sha1 0.10/0.11`, `sha2 0.10/0.11`, `bitflags 1.3/2.11`, `hashbrown` five lines, `windows-*` dual lines, `toml` three lines.
- C-linked crates (build-dependencies contain `cc`): `boringssl_sys`, `cares_sys`, `libuv_sys`, `lsquic_sys`, `uws_sys`, `libarchive`. Others compile foreign sources through their own build scripts (to be enumerated by the audit).
- Ownership facts already observed: servo components pin `base64 0.23` / `rand 0.10` / `sha2 0.11` / `phf 0.14` while some in-house crates use `base64 0.22` (`bao_browser`) and workspace `phf 0.11` (`js_parser`). `bun_boringssl` already replaced c-ares parsing with `std::net`, shrinking the remaining `cares_sys` surface.

## Goals / Non-Goals

**Goals:**
- A committed, reproducible audit (script + report) that classifies every duplicate cluster and every foreign-code link face.
- Decision records for functional overlaps and pure-Rust candidates, each grounded in the reuse ladder and red lines.
- Safe convergences landed in this change with lock-delta and farm verification.

**Non-Goals:**
- Replacing BoringSSL or any stealth-fingerprint-critical C dependency.
- Touching upstream-owned servo/stylo/mozjs pins beyond what the audit classifies as ours.
- Replacing SpiderMonkey (JS engine) or gstreamer (already opt-in packaging feature).
- API/behavior-changing swaps: accepted candidates get their own follow-up change; this change lands only behavior-preserving convergences.

## Decisions

1. **Audit tooling = a standalone Python scanner (`scripts/dep-audit.py`).** It reads `Cargo.lock` and every `Cargo.toml`, emits the duplicate-cluster table with owner classification (in-house / upstream-owned / semver-forced) and the foreign-link table. Rationale: deterministic, zero build coupling, reproducible in CI-less environments; shell grep cannot model `[dependencies.X]` blocks reliably (an earlier audit script bug class).
   - Alternative: `cargo metadata` graph walks. Rejected for the report because metadata cannot classify *ownership* of a constraint; manifest text can.
2. **Cluster ownership test is textual but structural**: a cluster is "in-house" iff a non-vendored manifest declares a version req that selects the outlier line; "upstream-owned" iff only `vendor/servo|stylo|mozjs` manifests do; otherwise "semver-forced" (transitive). The report prints the deciding manifest path for every in-house cluster, so convergence tasks are actionable without re-analysis.
3. **Convergence strategy = majority-line adoption for in-house outliers.** E.g. `bao_browser` `base64 0.22` moves to `0.23` (or to `bun_base64` if the call sites only encode/decode); `js_parser` workspace `phf` moves to the majority `0.14` **only if** the phf macro surface used by the parser is unchanged (decision record verifies via isolated package build). Where an outlier line is transitive-forced (hashbrown/windows-*), the decision is `justify-dual`.
4. **Pure-Rust evaluation excludes two red lines by construction**: `boringssl_sys` (JA3/JA4 wire fidelity is a product requirement; the project previously reverted rustls) and `mozjs`/SM. Every other linked crate gets: consumed-symbol surface, at least one mature candidate or a recorded "none", and a benchmark definition (wall-clock parity on a stated scenario, measured in `test-ci` opt profile; failure ⇒ `justify-keep`).
5. **Functional overlaps are judged by the reuse ladder, not by popularity**: in-house `bun_base64`/`bun_url`/`bun_sha_hmac` are preferred for bao-owned call sites; servo components keep their crates.io equivalents because they are upstream code we do not fork. The registry records both directions so the two systems do not drift into accidentally-new third implementations.
6. **Report location**: `.plans/dependency-portfolio-20261204.md` (the repo's established plan/audit convention); decision records live beside it under `.plans/dependency-decisions/`.

## Risks / Trade-offs

- **Feature-unification illusion on convergence**: workspace builds can hide missing features in isolated package builds (the rc-pin class). → Verify each converged crate with isolated `cargo publish --dry-run`/`cargo check` on the farm before declaring done.
- **Upstream pin churn**: servo/stylo version lines move when upstream absorbs; a "upstream-owned" classification can flip. → The scanner prints the deciding manifest, so a flip is visible in the next audit run; decisions are re-checked at wave end.
- **Benchmark noise for pure-Rust swaps**: micro-benchmarks on shared farm hardware are noisy. → Gate uses ≥5 runs, median-of-medians, and a generous parity band recorded per candidate; doubtful results defer to a dedicated benchmark change rather than forcing a swap.
- **Convergence can force source edits** (e.g. phf 0.11→0.14 macro differences). → Each convergence decision includes a compile gate; if source changes exceed a small diff, the cluster is downgraded to `justify-dual` in this change and a migration is filed separately.

## Migration Plan

1. Land the scanner + report (no dependency changes yet).
2. Fill the functional-overlap registry and the pure-Rust decision records from the report.
3. Execute the accepted safe convergences (manifest-only or minor source edits), each with isolated build verification.
4. Wave-end: lock-delta audit (cluster count must drop, no new duplicates), farm `cargo check -p bao-core`, commit/push.

## Open Questions

- Does `js_parser`'s phf usage survive 0.11 → 0.14 without source edits? Resolved during task execution by compiling the isolated package; either way the design's decision path (keep dual vs migrate) applies.
- Which crate(s) still consume `cares_sys` after `bun_boringssl` moved to `std::net`? Resolved by the audit's symbol-surface step; the replacement candidate ranking (`hickory-resolver`/`std`) depends on that answer.
