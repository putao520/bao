# registry/vendored-crate-publish Specification

## Purpose

Defines how non-workspace-member vendored crates (bao-usvg and its dependent bao-resvg) reach crates.io with their full tracked content, including tests, despite living outside the main workspace publish set.

## Requirements

### Requirement: Vendored crates publish via manifest path
A vendored crate that is not a workspace member SHALL be published with `cargo publish --manifest-path <crate>/Cargo.toml`, because `cargo publish -p <name>` from the root cannot address non-member packages.

#### Scenario: bao-usvg publish
- **WHEN** `bao-usvg` is released at a new version
- **THEN** the publish command targets `vendor/usvg/Cargo.toml` explicitly and the crates.io API confirms the new version

### Requirement: Tracked tests ship in the package
Tracked `tests/` content in a vendored crate SHALL be included in the published tarball unless an explicit package `exclude` says otherwise.

#### Scenario: Tests present in tarball
- **WHEN** the newly published `bao-usvg` tarball is downloaded and inspected
- **THEN** the `tests/` directory (clip-cycle regression) is present in the tarball

### Requirement: Consumer ranges resolve the new version
All in-tree consumers of the republished vendored crate SHALL use caret/interval ranges that include the new patch version, so no consumer needs a manifest edit.

#### Scenario: bao-resvg and servo consumers resolve
- **WHEN** the workspace resolves after the `bao-usvg` patch bump
- **THEN** `bao-resvg` and the servo components depending on `bao-usvg` resolve the new version without any req changes
