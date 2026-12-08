# 全量 Rust 化整体设计规划（所有库与能力）

> 来源：用户裁决 2026-12-08（「做一个整体设计规划，实现所有库和能力的纯 rust 化，mozjs 决策我做好了，其他的库继续你要维护一个计划」+「除了MOZJS,其他能RUST化库的都直接列到开发计划里,然后其他一些不能简单RUST对应的,看看有相似的库吗」）。
> **本文件是活计划（living plan）**：每库一行，状态随波次推进更新；每波收口时同步勾选与登记。
> 证据基线：`src/docs/pure-replacement-inventory.md`（master，实测语言构成/links=/lock 解析）+ `eval/mozjs-pure-rust-evaluation.md`（本分支，crates.io 索引实测）+ 本分支 S1-S4 相似库候选索引实测（swash/ab_glyph/fontdue/rustls/quiche/quinn/cranelift-codegen 直探 http=200 与 pubtime）。
> 治理锚：PRD-REQ-PURE-009（master 落档）。

## 一、总目标与不变量

**目标**：把 bao 的 native C/C++ 边界收敛到「mozjs 子项目替换 + 逐库替代/裁撤」双轨，最终产物零非必要 C/C++ 依赖（fingerprint/引擎宪法项除外）。

**用户裁决 2026-12-08（本波新增）**：**所有能 Rust 化的库直接进开发计划**（不再停留在「待裁决/待立项」）；不能简单对应的库，登记相似库候选供后续评估。

**不变量（不可违背）**：
1. **Stealth 指纹宪法**（REQ-PURE-001）：boringssl 不动（JA3/JA4 由 cipher/extension 精细排序承载）；任何牵动 H2 AKAMAI 帧指纹的迁移（uWS 项）须先出指纹 parity 对拍方案。
2. **spec/兼容真源**：每次替代以对拍（真实 DNS 解析/整形/SIMD 输出/test262）定论，禁以生态认知直接切换。
3. **复用优先铁律的修订面**：uWS 项推进前需用户显式推翻「禁替代 `us_socket_*`」立法条目——本计划把它列为立法前置任务而非直接开工项。
4. **性能零回退**：每项替代 PoC 附 farm 同机 bench，回退 >5% 不收口。

## 二、开发计划表（直接列入；状态：📋规划中 / 🔬PoC中 / 🚧实施中 / ✅完成 / 🚫不立项）

### A. 直接可 Rust 化（已进开发计划，按波次执行）

| # | 库/能力 | 现状（实测） | 目标形态 | 候选（实测索引状态） | 波次 | 状态 |
|---|---|---|---|---|---|---|
| 1 | **mozjs（JS 引擎）** | 1799 C++ 文件，11 项 BAO patch | **baojs 子项目**（`/home/putao/code/rust/baojs`，JIT-first：Cranelift tier-1 + 分代 GC + ICU4X 2.3 直连；cranelift-codegen 实测 latest 0.139.0-rc.1 / 2026-12-05 活跃） | 用户已裁决；对拍 oracle=boa 0.22 + SM153 | 子项目 P0-P5（见 baojs/PLAN.md） | 🚧 P0（规划已落档） |
| 2 | **libuv** | 323 C 文件（links=uv） | 裁撤：事件循环已由 `bao_uloop`（纯 Rust，epoll 共享 FilePoll fd）承载 | bao_uloop 0.2.4 在位 | W1 消费面盘点 → W2 逐面迁移 → W3 删 crate | 🚧 W1 盘点完成（lock 依赖图实测：消费 crate = bun_cares_sys / bun_errno / bun_spawn_sys / bun_sys / bun_uws_sys 五件 + crate 内部 uv_run/uv_timer_init/uv_async_send 调用面；bao_uloop 零 libuv 引用） |
| 3 | **c-ares** | 91 C 文件 | `hickory-resolver`（纯 Rust DNS） | NOT-IN-LOCK（待加；注意与 #68 `external-cares` feature 动静面重排） | W1 PoC 对拍（真实解析/EDNS/超时）→ W2 bun_dns 切换 | 📋→🔬 |
| 4 | **harfbuzz** | registry `harfbuzz-sys`（servo fonts 消费） | `rustybuzz`（真移植） | NOT-IN-LOCK | W1 PoC 对拍（shaping 输出逐例）→ W2 fonts 栈切换 | 📋→🔬 |
| 5 | **simdutf** | 1 C 文件 | `simdutf8`（校验）+ `encoding_rs`（转码） | simdutf8 0.1.5 已在 lock | W1 API 覆盖矩阵 → W2 切换 | 📋 |
| 6 | **lolhtml** | sys 层（上游本体 Rust） | 去 sys 层直连 `lol_html` crate | REQ-PURE-008 已覆盖 | W1 实施核验 | ✅ W1 核验完成（实测：bun_lolhtml_sys 零 C/C++ 文件、thin compat over lol_html 3.0 纯 Rust、vendor c-api stub 已删——目标态已达成，wrapper crate 删除属零收益改名留 W5 可选） |
| 7 | **uWS/uSockets** | 29 C 文件 + `libuwsockets.cpp` | mio + hyper + tungstenite 重组 `bun_uws::App` 面 | mio 1.2.1 / hyper 1.10 / tungstenite 0.30 均已在 lock | W1 立法裁决请求 → W2 指纹 parity 方案 → W3 PoC 重组 → W4 消费面切换 | 📋 W1 立法修订完成（CLAUDE.md「复用优先/禁替代 us_socket_*」条目已标注被 2026-12-08 裁决取代路径，W2 指纹 parity 过门前 incumbent 保留生效；PoC 未启动） |

### B. 不能简单 Rust 对应 → 相似库候选（实测索引直探）

| # | 库 | 现状 | 相似库候选（crates.io 实测） | 评估方向 |
|---|---|---|---|---|
| 8 | **freetype 底层光栅化** | registry freetype-sys 0.23（wrapper 已是 Rust） | **swash 0.2.10**（2026-07-17 活跃；fontdue 0.9.5 2026-10-19；ab_glyph 0.2.32 2025-09） | swash：纯 Rust 字体整形+光栅化（servo fonts 栈的 harfbuzz+freetype 双替潜在合一）；fontdue：纯 Rust 光栅化。**PoC 判据 = 与 freetype 输出逐像素对拍 + 性能 bench**。若 swash PoC 过，#4 harfbuzz 与本项可能一并收敛 |
| 9 | **tcc（C JIT 编译器）** | 绑外部 libtcc（实测消费面：`bun_tcc_sys` 无上游 workspace 消费者——根 Cargo.toml 无依赖声明命中） | 无 C 源兼容的纯 Rust C 编译器；**cranelift-codegen 0.139.0-rc.1**（2026-12-05 活跃）是其代码生成域的相似物（baojs JIT 后端已选用） | ✅ W1 裁撤完成（实测根图零消费者：src/tcc_sys 3 文件已删、根 manifest 悬空 workspace-dep 行已移除、farm 再生 lock 无 bun_tcc_sys 条目） |
| 10 | **lsquic（QUIC）** | 92 C 文件（links=lsquic） | **quiche 0.30.1**（2026-11-10 活跃，Cloudflare，本体 Rust）/ quinn 0.11.12（2026-09-14） | 回指 REQ-PURE-007（保留已推翻）；h3 面走 REQ-H3-001 跟踪。quiche 作为未来 h3 立项时的首选候选在此登记 |
| 11 | **boringssl** | csrc 镜像 | **rustls 0.23.48**（2026-12-03 活跃；已在 lock 0.23.46） | 🚫 不立项（REQ-PURE-001 指纹宪法：JA3/JA4 由 cipher/extension 精细排序承载，rustls 形态不同）；rustls 仅作相似库登记 |
| 12 | **servo / stylo / webrender** | 实测纯 Rust（C/C++=0） | 无需动作 | — | ✅ 天然达标 |

## 三、执行顺序与里程碑

**M1（近期，立法+盘点+PoC 波）**：#2 libuv 消费面盘点（W1）；#3 c-ares PoC 立项；#4 harfbuzz PoC 立项；#9 tcc 消费面核验（若零消费则裁撤）；#7 uWS 立法裁决请求（唯一须用户显式拍板项）。
**M2（中期替代波）**：#3/#4/#5 PoC → 实施切换；#2 libuv 裁撤落地；#6 lolhtml 实施核验；#8 swash PoC（可能收敛 harfbuzz+freetype 双面）。
**M3（远期宪法级）**：#7 uWS 重组（指纹 parity 达标后）；#1 baojs 到 P5 servo 接入评估（宪法级独立裁决）。

## 四、维护协议

- 每波收口：更新 §二 状态列 + 附实测证据（bench/对拍输出引用）。
- 状态变更 `📋→🔬→🚧→✅` 须带 farm 实测；`🚫` 项附 REQ 回指。
- 本计划与 baojs/PLAN.md §五 互为锚：baojs 进度在 #1 行登记链接，不复制内容。
- 新发现候选库 → 先加行后评估，禁口头评估不入表。
