# Decision: `bun_libarchive` — libarchive native archive surface

- **Decision:** `justify-keep`; no pure-Rust replacement is accepted in this change.
- **Consumed surface:** `src/libarchive/build.rs` compiles the vendored libarchive source. `src/libarchive/lib.rs` declares read/write archive and entry handles, tar/GNUTAR format support, gzip filter support, memory/streaming readers, sparse-file handling, and archive entry metadata operations.
- **Candidate:** no source-compatible pure-Rust crate covering this archive-format and streaming surface was established by the baseline audit. Individual Rust archive crates cannot be substituted without narrowing supported formats or changing error/stream semantics.
- **Reuse ladder:** retain the existing mature implementation for its broad format surface; a future dedicated migration may compose mature Rust crates only after a feature-by-feature compatibility matrix, never by hand-writing a replacement parser.
- **Benchmark gate:** test-ci fixture corpus covering tar/GNUTAR, gzip filters, headers, sparse files, streaming callbacks, malformed archives, throughput, peak memory, and error mapping. Any missing format or regression yields `justify-keep`.
