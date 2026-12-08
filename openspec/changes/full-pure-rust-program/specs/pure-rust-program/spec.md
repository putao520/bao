## ADDED Requirements

### Requirement: Program governance and wave DAG

The pure-Rust program SHALL be executed as a dependency-ordered DAG of waves. The system SHALL:

- Maintain `eval/full-pure-rust-tech-proposal.md` (rulings ledger R1–R13) as the canonical scope source, and `eval/full-rust-ification-plan.md` as the living per-library status table.
- Execute waves in dependency order: W1 (legislation amendment + allocator-feature deletion + libuv survey + tcc/lolhtml decommission) → W2 (uWS PoC + baotls fork PoC, both fingerprint-parity gated) → W3 (DNS/SIMD/turso PoCs) → W4 (font stack PoCs) → W5 (per-item production cutover).
- Run the baojs subproject waves (P1–P5) in parallel with the main-program waves; P5 (servo integration) requires an explicit separate user ruling before touching the bao tree.

#### Scenario: Wave gating

- **WHEN** a wave's PoC gate fails (fingerprint parity diff ≠ 0, bench regression > 5%, or oracle mismatch)
- **THEN** the item SHALL NOT be cut over; the failure SHALL be reported honestly and the incumbent C/C++ implementation SHALL remain in production.

### Requirement: Allocator feature wholesale deletion (R12, direct ruling)

The custom allocator capability SHALL be deleted wholesale:

- The `install-global-allocator`, `use-jemalloc`, and `allocation-tracking` features of `bao-servo-allocator` SHALL be removed together with `tracking.rs`, the jemalloc introspection platform module, and the tikv-jemalloc-sys/tikv-jemallocator optional dependencies.
- The `src/bao_bin` feature enablement line SHALL be removed; the process allocator becomes System unconditionally.
- `tikv-jemalloc-sys` SHALL exit Cargo.lock after the deletion wave.

#### Scenario: Allocator deletion

- **WHEN** the W1 deletion lands
- **THEN** `cargo check -p bao_bin` on farm is green, no `install-global-allocator` references remain repo-wide, and the lock contains no tikv-jemalloc-sys entry.

### Requirement: Fingerprint constitution invariant

Every replacement touching TLS or HTTP/2 wire shape (baotls, uWS re-implementation) SHALL pass the Chromium wire oracle with zero JA3/JA4/extension byte difference before cutover, per REQ-PURE-001's baotls long-term line. BoringSSL remains the sole production TLS stack until that gate passes.

#### Scenario: Fingerprint parity gate

- **WHEN** the baotls or uWS re-implementation is ready for cutover
- **THEN** the Chromium wire oracle comparison SHALL show zero JA3/JA4/extension byte difference; any non-zero diff blocks cutover and BoringSSL/uSockets remain in production.

### Requirement: PoC-or-no-switch invariant

Every replacement candidate (hickory-resolver, rustybuzz/swash, simdutf8, turso, libz-rs, quiche) SHALL be proven by a paired-comparison PoC against the incumbent (real DNS resolution semantics, glyph-cluster shaping output, per-API SIMD output, SQL semantics vs SQLite oracle) with farm same-machine benches; a >5% performance regression blocks closure.

#### Scenario: Candidate PoC gate

- **WHEN** a replacement candidate's paired-comparison PoC shows an oracle mismatch or a >5% farm-bench regression
- **THEN** the candidate SHALL NOT be switched in; the incumbent C/C++ implementation stays and the failure is reported honestly.

### Requirement: Node-compat gate for bun:sqlite

The SQLite → turso replacement SHALL keep the entire existing bun:sqlite test suite green; turso SQL semantics are validated against a SQLite oracle before the libsqlite3-sys chain retires.

#### Scenario: turso cutover gate

- **WHEN** the turso backend is wired into `bao_runtime`'s bun:sqlite face
- **THEN** the full existing bun:sqlite test suite runs green against it and the SQL-semantics comparison corpus (vs SQLite oracle) shows parity; libsqlite3-sys retires only after both pass.
