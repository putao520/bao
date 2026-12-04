# Decision: `bun_cares_sys` — c-ares / DNS native surface

- **Decision:** `justify-keep`; evaluate only in a dedicated DNS migration change.
- **Consumed surface:** `src/cares_sys/build.rs` compiles the vendored c-ares C source; `src/cares_sys/lib.rs` exposes the `c_ares` module and the `ares_inet_ntop`/`ares_inet_pton` wrappers. The crate also supplies Windows socket/time/iovec ABI types and links to the local libuv type surface on Windows.
- **Candidate:** `hickory-resolver` is the mature Rust DNS candidate recorded by the prior functional replacement audit. It is not a drop-in replacement for the current synchronous c-ares ABI and would require a runtime integration and behavior oracle. `std::net` already replaced the small inet conversion use in `bun_boringssl`; that does not remove the c-ares resolver surface.
- **Reuse ladder:** prefer existing Bao/Bun DNS integration for parity; use a mature Rust resolver only after a dedicated adapter is specified; do not hand-write a resolver.
- **Benchmark gate:** test-ci benchmark with DNS cache cold/warm, IPv4/IPv6, timeout/cancellation, concurrent resolution, Windows and Linux, plus Node/Bun result/error oracle. A candidate fails closed to `justify-keep` if parity or throughput is not demonstrated.
