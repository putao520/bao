# Decision: duplicate-version convergence exceptions

Scope: every cluster the scanner does **not** classify as an editable in-house outlier, plus the two in-house clusters whose convergence is blocked by registry consumers. Evidence is the `scripts/dep-audit.py` reverse-edge blocker list (lock dependents per resolved version), regenerated 2026-12-04.

## In-house clusters blocked by external consumers

| Cluster | Editable deciders | Blocker evidence (version <- external dependents) | Disposition |
|---|---|---|---|
| `base64` | `Cargo.toml`, `src/base64`, `src/bao_browser` (0.22) | 0.22.1 <- `bcrypt 0.19.2`, `content-security-policy 0.9.0`, `headers 0.4.1`, `hyper-util 0.1.20`, `rust-argon2 3.0.0`, `serde_with 3.22.0`, `swc_ecma_transforms_react 49.0.0`, `webdriver 0.54.0` | `justify-dual`: moving our declarations cannot remove the 0.22 line; see `base64.md` |
| `hashbrown` | `Cargo.toml`, `src/collections` (0.15) | 0.15.5 <- `oxc_allocator 0.52.0`, `petgraph 0.8.3` (plus our `bun_collections`); 0.12.3 <- `indexmap 1.9.3`; 0.14.5 <- `dashmap`/`hstr`/`swc_allocator`; 0.16.1 <- `hashlink`/`rsqlite-vfs` | `justify-dual`: four of five lines are external/vendor-anchored; see `collections-hashbrown.md` |

## Upstream-owned / semver-forced clusters with recorded blockers

| Cluster | Blocking owner (sample) | Disposition |
|---|---|---|
| `phf` 0.11.3 / 0.13.1 / 0.14.0 | 0.11 held by EXT `swc_ecma_ast`/`swc_ecma_parser`/`swc_ecma_transforms_base`/`oxc_regular_expression`/`oxc_syntax`; 0.13 held by `cssparser 0.36`/`selectors 0.37`; 0.14 held by vendored servo components | `justify-dual` (workspace line 0.11 is the majority; convergence to 0.14 would not remove 0.11/0.13) |
| `rand` 0.8.6 / 0.9.4 / 0.10.2 | 0.8 <- `phf_generator` (build-only); 0.9 <- `rav1e 0.8.1`; 0.10 <- `tungstenite 0.30.0` | `justify-dual`; prior campaign already removed the tungstenite 0.26-driven 0.9 usage, rav1e keeps a residue |
| `sha1` 0.10.6 / 0.11.0 | 0.10 <- `headers 0.4.1`, `swc_ecma_transforms_react 49.0.0`; 0.11 <- `tungstenite 0.30.0` | `justify-dual`; see `sha-hmac.md` |
| `sha2` 0.10.9 / 0.11.0 | 0.10 <- `content-security-policy 0.9.0`; 0.11 RustCrypto consumers | `justify-dual`; see `sha-hmac.md` |
| `bitflags` 1.3.2 / 2.x | 1.3 <- `core-graphics`/`core-graphics-types` (macOS backends); 2.x broad ecosystem | `justify-dual` |
| `criterion` 0.5.1 / 0.6.0 | dev-dependency of vendored `bao-mozjs`/`bao-mozjs-icu-*` and `bun_js_parser`; bench-only | `justify-dual` (compile-time only; prior audit classified as optional low-value follow-up) |
| `criterion`-driven `itertools` 0.10/0.13/0.14/0.15 | registry `criterion`, `bindgen`, `rav1e`, `gstreamer`, vendored servo/stylo | `justify-dual` |
| `toml` 0.8/0.9/1.x | `cbindgen 0.29.4`, `system-deps 7.0.8`, vendored servo/Bun consumers | `justify-dual` (upstream-owned lines) |
| `skrifa`/`read-fonts` two lines | `glifo 0.3.0` vs vendored servo fonts | `justify-dual` |
| Remaining semver-forced families (transitive-only, e.g. `darling`×3, `windows-*`, `syn`, `thiserror`, `getrandom`, `indexmap`, `digest`-support crates, `cssparser-macros`, `heap`/`foldhash`, `nom`, `hex`, `heck`, `pastey`, `siphasher`, `winnow`, `embedded-io`, `compact_str`, `cookie`) | proc-macro/ecosystem/OS crates each pinned by different upstream packages; scanner shows no editable decider on the outlier line | `justify-dual` by classification (no repository-owned constraint creates the split) |

## Verification

Post-decision lock audit: cluster count stays at 59 and no duplicate line was added or removed (no manifest edit was made in this change). The scanner's `classificationCounts` (in-house=2, upstream-owned=7, semver-forced=50) and per-cluster blocker lists are the reproducible evidence for every disposition above.
