# 全量纯 Rust 化技术方案（v1 · 供用户审批）

> 状态：**待审批**——本文档是技术方案，未开始任何实施。批准后按 §六 波次开工。
> 裁决链（用户，2026-12-08）：①mozjs 自研（baojs 子项目，性能优化版，不采用 boa 作为方案）；②UW/freetype/lolhtml 等所有非纯 Rust 库全部更换为纯 Rust 实现或替代；③先出技术方案审批。
> 证据基线：本会话实测（`src/*_sys` C/C++ 文件计数、workspace `links=` 扫描、Cargo.lock 解析状态、crates.io 索引直探 pubtime/latest，见 `src/docs/pure-replacement-inventory.md` 与 `eval/mozjs-pure-rust-evaluation.md`）。

## 一、目标与范围

**目标**：bao 依赖链中所有非必要 C/C++ 全部替换为纯 Rust 实现或成熟纯 Rust 替代库；JS 引擎以自研 baojs（性能优化版）为长期替换线。最终产物在纯净环境零非必要 native 依赖编译可部署。

**范围总表（实测计数）**：

| # | 库 | 实测 C/C++ 体量 | 处置 | 方案 |
|---|---|---|---|---|
| 1 | mozjs (SM153) | 1799 文件 | **自研替换** | baojs 子项目（见 §二） |
| 2 | libuv | 323 文件 | **裁撤** | bao_uloop 已承载，盘点残余消费面后删 crate |
| 3 | uWS/uSockets | 29 文件 + 2 cpp | **替换** | mio + hyper + tungstenite 重组（见 §三） |
| 4 | c-ares | 91 文件 | **替换** | hickory-resolver（DNS 面对拍后切） |
| 5 | lsquic | 92 文件 | **替换** | quiche（本体 Rust，h3 线） |
| 6 | harfbuzz | registry sys | **替换** | rustybuzz（真移植）或 swash（与 #8 合并收敛） |
| 7 | simdutf | 1 文件 | **替换** | simdutf8（已在 lock 0.1.5）+ encoding_rs |
| 8 | freetype 光栅化 | registry sys 0.23 | **替换** | swash / fontdue（像素级对拍） |
| 9 | lolhtml | sys 层绑 C API | **去 sys 层** | 直连上游 `lol_html` crate（本体就是 Rust，REQ-PURE-008） |
| 10 | tcc | 0 文件（纯绑 libtcc） | **裁撤** | 实测根图零消费者 → 删 crate，不找替代 |
| 11 | boringssl | csrc 镜像 300 C/C++（含头 492） | **fork-rustls 自维护（baotls）** | 见 §五 |
| 12 | libarchive（bun_libarchive） | 445 C 文件 | **待补裁** | 纯 Rust 归档面候选薄弱（zip/tar 走 `zip`/`tar` crate 可覆盖子集，libarchive 特有格式需逐 API 盘点）；先盘点 Bun.install 的实际解包格式面再定 |
| 13 | aws-lc-sys 0.46.0（servo net/script 经 aws-lc-rs→rustls provider 引入） | C 密码库 | **随 baotls 收敛** | servo 侧 rustls 默认 provider 绑 aws-lc；baotls 落地时 servo 两组件同步切 rust provider，aws-lc 整链退役 |
| 14 | libz-sys 1.1.33（C zlib；lock 内另有纯 Rust libz-rs-sys 0.6.8 双轨） | C | **切 libz-rs** | mozjs 已有 `libz-rs` feature（实测 vendor/mozjs/mozjs/Cargo.toml:32）；servo 侧引入者逐个切 libz-rs-sys 后 libz-sys 退役 |
| 15 | zstd-sys 2.2.0 | C | **待裁/替换** | zstd 纯 Rust 无对等（ruzstd 只解压）；先盘点消费面（若仅 servo 资源解码窄面，评估换 ruzstd 或保留并如实登记） |
| 16 | libsqlite3-sys 0.40.0（bao_runtime，bundled） | C | **待裁** | 纯 Rust 嵌入式 SQL 对等物（limbo/surrealkv）不成熟；bun:sqlite 是 Node 兼容承诺面——如实登记为宪法级保留项，除非用户裁决 |
| 17 | tikv-jemalloc-sys（servo allocator，`install-global-allocator` feature 门控，库链路默认不装） | C | **保留** | 分配器性能件；库形态已门控为零默认依赖，binary 显式开启属性能决策非兼容承诺 |
| 18 | gstreamer-sys 家族 14 件 | C | **已是零默认** | `media-gstreamer` feature 门控（2026-10-21 打包决策），默认构建纯 Rust 媒体面，无需动作 |

## 二、mozjs → baojs（自研，性能优化版）

**不采用 boa**。boa 0.22 仅作为两个参考件之一（test262 通过率参考 + 性能对照 oracle），不是方案载体。

**架构**（详见 `/home/putao/code/rust/baojs/PLAN.md`，已落档）：
- **JIT-first**：Cranelift tier-1 从第一天主线（cranelift-codegen 实测 latest 0.139.0-rc.1 / 2026-12-05 活跃）；tier-0 = 字节码寄存器机解释器（禁 AST-walking）。
- **GC**：分代标记清扫 + 增量屏障，接口按未来并发三色设计。
- **Intl**：ICU4X 2.3 Rust API 直连（与主树 `icu_capi =2.3.0` 同线，零依赖图冲突）。
- **真源与验收**：spec 真源 = TC39 test262；双 oracle 对拍（boa 0.22 + SM153 同机 farm bench）；性能回退 >5% 禁波次收口。
- **波次**：P1 最小解释器 → P2 完整 ES2020+GC → P3 Cranelift JIT + tiering → P4 Intl/模块/微任务 → P5 servo 接入评估（宪法级，届时单独提请裁决）。

**替换路径**：baojs 成熟前主树 SM153 照常运转（含 #71 ICU4X 2.3 lift 等维护）；成熟后在 `pure-rust-eval` 型分支做 servo script 栈桥接实验，不直接动 master。

## 三、uWS/uSockets → 纯 Rust 栈（用户点名项）

**现状**（实测）：`bun_uws_sys` = `libuwsockets.cpp` + `libuwsockets_h3.cpp` + `csrc/bun-usockets/`（loop.c/socket.c/bsd.c/quic.c 等 29 C 文件）；`bun_uws::App` 是 HTTP/WS 服务面，`bao_cdp` 等 CDP WS 也消费。

**目标形态**：`bun_uws::App` 公共 API **不变**，底层换 mio + hyper + tungstenite（三件实测已在 lock：mio 1.2.1 / hyper 1.10.0 / tungstenite 0.30.0）。

**关键工程点**：
1. **立法修订**：CLAUDE.md「复用优先」表中「禁手写 us_socket_*、必须链接 libuwsockets.cpp」条目改为「已由纯 Rust 栈取代（用户裁决 2026-12-08）」。
2. **Stealth H2 AKAMAI 指纹载体迁移**：bun_uws 是 HTTP/2 SETTINGS 帧指纹的载体之一（REQ-STL-001 面）。替换层必须保留 per-WebViewId 的帧序/参数注入能力（hyper 的 `http2_builder` settings 面），先做**指纹 parity 对拍**（Chromium wire oracle，既有配方），差异=0 才切换。
3. **分层迁移**：socket/loop 层（mio）→ HTTP 服务层（hyper）→ WS 层（tungstenite）→ bun_uws::App 门面适配 → 消费面（bun_http/bao_cdp）回归。
4. **性能门**：farm 同机 bench（吞吐/延迟/并发连接），回退 >5% 禁收口；mio readiness 模型与 uSockets 同形，预期持平。

## 四、DNS / QUIC / 文本 shaping / 光栅化 / SIMD

| 项 | 方案 | 对拍判据（PoC 过门才切） |
|---|---|---|
| c-ares → hickory-resolver | bun_dns 适配层换底 | 真实域名解析语义（A/AAAA/CNAME/EDNS/超时/并发查询行为）逐例对拍 c-ares；`external-cares` feature 面（#68）随替换退役 |
| lsquic → quiche | h3 面（REQ-H3-001 线） | QUIC 握手/流语义 interop 测试 |
| harfbuzz → rustybuzz 或 swash | servo fonts 栈 | shaping 输出逐字形 cluster 对拍（真实字体 + WPT 文本布局面）；若 swash 过门则与 freetype 替换合并收敛 |
| freetype → swash/fontdue | servo fonts 光栅化 | 像素级对拍（hinting 差异如实登记）+ 渲染回归（WPT ref 快照） |
| simdutf → simdutf8 + encoding_rs | bun_string_encoding 面 | 逐 API 对拍（validate/convert 族），覆盖不到的 API 由 encoding_rs 或自研 SIMD（std::simd 稳定面）补 |

## 五、boringssl → baotls（fork-rustls 自维护路线，用户裁决 2026-12-08）

**已裁决**：走 fork-rustls 自维护（类名 `baotls`），与 baojs 平行的第二个自研回合。**不是**直接换 rustls——rustls 上游 `client_hello.rs` 的扩展序列/cipher 顺序/GREASE 逻辑固定在状态机里，直换 = 指纹面整体丢失。

**两阶段**：
1. **PoC（唯一验证目标）**：fork rustls，把 ClientHello 序列化层改为 profile 驱动——cipher 列表/顺序、extension 列表/顺序、per-profile GREASE、压缩算法列表按 `SSLConfig` 形注册表注入。**过门判据 = Chromium wire oracle 对拍 JA3/JA4/extension 逐字节差异=0**（既有配方）。不过门一切免谈。
2. **过门后**：`SSLConfig` intern 注册表 → baotls 映射层 + per-WebViewId 分桶迁移；bssl-sys / csrc 镜像（实测 300 C/C++ 文件）整链退役。

**维护义务**：rustls 上游对 fingerprint-mimicry 是反对立场，0.23→0.24 演进会持续重构 client_hello 层——fork 后每轮上游吸收都要重放我们的补丁，与 vendor/servo 31 条 patch 清单同级的长期义务（用户已知悉裁决）。

## 六、波次与里程碑

| 波 | 内容 | 验收门 |
|---|---|---|
| W1 | 立法修订（CLAUDE.md us_socket_* 条目）+ libuv 消费面盘点 + tcc 零消费裁撤 + lolhtml 去 sys 层实施 | cargo check 绿；tcc/lolhtml sys 层删除；CLAUDE.md 修订落盘 |
| W2 | uWS 纯 Rust 栈 PoC（mio+hyper+tungstenite 原型 + H2 指纹 parity 对拍） | 指纹差异=0；bench 持平 |
| W3 | c-ares→hickory PoC + simdutf→simdutf8 对拍 | 对拍全绿 |
| W4 | harfbuzz/freetype → rustybuzz 或 swash PoC | shaping/像素对拍 + WPT 渲染回归 |
| W5 | 各替换项正式切换（逐项独立 commit + 全量验证门） | farm 全量测试绿 |
| 并行 | baojs P1-P5 按子项目 PLAN 推进 | 见 baojs/PLAN.md 各波验收门 |

## 七、风险与不变量

1. **指纹宪法**：任何触及 TLS/H2 wire 形态的替换（uWS 项）必须先过 Chromium wire oracle 对拍差异=0。
2. **性能零回退**：每项替换 farm 同机 bench，>5% 回退禁收口。
3. **PoC 定论**：所有「替换」均以对拍门过门为准，不过门就如实上报不硬切。
4. **servo 接入面**：baojs P5 是宪法级独立裁决点，不在本方案内预先承诺。
