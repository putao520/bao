# Decision: `bun_boringssl_sys` / `bao-mozjs` — BoringSSL and SpiderMonkey red lines

- **Decision:** `keep`; no pure-Rust swap is proposed.
- **BoringSSL evidence:** `src/boringssl_sys/build.rs` compiles the vendored BoringSSL crypto/TLS source set and `src/uws_sys/build.rs` consumes BoringSSL headers for native TLS. The project’s stealth contract requires controllable TLS/HTTP2 wire fingerprint behavior (JA3/JA4); `.plans/pure-rust-migration.md` records that the Rust TLS ecosystem does not provide the required ClientHello control surface. The OpenSpec red-line requirement therefore excludes this dependency.
- **SpiderMonkey evidence:** the lock and local manifests contain `bao-mozjs`/`bao-mozjs-sys`; the project architecture makes SpiderMonkey the JS engine core. Its C++ build is not an optional utility dependency and cannot be replaced by a generic Rust parser/runtime without changing the product.
- **Reuse ladder:** these are required platform/engine foundations, not replaceable convenience libraries. Keep the established native implementation at the highest available compatibility rung.
- **Exception policy:** only an explicit user ruling may change either decision.
- **Benchmark gate:** not applicable; no migration candidate is admitted.
