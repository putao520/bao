# Decision: SHA/HMAC overlap

- **Decision:** `justify-dual` for the current `sha1`/`sha2`/`digest` lines; keep `bun_sha_hmac` as the Bao-owned façade.
- **Evidence:** The lock audit reports `sha1` 0.10.6/0.11.0, `sha2` 0.10.9/0.11.0, `digest` 0.10.7/0.11.3, and their support crates. The 0.10 line is held by external `headers`, `content-security-policy`, `swc_react`, and other consumers; the 0.11 line is used by the current RustCrypto ecosystem and Servo/Bao code. Major API/trait lines are not interchangeable without changing downstream generic bounds.
- **Reuse ladder:** Bao-owned code should continue to use `bun_sha_hmac`/the workspace RustCrypto line already selected by the façade; external and vendored consumers retain their declared mature crates.
- **Blocker:** changing a digest version can split `Digest`, `BlockInput`, `FixedOutput`, and HMAC trait types even when algorithm names match. No safe manifest-only convergence is proven.
- **Benchmark gate:** not applicable to the keep decision. A future replacement must compare algorithm vectors, streaming behavior, constant-time paths, and `test-ci` throughput/allocations.
