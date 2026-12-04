# Design

## Context

- ICU extracted family: `vendor/mozjs/mozjs-extracted-crates/icu_{collator,collections,normalizer}` are published as `bao-mozjs-icu-*` at 153.3.0. Their tree already carries the `#[cfg(all(test, feature = "icu-meta-dev"))]` gating fix; the exact-pin web is: glue crates (`normalizer_glue`, `properties_glue`, `collator_glue`, `utf16_iter`, `utf8_iter`) pin family members `=153.3.0`; `vendor/mozjs/mozjs-sys` pins those glues `=153.3.0`; `vendor/mozjs/mozjs` pins `mozjs-sys = 153.3.0-5`. Upward consumers use caret (`mozjs ^0.24.1`, `mozjs_sys ^153.3.0-1` in root workspace deps), so they flow automatically.
- `vendor/usvg` is a non-workspace-member fork (`bao-usvg`), so the publish-closure script (members + `vendor/servo/components`) cannot address it. `vendor/usvg/Cargo.toml` declares `[[test]] clip_cycle` and a tracked `tests/` dir that the 0.48.1 registry tarball lacks.
- `rsa` consumers: `vendor/servo/components/net/dbsc/keys.rs` (DBSC proof signing) and the script crate's WebCrypto RSA face. Both target the `0.10.0-rc.19` API and are exact-pinned after the rc→final break. Verified facts about `rsa 0.10.0` final: `PKCS1v15` module is behind the `pkcs1v15` feature; `pkcs1v15::SigningKey` still exists; key types are `PrivateKey`/`PublicKey` with **deprecated aliases** `RsaPrivateKey`/`RsaPublicKey` (deprecation warnings are denied by `[workspace.lints.rust] warnings = deny`); `signature` and `traits` are still re-exported.

## Goals / Non-Goals

**Goals:**
- Ship the ICU test-gating fix to the registry with the whole exact-pin ladder bumped coherently (family, glues, `mozjs-sys`, `mozjs`).
- Publish `bao-usvg 0.48.2` with its tracked `tests/` included.
- Migrate both rsa consumers to `rsa 0.10.0` final, remove the rc pin, and republish `bao-servo-net` / `bao-servo-script`.
- Every publish registry-verified; every touched crate farm-checked (Linux) before upload.

**Non-Goals:**
- Upgrading ICU to any newer upstream line; moving to `rsa 0.11+`; changing DBSC/WebCrypto behavior or public crate APIs.
- Republishing upward mozjs consumers (`bao_engine`/`bun_sm`/…) — they flow via caret; no manifest change needed.
- The `rdb`/servo family-wide migration of every other exact pin.

## Decisions

1. **ICU closure = 9 publishes, not 3.** The test-gating content fix alone lives in the three icu crates, but the in-tree `=153.3.0` pins in five glue manifests and `mozjs-sys` must move to `=153.3.1` for the workspace to resolve — those are content changes, and same-number-drift discipline forbids publishing them under the existing version. Therefore: icu trio → 153.3.1, glue five → 153.3.1, `bao-mozjs-sys` → 153.3.0-6 (pins `=153.3.1`), `bao-mozjs` → 0.24.6 (pins `=153.3.0-6`). Upward caret consumers resolve the new ladder untouched.
   - Alternative considered: skip glue/sys republish and leave registry on the 153.3.0 line. Rejected: in-tree pins would diverge from published glue/sys manifests, re-creating exactly the same-number drift this program exists to remove.
   - Alternative: bump only `mozjs-sys` without `mozjs`. Rejected: `mozjs`'s `=153.3.0-5` pin would exclude `-6`, breaking both local and published resolution.
2. **`bao-usvg` uses the manifest-path channel.** `cargo publish --manifest-path vendor/usvg/Cargo.toml` with a patch bump 0.48.1 → 0.48.2. Consumers (`bao-resvg`, four servo components) use `version = "0.48.1"` caret ranges, which include 0.48.2 — verify, don't edit.
3. **rsa pin strategy = final-line caret, not exact.** Use `rsa = { version = "0.10", features = ["pkcs1v15"] }` (plus whatever default features the code needs — `std`/`encoding`/`getrandom` are on by default and the rc line already relied on them). A plain `"0.10"` requirement does not match pre-releases, admits only 0.10.x finals, and excludes future 0.11. Exact-pin remains forbidden for the final line (nothing to protect against inside a stable patch line).
   - Alternative: keep `=0.10.0` exact. Rejected: unnecessary rigidity; caret on a stable final line is semver-safe and lets patch fixes in.
4. **Migration scope is API-surface adaptation only.** Rename the deprecated key-type aliases to `PrivateKey`/`PublicKey`, switch imports to the final module layout (`pkcs1v15` feature), and keep every behavior (RS256 PKCS#1 v1.5 signing, 3072-bit keygen, JWK thumbprint over canonical DER) identical. Behavior specs are in the delta spec.

## Risks / Trade-offs

- **`mozjs-sys` / `mozjs` publish verification is heavy (SpiderMonkey-scale builds).** → Run the closure in background with per-crate verification and index-propagation retries; accept multi-hour wall clock; do not batch-verify.
- **Exact-pin ladder ordered uploads can hit sparse-index lag.** → Publish strictly bottom-up (icu → glue → sys → mozjs); retry dependents on "failed to select a version" up to a bounded number of passes.
- **rsa final feature-gating changes could expose missing features under the workspace feature-unification illusion.** → Isolated `cargo publish --dry-run` per crate is the gate (this is the exact class that produced the current rc pin).
- **Deprecated aliases compile but warn; workspace denies warnings.** → Rename all uses in the same change; `cargo check` on farm is the gate.
- **`bao-servo-script` is a large servo component (build.rs, WebIDL codegen).** → Farm-check before publish; reuse the existing isolated bao-winx venue only if a Windows-visible manifest change appears (none expected).

## Migration Plan

1. Apply all manifest edits and code adaptation in-tree; root lock sync.
2. Farm `cargo check` the touched crates (`bao-mozjs-icu-*`, glues, sys, mozjs via `-p` where addressable, `bao-servo-net`, `bao-servo-script`).
3. Publish ICU ladder → `bao-usvg` → rsa-migrated net/script, each registry-verified; any failure short-circuits and resumes from the failed crate after root-cause fix.
4. Consumer resolution probe for each family (fresh scratch crate) + final triangle scan.
5. Rollback: registry versions are immutable; if a bad tarball ships, yank it and publish a corrected patch — no local revert is a "rollback" for registry state.

## Open Questions

- Does the script crate's WebCrypto RSA module import `rsa::traits::PublicKeyParts` (name retained in final) or a renamed trait? Resolve during implementation discovery; API names are not behavior and do not change the specs or task shape.
- Exact list of `=153.3.0` sites inside `collator_glue`/`properties_glue` (e.g. collections + normalizer cross-pins) — enumerate at implementation with a manifest sweep; the closure set is already captured.
