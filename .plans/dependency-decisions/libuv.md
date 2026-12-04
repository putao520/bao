# Decision: `bun_libuv_sys` — libuv native surface

- **Decision:** `justify-keep` for the current ABI crate; do not duplicate the existing `bao_uloop` event-loop project as a drop-in claim.
- **Consumed surface:** `src/libuv_sys/build.rs` compiles the Windows libuv C sources and `src/libuv_sys/libuv.rs` exposes the Windows libuv ABI; `src/libuv_sys/lib.rs` also provides cross-platform constants and type re-exports consumed by Bun compatibility layers.
- **Candidate:** `bao_uloop` is the existing in-house Rust event-loop layer, but libuv is not only an event loop in this package: the current ABI surface includes Windows filesystem/network/process support and compatibility constants. Replacing it requires a symbol-by-symbol consumer inventory and Windows behavior oracle.
- **Reuse ladder:** use `bao_uloop` for Bao-owned loop scheduling; retain libuv where Bun/Node compatibility requires its mature ABI semantics. Do not hand-write a second Windows compatibility layer in this audit.
- **Benchmark gate:** test-ci Linux/Windows event-loop latency, timer ordering, filesystem watcher/async I/O behavior, cancellation, and process/socket operations; any semantic or performance regression yields `justify-keep`.
