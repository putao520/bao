# Decision: `base64` overlap

- **Decision:** `justify-dual` at the current baseline; do not claim that a local version edit removes the 0.22 line.
- **Evidence:** `scripts/dep-audit.py` reports `base64` 0.22.1/0.23.1. Local declarations are `Cargo.toml`/`src/base64/Cargo.toml` (`0.22`) and `src/bao_browser/Cargo.toml` (`0.22`); Servo/usvg consumers select 0.23.1. Prior audit evidence in `.plans/audits-20261017/dedup-versions-report.md` records external 0.22 consumers including bcrypt, hyper-util, headers, serde_with, webdriver, content-security-policy, swc_react, rust-argon2, and pem.
- **Reuse ladder:** prefer the workspace `bun_base64` implementation for Bao-owned APIs, but do not replace external crate APIs or Servo-owned declarations by assumption.
- **Safe follow-up:** inspect `bao_browser` call sites and the root workspace dependency graph, then perform an isolated package check. Accept convergence only if the lock delta removes no required public/API surface and the farm check is green. A lock line that remains due to external consumers is a valid `justify-dual` result.
- **Benchmark gate:** not applicable to a manifest-only convergence; if a pure-Rust replacement is proposed, use `test-ci` encode/decode throughput and allocation measurements.
