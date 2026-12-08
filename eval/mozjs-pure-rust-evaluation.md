# 全量 Rust 化评估（含 mozjs 纯 Rust 化）——pure-rust-eval 分支

> 来源：用户裁决 2026-12-08（「开个新分支，再在新分支上实验全量 RUST 化评估，包括 mozjs 也纯 RUST 化」）。
> 分支：`pure-rust-eval`（基于 `ede4e8259`）。本文件是评估结论；未含任何 PoC 代码。
> 证据面：crates.io sparse-index 直探（http 状态/latest 版本/rust_version/pubtime）、boa_engine 0.22.0 完整索引条目（deps/features 逐字段解析）、本仓 Cargo.lock 解析状态、本仓语言构成实测（见 `src/docs/pure-replacement-inventory.md`，master 已落档）。

## 一、纯 Rust JS 引擎候选实测（crates.io index 直探）

| 候选 | http | latest | rust_version | 最后发布 | 本仓 lock | 判定 |
|---|---|---|---|---|---|---|
| **boa_engine / boa_gc** | 200 | **0.22.0** | 1.91.0 | 2026-08-28 | NOT-IN-LOCK | 唯一活跃候选（Boa Society 维护，TC39 test262 参与者） |
| boa_interop | 200 | 0.20.0 | 1.82.0 | 2024-12-05（滞后两代） | NOT-IN-LOCK | 滞后两代，不可依赖 |
| rustpython | 200 | 0.6.0 | 1.95.0 | 2026-10-02 | — | **Python 解释器，JS 面零相关，排除** |
| starlight | 200 | 0.5.0 | 1.88 | 2026-08-26 | — | V8 API 形态实验（wasmtime 后端），低活跃，排除 |

## 二、boa_engine 0.22.0 vs SpiderMonkey 153 能力对勘

### 2.1 Intl/ICU4X（本轮实测的新关键事实）

boa_engine 0.22.0 索引条目（实测解析）Intl 面依赖：`icu_calendar / icu_casemap / icu_collator / icu_datetime / icu_decimal / icu_list / icu_locale / icu_normalizer / icu_plurals / icu_provider / icu_segmenter / icu_time`（均 `~2.3.0`，`intl` feature 门控）+ `boa_icu_provider`（`intl_bundled` 打包数据）。

**与我们刚完成的 ICU4X 2.3 lift（issue #71）同线** —— 若做 boa PoC，Intl 依赖图与当前主树无 ICU4X 版本冲突。这是本次实测最有价值的发现：Intl 面不再是「boa 薄弱不可用」的一边倒，而是「覆盖广度待对拍、但底层 ICU4X 栈同代」。剩余差距在 API 覆盖（SM153 经 diplomat C ABI 全量暴露 vs boa 按需绑定）——须 PoC 实测，不可凭生态认知定论。

### 2.2 数量级差距面（定性，PoC 待定量化）

1. **JIT**：boa 无生产级 JIT（试验性 IR）；SM153 的 Warp/Baseline/Ion 全丢失。compute-bound 负载预期 10-50× 差距（待 bench 实测）。
2. **spec 完整度**：boa 对 ES2024+ 覆盖显著低于 SM153（test262 通过率为权威口径，PoC 实测）。
3. **servo 绑定层**：`vendor/servo` `script/bindings` 整层 codegen 深度绑定 JSAPI 形态 + mozjs 11 项 BAO patch（XDR stencil 缓存/JSEngineSetup 幂等 init/JS_IsProxy 探针/BaoCollectRuntimeStats/GC chunk 池…）。换引擎 = **servo script 栈整体重写**（重建浏览器脚本层），非「换依赖」。
4. **WPT 面**：本仓大量 WPT 翻绿依赖 SM 特定行为，boa 无对应 WPT 跑分基础设施。

## 三、结论

**mozjs 纯 Rust 化 = 当前无可行对等物**：
- 唯一活跃候选 boa 0.22 的 Intl 底层（ICU4X 2.3）已与主树同线（本轮实测），但 JIT/spec 覆盖/servo 绑定生态三面差距为数量级。
- 接入 servo = 重建浏览器脚本栈级手术，且需推翻「JSC→SM 桥是立项根基」的既有架构假设——宪法级决策，须用户显式裁决，不自行推进。
- rustpython（非 JS）与 starlight（低活跃 V8 形态）均不合格。

**评估后的合法实验形态**（未立项，点名即做）：
- **boa PoC = 独立 crate 对拍，不接 servo**：`eval/` 目录建 test262 子集 + Intl 子集对拍 + 微基准，与 SM153 同机（farm）跑，产出覆盖率/性能差距实测数据。
- 接入 servo 是评估结论出来后的独立手术立项。

## 四、与其余 pure 替代面的关系

本评估只覆盖 mozjs 替代；其余库（uWS/c-ares/libuv/harfbuzz/simdutf 等）的盘点与档位见 master 的 `src/docs/pure-replacement-inventory.md`（PRD-REQ-PURE-009），结论不受本分支影响。
