# Design

## Context

The pure-Rust program is a multi-month, multi-wave effort spanning two new self-developed subprojects (baojs JS engine, baotls TLS fork) and ~16 library replacements/decommissions in the bao tree. Canonical scope lives in `eval/full-pure-rust-tech-proposal.md` (rulings ledger R1–R13) and `eval/full-rust-ification-plan.md` (living per-library status table); governance anchors are PRD-REQ-PURE-009/010 and SPEC REQ-PURE-001/007. The measured native boundary (session probes): mozjs 1799 C++, libuv 323 C, libarchive 445 C, lsquic 92 C, c-ares 91 C, uWS 29 C + 2 cpp, boringssl csrc 300 C/C++ (492 incl. headers), simdutf 1 C, plus registry-side aws-lc-sys/libz-sys/zstd-sys/libsqlite3-sys/tikv-jemalloc-sys and the feature-gated gstreamer family.

## Goals / Non-Goals

**Goals:**
- A dependency-ordered DAG that any wave can be executed against without re-deriving prerequisites
- PoC gates that make every cutover reversible (incumbent stays until the gate passes)
- Legislative and governance changes (CLAUDE.md amendment, stale-decision cleanup) done before code cutover begins

**Non-Goals:**
- Implementing any replacement in this change (plan only)
- baojs P5 servo integration (explicit separate user ruling required before any bao-tree script-stack work)
- Changing the fingerprint constitution (REQ-PURE-001): BoringSSL stays production TLS until baotls PoC passes the wire oracle with zero diff

## Decisions

1. **Wave ordering follows dependency, not value**: W1 (legislation + allocator deletion + surveys + zero-consumer decommissions) has no external dependencies and unblocks everything; W2's two PoCs (uWS, baotls) are independent of each other but both gated on fingerprint tooling; W3 PoCs depend on nothing but are lower-risk, so they ride after W2 to keep the two hardest items from starving each other of farm bandwidth; W5 cutovers depend on all PoCs.
2. **baojs/baotls run as parallel tracks in separate repos** (`/home/putao/code/rust/baojs`, future `baotls`), coordinated only at milestone boundaries — no cross-dependency with main-tree waves until P5/servo-integration ruling.
3. **PoC-or-no-switch invariant**: every candidate (hickory/rustybuzz/swash/simdutf8/turso/libz-rs/quiche) is proven by paired comparison against the incumbent before cutover; >5% farm-bench regression blocks closure. A failed gate = incumbent stays + honest report.
4. **Allocator deletion (R12) is a direct ruling, not PoC-gated**: remove `install-global-allocator`/`use-jemalloc`/`allocation-tracking` features, tracking.rs, the jemalloc platform module, optional deps, and the bao_bin enablement line; process allocator becomes System; tikv-jemalloc-sys exits the lock.
5. **Wave DAG shape**:
   - W1 → W2 → W3 → W4 → W5 (main tree, strictly ordered)
   - W1 → W2 (baotls PoC needs CLAUDE.md amendment done)
   - baojs P1–P5 independent chain
   - W5 cutover of each item depends on that item's PoC (W2/W3/W4) being green

## Risks / Trade-offs

- **Fingerprint parity is the highest-risk gate** (baotls + uWS): if the Chromium wire oracle shows non-zero diff that cannot be eliminated, the item halts with incumbent retained — this is an accepted program risk, not a failure of the plan.
- **fork-rustls maintenance burden**: upstream opposes fingerprint-mimicry; every 0.23→0.24 absorption will require patch replay (same class as the vendor/servo 31-item patch list). User has accepted this.
- **turso maturity**: 0.9.0-pre.9 is pre-1.0; the bun:sqlite Node-compat gate (full existing test suite green + SQLite-oracle semantics comparison) is the guard against premature cutover.
- **Program duration**: this is a quarters-scale effort; the living plan table is the anti-drift mechanism (every wave close updates it with measured evidence).
