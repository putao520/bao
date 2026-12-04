# Tasks

## 1. ICU family manifest ladder

- [x] 1.1 Sweep and list every `=153.3.0` pin that references a family member (`vendor/mozjs/mozjs-extracted-crates/*/Cargo.toml`, `vendor/mozjs/mozjs-sys/Cargo.toml`); verify the sweep output covers `normalizer_glue`, `properties_glue`, `collator_glue`, `utf16_iter`, `utf8_iter`, and `mozjs-sys` glue pins
- [x] 1.2 Bump `bao-mozjs-icu-{collator,collections,normalizer}` to 153.3.1 and update every listed pin to `=153.3.1`; verify `grep '"=153.3.0"'` finds no family-member reference left
- [x] 1.3 Bump the five glue crates to 153.3.1, `bao-mozjs-sys` to 153.3.0-6 (pins `=153.3.1`), `bao-mozjs` to 0.24.6 (pins `=153.3.0-6`); verify via `cargo metadata --no-deps` that all sixteen manifest versions read as intended
- [x] 1.4 Run `cargo update --workspace` and verify resolution succeeds with the new exact-pin ladder
- [x] 1.5 Farm-check the ladder on the bao farm venue (`cargo check -p` for the addressable crates incl. `bao-mozjs-icu-*`, glues, `bao-mozjs-sys`, `bao-mozjs`) and verify the log ends `Finished` with RC=0; commit the manifest/version edits

## 2. ICU ladder publish closure

- [x] 2.1 Publish the ICU trio and the glue crates bottom-up with per-crate registry `curl` verification; verify each appears at 153.3.1 before the next upload
- [x] 2.2 Publish `bao-mozjs-sys` 153.3.0-6 then `bao-mozjs` 0.24.6, retrying dependents on sparse-index lag up to a bounded number of passes; verify registry max versions match local for all nine crates
- [x] 2.3 Fresh-consumer probe (scratch crate depending on `bao-mozjs-sys = "153.3.0-6"` + `bao-mozjs = "0.24.6"`, `cargo metadata`) verifies the ladder resolves with no exact-pin conflict

## 3. bao-usvg release

- [x] 3.1 Bump `vendor/usvg/Cargo.toml` to 0.48.2 and verify consumer caret ranges (`bao-resvg`, four servo components) still resolve locally
- [x] 3.2 `cargo publish --manifest-path vendor/usvg/Cargo.toml` and verify registry reports the new version; download the tarball and verify the `tests/` directory (clip_cycle) is present. (0.48.2 shipped without tests because of the upstream `exclude = ["tests"]`; the exclude was removed and 0.48.3 published — tarball verified to contain `tests/clip_cycle.rs`.)

## 4. rsa final migration

- [x] 4.1 Change both rsa declarations (`vendor/servo/components/net`, `vendor/servo/components/script`) to `rsa = { version = "0.10", features = ["pkcs1v15"] }` (keep the script crate's `optional = true`); verify the manifest text and that `cargo metadata` resolves `rsa 0.10.0`
- [x] 4.2 Adapt `vendor/servo/components/net/dbsc/keys.rs` to the final API (rename `RsaPrivateKey`/`RsaPublicKey` to `PrivateKey`/`PublicKey`, adjust `pkcs1v15` imports) and verify no deprecated-alias warnings remain in that file's build output
- [x] 4.3 Adapt the script crate WebCrypto RSA module(s) likewise and verify the module's imports compile against final (incl. multi-prime export path `Odd::as_nz_ref`)
- [x] 4.4 Run `cargo update --workspace` and verify the workspace lock selects `rsa 0.10.0` (no `0.10.0-rc.*` left)
- [x] 4.5 Farm-check `bao-servo-net` and `bao-servo-script` against the final line and verify `Finished` RC=0; commit the edits

## 5. rsa publish and verification

- [x] 5.1 `cargo publish` (isolated package verification with fresh resolution, superseding a separate dry-run) for `bao-servo-net` passes the rc-trap regression case
- [x] 5.2 Publish `bao-servo-net` (0.5.45) and `bao-servo-script` (0.5.41) in order with per-crate registry verification
- [x] 5.3 Fresh-consumer probe resolving `bao-servo-net`/`bao-servo-script` from the registry verifies a single `rsa 0.10.0` in the graph and no rc version

## 6. Integration closure

- [x] 6.1 Rerun the full version-triangle scan and verify zero UNPUBLISHED-BUMP rows for the touched crates (CLI exclusions remain the only expected non-published entries)
- [x] 6.2 Final farm `cargo check -p bao-core` with the final lock verifies RC=0 (Finished `dev` in 2m44s)
- [x] 6.3 Commit and push the change; verify `git log origin/master..HEAD` is empty and the remote reports the new tip

## Workflow follow-up

- After the user reviews the landed work, archive this OpenSpec change.
