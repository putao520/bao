# dependencies/pure-rust-migration Specification

## Purpose

Governs when and how a C/C++-linked dependency may be replaced by a pure-Rust implementation, so slimming never silently trades away anti-fingerprinting fidelity or measured performance.

## Requirements

### Requirement: Red-line dependencies are excluded
Dependencies on the anti-fingerprinting red line — currently the BoringSSL TLS stack and any crate whose C code is required to reproduce browser wire fingerprints — SHALL NOT be proposed for pure-Rust replacement, and any exception requires an explicit user ruling recorded as a decision.

#### Scenario: Red line respected
- **WHEN** the migration evaluation covers `boringssl_sys`
- **THEN** the decision record is `keep` with the stealth-fingerprint rationale, and no pure-Rust TLS swap is proposed

### Requirement: Candidate evaluation evidence
For every other C/C++-linked crate (`cares_sys`, `libuv_sys`, `lsquic_sys`, `uws_sys`, `libarchive`, and any crate whose build compiles foreign sources), the evaluation SHALL state the consumed symbol/feature surface, at least one mature pure-Rust candidate (or record that none exists), and the verification plan.

#### Scenario: Evaluation completeness
- **WHEN** a linked crate is evaluated
- **THEN** its decision record lists the consumed surface, candidate alternatives with maturity evidence, and either a migration plan or a `justify-keep` rationale

### Requirement: Benchmark gate for accepted swaps
An accepted pure-Rust replacement SHALL pass a per-candidate performance parity gate (defined in the decision record) before landing; failing parity converts the decision to `justify-keep`.

#### Scenario: Swap gated by measurement
- **WHEN** a candidate replacement is accepted for implementation
- **THEN** its decision record contains the benchmark definition and the measured parity result, and the wave's farm gates pass with the replacement in place
