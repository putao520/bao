# dependencies/functional-overlap-registry Specification

## Purpose

Prevents the dependency portfolio from growing two implementations of the same capability, and records why an overlap is kept when unification would be wrong.

## Requirements

### Requirement: Overlap inventory with decisions
The project SHALL maintain an inventory of functionally overlapping dependency clusters (for example in-house base64 vs the `base64` crate, in-house URL/hash/collection crates vs third-party equivalents), with a per-cluster decision of keep / unify / replace / justify-dual and the reuse-ladder rationale.

#### Scenario: Inventory covers the known clusters
- **WHEN** the audit report is produced
- **THEN** every identified functional-overlap cluster appears with a decision and a rationale, including any cluster deliberately kept dual

### Requirement: New dependencies consult the registry
A proposal that introduces a new dependency providing an already-inventoried capability SHALL reference the registry entry and justify why the existing implementation is not used.

#### Scenario: Duplicate introduction blocked or justified
- **WHEN** a change adds a crate that duplicates an inventoried capability
- **THEN** the change record cites the registry decision and either uses the existing implementation or records an accepted exception with evidence

### Requirement: Reuse-ladder grounding
Every keep or replace decision SHALL cite the project's reuse ladder (workspace Bun crate > crates.io mature library > translated implementation > hand-written) and the concrete reason the chosen rung wins.

#### Scenario: Decision traceability
- **WHEN** a cluster decision is reviewed
- **THEN** its rationale names the reuse-ladder rung and the specific evidence (API surface coverage, maintenance status, performance constraint) that decided it
