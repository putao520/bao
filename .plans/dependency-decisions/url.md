# Decision: URL parsing overlap

- **Decision:** `keep` the split between Bao's `bun_url`/URL integration and upstream URL crates.
- **Evidence:** The repository's URL layer is part of the Bun/Servo integration surface; the prior pure-Rust review `.plans/pure-rust-migration.md` lists WHATWG URL as an already-qualified upstream/layered implementation. Replacing it with a generic URL crate would alter parsing, serialization, origin, and web-platform behavior. The lock audit is the authority for version duplicates; no source-compatible generic swap is proven by this baseline.
- **Reuse ladder:** use the existing workspace Bun URL crate for Bao-owned call sites; use the mature upstream crate required by Servo or another external package rather than adding a third parser.
- **Blocker:** WHATWG semantics and upstream API types are not interchangeable with a generic URL API. Any future reduction requires a behavior oracle over parsing, serialization, origin, and navigation cases, plus affected-crate farm checks.
- **Benchmark gate:** no migration proposed; if revisited, measure parse/serialize throughput and allocation counts in `test-ci` against the current implementation.
