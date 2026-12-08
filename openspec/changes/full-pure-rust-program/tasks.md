# Tasks

## 0. Plan-only gate (this change)

- [ ] 0.1 Confirm this change ships zero code edits to the bao tree (planning artifacts only; waves W1+ execute in follow-up changes under this DAG)

## 1. W1 — Legislation + direct rulings + surveys

- [ ] 1.1 Amend CLAUDE.md「复用优先」table: mark the `us_socket_*` / libuwsockets.cpp row as superseded by the pure-Rust re-implementation ruling (user ruling 2026-12-08), with the fingerprint-parity gate noted
- [ ] 1.2 Delete the allocator feature set wholesale (R12): remove `install-global-allocator` / `use-jemalloc` / `allocation-tracking` features, `tracking.rs`, the jemalloc platform module, tikv-jemalloc-sys/tikv-jemallocator optional deps from `vendor/servo/components/allocator`; drop the feature line in `src/bao_bin/Cargo.toml`; update the CLAUDE.md allocator patch row to「特性已删除」
- [ ] 1.3 Verify post-deletion: farm `cargo check -p bao_bin` green; repo-wide zero `install-global-allocator` references; Cargo.lock free of tikv-jemalloc-sys
- [ ] 1.4 libuv consumer survey: map every `bun_libuv_sys` consumption face (Node-compat remnants) and produce the decommission inventory for bao_uloop takeover
- [ ] 1.5 tcc decommission: confirm zero-consumer status (already measured), delete `src/tcc_sys` and any dead references
- [ ] 1.6 lolhtml de-sys (REQ-PURE-008): switch the binding layer to consume the upstream `lol_html` crate directly; delete the sys wrapper
- [ ] 1.7 libarchive format-coverage survey (445 C files): enumerate the archive formats Bun.install actually unpacks, to decide zip/tar crate coverage vs. retained subset
- [ ] 1.8 zstd consumer survey: determine whether zstd is decode-only in this tree (ruzstd candidate) or broader

## 2. W2 — High-risk PoCs (fingerprint-gated)

- [ ] 2.1 uWS re-implementation PoC: mio+hyper+tungstenite prototype behind the `bun_uws::App` facade (API unchanged), including per-WebViewId H2 SETTINGS injection via hyper's http2 settings surface
- [ ] 2.2 uWS fingerprint parity gate: Chromium wire oracle comparison — JA3-adjacent H2 SETTINGS/frames byte diff must be 0 before any cutover
- [ ] 2.3 uWS performance gate: farm same-machine bench (throughput/latency/concurrent connections) vs uSockets baseline; >5% regression blocks closure
- [ ] 2.4 baotls fork setup: fork rustls, create the `baotls` subproject repo with PLAN.md mirroring baojs structure
- [ ] 2.5 baotls PoC: profile-driven ClientHello serialization (cipher list/order, extension list/order, per-profile GREASE, compression algorithms) injected from an SSLConfig-shaped registry
- [ ] 2.6 baotls fingerprint parity gate: Chromium wire oracle — JA3/JA4/extension byte diff must be 0; failing this halts the line with BoringSSL retained
- [ ] 2.7 On baotls pass: SSLConfig registry → baotls mapping + per-WebViewId bucket migration; retire bssl-sys/csrc (300 C/C++); switch servo net/script rustls provider off aws-lc-rs so aws-lc-sys exits the graph

## 3. W3 — DNS / SIMD / SQL PoCs

- [ ] 3.1 c-ares → hickory-resolver PoC: paired comparison on real resolution semantics (A/AAAA/CNAME/EDNS/timeouts/concurrency); retire the `external-cares` feature face on pass
- [ ] 3.2 simdutf → simdutf8 + encoding_rs: per-API comparison matrix (validate/convert family); std::simd for uncovered APIs
- [ ] 3.3 turso SQL-semantics PoC: SQL semantics/error codes/edge behaviors vs a SQLite oracle corpus
- [ ] 3.4 bun:sqlite Node-compat gate: entire existing test suite green against the turso backend; libsqlite3-sys retires only on pass

## 4. W4 — Font stack PoCs

- [ ] 4.1 rustybuzz vs swash shaping comparison: glyph-cluster output on real fonts + WPT text-layout surface; decide rustybuzz vs swash (swash may converge shaping+rasterization)
- [ ] 4.2 freetype rasterization comparison: swash/fontdue pixel-level comparison (hinting differences recorded honestly) + WPT reftest rendering regression
- [ ] 4.3 On pass: switch the servo fonts stack; harfbuzz-sys and/or freetype-sys exit the lock

## 5. W5 — Production cutovers

- [ ] 5.1 Per-item cutover commits (each PoC-green item gets its own commit + full verification gate)
- [ ] 5.2 libz-sys → libz-rs-sys switch across consumers (mozjs already has the `libz-rs` feature)
- [ ] 5.3 libuv decommission execution per the 1.4 survey (bao_uloop takeover, then delete `bun_libuv_sys`)
- [ ] 5.4 Farm full-test green gate for each cutover wave; update `eval/full-rust-ification-plan.md` status column with measured evidence per wave

## 6. Parallel track — baojs subproject (P1–P5)

- [ ] 6.1 P1: parser decision (reuse boa_parser vs self-write) + bytecode definition + minimal register-machine interpreter; test262 smoke subset ≥500 cases; farm bench baseline
- [ ] 6.2 P2: full ES2020 semantics (closures/prototypes/exceptions/generators) + GC v1 (generational mark-sweep); test262 ≥60%; leak-free soak
- [ ] 6.3 P3: Cranelift JIT tier-1 + tiering (hot-count/deopt frame); ≥10× vs boa, ≥0.5× vs SM153 Baseline on farm compute benches
- [ ] 6.4 P4: Intl (ICU4X 2.3 direct) + modules/async/microtasks; Intl subset parity vs SM153
- [ ] 6.5 P5: servo integration feasibility assessment — **requires explicit separate user ruling before any bao-tree work**
- [ ] 6.6 Each wave close: update baojs/PLAN.md and the row #1 status in `eval/full-rust-ification-plan.md`

## 7. Governance upkeep (every wave)

- [ ] 7.1 Per-wave: update the living plan status column with farm-measured evidence; PRD-REQ-PURE-010 remains the governance anchor
- [ ] 7.2 Wave-close verification per the repo's wave-end discipline (farm full gates; >5% perf regressions block closure)
