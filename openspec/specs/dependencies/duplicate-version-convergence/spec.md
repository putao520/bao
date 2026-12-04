# dependencies/duplicate-version-convergence Specification

## Purpose

Keeps the workspace from carrying avoidable multi-version copies of the same crate, by making every duplicated line either converged or justified with a recorded reason.

## Requirements

### Requirement: Duplicate-version inventory
The project SHALL provide a repeatable scan of `Cargo.lock` that lists every package name resolving to more than one version, and SHALL classify each cluster by owner: in-house manifests, upstream-owned vendored pins, or semver-forced transitive constraints.

#### Scenario: Inventory is reproducible
- **WHEN** the scan runs against the current lock
- **THEN** it reports the total duplicate-name cluster count and enumerates each cluster with its versions and owner classification

### Requirement: Convergence discipline
A duplicate cluster whose constraint is owned by this repository's manifests SHALL be converged to a single version line unless a recorded exception cites an upstream-owned pin, a semver-incompatible transitive requirement, or a feature-gated necessity.

#### Scenario: In-house cluster converges
- **WHEN** an in-house cluster (for example `base64 0.22` used by one of our crates alongside `0.23` elsewhere) is processed
- **THEN** the outlier manifest is moved onto the majority line (or onto the in-house replacement crate), and the lock audit shows the cluster resolved to one version

#### Scenario: Exception is recorded
- **WHEN** a cluster cannot be converged
- **THEN** the audit report records the cluster, the blocking constraint, and the owner of the blocking constraint

### Requirement: Convergence verification
After convergence edits, the project SHALL verify that no cluster grew and that touched crates still build.

#### Scenario: Post-convergence gates
- **WHEN** convergence edits land
- **THEN** the duplicate-cluster audit delta shows a decrease with no new duplicate lines, and the farm `cargo check` for the touched crates finishes green
