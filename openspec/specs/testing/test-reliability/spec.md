# testing/test-reliability Specification

## Purpose

TBD - created by archiving change improve-test-reliability. Update Purpose after archive.

## Requirements

### Requirement: Flake triage protocol
The project SHALL provide a written triage protocol that classifies any newly-failing test into exactly one of three states before any code change or quarantine action. A test may enter quarantine ONLY after the protocol's evidence is recorded; an unclassified failure MUST NOT trigger a quarantine override.

#### Scenario: Fleet-only failure is classified as starvation
- **WHEN** a test fails in a batch run and the same test passes when run alone with default thread count
- **THEN** the protocol classifies it as scheduling-starvation and the recorded disposition is a threads-required quarantine entry (or equivalent resource reservation), not a test-logic change

#### Scenario: Isolated failure is classified as regression
- **WHEN** a test fails when run alone
- **THEN** the protocol classifies it as a genuine regression and the disposition is root-cause fixing, never quarantine

#### Scenario: Distribution shift requires multi-run evidence
- **WHEN** a test exhibits intermittent failure across runs
- **THEN** classification REQUIRES pass/fail counts from at least 3 runs per arm (isolated and fleet), and the recorded evidence cites those counts

### Requirement: Quarantine entry lifecycle
Every resource-isolation override in the nextest profile SHALL carry structured audit metadata (diagnosis date, discriminating evidence, owning task) in its comment block. New overrides MUST include this metadata at creation time. Existing quarantined entries SHALL be periodically re-evaluated: if the quarantined test passes a full-fleet run under reserved threads, the entry is a candidate for removal.

#### Scenario: New override carries audit metadata
- **WHEN** a new threads-required override is added to the nextest profile
- **THEN** its comment block states the diagnosis date, the discriminating evidence (isolated-vs-fleet or multi-run counts), and the task that diagnosed it

#### Scenario: Quarantine re-evaluation
- **WHEN** a quarantined test is re-run under its reserved-thread configuration in a full-fleet context and passes
- **THEN** the override is flagged for removal review rather than kept indefinitely

### Requirement: Run-mode machine gates
The project SHALL provide thin machine gates that reject two documented misuse patterns before any test executes: plain `cargo test` without `--test-threads=1` on heavy-engine suites, and WPT campaign binaries built with a non-`test-ci` profile. Gates MUST fail-closed with an actionable message; they MUST NOT alter test semantics.

#### Scenario: Plain cargo test without thread pinning is rejected
- **WHEN** a gate observes an invocation of plain `cargo test` on a heavy-engine crate without `--test-threads=1`
- **THEN** the gate exits non-zero with a message directing the caller to the sanctioned commands (scoped nextest or `--test-threads=1`)

#### Scenario: Wrong-profile WPT binary is rejected
- **WHEN** a gate observes a WPT campaign launched from a binary built without the `test-ci` profile
- **THEN** the gate exits non-zero with a message directing the caller to rebuild with `--profile test-ci`

### Requirement: Test binary freshness gate
Before a batch test run is trusted, the project SHALL verify that each test binary's build timestamp is not older than the newest source-file mtime of the crates it was built from. When staleness is detected, the run MUST fail-closed with rebuild instructions; a stale binary MUST NOT be allowed to report green as evidence.

#### Scenario: Stale binary blocks the run
- **WHEN** a source file under a tested crate has an mtime newer than the corresponding test binary's build timestamp
- **THEN** the freshness gate exits non-zero, identifies the stale binary and the newer source files, and instructs rebuilding before running

#### Scenario: Fresh binary passes
- **WHEN** all test binaries are newer than their sources
- **THEN** the gate passes and the batch run proceeds unchanged

### Requirement: Windows cross-compile admission check
The project SHALL provide an automated check that scans a proposed change for new Windows-facing conditional-compilation surfaces and, when found, emits the admission checklist per the established Windows cross-compile admission law. The check is advisory-with-teeth: it lists what MUST be verified before merge but does not itself run the cross-compile.

#### Scenario: New cfg(windows) surface is flagged
- **WHEN** the diff introduces a new `#[cfg(windows)]` or `target_os`-gated block in a crate previously free of Windows-facing code
- **THEN** the check outputs the file and line inventory plus the mandatory farm cross-compile admission steps

#### Scenario: No Windows surfaces means clean pass
- **WHEN** the diff contains no new Windows-facing conditional-compilation surfaces
- **THEN** the check passes with an explicit empty finding, not a silent no-output

### Requirement: Golden honesty gate
Golden-output tests SHALL be protected by the established honesty discipline: a golden file may only be regenerated through the sanctioned re-pin procedure with real engine output, and any golden test observed passing while its harness produces placeholder/echo output MUST be treated as a fake-green defect. The project SHALL document this procedure in the triage protocol so flake triage never "fixes" a golden test by editing its expected file to match broken output.

#### Scenario: Golden regeneration follows re-pin procedure
- **WHEN** a legitimate engine behavior change requires updating a golden file
- **THEN** the update is performed via the sanctioned REGEN procedure with real output, and the change records which golden files were re-pinned

#### Scenario: Placeholder output is not accepted as golden pass
- **WHEN** a golden test passes while the engine under test produced no real output (placeholder/echo path)
- **THEN** the triage protocol classifies this as a fake-green defect requiring root-cause fixing, not a flake
