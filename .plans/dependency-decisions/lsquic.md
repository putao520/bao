# Decision: `bun_lsquic_sys` — lsquic / QUIC native surface

- **Decision:** `justify-keep`; defer any replacement to a protocol-specific change.
- **Consumed surface:** `src/lsquic_sys/build.rs` compiles lsquic, lshpack/lshpack wrapper, lsqpack, and xxhash C sources with BoringSSL headers and feature defines; the Rust crate exports the resulting QUIC/HTTP-3 ABI. `src/uws_sys/build.rs` also consumes this native QUIC stack for its HTTP/WebSocket path.
- **Candidate:** `quinn` is a mature Rust QUIC candidate, but its TLS backend, HTTP/3 integration, packet behavior, and callback surface do not prove parity with the current lsquic/BoringSSL stack. No swap is proposed from a manifest-only audit.
- **Reuse ladder:** retain the existing protocol implementation for current wire compatibility; evaluate a mature Rust implementation only behind a dedicated QUIC oracle and adapter contract; do not hand-write QUIC.
- **Benchmark gate:** test-ci HTTP/3 and WebTransport handshake, stream multiplexing, loss/retransmission, 0-RTT, cancellation, throughput/latency, packet capture/wire comparison, and BoringSSL stealth integration. Any protocol or parity failure yields `justify-keep`.
