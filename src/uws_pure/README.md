# bun_uws_pure (W2 PoC, REQ-PURE-011)

Pure-Rust prototype of `bun_uws::App` core facade for the full-pure-rust program
(W2 uWS PoC, tasks 2.1-2.3). Incumbent `src/uws` (C++ uSockets/uWebSockets line)
remains active; this crate is not wired into bao runtime until parity/perf gates pass.

## Parity target (bun_uws::App core facade)

Reference: `src/uws/lib.rs` re-exports + `src/uws_sys/App.rs` (`App<const SSL: bool>`).

| bun_uws::App (incumbent) | bun_uws_pure | Status | Notes |
|---|---|---|---|
| `App::<SSL>::create(opts) -> Option<*mut Self>` | `App::<SSL>::new() -> App<SSL>` | implemented | Pure-Rust constructor; no C++ `*mut App` handle |
| `get/post/put/delete/patch/options/head/connect/trace/any(pattern, handler, user_data)` | `get(pattern, handler) -> &mut Self` | implemented | `handler: Fn(&Request, &mut Response)` — Rust closure, no raw `user_data` |
| `del(pattern, handler, user_data)` | `del(pattern, handler)` | implemented | Alias of `delete` |
| `method(method, pattern, handler, user_data)` | `method(method, pattern, handler)` | implemented | |
| `ws(pattern, ctx, id, behavior_: WebSocketBehavior)` | `ws(pattern, behavior)` | implemented | Tokio-tungstenite async WS session; callbacks in Rust closures |
| `listen(port, handler, user_data)` | `listen(port, handler)` | implemented | Tokio TCP listen; handler receives `ListenSocket` |
| `listen_with_config(handler, user_data, config)` | `listen_with_config(config, handler)` | implemented | Host/port/options config |
| `close()` | `close()` | implemented | Graceful shutdown signal |
| `run()` | `run()` | implemented | Drives Tokio accept loop + hyper service loop until closed |
| `set_flags/.../clear_routes/filter/domain/publish` | not implemented | out of PoC scope | SNI/pub-sub not needed for W2 gate |

## Stack

- TCP listen: `tokio::net::TcpListener` (async accept loop)
- HTTP/1.1 + HTTP/2 server: `hyper` 1.x (`http1` + `http2` server) via `hyper-util::server::conn::auto`
- WebSocket upgrade/frames: `tungstenite` + `tokio-tungstenite` (RFC 6455 async session)
- Runtime: `tokio` (multi-thread executor)

## H2 SETTINGS injection (per-WebViewId)

`H2SettingsRegistry` maps `WebViewId -> H2Settings`. `App::set_h2_settings_registry`
installs it. Per-connection selection uses a `WebViewIdSelector` closure evaluated at
connection accept time (before hyper serves, so SETTINGS can still be injected);
default falls back to registry default. Settings applied via the
`hyper-util` auto builder's `http2()` face (which wraps hyper's http2 `Builder`):
`initial_stream_window_size`, `max_frame_size`, `max_concurrent_streams`,
`max_header_list_size`, `initial_connection_window_size`.
`header_table_size` and `enable_push` are carried in `H2Settings` for oracle parity;
**hyper-util's `Http2Builder` exposes neither `header_table_size` nor an ENABLE_PUSH
setter** (hyper 1.10's raw `hyper::server::conn::http2::Builder` has
`header_table_size`, used by `H2SettingsRegistry::apply_to_builder` directly), so
wire emission for those two follows h2 defaults (documented limitation for gate 2.2).

`H2Settings` derives `serde::Serialize/Deserialize`, so per-WebViewId profiles can be
carried as JSON data files (no custom format).

## Gates (not run in this task)

- 2.2 Chromium wire oracle: H2 SETTINGS frame byte-for-byte diff = 0 vs oracle
- 2.3 farm bench: same-machine throughput/latency/concurrent connections vs uSockets baseline,
  regression >5% blocks closure

Farm verify commands (wave-end, main session, single lane):
- `cargo check -p bun_uws_pure --manifest-path /home/putao/code/rust/bao/Cargo.toml`
- `cargo test -p bun_uws_pure --manifest-path /home/putao/code/rust/bao/Cargo.toml`

## Known limitations / gate risks

- No TLS in prototype (plain TCP). baotls PoC is separate (2.5/2.6).
- hyper server builder does not expose `enable_push` SETTINGS toggle; config carries it
  for oracle comparison but wire emission follows h2 defaults.
- WS permessage-deflate not implemented (prototype echo/route gate only).
- Not wired into bun_http/bao_cdp; incumbent preserved.
