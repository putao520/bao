# Decision: compression overlap

- **Decision:** `keep` the current split where Bao's pure-Rust compression crates coexist with upstream/system-linked consumers; no blanket replacement.
- **Evidence:** `.plans/pure-rust-migration.md` records completed pure-Rust moves for brotli, zstd, and zlib/deflate paths, while current foreign-link inspection still finds registry `libz-sys`, `zstd-sys`, and `rav1e` build surfaces. `bun_uws_sys` also compiles its embedded deflate sources as part of its native HTTP stack. These are different ownership and feature surfaces, not automatically duplicate runtime implementations.
- **Reuse ladder:** Bao-owned compression paths use the existing workspace pure-Rust crates; vendor/third-party consumers stay on their required mature implementation until an upstream-compatible change exists.
- **Blocker:** compression format/streaming/ABI behavior and feature selection differ across consumers. Removing a sys crate without a consumer-specific oracle would be a behavior change.
- **Benchmark gate:** any future native-to-Rust swap must compare round-trip vectors, streaming output, compression ratio, CPU time, and allocation counts in `test-ci`.
