# Proposal

## Why

User rulings 2026-12-08 (ledger R1–R13, canonical载体 = `eval/full-pure-rust-tech-proposal.md` v2 on branch `pure-rust-eval`, commit `1c514b1ec`) mandate a full pure-Rust-ification of the bao runtime: every non-pure-Rust native dependency is replaced, decommissioned, or self-developed. This is a super-large multi-wave program (mozjs 自研 baojs, boringssl fork-rustls baotls, SQLite→turso, allocator-feature deletion, uWS/c-ares/harfbuzz/freetype/simdutf/lolhtml/libuv/tcc/libarchive/libz/zstd lines) that needs a single DAG development plan as the execution truth source — this change is that plan.

## What Changes

- **Plan-only change**: creates the canonical OpenSpec DAG (proposal/spec/design/tasks) for the full pure-Rust program; no project code is modified in this change.
- Program content (executed by later changes per the DAG):
  - mozjs (1799 C++ files) → self-developed **baojs** subproject (JIT-first: Cranelift tier-1 + generational GC + ICU4X 2.3 direct).
  - boringssl (csrc 300 C/C++) → **baotls** (fork-rustls, profile-driven ClientHello; gate = Chromium wire oracle JA3/JA4/extension byte diff = 0).
  - SQLite (libsqlite3-sys, bun:sqlite) → **turso** (0.9.0-pre.9) behind SQL-semantics PoC; gate = bun:sqlite existing test suite all green.
  - Custom allocator features (`install-global-allocator`/`use-jemalloc`/`allocation-tracking` + bao_bin enablement) → **deleted wholesale** (direct ruling, not PoC-gated).
  - uWS/uSockets → mio+hyper+tungstenite re-implementation of `bun_uws::App` (legislation amendment + Stealth H2 AKAMAI fingerprint parity gate).
  - c-ares → hickory-resolver; harfbuzz/freetype → rustybuzz or swash; simdutf → simdutf8+encoding_rs; lolhtml → direct `lol_html` (REQ-PURE-008); libuv (323 C) → decommission via bao_uloop; tcc → decommission (zero consumers measured); libz-sys → libz-rs; libarchive/zstd → consumer surveys then disposition.
  - aws-lc-sys converges away with baotls; gstreamer stays feature-gated zero-default with symphonia registered as the pure-Rust media candidate.
- Governance anchors: PRD-REQ-PURE-009/010 (landed), SPEC REQ-PURE-001 (baotls long-term line AC), REQ-PURE-007 (superseded markers), memory `pure-rustification-program`.

## Capabilities

### New Capabilities
- `pure-rust-program`: the cross-cutting program capability — wave DAG, PoC gates, legislation amendments, fingerprint/performance invariants, and per-library replacement requirements for the full pure-Rust-ification of bao's native boundary.

### Modified Capabilities
(none — existing specs REQ-PURE-001/007/008 already carry their deltas in the gsc SPEC store; this change's spec is a new capability, not a modification of those.)

## Impact

- **Affected code (when waves execute)**: `vendor/servo/components/allocator` (feature deletion), `src/bao_bin/Cargo.toml` (allocator feature enablement line), `src/uws_sys` + `src/uws` (re-implementation), `src/cares_sys`+`bun_dns`, `src/lolhtml_sys`, `src/tcc_sys`, `src/libuv_sys`, fonts stack, `src/bao_runtime` (sqlite backend), `vendor/mozjs` (long-term: replaced by baojs), `src/boringssl_sys`+bridge (long-term: baotls).
- **New repos**: `/home/putao/code/rust/baojs` (exists, PLAN.md P0 committed) and future `baotls`.
- **Dependencies**: mio 1.2.1 / hyper 1.10 / tungstenite 0.30 / simdutf8 0.1.5 / rustls 0.23.46 already in lock; hickory-resolver / rustybuzz / swash / turso / quiche to be added at their PoC waves.
- **Legislation**: CLAUDE.md「复用优先/禁替代 us_socket_*」条目修订为已由纯 Rust 栈取代(用户裁决 2026-12-08)——W1 修订。
- **Risks**: fingerprint constitution (REQ-PURE-001) — every TLS/H2 wire-touching swap must pass Chromium wire oracle diff=0; Node-compat commitment for bun:sqlite; servo script stack rewrite scale for baojs P5 (constitutional, separate ruling).
