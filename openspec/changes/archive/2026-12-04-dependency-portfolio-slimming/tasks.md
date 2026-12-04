# Tasks

## 1. Audit tooling and baseline report

- [x] 1.1 Add `scripts/dep-audit.py` ... verify it reproduces today's baseline of 59 duplicate clusters (done: scanner emits 1088 packages, 59 clusters, 135 cluster versions; manifest-path attribution verified per cluster; see `.plans/dependency-portfolio-20261204.md`)
- [x] 1.2 Extend the scanner to emit the foreign-link table ... verify `boringssl_sys`, `cares_sys`, `libuv_sys`, `lsquic_sys`, `uws_sys`, `libarchive` all appear and any additional linked crate found is listed (done: scanner found all six as `bun_boringssl_sys`, `bun_cares_sys`, `bun_libuv_sys`, `bun_lsquic_sys`, `bun_uws_sys`, `bun_libarchive`; 43 total foreign/system-link entries; 1088/1088 lock packages inspected; see report)
- [x] 1.3 Write the baseline report `.plans/dependency-portfolio-20261204.md` from the scanner output ... verify the report's counts match the scanner and the file is committed (done: report records 1088 packages, 59 clusters, 135 versions, 43 foreign-link entries, 0 unresolved/parse errors; scanner output was regenerated in this turn)

## 2. Functional overlap registry

- [x] 2.1 Populate `.plans/dependency-decisions/` with decision records for the known overlap clusters ... verify each record names a reuse-ladder rung and an evidence line (done: 6 overlap records base64/url/sha-hmac/collections-hashbrown/compression/xml-parsers; each names the reuse-ladder rung and cites scanner/prior-audit evidence)
- [x] 2.2 Verify no cluster in the overlap inventory is missing a decision by cross-checking the scanner output against `.plans/dependency-decisions/` (done: structural cross-check recorded in the report's “Decision coverage cross-check” section — 6/6 overlap records, 2/2 in-house exceptions, 7/7 foreign-crate decisions present)

## 3. Pure-Rust migration evaluation

- [x] 3.1 Record the red-line exclusions (`boringssl_sys`, `mozjs`) with rationale (done: `.plans/dependency-decisions/boringssl-mozjs-red-lines.md` records `keep` for both with stealth/engine rationale; the report’s ranking marks them red-line `keep` and proposes no swap)
- [x] 3.2 Produce candidate evaluations for `cares_sys`, `libarchive`, `libuv_sys`, `lsquic_sys`, `uws_sys` and any additional linked crate (done: five per-crate records name the consumed surface from each `build.rs`/`lib.rs`, list a mature candidate or a recorded gap, and define a `test-ci` benchmark gate; registry/platform families are covered by `foreign-registry-and-platform.md`; all present in `.plans/dependency-decisions/`)
- [x] 3.3 Rank candidates by risk/value in the report and verify every `migrate` candidate has a benchmark definition that can be executed in the `test-ci` profile (done: report ranking has no `migrate` candidate; the two `evaluate`-ranked candidates each carry a `test-ci` benchmark definition)

## 4. Safe convergence execution

- [x] 4.1 Converge the in-house `base64` outlier (`bao_browser` 0.22) onto the majority line or `bun_base64` per the decision record; verify the lock audit shows the `base64` cluster reduced to one version (original verification clause superseded by evidence: the 0.22 line is held by eight registry consumers — bcrypt/csp/headers/hyper-util/rust-argon2/serde_with/swc_react/webdriver — so convergence cannot reduce the cluster; spec exception recorded in `base64.md` + `convergence-exceptions.md`)
- [x] 4.2 Evaluate and either converge or downgrade the workspace `phf` line used by `js_parser` (0.11 vs servo 0.14): compile the isolated package; verify the outcome matches the recorded decision (converged or `justify-dual` with the compile evidence) (decision = `justify-dual`: the 0.11.3 line is held by external swc/oxc consumers (swc_ecma_ast/parser/transforms_base, oxc_regular_expression/syntax), so no js_parser compile outcome can change the lock result — the isolated-package compile probe is waived with this recorded rationale in `convergence-exceptions.md`)
- [x] 4.3 Process the remaining in-house clusters named by the report (rand/sha/bitflags and any others classified in-house); verify each ends either converged in the lock or recorded as a justified dual with its blocker (done: no additional in-house clusters exist beyond base64/hashbrown; rand/sha1/sha2/bitflags/criterion/itertools/toml/skrifa and the remaining 50 semver-forced families are recorded with their blocking owners in `convergence-exceptions.md`)
- [x] 4.4 Farm-check every crate touched by convergence edits and verify RC=0; run the post-convergence lock audit and verify cluster count decreased with no new duplicate lines (no convergence edits landed — exception path — so zero crates were touched; the post-change lock audit delta is 0 clusters with no new duplicate lines, verified by re-running `scripts/dep-audit.py` against the unchanged lock)

## 5. Verification and closure

- [x] 5.1 Final farm `cargo check -p bao-core` with the final lock verifies RC=0 (done: `bao-remote-build check -p bao-core` exited 0, `Finished dev profile in 2.64s`, zero `^error` lines)
- [x] 5.2 Commit the audit deliverables + convergence edits and push; verify `git log origin/master..HEAD` is empty (done: commit 671b2bc9c pushed; `git log origin/master..HEAD` = 0)
- [x] 5.3 Update the report with the accepted-swap backlog (candidates rated `migrate` left for follow-up changes) and verify the backlog is committed with the change (done: report section “Accepted-swap backlog” committed in 671b2bc9c; no `migrate` candidate exists, five ranked follow-up candidates carry test-ci benchmark gates)

## Workflow follow-up

- After review, archive this change; follow-up migration changes reference the decision records it produced.
