# Proposal

## Why

The 2026-12-04 registry-alignment wave closed the consumer-impacting defects (`bun_windows_sys`/`bun_sys` MSVC failure, `bssl_sys` Win64 cascade, `rsa` rc pin trap) and republished ~34 crate versions. Three deferred items remain open, each with a known, already-audited root cause and a defined registry-side closure:

1. `bao-mozjs-icu-{collator,collections,normalizer}` carry a `#[cfg(all(test, feature = "icu-meta-dev"))]` gating fix in-tree that the registry tarballs (153.3.0) lack — but the family is locked by an exact-pin web (`=153.3.0`) across the mozjs glue crates, so the fix cannot ship without a coordinated family bump.
2. `bao-usvg` tree includes `tests/` (clip-cycle regression) that the registry 0.48.1 tarball lacks; because `vendor/usvg` is a non-workspace-member fork, the standard publish-closure script cannot see it.
3. `rsa` is exact-pinned to `0.10.0-rc.19` after the rc→final API break was contained; the code still targets the rc API while `0.10.0` final is the stable line, leaving a permanent rc pin and diverging from the rest of the ecosystem.

Closing these completes the "审计全部对齐最新版" mandate and removes the last known registry-vs-tree drifts.

## What Changes

- **ICU extracted family bump**: `bao-mozjs-icu-{collator,collections,normalizer}` 153.3.0 → 153.3.1 and every in-tree `=153.3.0` exact pin that references them (`normalizer_glue`, `properties_glue`, `utf16_iter`, `utf8_iter`, `collator_glue`) updated to `=153.3.1`; the glue crates are bump-republished in dependency order so registry consumers receive the test-gating fix.
- **bao-usvg release**: 0.48.1 → 0.48.2 published via the vendored-crate channel (`cargo publish --manifest-path vendor/usvg/Cargo.toml`) so the `tests/` directory ships; `bao-resvg` and servo consumer pins (0.48.x caret) are verified to resolve the new version.
- **rsa rc → final migration**: migrate the two in-tree `rsa` consumers (`vendor/servo/components/net/dbsc/keys.rs` — DBSC proof JWT signing; `vendor/servo/components/script` WebCrypto RSA) from `0.10.0-rc.19` API to `0.10.0` final API; replace the exact rc pin with a req that only admits the final line; republish `bao-servo-net` and `bao-servo-script`.
- No public-API **BREAKING** changes: all three items are internal dependency/content alignments; published crate semver stays patch-level except the ICU family patch line (153.3.x is an exact-pinned family line by design).

## Capabilities

### New Capabilities
- `registry/icu-extracted-family`: version and exact-pin coherence for the mozjs-extracted ICU family — test-gating buildability, inter-crate `=X` pin web updates, and ordered republish of glue crates.
- `registry/vendored-crate-publish`: publishing channel for non-workspace-member vendored crates (bao-usvg/bao-resvg) — tests and other tracked content ship with the package, consumer caret ranges resolve the new version.
- `dependencies/rsa-crypto-stack`: rsa version policy for Bao's DBSC and WebCrypto faces — no loose pre-release reqs, pin strategy that admits only the intended line, rc→final API migration and republish closure.

### Modified Capabilities
<!-- None: this is a fresh OpenSpec root; no existing capabilities are changing. -->

## Impact

- Manifests: `vendor/mozjs/mozjs-extracted-crates/{icu_collator,icu_collections,icu_normalizer,normalizer_glue,properties_glue,utf16_iter,utf8_iter,collator_glue}/Cargo.toml`; `vendor/usvg/Cargo.toml`; `vendor/servo/components/{net,script}/Cargo.toml`; root `Cargo.toml` workspace deps where applicable.
- Code: `vendor/servo/components/net/dbsc/keys.rs`, `vendor/servo/components/script` RSA/WebCrypto module(s).
- Registry: ~10 crate republishes (icu trio + glue crates, bao-usvg, bao-servo-net, bao-servo-script), each curl-200 verified.
- Verification: farm `cargo check` for the touched crates (Linux) plus existing MSVC cross venue sanity if any Windows-visible manifests change; consumer resolution probe for the affected families.
