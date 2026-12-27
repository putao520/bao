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
| 1 | **mozjs（JS 引擎）** | 1799 C++ 文件，11 项 BAO patch | **baojs 子项目**（`/home/putao/code/rust/baojs`，JIT-first：Cranelift tier-1 + 分代 GC + ICU4X 2.4.x；独立 OpenSpec `baojs-full-development-plan`） | 用户已裁决；对拍 oracle=boa 0.22 + SM153 | 子项目 P0-P5（见 baojs/PLAN.md §十七） | 🚧 V 波 8.1–8.3 已收口（farm V16 全绿 2026-12-16：BUILD/TREE/BOA_HITS/TESTS/T262/BENCH/SOAK 全 RC=0；interpreter lib 420/0，bytecode 11/11，harness 5/5，iteration 87/87，Intl 56/56，Modules 21/21；test262 固定清单 positive 1110/0 + engine-surface 91，parse-negative 4250/0；soak 8 轮 final_active=first_round_active=208；V14 40 失败经 BCE 至 V16 residual=0）。**未收口**：3.2c、4.1b、6.2；boa/SM153 性能门仍待完成，不宣告完整 PLAN 收口（2026-12-17：5.4 按 V16 Intl 56/56、Modules 21/21 收口；6.1 按 V20 JIT differential 7/7 + V17 V 单路零回归收口；8.4 按 `docs/bench-phase-attribution-2026-12-17.md` 三相位归因收口——compile 仅占 0.31%–3.17%，回退在执行期；7.1/7.1b 按 farm V v6 收口——91 条 engine-surface 全清，test262 positive 1201/0/0、parse-negative 4250/0、全门 RC=0；3.2c(b) Intl unit style 已实现并收口——CLDR 49 units 全表摄取 + `intl/units.rs` + 11 条测试 + scientific significand 真缺陷根治（`0.001`→`1e-3 meters`）；6.2 oracle/合同/测量已交付——两进程外 oracle（boa-0.22.0 / sm153-baseline-153.3.0，`BOA_HITS=0`）+ `docs/oracle-execution-contract.md` + `--bench-oracle`（27 测试）+ `docs/bench-report-2026-12-17.md`；farm V 终局 `outbox/v-final4-6-2.log` 全门 RC=0（lib 436/0、test262 positive 1201/0/0、soak 209→209），**门判 FAIL 为真实测量（比 boa 慢 1.7–24×、比 SM153 慢 5.8–24×），不 re-baseline**；3.2c 已于 2026-12-18 收口——(a) timeZone/timeZoneName（jiff =0.2.46 + ICU4X `unstable_jiff_0_2`）与 (c) Collator usage:"search"（官方 ICU4X datagen blob，`tools/icu-collator-datagen` + `collator_search.blob`）实现并经 farm 单路验收全绿（`v-tz-collator3.log`：BUILD/TREE/BOA_HITS/TESTS/T262/BENCH/ORACLE/SOAK 全 RC=0，interpreter lib 451/0、intl_semantics 57/0、test262 positive 1201/0/0、soak 209→209）；残留一项待用户裁决：`timeZoneName` + 仅 calendar-period 日期字段 → `Unsupported(TimeZone)`（ICU4X 2.4 无 calendar-period+zone fieldset，TODO(#8531)）；同波登记引擎缺口 `Array.prototype.sort` 未实现（test262 `Collator/usage-de.js` 等直接传 `collator.compare` 的用例仍受此与 compare 绑定 getter 缺失限制）；剩余 4.1b（用户裁决延后）与 6.2 性能门（测量已交付、门判 FAIL））；**2026-12-26 JIT stage C**：farm `--jit-threshold 0` 下 6.2 性能门 11/16 行 `gate_pass:true`（boa 侧 arith-loop 25.60×、bitwise-loop 14.67×、compare-branch 10.44× 通过，sm153 侧 8 行全部通过；fib-recursion 3.81×、function-calls 4.02×、string-concat 4.28×、array-index 1.93×、object-property 1.48× 未达 10×），报告 `baojs/docs/bench-parity-jit-stage-c-2026-12-25.md`；剩余 5 条线的成因是 helper 层缺口（非 Number 全局绑定绕过 IC、IC 命中前的哈希查找等），由 baojs change `jit-gate-helper-fast-paths` 承接，实现与 farm 验证进行中 |
| 2 | **libuv** | 323 C 文件（links=uv） | 裁撤：事件循环已由 `bao_uloop`（纯 Rust，epoll 共享 FilePoll fd）承载 | bao_uloop 0.2.4 在位 | W1 消费面盘点 → W2 逐面迁移 → W3 删 crate | 🚧 W1 盘点完成（lock 依赖图实测：消费 crate = bun_cares_sys / bun_errno / bun_spawn_sys / bun_sys / bun_uws_sys 五件 + crate 内部 uv_run/uv_timer_init/uv_async_send 调用面；bao_uloop 零 libuv 引用）。**2026-12-27 5.3 调研 + Step1 落地**：`eval/libuv-decommission-survey.md`（R3，256 行）实测——Linux 默认构建面唯一非条件 libuv 依赖 = `bun_errno`（7 个 POSIX 合成常量），`bun_uws_sys/eventing/libuv.c` 是唯一真正的 libuv C 运行时消费者且仅 Windows 后端，`bao_uloop` 当前不提供 Windows 事件后端；Step1（commit `f7c68988a`）把 7 常量内迁、`bun_libuv_sys` 降为 windows 门控——farm `cargo check -p bun_errno` RC=0、`cargo test -p bun_errno` 5/0、`cargo tree -e features -p bao_bin` 中 `bun_libuv_sys` 行 **0**（已退出 Linux 默认图）。残留 Step2（POSIX 纯洁性门）/Step3（Windows 事件后端替代）/Step4（删 crate）。 |
| 3 | **c-ares** | 91 C 文件 | `hickory-resolver`（纯 Rust DNS） | NOT-IN-LOCK（待加；注意与 #68 `external-cares` feature 动静面重排） | W3 PoC 对拍（真实解析/EDNS/超时）→ W5 bun_dns 切换 | ❌ **V 实测过语义门、不过性能门（2026-12-09）→ 不切换，c-ares 保留**：farm `cargo test` 25 passed/0 failed；`--mode=collect` 39 行×2 引擎×2 EDNS 档 `all_matched:true`；`--mode=matrix`（concurrency 1/2/4/8 × timeout 500/2500 × 2 EDNS）全 `all_matched:true`（逐任务 resolver 隔离后语义完全对齐）；`--mode=bench` 5 轮×38 workload `regression_over_5pct:true`（edns-off qps 724 vs 900=0.805、p95 1.16×；edns-on 462 vs 694=0.665、p95 1.38×）→ 按 PoC-or-no-switch 保 incumbent。已知边界：hickory 共享 resolver 并发多跳 CNAME 时 `query_depth` 误判（生产需 per-lookup resolver）。3.1 不勾选，retirement 归 W5 |
| 4 | **harfbuzz** | registry `harfbuzz-sys`（servo fonts 消费） | `rustybuzz`（真移植） | NOT-IN-LOCK | W1 PoC 对拍（shaping 输出逐例）→ W2 fonts 栈切换 | 🔬 **2026-12-26 PoC farm 实跑（4.1）**：`eval/poc/font-stack/shaping-poc` build RC=0、`cargo test` 17 passed/0 failed、`--run` farm 真字体（DejaVuSans/FreeSerif/DroidSansFallbackFull）46 comparisons × 0 errors：**rustybuzz 23/23 全过**（glyph 数/id/UTF-8 byte cluster/positions 全等）；swash 17/23（6 fail：latin_marks/cluster、latin_ignorables/ZWJ、latin_controls、hebrew_marks、arabic_marks、devanagari cluster 差）→ **选型 rustybuzz**；WPT text-layout 面被 4.2 FAIL 门控（4.3 切换试验随附）。4.1 未勾选（WPT 面未跑） |
| 5 | **simdutf** | 1 C 文件（实为纯 Rust 镜像） | `simdutf8`（校验）+ `encoding_rs`（转码）+ `std::simd`（覆盖不到的 API） | simdutf8 0.1.5 已在 lock | W3 覆盖矩阵 → W5 切换 | ✅ **PoC 双门闭合（2026-12-09，3.2 勾选）**：语义门 farm `cargo +nightly-2026-07-20 test` 26 passed/0 failed/0 ignored（56 对比对四通道矩阵、provenance 对拍、BE-divergence 负例、invalid-input 拒假绿）；性能门 farm bench 15/15 PASS `throughput gate: PASS`——`std::simd` 版 `validate_utf16le` 1.048（贴门 4.8%，NOISY 如实标注）、`utf8_length_from_utf16le` 0.493；标量版 bench9/10 两行稳定 FAIL（1.060/1.185、1.059/1.148）已翻绿。生产切换（simdutf 退役）归 W5 逐项 cutover |
| 6 | **lolhtml** | `bun_lolhtml_sys` 是纯 Rust `lol_html` 的兼容层，两个消费文件在用（`HTMLScanner.rs`、`linker_context/generateCompileResultForHtmlChunk.rs`） | 直连 `lol_html` 并退役兼容包（用户裁决 R7 + OpenSpec 1.6） | `REQ-PURE-008` 契约已订正（2026-12-08）：AC1=两消费面直连、核实闭包后删 wrapper，html5ever 不再点名 | W1 | ✅ **6.1 闭合（2026-12-09 V 实测）**：farm `cargo check -p bun_bundler -p bao_bin` exit 0（1m19s）；farm `cargo test -p bun_bundler` 10 passed/0 failed；lock 无 `bun_lolhtml_sys`、`lol_html 3.0.0` 在锁。提交 `a6a668c3e` 落盘迁移（两消费文件直连 + wrapper 240 行删除 + manifest/lock 清理 + 行为测试）。 |
| 7 | **uWS/uSockets** | `bun_uws` 经 `NewApp` 等符号使用现有 uWS 实现 | mio + hyper + tungstenite 重组 | `REQ-PURE-011`；OpenSpec 2.1–2.3 | W1 修订、W2 PoC、W5 切换门 | 2.1 **PoC 实现已过 farm 门（2026-12-26）**：`src/uws_pure`（bun_uws_pure，tokio+hyper-util auto+tungstenite）落地，`cargo check -p bun_uws_pure` RC=0，`cargo test -p bun_uws_pure` 5 passed + 1 doctest；per-WebViewId H2 SETTINGS 注入经 hyper http2 builder 接线（hyper 1.10 无 header_table_size/enable_push setter 如实登记）。2.2 指纹 parity 门 **已过（2026-12-27，commit `a82987dfd`）**：`h2_settings.rs` 4 测试（chrome/firefox profile 逐字段 == bao_stealth Http2Fingerprint 合同、RFC7540 id 0x01..0x06 严格序、36 字节 wire payload golden），farm `cargo test -p bun_uws_pure` 9 passed/0 failed；2.3 性能门 bench 载体（`eval/poc/uws-perf`，incumbent bun_uws vs bun_uws_pure 同机 qps/p95，>5% 回退阻断）在途；cutover 仍待 2.3。 |

### B. 不能简单 Rust 对应 → 相似库候选（实测索引直探）

| # | 库 | 现状 | 相似库候选（crates.io 实测） | 评估方向 |
|---|---|---|---|---|
| 8 | **freetype 底层光栅化** | registry freetype-sys 0.23（wrapper 已是 Rust） | **swash 0.2.10**（2026-07-17 活跃；fontdue 0.9.5 2026-10-19；ab_glyph 0.2.32 2025-09） | swash：纯 Rust 字体整形+光栅化（servo fonts 栈的 harfbuzz+freetype 双替潜在合一）；fontdue：纯 Rust 光栅化。**PoC 判据 = 与 freetype 输出逐像素对拍 + 性能 bench**。若 swash PoC 过，#4 harfbuzz 与本项可能一并收敛。**W4.2 V 实测（2026-12-09）→ 像素门 FAIL，FreeType 保留**：raster-poc 单测 15/15 绿；farm 全语料真跑（真实 FreeSerif，`render_errors=0`、96 case-sizes、288 对）`same_form_pairs_failed=120`——FT(no-hinting)×fontdue 96/96 全 `pixel_diff`（placement/shape 全等，max_channel_delta 2~3）、FT(no-hinting)×swash(no-hinting) 72 identical / 24 `pixel_diff`（delta 1，1~3 像素）→ 逐字节硬门不过；bench 侧 swash 0.961 / fontdue 0.245（within_5pct）不改变语义门结论。**2026-12-27 用户追加 4.4（skrifa+swash fork 路线）**：4.4a 载体落地（`76e2565f6`，farm 17/0）；4.4b 首轮基线 `same_form_pairs_failed=216`（skrifa-swash 0/96，整幅纵向错位）→ E11 定位根因 = zeno `Mask::render()` 未先 `inspect` 时 `placement.top` 报 bottom edge，修复后 **216→144**，skrifa-swash 与 swash 同门同数（no-hint 72/96、hint 80/96，残余 delta=1、1~4 像素）；剩余 144 = swash 24 + skrifa-swash 24 + fontdue 96，光栅覆盖算法级收敛测绘中（`eval/raster-coverage-delta-survey.md`）。FreeType 仍保留直至 4.4b 过门。 |
| 9 | **tcc（C JIT 编译器）** | 绑外部 libtcc（实测消费面：`bun_tcc_sys` 无上游 workspace 消费者——根 Cargo.toml 无依赖声明命中） | 无 C 源兼容的纯 Rust C 编译器；**cranelift-codegen 0.139.0-rc.1**（2026-12-05 活跃）是其代码生成域的相似物（baojs JIT 后端已选用） | ✅ W1 裁撤完成（实测根图零消费者：src/tcc_sys 3 文件已删、根 manifest 悬空 workspace-dep 行已移除、farm 再生 lock 无 bun_tcc_sys 条目） |
| 10 | **lsquic（QUIC）** | 92 C 文件（links=lsquic） | **quiche 0.30.1**（2026-11-10 活跃，Cloudflare，本体 Rust）/ quinn 0.11.12（2026-09-14） | 回指 REQ-PURE-007（保留已推翻）；h3 面走 REQ-H3-001 跟踪。quiche 作为未来 h3 立项时的首选候选在此登记 |
| 11 | **boringssl** | BAO 现有 TLS 实现 | **baotls**：用户已选 fork-rustls 维护路线，基线见 `baotls` 提交 `03c4736` | OpenSpec 2.4 仅建立基线；2.5–2.7 涉及浏览器指纹仿冒及依其放行的切换，执行暂停。fork 目录有未提交改动，未纳入交付；BoringSSL 不切换。**2026-12-26 用户授权**（原话见 #7 行）解除 2.5 PoC 的执行暂停：已派发 rustls fork 的 ClientHello profile 驱动实现（`/home/putao/code/rust/baotls`）；**2026-12-27 2.5/2.6 双门闭合**：baotls fork（`/home/putao/code/rust/baotls`，commits `ea53cdc`/`2bb4db1`/`0d88851`）—— `ClientHelloProfile` 10 维 profile 驱动 ClientHello 发射（groups/sigalgs/alpn/cert-compression/record_size_limit/padding/QUIC/SCT/ETM/ECH-GREASE + 新 `ExtensionType::EncryptThenMac`/`RecordSizeLimit`），零 profile 零漂移；farm `cargo test` **14 passed / 0 failed**（4 lib + 5 capture + 2 HRR 重试形态 + 3 zero-drift）；`emit_clienthello` 与 `profiles/chrome-latest.json` 逐字段 diff 全 True（cipher/compression/18 类型扩展序/groups/sigalgs，JA3 `771,4865-…-103,0-5-10-…-57,29-23-24,1027-…-513`）。2.7 切换（SSLConfig 注册表→baotls 映射、bssl-sys/csrc 退役、servo rustls provider 切换）测绘中（`eval/baotls-cutover-survey.md`），过门前 BoringSSL 不切换。 |

### C. SQLite → turso（W3 3.3/3.4，PoC 载体已落盘）

`eval/poc/sql-turso/`（独立工程，含空 `[workspace]`）：120 条 SQL 语义语料 + `judge.rs` 共享判定面（逐语句 `StatementRecord`、SQLite 主结果码比较、工具失败/未知/语义不符三态分离、唯一标签化值投影 `CellValue::to_tagged_json`、截断三态、退出码 0–4）+ `oracle.rs` 真 SQLite（rusqlite in-memory）+ `runner.rs` turso 侧执行器 + `main.rs` `--list/--sqlite/--compare` 与语句数组承载。

**3.3 已 V 闭合（2026-12-09）**：farm `cargo +nightly-2026-07-20 test` → 43 lib + 1 main 全绿；`--compare` → `120 cases · match=120 mismatch=0 pending=0 tool_failure=0 sqlite_self_mismatch=0 exit=0`。归因修复三项：`sqlite_primary_code` 增 `SqlInputError { error, .. }`（rusqlite 0.43 prepare 期包装）、ddl-08 语料自包含化、7 个 oracle 槽按真库实测定值。

**3.4（`bun:sqlite` 既有测试面在 turso 后端全绿）**：**✅ 已闭合（2026-12-27，commit 3d43a9373）**：`bun_sqlite.rs` 直驱 `turso_sdk_kit::rsapi` 同步驱动（async_io=false + open() io_completion.wait）；Cargo.toml 增 `turso_sdk_kit 0.9.0-pre.9` + `branches 0.4.6`(std feature)；套件测试重写 turso self-read + SQLite header 校验；farm `cargo test -p bun_runtime --lib sqlite` 8 passed/0 failed，`--test suite sqlite` 8 passed/0 failed。libsqlite3-sys 仍留锁（rusqlite 0.43 保留供交叉读回）。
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
