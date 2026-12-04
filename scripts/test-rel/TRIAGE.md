# Test Flake Triage Protocol(SSOT)

> 本文档是 bao 测试舰队 flake 判别 / quarantine 生命周期 / golden 诚实的唯一 SSOT。
> CLAUDE.md「测试运行纪律」节持有指向指针,内容不复制。
> 建立依据:OpenSpec change `improve-test-reliability`(proposal/specs/design/tasks 四件套,2026-12-04 用户批准)。

## 1. 三态判别协议

任何新失败测试,在**任何代码改动或隔离动作之前**,必须先归类到恰一态:

| 态 | 判别条件 | 处置 |
|----|---------|------|
| (a) 调度饥饿 flake | 隔离跑(独占调度、默认线程数)绿;舰队批量跑红 | 加 `threads-required = "num-test-threads"` 隔离(或等价资源保留);**禁改测试逻辑** |
| (b) 真回归 | 隔离跑红 | 走 BUG SOP 根因修复;**禁隔离**(隔离真回归=掩盖缺陷) |
| (c) 环境时序 flake | 双红但通过率随重复跑分布漂移 | 定位环境因素(时钟/负载/端口/显示);无产品代码修法时文档化登记 |

判别证据硬要求:
- 分布漂移结论必须**每臂 ≥3 跑**的通过/失败计数,单样本 A/B 是噪声(memory:`flaky-distribution-ab-requires-multi-sample`)
- 调度饥饿结论须引用:隔离绿 run + 舰队红 run 的命令与输出锚
- 未分类失败**禁止**触发 quarantine override

判别先例(权威形态,新案对齐):`.config/nextest.toml` 各 override 注释块——含负控排除法(bun_http 案:实测 TIME_WAIT/conntrack 排除 socket 耗尽)、deadline 余量法(隔离 ~90× headroom vs 舰队零送达)。

## 2. 证据记录模板

每个 quarantine entry 的注释块必须含三行元数据(写入 `.config/nextest.toml`):

```
# diagnosed: <YYYY-MM-DD>
# evidence: <判别证据一句话(隔离绿/舰队红/每臂计数,引用负控排除)>
# task: <波次/任务标识;无法考证的历史条目填 legacy>
```

复审解除判据:被隔离测试在**保留线程配置下的全舰队 run** 通过 → 该 entry 标记为移除候选,复审后删除 override。

## 3. Golden 诚实条款

1. **golden 期望值只能经 REGEN 诚实重 pin 流程更新**(真实引擎输出产出,记录哪些 golden 文件被重 pin 及原因);**禁止**为凑绿手改期望值。
2. **占位/echo 输出下的 golden 通过 = 假绿缺陷**,按真缺陷根治处理,不按 flake 处理(memory:`golden-double-coincidence-fakegreen` 占位 echo 判别法)。
3. golden fixture 本身是资产:毒 fixture(SEGV 级联/自嵌套)按反向毒化类根治(memory:`golden-fixture-backpoison-class`),禁在 fixture 里加豁免。
4. flake 三态判别**永不**以"改 golden 期望值"为出口。

## 4. Memory 归档引用锚

判别方法论的完整事故档案(本文档引用不复制):

- `golden-double-coincidence-fakegreen` — golden 双巧合假绿 + REGEN 诚实重 pin + 禁改
- `test-binary-staleness-class` — 陈旧二进制假绿类
- `nextest-runbook-pitfalls` — fail-fast 砍面 / EXIT_CODE / run_isolated 假绿
- `golden-fixture-backpoison-class` — fixture 反向毒化
- `flaky-distribution-ab-requires-multi-sample` — 分布漂移 A/B 每臂 ≥3 跑
- `nextest-isolation-flake-class` — 隔离与布局翻转类
- `bao-build-test-farm-only` — 编译/测试一律 farm

## 5. 波末消费清单

波末验收(主会话单路收尾)必须执行以下两项机器门,与既有 commit_gate/BCE 项同列:

| 门 | 命令 | 期望 |
|----|------|------|
| Windows 准入检查 | `make test-rel-windows`(或 `make test-rel-windows RANGE=<commit-range>`) | 命中新面 → 过 e239 准入清单后再合入;零命中 → "no new windows-facing surfaces" |
| 二进制新鲜度 | `make test-rel-freshness FRESHNESS_ARGS="--binary <test-bin> <src-dirs...>"` | 陈旧 → 先重建再跑;新鲜 → 通过 |

运行模式门(cargo-test / WPT 二进制形态)在派发与收尾命令构造时使用:`make test-rel-cargo-gate CARGO_TEST_ARGS="..."`、`make test-rel-wpt-gate WPT_BINARY=<path>`。
