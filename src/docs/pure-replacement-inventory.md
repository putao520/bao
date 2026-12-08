# Pure Rust 替代盘点（native 边界实测）

> 来源：用户裁决 2026-12-08（「除 mozjs 以外其他所有库都升级成纯 Rust 的可能性，包括 uWS」）。
> 证据面：语言构成计数（C/C++ 含头 vs .rs）、workspace `links=` 扫描、`src/*_sys` C/C++ 文件计数、Cargo.lock 候选解析状态，全部为本仓实测（2026-12-08）。
> 关联：REQ-PURE-001（TLS 已定为 BoringSSL）、REQ-PURE-007（lsquic 保留已推翻，h3 能力转 REQ-H3-001 跟踪）、REQ-PURE-008（lolhtml 去 sys 层）。

## 一、语言构成实测（纠正「都是 Rust」的记忆）

| 组件 | 实测 | 结论 |
|---|---|---|
| `vendor/mozjs/src-js/mozjs/js/src` | C/C++（含头）=1799，Rust=0 | SpiderMonkey 本体是 C++，本仓最大 C++ 单体；仓内 Rust 部分只是 FFI 绑定层。**不可替代**（无纯 Rust JS 引擎对等物） |
| `vendor/servo/components/servo` | C/C++=0，Rust=29 | servo 全栈纯 Rust，无需动作 |
| `vendor/stylo` | Rust=306，C/C++=0 | 纯 Rust，无需动作 |
| `vendor/servo` 全树 `.cpp/.cc` | 0 | servo 无内嵌 C++ |
| `vendor/freetype-wrapper` | Rust=3，C/C++=0 | wrapper 是 Rust；底层光栅化 C 库经 registry `freetype-sys`（lock 0.23）链入 |

## 二、绑定 C 库、候选可替（用户裁决的推进面）

| crate | C/C++ 文件（实测） | 纯 Rust 候选 | lock 内状态（实测） | 档位 |
|---|---|---|---|---|
| `bun_uws_sys`（uSockets） | 29（`libuwsockets.cpp`×2 + `csrc/bun-usockets/`） | 事件循环 `mio`；HTTP `hyper`；WS `tungstenite` | mio 1.2.1 / hyper 1.10.0 / tungstenite 0.30.0 均在 lock | **需立法变更**（见 §四） |
| `bun_cares_sys`（c-ares） | 91 | `hickory-resolver` | NOT-IN-LOCK | 待立项 PoC 对拍；注意 #68 刚立法 `external-cares` feature，动静面要重排 |
| `bun_lsquic_sys`（lsquic） | 92 | `quiche`/`quinn` | NOT-IN-LOCK | 回指 REQ-PURE-007：保留 lsquic 已被用户裁决推翻；h3 面走 REQ-H3-001，本盘点不再单列替换立项 |
| `bun_libuv_sys`（libuv） | 323 | `bao_uloop` 已是自有纯 Rust 事件循环（epoll 共享 FilePoll fd） | — | 先盘点 libuv 面 Node-compat 残余用途，确认可删面后裁撤 |
| `bun_simdutf_sys` | 1 | `simdutf8`（校验）/`encoding_rs`（转码） | simdutf8 0.1.5 在 lock | 待立项 PoC，逐 API 对拍 |
| harfbuzz（registry `harfbuzz-sys`） | — | `rustybuzz`（真移植） | NOT-IN-LOCK | 待立项 PoC |
| `bun_lolhtml_sys` | 0（绑 C API） | 上游 `lolhtml` 本体就是 Rust | NOT-IN-LOCK | **已由 REQ-PURE-008 覆盖** |

## 三、不可替代项（定性理由）

- **mozjs**：无成熟纯 Rust JS 引擎对等物（1799 C++ 文件本体）；JSC→SM 桥是本仓立项根基。
- **freetype 底层光栅化**：无成熟纯 Rust 光栅化对等物（wrapper 已是 Rust，servo fonts 栈消费）。
- **tcc**（`bun_tcc_sys`，纯绑外部 libtcc，零 C 源在仓）：无成熟纯 Rust C 编译器（cranelift 非 C 源兼容）。
- **boringssl**（`bssl-sys`）：Stealth JA3/JA4 指纹依赖 cipher/extension 精细排序，rustls 形态不同 = 指纹宪法级重做——显式回指 REQ-PURE-001（BoringSSL 唯一 TLS 裁决），不立项。

## 四、uWS/uSockets 专项（用户点名的最后一个事件循环库）

- **有纯 Rust 对等物**：uSockets 的 C 事件循环（epoll/kqueue/LIBUV 后端）在 Rust 生态有直接对等——`mio`（事实标准，tokio 底层，readiness 模型同形，**已在本仓 lock 1.2.1**）、`polling`（更薄）、`glommio`/`monoio`/`tokio-uring`（io_uring 原生派）；HTTP/WS 层 `hyper` + `tungstenite`/`fastwebsockets` 可重组 `bun_uws::App` 面。
- **结构性约束**：本仓不缺事件循环——`bao_uloop` 0.2.4 已存在（`poll.rs`/`addrinfo.rs`，epoll 与 FilePoll 共享 fd）。且 CLAUDE.md「复用优先」铁律立法禁止替代 `us_socket_*` 面（必须链接 C++ `libuwsockets.cpp` 二进制）。推进 uWS 纯 Rust 化 = **立法变更**（推翻该条）+ `bun_http`/`bao_cdp` 全部消费面重写 + Stealth HTTP2 AKAMAI 帧指纹路径迁移（bun_uws 是 H2 指纹载体之一）。
- **当前状态 = 不立项，待用户显式立法裁决**。

## 五、推进排序（供裁决）

| 档 | 项 | 动作 |
|---|---|---|
| 低风险高收益 | lolhtml 去 sys 层 | REQ-PURE-008 已覆盖 |
| 中风险（各需 PoC 对拍立项） | c-ares→hickory-resolver；harfbuzz→rustybuzz；simdutf→simdutf8 | 点名即立项 |
| 中风险（先盘点后裁撤） | libuv 323 C 文件残余用途 | 盘点 Node-compat 消费面 |
| 高风险（需立法变更） | uWS/uSockets→mio+hyper 栈 | 需推翻「禁替代 us_socket_*」立法 + 指纹面迁移方案 |
| 不立项 | mozjs / freetype / tcc / boringssl | 见 §三 |
