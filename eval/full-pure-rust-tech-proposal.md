# 全量纯 Rust 化技术方案（v2 · 裁决总账 + 统一方案 · 供用户审批）

> 状态：**待审批**。本文档是全部用户裁决的汇总记录 + 统一技术方案；未开始任何实施（W1 待批准后开工）。
> 分支：`pure-rust-eval`（基于 master `ede4e8259`）。
> 证据基线：本会话实测（`src/*_sys` C/C++ 文件计数、workspace `links=` 扫描、Cargo.lock 解析状态、crates.io 索引直探 pubtime/latest——turso 0.9.0-pre.9 / symphonia 0.6.1 / swash 0.2.10 / quiche 0.30.1 / cranelift-codegen 0.139.0-rc.1 / rustls 0.23.48 / boa_engine 0.22.0 均为本会话索引直探实测）。

## 〇、用户裁决总账（2026-12-08，按时间序，全部 verbatim 入档）

| # | 时间 | 裁决原文 | 落点 |
|---|---|---|---|
| R1 | 02:35 | 「我们现在还有那些苦可以用PURE替代,同时调研最后的事件循环库UW是不是也有RUST PURE的库?」 | 盘点启动（→ `src/docs/pure-replacement-inventory.md`，master 已落档） |
| R2 | 02:36 | 「那考虑除了mozjs意外其他所有库都升级成纯RUST的可能性,包括UW等刚刚说的所有库」 | 立法：除 mozjs 外全部库评估纯 Rust 升级（含 uWS）（→ PRD-REQ-PURE-009） |
| R3 | ~02:38 | 「我觉得可以开个新分支,然后再在新分支上实验全量RUST化评估,包括mozjs也纯RUST化」 | `pure-rust-eval` 分支（在位，基于 ede4e8259） |
| R4 | ~02:44 | 「那么我们自己开个子项目来实现mozjs的rust化,而且性能优化版」 | **mozjs 决策 = 自研 baojs 子项目（JIT-first 性能优化版）**——boa 仅是调研参考件，不是方案载体（→ `/home/putao/code/rust/baojs` PLAN.md） |
| R5 | ~02:45 | 「做一个整体设计规划,实现所有库和能力的纯rust化,mozjs决策我做好了,其他的库继续你要维护一个计划」 | 活计划（→ `eval/full-rust-ification-plan.md`，本分支） |
| R6 | ~02:46 | 「除了MOZJS,其他能RUST化库的都直接列到开发计划里,然后其他一些不能简单RUST对应的,看看有相似的库吗」 | Track A（直接进开发计划）/ Track B（相似库候选）双轨 |
| R7 | ~02:50 | 「还有UW,FREETYPE,LOLHTML等所有目前非PURE RUST的库全部更换成纯RUST的实现或者替代」 | 立法：所有非纯 Rust 库全部更换（uWS/freetype/lolhtml 点名） |
| R8 | ~02:52 | 「你要先写个技术方案给我看看」 | 本文档（技术方案先行，批准后开工） |
| R9 | ~02:55 | 「rusttls为什么无法提到boringssl」 | 归因：ClientHello 逐字节控制力三重硬阻塞（cipher 静态切片/extension 状态机固定/GREASE 形态不同） |
| R10 | ~02:57 | 「那就换个RUST的TLS库,或者自己FROK RUSTLS来修改呢」 → 「那就FROK-RUSTLS自己来维护的路线吧!」 | **boringssl 决策 = fork-rustls 自维护（baotls）**，与 baojs 平行的第二自研回合 |
| R11 | ~03:00 | 「还有几个库和面目前你给的方案没有给纯RUST方案…比如rust写的类sqlite3,然后自定义malloc我们直接删除这个特性,gstreamer好像也有rust版本吧」 | 三缺口点名：sqlite 纯 Rust 候选 / 自定义 malloc 删除 / gstreamer Rust 版 |
| R12 | ~03:05 | 「那SQLLITE就替换它,然后自定义内存分配器不需要了,这个特性整体我要删除」 | **SQLite 决策 = 替换（turso 线）；自定义分配器决策 = 特性整体删除** |
| R13 | ~03:10 | 「我是让你把我的裁决和之前的裁决一起记录做成一个方案」 | 本文档 v2 形态 = 裁决总账 + 统一方案 |

## 一、目标与范围

**目标**：bao 依赖链中所有非必要 C/C++ 全部替换为纯 Rust 实现或成熟纯 Rust 替代库；JS 引擎以自研 baojs（性能优化版）、TLS 以自研 baotls（fork-rustls）为长期替换线。最终产物在纯净环境零非必要 native 依赖编译可部署。

**范围总表（实测计数；处置列已按 R1-R12 最终裁决定稿）**：

| # | 库 | 实测 C/C++ 体量 | 处置（裁决锚） | 方案 |
|---|---|---|---|---|
| 1 | mozjs (SM153) | 1799 文件 | **自研替换**（R4） | baojs 子项目（见 §二） |
| 2 | libuv | 323 文件 | **裁撤** | bao_uloop 已承载，盘点残余消费面后删 crate |
| 3 | uWS/uSockets | 29 文件 + 2 cpp | **替换**（R1/R7 点名） | mio + hyper + tungstenite 重组（见 §三） |
| 4 | c-ares | 91 文件 | **替换** | hickory-resolver（DNS 面对拍后切） |
| 5 | lsquic | 92 文件 | **替换** | quiche（本体 Rust，h3 线，回指 REQ-H3-001） |
| 6 | harfbuzz | registry sys | **替换** | rustybuzz（真移植）或 swash（与 #8 合并收敛） |
| 7 | simdutf | 1 文件 | **替换** | simdutf8（已在 lock 0.1.5）+ encoding_rs |
| 8 | freetype 光栅化 | registry sys 0.23 | **替换**（R7 点名） | swash / fontdue（像素级对拍） |
| 9 | lolhtml | sys 层绑 C API | **去 sys 层**（R7 点名） | 直连上游 `lol_html` crate（本体就是 Rust，REQ-PURE-008） |
| 10 | tcc | 0 文件（纯绑 libtcc） | **裁撤** | 实测根图零消费者 → 删 crate，不找替代 |
| 11 | boringssl | csrc 镜像 300 C/C++（含头 492） | **fork-rustls 自维护（baotls）**（R9/R10） | 见 §五 |
| 12 | libarchive（bun_libarchive） | 445 C 文件 | **待补裁** | 纯 Rust 归档面候选薄弱（zip/tar 走 `zip`/`tar` crate 可覆盖子集）；先盘点 Bun.install 实际解包格式面再定 |
| 13 | aws-lc-sys 0.46.0（servo net/script 经 aws-lc-rs→rustls provider） | C 密码库 | **随 baotls 收敛** | servo 两组件同步切 rust provider 后整链退役 |
| 14 | libz-sys 1.1.33（lock 内另有纯 Rust libz-rs-sys 0.6.8 双轨） | C | **切 libz-rs** | mozjs 已有 `libz-rs` feature（实测 manifest:32）；引入者逐个切后 libz-sys 退役 |
| 15 | zstd-sys 2.2.0 | C | **待裁/替换** | 纯 Rust 无对等（ruzstd 只解压）；先盘点消费面（若仅窄面解码，评估 ruzstd 或如实登记） |
| 16 | libsqlite3-sys 0.40.0（bao_runtime rusqlite bundled） | C | **替换 → turso**（R11/R12） | 见 §五b（turso 0.9.0-pre.9 = 原 limbo 项目，Turso 主导纯 Rust SQLite 重写，2026-12-07 活跃） |
| 17 | tikv-jemalloc-sys / bao-servo-allocator 自定义分配器特性 | C | **特性整体删除**（R11/R12：「自定义内存分配器不需要了,这个特性整体我要删除」） | 见 §五b（删 install-global-allocator/use-jemalloc/allocation-tracking feature 面 + src/bao_bin 开启点；进程分配器 = System） |
| 18 | gstreamer-sys 家族 14 件 | C | **已是零默认 + symphonia 登记**（R11） | gstreamer 本体是 C（gstreamer-rs 只是绑定，非纯 Rust）；默认构建已纯 Rust（2026-10-21 打包决策）。真媒体解码的纯 Rust 候选 = **symphonia 0.6.1**（2026-08-13 活跃，flac/mp3/ogg/vorbis/wav/aac 全家桶）——登记为 `media-gstreamer` 需求的纯 Rust 替代候选，PoC 后定论 |

## 二、mozjs → baojs（自研，性能优化版；R4）

**不采用 boa**（R4 纠正：boa 从未被选为方案，只是候选调研）。boa 0.22 仅作两个参考件：test262 通过率参考 + farm 同机性能对照 oracle。

**架构**（详见 `/home/putao/code/rust/baojs/PLAN.md`，commit `9aed9cd` 已落档）：
- **JIT-first**：Cranelift tier-1 从第一天主线（cranelift-codegen 实测 latest 0.139.0-rc.1 / 2026-12-05 活跃）；tier-0 = 字节码寄存器机解释器（禁 AST-walking）。
- **GC**：分代标记清扫 + 增量屏障，接口按未来并发三色设计。
- **Intl**：ICU4X 2.3 Rust API 直连（实测 boa_engine 0.22 已消费 12 个 icu_* ~2.3.0；本仓 lock icu_capi=2.3.0 同线，零依赖图冲突）。
- **真源与验收**：spec 真源 = TC39 test262；双 oracle 对拍（boa 0.22 + SM153 同机 farm bench）；性能回退 >5% 禁波次收口。
- **波次**：P1 最小解释器 → P2 完整 ES2020+GC → P3 Cranelift JIT + tiering → P4 Intl/模块/微任务 → P5 servo 接入评估（宪法级，届时单独提请裁决）。

**替换路径**：baojs 成熟前主树 SM153 照常运转（含 #71 ICU4X 2.3 lift 等维护）；成熟后在 `pure-rust-eval` 型分支做 servo script 栈桥接实验，不直接动 master。

## 三、uWS/uSockets → 纯 Rust 栈（R1/R7 点名项）

**现状**（实测）：`bun_uws_sys` = `libuwsockets.cpp`×2 + `csrc/bun-usockets/`（loop.c/socket.c/bsd.c/quic.c 等 29 C 文件）；`bun_uws::App` 是 HTTP/WS 服务面，`bao_cdp` 等 CDP WS 也消费。

**目标形态**：`bun_uws::App` 公共 API **不变**，底层换 mio + hyper + tungstenite（三件实测已在 lock：mio 1.2.1 / hyper 1.10.0 / tungstenite 0.30.0）。

**关键工程点**：
1. **立法修订**：CLAUDE.md「复用优先」表中「禁手写 us_socket_*、必须链接 libuwsockets.cpp」条目改为「已由纯 Rust 栈取代（用户裁决 2026-12-08）」。
2. **Stealth H2 AKAMAI 指纹载体迁移**：bun_uws 是 HTTP/2 SETTINGS 帧指纹载体之一（REQ-STL-001 面）。替换层必须保留 per-WebViewId 帧序/参数注入能力（hyper `http2_builder` settings 面），先做**指纹 parity 对拍**（Chromium wire oracle，既有配方），差异=0 才切换。
3. **分层迁移**：socket/loop 层（mio）→ HTTP 服务层（hyper）→ WS 层（tungstenite）→ bun_uws::App 门面适配 → 消费面（bun_http/bao_cdp）回归。
4. **性能门**：farm 同机 bench（吞吐/延迟/并发连接），回退 >5% 禁收口；mio readiness 模型与 uSockets 同形。

## 四、DNS / QUIC / 文本 shaping / 光栅化 / SIMD

| 项 | 方案 | 对拍判据（PoC 过门才切） |
|---|---|---|
| c-ares → hickory-resolver | bun_dns 适配层换底 | 真实域名解析语义（A/AAAA/CNAME/EDNS/超时/并发）逐例对拍 c-ares；`external-cares` feature 面（#68）随替换退役 |
| lsquic → quiche | h3 面（REQ-H3-001 线） | QUIC 握手/流语义 interop 测试 |
| harfbuzz → rustybuzz 或 swash | servo fonts 栈 | shaping 输出逐字形 cluster 对拍（真实字体 + WPT 文本布局面）；swash 过门则与 freetype 替换合并收敛 |
| freetype → swash/fontdue | servo fonts 光栅化 | 像素级对拍（hinting 差异如实登记）+ 渲染回归（WPT ref 快照） |
| simdutf → simdutf8 + encoding_rs | bun_string_encoding 面 | 逐 API 对拍（validate/convert 族），覆盖不到的由 encoding_rs 或 std::simd 补 |

## 五、boringssl → baotls（fork-rustls 自维护；R9/R10）

**已裁决**（R10）：fork-rustls 自维护（类名 `baotls`），与 baojs 平行的第二自研回合。**不是**直接换 rustls——rustls 上游 `client_hello.rs` 的扩展序列/cipher 顺序/GREASE 逻辑固定在状态机里，直换 = 指纹面整体丢失。

**两阶段**：
1. **PoC（唯一验证目标）**：fork rustls，把 ClientHello 序列化层改为 profile 驱动——cipher 列表/顺序、extension 列表/顺序、per-profile GREASE、压缩算法列表按 `SSLConfig` 形注册表注入。**过门判据 = Chromium wire oracle 对拍 JA3/JA4/extension 逐字节差异=0**（既有配方）。不过门一切免谈。
2. **过门后**：`SSLConfig` intern 注册表 → baotls 映射层 + per-WebViewId 分桶迁移；bssl-sys / csrc 镜像（实测 300 C/C++）整链退役。

**维护义务**：rustls 上游对 fingerprint-mimicry 是反对立场，0.23→0.24 演进会持续重构 client_hello 层——fork 后每轮上游吸收都要重放我们的补丁，与 vendor/servo 31 条 patch 清单同级的长期义务（用户已知悉裁决）。

## 五b、SQLite → turso 替换 + 自定义分配器特性整体删除（R11/R12）

**SQLite → turso（替换，R12）**：
- 候选实测：**turso 0.9.0-pre.9**（crates.io 索引直探，pubtime 2026-12-07 极活跃）= 原 limbo 项目（limbo 旧名 0.0.22 已停更 2025-06），Turso 主导的纯 Rust SQLite 重写。
- 落地形态：`bao_runtime` 的 `bun:sqlite` 面（rusqlite bundled → libsqlite3-sys C 链）换 turso 后端。**bun:sqlite 是 Node.js 兼容承诺面，PoC 过门判据 = SQL 语义/错误码/边缘行为对拍 sqlite oracle（真实 SQL 语料）+ bun:sqlite 既有测试面全绿**；不过门如实上报不硬切。
- 阶段：W3 PoC（turso 语义对拍）→ 过门后 W5 切换 + libsqlite3-sys 退役。

**自定义分配器特性整体删除（R12：「这个特性整体我要删除」）**：
- 实测现状：`bao-servo-allocator`（vendor/servo/components/allocator）的 feature 面 = `install-global-allocator`（implies `use-jemalloc`）/ `use-jemalloc` / `allocation-tracking`；唯一开启点 = `src/bao_bin/Cargo.toml:25`（`features = ["install-global-allocator"]`）；库链路零默认（embed-host fix，2026-10-28）。
- 删除面：① allocator crate 三 feature + tikv-jemalloc-sys/tikv-jemallocator 可选依赖 + jemalloc 内省平台模块（platform/usable_size/libc_compat/heap_reports 全部收 System 形）+ tracking.rs；② `src/bao_bin` 的 feature 开启点一行；③ CLAUDE.md vendor patch 清单对应条目改写为「特性已删除（用户裁决 2026-12-08）」。
- 终态：进程分配器 = System，零自定义分配器特性、tikv-jemalloc-sys 出 lock。
- 归属：W1 实施（直接裁决项，非 PoC 门控）。

## 六、波次与里程碑（更新：分配器删除入 W1，sqlite PoC 入 W3）

| 波 | 内容 | 验收门 |
|---|---|---|
| W1 | 立法修订（CLAUDE.md us_socket_* 条目）+ **分配器特性整体删除**（R12）+ libuv 消费面盘点 + tcc 零消费裁撤 + lolhtml 去 sys 层实施 | farm cargo check 绿；分配器三 feature 零残留；tcc/lolhtml sys 层删除；CLAUDE.md 修订落盘 |
| W2 | uWS 纯 Rust 栈 PoC（mio+hyper+tungstenite 原型 + H2 指纹 parity 对拍）+ baotls fork PoC（ClientHello profile 驱动重排） | 指纹差异=0（两项各自过门）；bench 持平 |
| W3 | c-ares→hickory PoC + simdutf→simdutf8 对拍 + **turso SQL 语义 PoC**（R12） | 对拍全绿 |
| W4 | harfbuzz/freetype → rustybuzz 或 swash PoC | shaping/像素对拍 + WPT 渲染回归 |
| W5 | 各替换项正式切换（逐项独立 commit + 全量验证门）；libz-rs 切换；zstd 消费面盘点落地 | farm 全量测试绿 |
| 并行 | baojs P1-P5 按子项目 PLAN 推进 | 见 baojs/PLAN.md 各波验收门 |

## 七、风险与不变量

1. **指纹宪法**：任何触及 TLS/H2 wire 形态的替换（uWS/baotls）必须先过 Chromium wire oracle 对拍差异=0。
2. **性能零回退**：每项替换 farm 同机 bench，>5% 回退禁收口。
3. **PoC 定论**：所有「替换」均以对拍门过门为准，不过门如实上报不硬切（turso/对称 sqlite oracle、hickory/真实 DNS、swash/像素）。
4. **Node 兼容承诺面**：bun:sqlite 换 turso 须既有测试面全绿才算过门。
5. **servo 接入面**：baojs P5 是宪法级独立裁决点，不在本方案内预先承诺。
