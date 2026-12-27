<!-- @trace REQ-PURE-011 — openspec full-pure-rust-program task 2.7 (read-only cutover survey; produced by R2 agent 2026-12-27, file landed by Commander) -->
本调研已完成所有必读源码的逐行核验（`src/http/ssl_config.rs`、`connector.rs`、`bun_bridge.rs`、`runtime_bridge.rs`、`tls.rs`、`http2.rs`、`stealth_wire.rs`、`boringssl_sys/build.rs`、`baotls` 三仓），以下是评估报告。

# baotls Cutover Surface Survey (read-only)

**治理锚**：REQ-PURE-011，openspec `full-pure-rust-program` task 2.7。本文件为纯研究产物，不编辑任何源码，不运行 cargo。

## 1. 概述与结论

当前 Bao TLS 链条完全由 BoringSSL 承载：

-  vendored C++ 源树：`src/boringssl_sys/csrc/boringssl/`，实测 **300 个 `.cc` 文件**（0 个 `.c`，全部 `.cc`），以及 `gen/` 下 24 个 `.S`（Linux/GNU）+ 20 个 `.asm`（Windows）。
- Rust 绑定层：`bun_boringssl_sys`（`src/boringssl_sys`），`bun_boringssl`（`src/boringssl`），`bao_boringssl_bridge`（`src/bao_boringssl_bridge`）。
- 消费侧：`bun_http`（`src/http`，`SSLConfig` intern 注册表 + `configure_http_client_with_alpn`），`bun_runtime`（`node_tls.rs` node:tls driver，`stealth_http.rs` StealthProfile→SSLConfig，`web_api.rs` wss），`bun_uws`/`bun_uws_sys`（uSockets TLS socket），`sha_hmac`（libcrypto EVP/HMAC/scrypt），`bao_crypto`（KeyObject/ECDH/RSA/X509），`lsquic_sys`（QUIC build include + force_link），`bao_native_stubs`，`vendor/servo/components/net`（`connector.rs` per-WebViewId stealth registry + `bun_bridge.rs` 页网络唯一 HTTP 交换路径），`vendor/servo/ports/servoshell`。
- servo 侧 rustls 已在 2026-10-21 做过“rustls excision”：HTTP 客户端全面改走 bun BoringSSL bridge，残余 rustls 仅限类型枚举（`TlsHandshakeInfo` 承载）、测试 TLS server（`test_util::make_ssl_server`）及 webcrypto/子资源完整性对 aws-lc-rs/ring 的直接调用。**没有全图范围的 `CryptoProvider` 安装点**（唯一 `install_default()` 出现在 `net/tests/main.rs:116` 测试 entry）。

**cutover 结论**：baotls（fork-rustls，`/home/putao/code/rust/baotls`，P0 基线已落，rustls 0.23.48 + `client/hs.rs` profile 驱动 ClientHello）可作为替代方案，但 **2.6 指纹 parity 门与 2.7 切换门尚未过门**；过门前 BoringSSL 链不得退役。切换面不只是把 `bun_boringssl_sys` 换成 baotls，还需要：(a) SSLConfig 注册表字段 → ClientHelloProfile 的映射层；(b) per-WebViewId `STEALTH_TLS_BY_WEBVIEW` / `STEALTH_H2_BY_WEBVIEW` 注册表 → baotls profile 安装点（当前 baotls 仅过程级 `OnceBox`，无 per-WebViewId 桶）；(c) H2 SETTINGS/伪头顺序/PRIORITY 帧从 hyper builder 迁到 rustls fork 的握手序列化层（baotls 当前 IR 尚无 H2Settings 字段）；(d) servo net `TlsHandshakeInfo` 中 `rustls::{CipherSuite, ProtocolVersion}` 类型映射的去 rustls 化（或替换为 baotls 字符串快照映射）；(e) 测试 TLS server 的 `tokio_rustls`/`rustls::ServerConfig` 迁移或保留作为测试专用例外。

## 2. bssl-sys / bun_boringssl_sys / bun_boringssl / bao_boringssl_bridge 全消费面清单

按 file:line 列出每个消费者及其调用形态。

### 2.1 系统库 crates

| crate | 文件:line | 调用形态 |
|-------|-----------|----------|
| `bun_boringssl_sys` | `src/boringssl_sys/Cargo.toml:1` | package name `bun_boringssl_sys`（非 `bssl-sys`），`build.rs` 编译 vendored C++ 归档，`lib.rs` 声明 `force_link()`、`constant_time_eq()` |
| | `src/boringssl_sys/lib.rs:7` | `pub mod boringssl; pub use boringssl::*;` |
| | `src/boringssl_sys/boringssl.rs` | 手写 FFI，287 个导出函数 + 39 个 `unsafe extern "C"` 块（约 line 516-1048）。按前缀：EVP_×85, SSL_×41, SHA×20, SSL_CTX_×14, X509_×13, EC_×13, DH_×13, ERR_×12, BN_×10, BIO_×10, RSA_×8, PEM_×6, CRYPTO_×4, 其余 ASN1/d2i/i2d/HKDF 等。不含 `SSL_CTX_set_default_verify_paths`（各消费者本地再声明） |
| | `src/boringssl_sys/build.rs` | `cc::Build` 编译 `csrc/boringssl/`：BCM `crypto/fipsmodule/bcm.cc` (1) + `CRYPTO_SRCS` (244) + `SSL_SRCS` (38) + `DECREPIT_SRCS` (16) = 299 个 `.cc`；`gen/crypto/err_data.cc` 使 300 个全部入库。Linux 面 24 个 `.S`，Windows 面 20 个 `.asm`。`cargo:rustc-link-lib=stdc++` (linux) |
| `bun_boringssl` | `src/boringssl/Cargo.toml` | package `bun_boringssl`，依赖 `bun_boringssl_sys.workspace` + phf/scopeguard/bun_alloc/bun_core/bun_sys/bun_cares_sys/idna |
| | `src/boringssl/lib.rs:9` | `pub use bun_boringssl_sys as boring;`，`pub use boring as c;` |
| | `src/boringssl/lib.rs:53-75` | `load()`：`CRYPTO_library_init()` / `SSL_library_init()` / `SSL_load_error_strings()` / `ERR_load_BIO_strings()` / `OpenSSL_add_all_algorithms()`，`bun_core::run_once!` 单次初始化 |
| | `src/boringssl/lib.rs:99-105` | `SSL_CTX_set_custom_verify` 本地声明 + `noop_custom_verify` |
| `bao_boringssl_bridge` | `src/bao_boringssl_bridge/Cargo.toml:11-12` | 依赖 `bun_boringssl` / `bun_boringssl_sys` + `bun_uws_sys` + `bao_crypto` |
| | `src/bao_boringssl_bridge/src/lib.rs:2-34` | re-export `client::TlsClient`, `connection::{…, TlsConnection, …}`, `profile::TlsProfile`, `server::TlsServer`, `session_cache::{…, offer_session, …}`；本地 PEM 解析 `pem_parse_certs`/`pem_parse_key`（line 48-101）自声明 FFI |
| | `src/bao_boringssl_bridge/src/client.rs:2-96` | `TlsClient` 包 `*mut SSL_CTX`；`new()` (line 31-44) 调 `connection::new_tls_ctx()` + `session_cache::enable_client(ctx)`；`add_trusted_der` (line 55-76) 用 `d2i_X509` + `SSL_CTX_get_cert_store`（本地声明 line 9）；`Drop`/`Clone`（`SSL_CTX_up_ref`） |
| | `src/bao_boringssl_bridge/src/profile.rs:9-131` | `TlsProfile {Chrome, Firefox, Safari, Default}`，`build_client`/`build_with_profile` 用 `SSL_CTX_set_cipher_list`，硬编码 cipher 字符串（chrome `TLS_AES_128_GCM_SHA256:…`，curves `X25519:P-256:P-384`） |
| | `src/bao_boringssl_bridge/src/connection.rs:19-1112` | `TlsConnection` 包 `*mut SSL` + BIO 对；`new_client` (line 546-556) 用 `SSL_new`/`SSL_set_connect_state`/`SSL_set_tlsext_host_name`/`SSL_set_alpn_protos`；`new_server_boringssl`；`process()` 驱动手shake/读写；`switch_ssl_ctx`（SNI）；`ssl_protocol_version`/`ssl_cipher_name`/`ssl_cipher_version`/`peer_cert_info` 等独立访问器；本地声明 `SSL_CTX_set_select_certificate_cb`/`SSL_set_SSL_CTX`/`SSL_get_peer_certificate`/`TLS_method` 等 |
| | `src/bao_boringssl_bridge/src/server.rs:8-179` | `TlsServer` 包 `*mut SSL_CTX`；`new` 用 `SSL_CTX_use_certificate`/`SSL_CTX_add1_chain_cert`/`SSL_CTX_use_PrivateKey` |
| | `src/bao_boringssl_bridge/src/session_cache.rs:59-429` | `SSL_CTX_set_session_cache_mode`/`SSL_CTX_sess_set_new_cb`/`SSL_set_session`/`SSL_get_ex_data`/`SSL_set_ex_data`；`on_new_session` 回调；`offer_session` (line 327-335) |
| | `src/bao_boringssl_bridge/src/socket.rs:2-157` | `UpgradedDuplex__*` FFI（uSockets upgraded duplex TLS 面）；`SSL_set_ciphersuites` no-op stub (line 155-157) |

### 2.2 bun_http（SSLConfig 注册表 + 指纹应用）

| 文件:line | 调用形态 |
|-----------|----------|
| `src/http/Cargo.toml:32-34` | 依赖 `bao_boringssl_bridge.workspace` / `bun_boringssl.workspace` / `bun_boringssl_sys.workspace` |
| `src/http/ssl_config.rs:22-86` | `SSLConfig` 结构体：`tls12_cipher_list`/`tls13_cipher_suites`/`tls_curves_list`/`tls_sigalgs_list` (`CStrPtr`)，`h2_settings_payload: Option<Box<[u8]>>`，`h2_initial_window_size: u32`，`h2_pseudo_header_order`，`h2_priority_frames`，`ca_certs_der`，`cached_hash: AtomicU64` |
| `src/http/ssl_config.rs:654-779` | `global_registry`：`REGISTRY: Mutex<Vec<(u64, WeakPtr)>>`，`intern(config) -> SharedPtr`（内容哈希 + weak upgrade + `is_same()`），`remove(config)` 在 `Drop` 中调用 |
| `src/http/ssl_config.rs:681` | `pub fn intern(config: SSLConfig) -> SharedPtr` —— 核心注册表入口 |
| `src/http/lib.rs:73-75` | `pub mod ssl_config; pub use ssl_config::SSLConfig;` |
| `src/http/lib.rs:702` | `HTTPClient.tls_props: Option<ssl_config::SharedPtr>` |
| `src/http/lib.rs:1023-1076` | `configure_http_client_with_alpn(ssl, hostname, offer, tls_props)`：`SSL_set_tlsext_host_name` / `SSL_set_alpn_protos` / `SSL_enable_signed_cert_timestamps` / `SSL_enable_ocsp_stapling`，然后按 `tls_props` 应用 `SSL_set_cipher_list` (1056) / `SSL_set_ciphersuites` (1059) / `SSL_set1_curves_list` (1062) / `SSL_set1_sigalgs_list` (1065) + `apply_ca_certs_der` (1072) |
| `src/http/lib.rs:1086-1124` | `apply_ca_certs_der(ssl, ders)`：本地声明 `X509_STORE_new`/`X509_STORE_free`/`X509_STORE_add_cert`/`d2i_X509`，`SSL_set0_verify_cert_store` |
| `src/http/HTTPContext.rs:213` | `socket.ssl_config: Option<SharedPtr>` |
| `src/http/HTTPContext.rs:757` | `SSLConfig::raw_ptr(socket.ssl_config.as_ref()) != ssl_config` —— 指针相等命中复用 |
| `src/http/HTTPContext.rs:935/995/1078/1083` | `SSLConfig::raw_ptr(client.tls_props.as_ref())` → h2 session/pending-connect matcher 输入 |
| `src/http/HTTPThread.rs:49/73` | `SslContextCacheEntry { ctx: RefPtr<NewHttpContext<true>>, _config_ref: SharedPtr }`；`custom_ssl_context_map(): ArrayHashMap<*const SSLConfig, SslContextCacheEntry>` |
| `src/http/HTTPThread.rs:427/449-483` | custom SSL ctx cache miss → `NewHttpContext::<true>`，`init_with_client_config(client)` → `enable_client(self.ssl_ctx())` (line 545/610) |
| `src/http/HTTPThread.rs:935/956/978/1078` | `SSLConfig::raw_ptr(client.tls_props.as_ref())` → h2 `ClientSession::matches` / `PendingConnect::matches` 指针比较 |
| `src/http/AsyncHTTP.rs:22/282` | `tls_props: Option<SSLConfigSharedPtr>` |
| `src/http/ProxyTunnel.rs:13/638-696` | `ProxyTunnel::start(ssl_options: &SSLConfig)` → `as_usockets_for_client_verification()` → `create_ssl_context` + `enable_client(ctx.as_ptr())` |
| `src/http/websocket_http_client.rs:39-152/479-733` | `WsTlsStream::new(tcp, &TlsClient, host, port, opts)`：`SSL_set1_sigalgs_list` (143) / `SSL_set_alpn_protos` (149) / `set_curves_list` (160) / `set_verify_off` (166) + `session_cache::offer_session(ssl, host, port, profile_salt)` (179) |
| `src/http/h2_client/ClientSession.rs:60/392/441-448/794/1137` | `ssl_config: Option<SharedPtr>` 用于 `matches(hostname, port, cfg)` 指针比较、`replenish_window()` 的 `h2_initial_window_size` |

### 2.3 bun_runtime（Node.js/Bun 兼容层）

| 文件:line | 调用形态 |
|-----------|----------|
| `src/bao_runtime/Cargo.toml:35-36` | 依赖 `bao_boringssl_bridge` / `bun_boringssl_sys` + `bao_crypto` / `bun_uws` / `bun_uws_sys` / `bun_lsquic_sys` / `bun_sha_hmac` |
| `src/bao_runtime/src/lib.rs:352` | `bun_boringssl_sys::force_link` 强制链接 |
| `src/bao_runtime/src/node_tls.rs:17-23` | `use bao_boringssl_bridge::{TlsClient, TlsConnection, TlsServer, pem_parse_certs, pem_parse_key, …}` + `use bun_boringssl_sys::boringssl::*;` |
| `src/bao_runtime/src/node_tls.rs:916-928` | `tls_sni_ctx_for`：`TlsServer::new(cert_pem, key_pem)` + `SSL_CTX_set_alpn_select_cb` |
| `src/bao_runtime/src/node_tls.rs:3105-3114 / 3424-3432` | `tls_connect`：`TlsClient::new()` → `TlsConnection::new_client(&client, servername)` → `set_verify_peer` |
| `src/bao_runtime/src/node_tls.rs:4186-4214` | `tls_check_server_identity`（当前 stub，返回 undefined） |
| `src/bao_runtime/src/node_tls.rs:4747-4768` | `tls_create_secure_context`：`TlsServer::new(&pem_certs, &pem_key)` + `SSL_CTX_set_alpn_select_cb` |
| `src/bao_runtime/src/stealth_http.rs:13/104-140` | `stealth_profile_to_ssl_config(profile)`：`TlsFingerprintConfig::from_fingerprint(&p.tls)` → `tls12_cipher_list`/`tls13_cipher_suites`/`tls_curves_list`/`tls_sigalgs_list`（`bun_core::dupe_z`） + `h2_settings_payload`/`h2_initial_window_size`/`h2_pseudo_header_order`/`h2_priority_frames` |
| `src/bao_runtime/src/fetch_async.rs:1037-1054` | `tls_props` 构造：`stealth_profile_to_ssl_config(&profile)` → `ca_certs_der`/`server_name` 注入 → `bun_http::ssl_config::GlobalRegistry::intern(ssl_config)` |
| `src/bao_runtime/src/web_api.rs:82-131` | `TlsClient::new()` → `TlsConnection::new_client` → `configure_http_client_with_alpn` → `session_cache::offer_session(...)` |
| `src/bao_runtime/src/fetch_api.rs:2144/2211` | `bao_boringssl_bridge::pem_parse_certs(&pem)`（fetch init.tls CA） |
| `src/bao_runtime/src/node_https.rs:198` | `bao_boringssl_bridge::pem_parse_certs(pem)` |
| `src/bao_runtime/src/socket.rs:38/107` | `ssl: Option<*mut bun_boringssl_sys::SSL>`（WindowsNamedPipe，无 TLS，null 占位） |
| `src/bao_runtime/src/node_crypto.rs` | 大量 `bun_boringssl_sys::`：`constant_time_eq` (2390/3166)，`EVP_PKEY_free` (3300/5011/5319/5329/7319)，`BIO_*`/`RSA_*`/`BN_*`/`d2i_PUBKEY`/`PEM_read_bio_*`（4179-5373），`BN_is_prime_fasttest_ex` (7101) |

### 2.4 其他 Bao crates

| crate | 文件:line | 调用形态 |
|-------|-----------|----------|
| `src/uws/Cargo.toml:25-26` | 依赖 `bun_boringssl` / `bun_boringssl_sys` |
| `src/uws/lib.rs:44/171-181` | `SslCtx = bun_boringssl::c::SSL_CTX`；`ssl_wrapper` 模块本地声明 `SSL_new`/`SSL_free`/`SSL_do_handshake`/`SSL_set_bio`/`SSL_set_verify`/`SSL_CTX_free` 等 |
| `src/uws/lib.rs:407-545` | `init_with_ctx`：`SSL_new(ctx)` / `SSL_set_connect_state`/`SSL_set_accept_state` / `SSL_set_verify` / `SSL_set0_verify_cert_store` / `BIO_new_bio_pair` / `SSL_set_bio` |
| `src/uws/lib.rs:646-903` | 驱动循环：`SSL_do_handshake` (899) / `SSL_get_error` (646/761/791/903/989) / `SSL_get_wbio`/`SSL_get_rbio` / `SSL_free` (792) / `SSL_CTX_free` (796) / `SSL_get_shutdown` (876) |
| `src/uws/ws_handshake.rs:185` | `bun_boringssl_sys::SHA1`（WebSocket 握手密钥） |
| `src/uws_sys/Cargo.toml:40` | 依赖 `bun_boringssl_sys.workspace`；`build.rs:28` `with_tls` 默认开启（`BAO_UWS_WITH_TLS != "0"`），但当前编译 `crypto/ssl_stubs.c`（无 TLS）；`with_tls=true` 时编译 `crypto/openssl.c` + BoringSSL 头 |
| `src/uws_sys/SocketContext.rs:9/299-322` | `SSL_CTX` 类型别名；`Sha256` 封装 `SHA256_Init/Update/Final` |
| `src/uws_sys/lib.rs:35/192/223/274/308` | `SslCtx = bun_boringssl_sys::SSL_CTX`；`UpgradedDuplex__ssl` → `*mut SSL` |
| `src/uws_sys/socket.rs:520` / `us_socket_t.rs:185/192` | `ssl()` 返回 `*mut bun_boringssl_sys::SSL` |
| `src/sha_hmac/Cargo.toml:19-20` | 依赖 `bun_boringssl` / `bun_boringssl_sys` |
| `src/sha_hmac/sha.rs:4-28` | `use bun_boringssl as boringssl; use bun_boringssl_sys as boringssl_sys;`；`pub mod ffi` 导出 `EVP_Digest*`/`EVP_MD_CTX*`/`HMAC`/`PKCS5_PBKDF2_HMAC` |
| `src/sha_hmac/hmac.rs:22-31` | `ffi::HMAC(md, key, …, out, &outlen)` |
| `src/sha_hmac/scrypt.rs:20-32` | `ffi::EVP_PBE_scrypt(...)` / `EVP_PBE_validate_scrypt_params` |
| `src/bao_crypto/Cargo.toml:14` | 依赖 `bun_boringssl_sys` |
| `src/bao_crypto/src/lib.rs:78-80` | `DeepSeek V4.1 Flash 1214 (RC)_pkey_if_non_null` → `bun_boringssl_sys::EVP_PKEY_free` |
| `src/bao_crypto/src/cipher.rs:8` / `verify.rs:4` / `sign.rs:3` | `use bun_boringssl_sys as bssl;` / `use bun_boringssl_sys::*;` |
| `src/lsquic_sys/Cargo.toml:25` | 依赖 `bun_boringssl_sys`；`build.rs:189` `.include(boringssl_dir.join("include"))`（仅头文件，链接通过 `bun_boringssl_sys` 传递） |
| `src/bao_native_stubs/Cargo.toml:30` | 依赖 `bun_boringssl_sys`；`src/c_lib_stubs.rs:82` `force_link` 引用 |
| `vendor/servo/ports/servoshell/Cargo.toml:78` | 依赖 `bun_boringssl`；`src/lib.rs:45` `bun_boringssl::load()` |

### 2.5 未被主 workspace 锁消费的 vendor bssl rust crates

`vendor/boringssl/rust/` 下的 `bssl-sys` / `bssl-crypto` / `bssl-x509` / `bssl-rustls-adapters` / `bssl-tls` **不在主 Cargo.lock 中**（搜索 `bssl-sys` 无命中），`publish = false`，未被任何主 workspace crate 消费，属于上游绑定记录，可在 cutover 时评估是否保留。

## 3. SSLConfig 注册表与 per-WebViewId 桶的数据流

### 3.1 SSLConfig → BoringSSL ClientHello（现状）

`src/http/ssl_config.rs` 的 `intern()` 按内容哈希去重，`SharedPtr` 指针是 bun_http 连接池（`PooledSocket.ssl_config`）和 h2 session/pending-connect matcher（`ClientSession::matches` / `PendingConnect::matches`）的合并键：内容相等的配到同一 `*const SSLConfig`，同一 origin 的请求复用同一 TLS/h2 连接；指纹变更产生不同内容 → 不同 intern 指针 → 新连接桶，天然隔离。

指纹字段在连接建立时由 `configure_http_client_with_alpn` (`src/http/lib.rs:1023`) 在 `on_open` 后、handshake 前逐条应用到每个 `*mut SSL`：TLS1.2 密码列表、`SSL_set_ciphersuites`（TLS1.3，BoringSSL 此版为 no-op stub，见 `socket.rs:155`）、`SSL_set1_curves_list`、`SSL_set1_sigalgs_list`，以及 `apply_ca_certs_der`（`SSL_set0_verify_cert_store` 替换该连接验证存储）。

### 3.2 per-WebViewId stealth registry（R53-A）

`vendor/servo/components/net/connector.rs`：
- `line 149` `STEALTH_TLS_BY_WEBVIEW: LazyLock<RwLock<HashMap<WebViewId, Option<StealthTlsWireConfig>>>>`
- `line 153` `STEALTH_H2_BY_WEBVIEW: LazyLock<RwLock<HashMap<WebViewId, Option<bao_stealth::Http2Fingerprint>>>>`
- `line 164` `set_stealth_wire_config_for_webview(webview_id, tls, h2)` —— 双表一起 upsert
- `line 181` `clear_stealth_wire_config_for_webview(webview_id)` —— page close 清理
- `line 193` `resolve_stealth_tls_config(webview_id)` → keyed hit（含显式 `None`）优先，miss 回落 `get_stealth_tls_config()` 过程级全局
- `line 212` `resolve_http2_fingerprint(webview_id)` → 同语义，回落 `bao_stealth::global_http2_fingerprint()`

`vendor/servo/components/servo/lib.rs:376-415`：facade re-export `StealthTlsWireConfig` / `Http2Fingerprint` + `set_stealth_tls_config` / `set_stealth_wire_config_for_webview` / `clear_stealth_wire_config_for_webview`（转发到 `net::connector`）。

`vendor/servo/components/net/fetch/bun_bridge.rs`（页网络唯一 HTTP 路径，U2 terminal）：
- `line 681` `build_ssl_config(wire, h2_fingerprint, ca_override) -> SSLConfig`：把 wire 的 `tls12/tls13 cipher suites`（`boringssl_cipher_list_string`）、`supported_groups`（`boringssl_curves_list_string`）、`signature_algorithms`（`boringssl_sigalgs_list_string`）、`alpn_protocols`、`h2_settings_payload`（二进制 wire）、`h2_initial_stream_size`，以及 h2 fingerprint 的 `pseudo_header_order` / `priority_frames` 填进 `SSLConfig`。
- `line 1997` `resolve_stealth_tls_config(target_webview_id)` + `line 2028` `resolve_http2_fingerprint(target_webview_id)` → `line 2042` `GlobalRegistry::intern(ssl_config)` → `tls_props` → `fetch_core` → bun_http HTTPThread。

`vendor/servo/components/net/websocket_loader.rs:476` / `connector.rs:285`：wss 路径 `create_ws_tls_config(webview_id, …)`，对 `TlsClient` 共享 ctx 用 `SSL_CTX_set_cipher_list(boringssl_cipher_list_string(&stealth.tls12_cipher_suites))`，per-connection `sigalg_list`/`alpn_wire`/`curves_list`（`SSL_set1_*`）应用于 `WsTlsStream`（`websocket_http_client.rs:143-166`）。

`src/bao_browser/src/runtime_bridge.rs`（嵌入方写入点）：
- `line 1753` `stealth_servo_wire_config(profile)`：`bao_stealth::StealthTlsWireConfig::from_profile` → `servo::StealthTlsWireConfig` 逐字段拷贝（两 crate 结构体字段必须保持同步，connector.rs line 58 注释已声明）。
- `line 1782` `register_stealth_keyed_config_for_webview(webview_id, profile)`：`set_stealth_wire_config_for_webview(webview_id, Some(wire), Some(profile.http2.clone()))` + canvas noise。
- `line 1861` `servo::set_stealth_tls_config(Some(wire))` —— 过程级 fallback（SW script update 等无身份 infra fetch）。
- `line 1866` `bao_stealth::set_global_http2_fingerprint(Some(&profile.http2))` —— 过程级 h2 快照（net 线程不可达 engine_props thread-local）。
- `line 1918/1926/1927`：stealth-DeepSeek V4.1 Flash 1214 (RC) 页写显式 `None`（避免跨页污染）。

`src/bao_browser/src/page_pool.rs:489-500`：popup 的早期 keyed 注册（`create_popup_page` 之前，避免新页面落到另一页的全局 fallback）。

`src/bao_browser/src/page.rs:2423`：page close `clear_stealth_wire_config_for_webview(wid)`。

### 3.3 映射到 baotls（cutover 所需）

baotls 当前 IR（`fork/rustls/src/client/profile.rs` `ClientHelloProfile`，`src/lib.rs` JSON `Profile` → `to_rustls_profile()`）支持的维度：
- `cipher_suites: Vec<u16>`（替换 provider-derived 列表，包括 TLS1.3 与 SCSV 处理，见 `hs.rs:255-282`）
- `compression_methods: Vec<u8>`
- `supported_groups: Vec<u16>`（ext 10）
- `signature_algorithms: Vec<u16>`（ext 13）
- `alpn_protocols: Vec<Vec<u8>>`（ext 16，`hs.rs:272-281`）
- `certificate_compression_algorithms`（ext 27），`record_size_limit`（ext 28），`padding`（ext 21），`signed_certificate_timestamp`（ext 18），`encrypt_then_mac`（ext 22），`ech_grease`（ext 65037）
- `extension_order: Vec<u16>`（扩展编码顺序）
- `grease: GreasePolicy {cipher_suite, extension}`（extension GREASE 当前 reserved，0.23 无编码路径）

**映射关系（SSLConfig / StealthTlsWireConfig → baotls ClientHelloProfile）**：

| Bao 现有字段 | baotls ClientHelloProfile 字段 | 备注 |
|---|---|---|
| `tls12_cipher_suites` + `tls13_cipher_suites`（IANA u16，ordered） | `cipher_suites` | 按 profile order 逐字节发射；注意 BoringSSL 面把 TLS1.3 suites 从 cipher list 剔除（builtin order），baotls IR 把它们并入 `cipher_suites`，需与 `hs.rs` 的 SCSV/TLS1.3 逻辑协调 |
| `signature_algorithms` | `signature_algorithms` | ext 13 |
| `supported_groups` | `supported_groups` | ext 10，需 FFDHE 过滤（BoringSSL `set1_groups_list` 遇 unrecognized 会整个失败，baotls IR 照原样发射，需端到端确认 provider 支持） |
| `alpn_protocols` | `alpn_protocols` | ext 16 |
| `h2_settings_payload` / `h2_initial_stream_size` / 伪头顺序 / PRIORITY 帧 | **无直接字段**（baotls 当前无 H2Settings 语义） | 这是切换前必须补的 gap：rustls fork 只管 TLS 握手，H2 SETTINGS 帧由 hyper/h2 栈发，需另一层（或 baotls IR 新增 `h2_settings` 透传）把 wire payload/窗口大小/伪头顺序/PRIORITY 帧注入连接 |
| GREASE | `grease.cipher_suite` / `grease.extension` | 当前策略 `disabled-pending-oracle`，bao_stealth `chrome_latest` 也不模拟 GREASE |

**过程级 vs per-WebViewId**：baotls `profile.rs` 是过程级 `OnceBox<Arc<ClientHelloProfile>>`（`set_client_hello_profile` 单 shot，无 uninstall），**没有 per-WebViewId 注册表**。cutover 需要新增一层：baotls 安装器接受 `(Option<WebViewId>, ClientHelloProfile)`，在 fork-local `LazyLock<HashMap<WebViewId, Option<ClientHelloProfile>>>` 中保存，并在 `emit_client_hello_for_retry` 的握手入口按 `ServerName`/连接上下文解析 webview id（这点在 rustls 0.23 的 `ClientConnection::new` 入口尚未携带 webview id，需评估怎么把 per-request webview id 传进握手线程——rustls 客户端握手在同一 tokio 任务内完成，可通过 thread-local 或连接级配置传递；这是 2.7 的关键设计空白）。

## 4. servo net/script 的加密 provider 选择与 baotls 切换要求

### 4.1 现状

- `vendor/servo/components/net/Cargo.toml:38` `aws-lc-rs = {version = "1.17", default-features = false, features = ["aws-lc-sys"]}`（非可选），`line 104` `rustls = {version = "0.23", default-features = false, features = ["logging", "std", "tls12"]}`（非可选，仅类型），`line 122` `tokio-rustls`（可选，test-util）。
- `vendor/servo/components/script/Cargo.toml:98` `aws-lc-rs`（非可选）。
- `vendor/servo/components/shared/net/Cargo.toml:46/55` `rustls-pki-types` + `rustls`（非可选，类型）。

使用位置（非测试）：
- `vendor/servo/components/net/connector.rs:17` `use rustls::{CipherSuite, NamedGroup, ProtocolVersion}` + `line 18` `rustls_pki_types::{CertificateDer, ServerName, UnixTime}` —— **仅 `TlsHandshakeInfo` 结构体字段类型**（`bun_bridge` 把 BoringSSL 字符串快照映射进 `rustls::{CipherSuite, ProtocolVersion}`，见 `bun_bridge.rs:1389-1424` `bun_protocol_version`/`bun_cipher_suite`），不涉及 rustls 握手执行。
- `vendor/servo/components/net/fetch/bun_bridge.rs:106-107` 同上（`TlsHandshakeInfo` 承载）。
- `vendor/servo/components/net/subresource_integrity.rs:9` `use aws_lc_rs::digest` —— SRI 哈希，与 TLS 握手无关。
- `vendor/servo/components/script/dom/webcrypto/subtlecrypto/{sha_operation.rs:5, hmac_operation.rs:5-6, pbkdf2_operation.rs:7}` —— WebCrypto 直接用 aws-lc-rs primitive，与 TLS 握手无关。

测试位：
- `vendor/servo/components/net/test_util.rs:193-198` `rustls::ServerConfig::builder()` + `tokio_rustls::TlsAcceptor` —— **test TLS server**（`make_ssl_server`，test-util feature）。
- `vendor/servo/components/net/tests/main.rs:116` `rustls::crypto::aws_lc_rs::default_provider().install_default()` —— 为 test server 安装默认 provider（process-wide，single shot）。

**切换到 baotls rustls fork 需要**：
1. 把 servo net/script 对 `rustls`/`tokio-rustls` 的测试专用依赖要么保留为测试例外（不可接受引入第二套 wire 指纹；建议测试 server 改用 BoringSSL `TlsServer`/`TlsConnection` 或标注为测试专用不参与产品指纹），要么统一。
2. `TlsHandshakeInfo` 中的 `rustls::CipherSuite`/`ProtocolVersion`：若彻底去 rustls，需把 `bun_bridge.rs:1365-1383` 的映射改为 baotls 兼容的字符串/枚举，或保留一个薄的类型兼容层（因 `build_tls_security_info` (`http_loader.rs:680`) 只读 `protocol_version`/`cipher_suite`/`alpn_protocol`/`certificate_chain_der`）。
3. aws-lc-rs/ring 的直接调用（webcrypto/SRI）不受 baotls 影响，属独立密码 primitive 层，不在 TLS cutover 范围。

## 5. 步骤式 cutover plan（含 farm 验收门与风险）

**前提**：baotls P2（Chromium wire oracle JA3/JA4 逐字节差异=0）已过门。以下为任务 2.7 本身的迁移步骤，read-only，不修改代码。

### Step 1 —  baotls IR 增加 H2Settings 与 per-WebViewId 注册表（在 `/home/putao/code/rust/baotls`）
- 在 `ClientHelloProfile` 新增 `h2_settings: Option<Vec<u8>>`（二进制 SETTINGS wire payload，与 `StealthTlsWireConfig.h2_settings_payload` 对齐）及 `h2_initial_window_size: u32`；伪头顺序/PRIORITY 帧由上层（bun_http/hyper 替代栈）另行处理，baotls 先只承载 SETTINGS 二进制。
- 新增 `LazyLock<HashMap<Option<WebViewId>, ClientHelloProfile>>`（或专用类型 `WebViewId` 类型需从 `servo_base::id` 引入，或 baotls 自定义 `u64` WebViewId 类型避免跨仓依赖）+ `set_client_hello_profile_for_webview(id, profile)` / `client_hello_profile_for_webview(id)` / `clear_client_hello_profile_for_webview(id)`；过程级 `client_hello_profile()` 保留作为 `None` fallback。
- 验收：baotls 仓内 `cargo test`（本地，非宝树）全绿；新增单测：per-webview profile 隔离（两个 id 不同 profile → 不同 `extension_order`/`cipher_suites`）。

### Step 2 — bao_stealth → baotls 转换层（`src/bao_stealth`）
- 新增 `StealthTlsWireConfig::to_client_hello_profile(&self) -> ClientHelloProfile`（把 `tls12/tls13 cipher suites`/`signature_algorithms`/`supported_groups`/`alpn_protocols`/`h2_settings_payload`/`h2_initial_stream_size` 编进 baotls IR），复用已有 `boringssl_cipher_list_string` 等单一真源的逆映射（IANA u16 已直接在 `StealthTlsWireConfig` 字段中，无需解析字符串）。
- 验收：`bao_stealth` 单测新增 `to_client_hello_profile_preserves_order`（firefox/chrome 与 `TlsFingerprint` 的 `cipher_suites`/`extensions`/`supported_groups`/`signature_algorithms` 逐字段相等）。

### Step 3 — SSLConfig 注册表迁出 BoringSSL 绑定（`src/http/ssl_config.rs`）
- `SSLConfig` 保留作为 bun_http 的连接池键（指针相等语义不可动），但新增字段 `client_hello_profile: Option<baotls::ClientHelloProfile>`（或 baotls 中间类型）并纳入 `content_hash()`/`is_same()`（这样指纹变更仍产生新 intern 指针，保持 h2 连接桶隔离）。
- `configure_http_client_with_alpn` (`src/http/lib.rs:1023`) 的 BoringSSL `SSL_set_cipher_list`/`SSL_set1_curves_list`/`SSL_set1_sigalgs_list` 调用：若 baotls profile 已安装，则**不再**在 BoringSSL 层重排 cipher（改由 baotls fork 在 ClientHello 发射时按 profile 顺序输出）；保留 `SSL_set_alpn_protos`（rustls 0.23 ALPN 由 `ClientConfig.alpn_protocols` 控制，可沿用）及 `apply_ca_certs_der`（验证存储与指纹正交，保留）。
- 风险：`SSL_set_ciphersuites` 在本地 BoringSSL build 为 no-op stub（`socket.rs:155`），切后该调用可保留为 no-op。

### Step 4 — bun_http / fetch_async / bun_bridge 的 profile 注入（`src/bao_runtime/src/fetch_async.rs:1037-1054`，`vendor/servo/components/net/fetch/bun_bridge.rs:1997-2042`）
- `stealth_profile_to_ssl_config` 产出的 `SSLConfig` 同时带 `client_hello_profile`（Step 3 字段）。
- `bun_bridge::build_ssl_config` 从 wire config 构造 `SSLConfig` 时，把 `StealthTlsWireConfig` 转成 baotls profile 填入 `SSLConfig.client_hello_profile`。
- 连接池与 h2 matcher 的 `SSLConfig::raw_ptr()` 指针相等语义不变。

### Step 5 — per-WebViewId 桶 → baotls 注册表（`vendor/servo/components/net/connector.rs`）
- `STEALTH_TLS_BY_WEBVIEW` / `resolve_stealth_tls_config`：`Option<StealthTlsWireConfig>` 改为 `Option<baotls::ClientHelloProfile>`（或双写过渡期）；`set_stealth_wire_config_for_webview` 调用 baotls `set_client_hello_profile_for_webview(id, profile)`；`resolve_*` 返回 baotls profile；过程级 fallback 映射 `set_client_hello_profile`。
- `STEALTH_H2_BY_WEBVIEW`：若 baotls IR 已承载 `h2_settings`，此表可并入 TLS profile 表；否则保留并由 h2 栈读取。
- `vendor/servo/components/servo/lib.rs` facade 同步更新。

### Step 6 — wss 路径迁移（`vendor/servo/components/net/connector.rs:285` `create_ws_tls_config` + `websocket_http_client.rs:124` `WsTlsStream::new`）
- `TlsClient` 共享 ctx 上的 `SSL_CTX_set_cipher_list` 改为 baotls profile；per-connection `sigalg_list`/`alpn_wire`/`curves_list` 改为 baotls IR 在握手时应用。
- 风险：wss 当前每请求新建 `TlsClient` + `SSL_CTX`，baotls profile 是 process/webview 级单 shot，需确认 per-connection `SSL_set1_*` 在 rustls 客户端是否可映射（rustls 客户端 sigalgs/groups 由 `CryptoProvider` + config 决定，per-connection 动态改造受限，需进一步评估或保留 BoringSSL 仅对 wss  leg 过渡）。

### Step 7 — servo net rustls 残余清理
- `connector.rs`/`bun_bridge.rs` 中 `rustls::{CipherSuite, ProtocolVersion}` / `rustls_pki_types` 仅用于 `TlsHandshakeInfo`：若彻底去 rustls，替换为本地类型或 baotls 映射；`http_loader.rs:680` `build_tls_security_info` 相应调整。
- `test_util.rs`/`tests/main.rs` 的 `tokio_rustls`/`rustls::ServerConfig` + `aws_lc_rs::default_provider().install_default()`：评估保留为测试专用（明确标注不参与产品指纹）或改用 BoringSSL test server；若保留，则 `aws-lc-rs`/`ring` 对 servo net/script 的产品依赖可退役（`net/Cargo.toml:38` `aws-lc-rs` 仅 webcrypto/SRI 仍需，属独立层）。

### Step 8 — 删除 bssl-sys/csrc 链（任务 2.7 终点，过门后）
- 退役 `bun_boringssl_sys`（`src/boringssl_sys`）、`bun_boringssl`（`src/boringssl`）、`bao_boringssl_bridge`（`src/bao_boringssl_bridge`）及所有 `boringssl::c::` 调用面（`src/http/lib.rs:1023-1076`、`src/uws/lib.rs` ssl_wrapper、`src/bao_runtime/src/node_tls.rs`、`websocket_http_client.rs`、`sha_hmac`、`bao_crypto`、`node_tls` driver 等）。
- `lsquic_sys` 仅是 build include + force_link，评估其 QUIC 面是否仍需 BoringSSL 头（`build.rs:189` include boringssl include dir，若不使用 BoringSSL 符号可移除）。
- 验收：farm `cargo check -p bao_bin -p bun_http -p bao_runtime -p bao-servo-net`（farm，禁本机 cargo）RC=0；`src/http`、`src/bao_runtime`、`vendor/servo/components/net` 的 TLS/stealth 测试套件全绿。

### Step 9 — 指纹 parity 对拍与性能门（REQ-PURE-001 / REQ-PURE-011 宪法项）
- Chromium wire oracle：baotls 发射的 ClientHello 与 BoringSSL 链在 firefox/chrome-latest profile 下 JA3/JA4/extension 逐字节差异=0（`baotls/examples/emit_clienthello.rs` 复用）。
- H2 AKAMAI：SETTINGS payload/窗口大小/伪头顺序与现行 `StealthTlsWireConfig` 等价。
- farm bench：TLS 握手延迟/吞吐与 BoringSSL 基线双基准，回退 ≤5%。

## 6. 开放问题与风险（按 stop 规则记录，不猜测）

1. **baotls 当前无 per-WebViewId 注册表**：`profile.rs` 是过程级 `OnceBox`；把 `WebViewId`（servo `servo_base::id::WebViewId`）引入 baotls 会建立跨仓依赖，或需在 baotls 内自定义 `u64` 标识并由上层映射，设计尚未定。
2. **rustls 客户端 per-connection 动态 sigalg/groups**：wss 路径当前用 `SSL_set1_sigalgs_list`/`SSL_set1_curves_list` 逐连接改造，rustls 0.23 客户端这些由 `CryptoProvider`/`ClientConfig` 在连接创建时固定，baotls fork 是否已支持 per-connection 覆写，需在 `fork/rustls/src/client/hs.rs` 逐行确认（已读部分未见 per-connection setter）。
3. **H2 SETTINGS/伪头/PRIORITY 不在 rustls 握手层**：现行指纹由 `SSLConfig` → `write_preface` (`src/http/h2_client/encode.rs:15-87`) + `PendingConnect`/h2 session matcher 承载；baotls fork 只能管 ClientHello，H2 帧指纹仍需 bun_http/hyper 替代栈配合，baotls IR 新增 `h2_settings` 仅解决一半。
4. **`SSL_set_ciphersuites` 本地 no-op stub**：切后 TLS1.3 密码顺序完全由 baotls profile 决定，与 BoringSSL 基线的差异需 oracle 对拍确认。
5. **servo net `TlsHandshakeInfo` 的 rustls 类型**：`rustls::{CipherSuite, ProtocolVersion}` 仅作数据承载，去 rustls 需替换类型或保留兼容层，`http_loader.rs:680` `build_tls_security_info` 的 `ServoProtocolVersion`/`ServoCipherSuite` 包装需同步。
6. **测试 TLS server (`test_util.rs` `make_ssl_server`)**：`tokio_rustls` + `rustls::ServerConfig` 是 test-util 唯一消费者，切后是保留测试例外还是改 BoringSSL，未决。
7. **farm 环境限制**：本机 `cargo` 即违规（`bao-build-test-farm-only.md`），上述所有 build/test 验收均须在 farm 执行，本评估不执行。

## 7. 交付物定位

本文件为 `eval/baotls-cutover-survey.md`，供后续任务头（task 2.7 实施）的架构决策与任务合同参考。不含任何代码更改；完成判据为文件存在并包含上述 (1)-(5) 五项内容。
