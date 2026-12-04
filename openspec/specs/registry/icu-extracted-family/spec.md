# registry/icu-extracted-family Specification

## Purpose

Keeps the mozjs-extracted ICU family coherent: version bumps, exact-pin webs, and registry packages all move together so every published member stays buildable and test-runnable.

## Requirements

### Requirement: Family version coherence
The three `bao-mozjs-icu-*` crates SHALL share one version line, and every in-tree exact pin (`=X`) that references a family member SHALL reference that same version.

#### Scenario: Coordinated bump
- **WHEN** the ICU family version moves from 153.3.0 to 153.3.1
- **THEN** all `bao-mozjs-icu-*` manifests read 153.3.1 and every `=153.3.0` pin in the extracted-crate glue manifests (`normalizer_glue`, `properties_glue`, `utf16_iter`, `utf8_iter`, `collator_glue`) reads `=153.3.1`

#### Scenario: No dangling exact pin
- **WHEN** any manifest grep for `"=153.3.0"` references a family member after the bump
- **THEN** the bump is incomplete and must be corrected before publishing

### Requirement: Test gating builds in isolation
The family crates SHALL gate upstream test modules that depend on absent meta-crates (e.g. `icu-meta-dev`), so that `cargo test` in this workspace and `cargo publish` verification both succeed without those dependencies.

#### Scenario: Isolated package verification
- **WHEN** `cargo publish --dry-run --manifest-path` runs for each family crate and its glue dependents
- **THEN** every package verification compiles green with the test modules correctly gated

### Requirement: Ordered republish closure
After the bump, the family and its glue dependents SHALL be republished in dependency order and each SHALL be registry-verified before the next upload.

#### Scenario: Registry verification
- **WHEN** each crate in the closure finishes uploading
- **THEN** the crates.io API reports that crate's version equal to the local manifest version before the next publish proceeds
