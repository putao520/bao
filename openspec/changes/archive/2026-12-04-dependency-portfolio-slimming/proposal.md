# Proposal

## Why

The 2026-12-04 alignment wave made the registry surface clean, which exposed the next structural cost: the dependency portfolio is wider than it needs to be. `Cargo.lock` carries 1012 packages, of which 59 package names resolve to more than one version (e.g. `sha2 0.10.7|0.11.3`, `rand 0.8.6|0.9.4|0.10.2`, `phf 0.11.3|0.13.1|0.14.0`, `hashbrown` five lines). Duplicated lines mean duplicated code in the binary, duplicated audit surface, and divergent feature/API behavior. Separately, six crates compile linked C/C++ sources (`boringssl_sys`, `cares_sys`, `libuv_sys`, `lsquic_sys`, `uws_sys`, `libarchive`) whose necessity has never been re-evaluated against pure-Rust equivalents. A disciplined portfolio audit is the only honest way to decide what can be trimmed without degrading the anti-fingerprinting red line or performance.

## What Changes

- **Deep dependency audit** producing a decision matrix: for each duplicated-version cluster, classify owner (our manifests vs upstream-owned servo/stylo/mozjs pins vs forced by semver-incompatible transitive constraints) and decide converge / justify-keep.
- **Pure-Rust migration evaluation** for the C/C++ link face: for each C-linked crate, identify the consumed symbol/feature surface and evaluate mature pure-Rust replacements, with explicit red lines (BoringSSL TLS/stealth fingerprinting stays C; performance-critical SIMD stays unless a benchmarked pure-Rust replacement exists) and a benchmark gate for any swap.
- **Functional-overlap inventory**: our own `bun_*` crates vs third-party crates doing the same job (base64, url, sha/hmac, collections) with keep/unify/justify decisions grounded in the existing reuse ladder.
- **Convergence execution** for clusters owned by our manifests (e.g. `base64 0.22→0.23`/`bun_base64` unification, `phf` line alignment, rand/sha line alignment where our crates are the outlier), each verified by a lock audit and a farm build.
- Deliverable artifacts: an audit report committed to the repo, decision records per candidate, and the convergence changes that are safe to land in this change.

No public-API **BREAKING** changes: swaps are internal dependency substitutions staged behind the audit; anything requiring behavior/API change is recorded as a decision record and, if accepted, becomes its own change.

## Capabilities

### New Capabilities
- `dependencies/duplicate-version-convergence`: policy and mechanics for converging same-crate multi-version lines where our manifests control the constraint, with explicit exceptions for upstream-owned pins and semver-forced duals.
- `dependencies/functional-overlap-registry`: a durable registry of functionally overlapping dependency clusters with per-cluster decisions (keep / unify / replace / justify-dual) and the reuse-ladder rationale.
- `dependencies/pure-rust-migration`: criteria and evidence requirements for replacing C/C++-linked crates with pure-Rust implementations, including the stealth/performance red lines and the benchmark gate.

### Modified Capabilities
<!-- None: no existing capability's requirements change; the release-side capabilities from the previous change are unaffected. -->

## Impact

- Audit inputs: `Cargo.lock` (duplicate-name scan, 59 clusters), all `Cargo.toml` manifests (version/feature declarations), `build.rs`/cc usage, servo/stylo/mozjs vendored pin topology.
- Code/manifests touched by convergence: clusters owned by our crates (`base64`, `phf`, `rand`, `sha1`/`sha2`, `bitflags` outliers), possibly `bao_browser`/`js_parser`/root workspace deps.
- Deliverable files: audit report under the repo's plan/audit conventions, OpenSpec decision records in this change, and whichever safe convergence edits are accepted.
- Verification: `Cargo.lock` duplicate-count deltas, farm `cargo check` for touched crates, and full-farm `bao-core` check at wave end.
