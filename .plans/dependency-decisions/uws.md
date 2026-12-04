# Decision: `bun_uws_sys` — uWS/uSockets native HTTP/WebSocket surface

- **Decision:** `justify-keep`; do not replace the performance-critical native path in this audit.
- **Consumed surface:** `src/uws_sys/build.rs` compiles uSockets C, TLS/SNI C++, QUIC/HTTP-3 bridge C++, and embedded support sources; `src/uws_sys/lib.rs` exposes socket loops, TLS context, HTTP, WebSocket, upgraded duplex, and QUIC handles. The surface is tightly coupled to Bun runtime and BoringSSL types.
- **Candidate:** hyper/tokio is a mature Rust HTTP candidate, but it is not an ABI- or behavior-compatible uWS replacement. The prior pure-Rust review explicitly retained uWS for its high-performance evented HTTP/WebSocket behavior.
- **Reuse ladder:** keep the existing native implementation; reuse Bun/Bao wrappers rather than introducing another HTTP stack. A future replacement requires an independent architecture change, not a dependency pin edit.
- **Benchmark gate:** test-ci HTTP/1.1, TLS, WebSocket backpressure/framing, upgraded duplex, HTTP/3, connection concurrency, latency distribution, throughput, allocations, and Linux/Windows behavior. Any regression or feature loss yields `justify-keep`.
