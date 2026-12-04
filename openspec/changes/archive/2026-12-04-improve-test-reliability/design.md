# Design

## Context

测试可靠性机制现状(全部实测取证):

1. **flake 应对是逐案手动补丁**:`.config/nextest.toml` 现存 7 条 `threads-required = "num-test-threads"` override(bun_http hog / bao-browser h2 wire e2e / page_net destination_matrix / fs.watchFile stat-poll 等),每条附带完整归因注释,但判别方法(隔离绿 vs 舰队红、deadline 余量、负控排除 socket/conntrack)只活在各注释与 memory 归档里,无统一协议文档
2. **运行纪律无机器强制**:plain `cargo test` 必须 `--test-threads=1`、WPT 必须 test-ci profile 二进制(B1 六格实证 dev 档假 TIMEOUT/假 CRASH)、批量跑前防陈旧二进制——全部是 CLAUDE.md 文字纪律 + memory 经验,没有拦截机制
3. **Windows 准入律纯手动**:e239 准入律(2026-10-14 立)要求 cfg(windows) 面改动必过 farm 交叉编译,但"哪些 diff 触发准入"靠人审查
4. **golden 假绿已两次实际发生**:golden-double-coincidence-fakegreen(memory)与 fixture 反向毒化(memory)各有实证,根治靠纪律记忆而非检查

约束:构建/测试一律走 farm(memory: bao-build-test-farm-only);主会话不编码(硬门①);本变更全部产物是薄脚本+文档+Makefile 目标,零 cargo 语义变更。

## Goals / Non-Goals

**Goals:**
- 把已实证的判别律固化为一个 triage 协议文档(单一 SSOT,引用而非复制各 memory 归档)
- 把三类误用(plain cargo test 多线程 / WPT 非 test-ci 二进制 / 陈旧二进制)变成 fail-closed 薄门
- quarantine override 获得结构化生命周期(建时必带证据、定期复审可解除)
- Windows 准入触发面自动化(diff 扫描产出清单)

**Non-Goals:**
- 不改任何测试用例/断言/suite 结构(已验证可靠,见 CLAUDE.md 测试运行纪律)
- 不做 CI 矩阵扩展、不追覆盖率指标
- 不自动跑 Windows 交叉编译(检查只产出清单,执行仍在 farm 按既有律)
- 不替代 memory 体系——协议文档引用 memory 归档,不重复其内容

## Decisions

### D1: 薄 Python 脚本 + Makefile 门,而非 cargo 插件/测试 harness 内拦截

**选择**:`scripts/test-rel/` 下纯 Python 脚本(python3 -I,零第三方依赖),Makefile 加 `test-rel-gate` 等目标。

**备选**:(a) cargo 自定义 runner / build.rs 拦截——侵入构建图,违背"零 cargo 语义变更"约束;(b) 只写文档不改机器——现状即此,已证明会漏。

**理由**:拦截点在"人发出命令"与"测试执行"之间,shell/Makefile 层最自然;纯 Python 零编译,与 bindings-contract-check.py 同形(项目先例)。

### D2: 二进制新鲜度 = mtime 对比,fail-closed

**选择**:门脚本对目标 crate 的测试二进制(build timestamp)与该 crate 源树最新 mtime 比较,旧即非零退出并列出陈旧面。

**备选**:cargo 元数据 fingerprint 哈希对比——精确但要解析 fingerprint 格式(不稳定内部格式);git dirty-state 门——rsync farm 场景下 mtime 保留、git 状态不可靠。

**理由**:mtime 是 farm rsync 增量保留语义下的可靠信号(memory: farm-ops-quirks rsync mtime 保留);陈旧类事故(memory test-binary-staleness-class)根因正是"改了源码没重编译",mtime 门直击该面。误报面(触碰 mtime 但内容没变)代价仅一次重构建,可接受。

### D3: triage 协议为项目内文档,三态判别带证据模板

**选择**:`scripts/test-rel/TRIAGE.md`(或 .claude/skills/tester 内引用文档)承载三态判别流程 + 证据记录模板;`nextest.toml` 注释约定增补审计元数据字段(诊断日期/证据锚/任务号)。

**备选**:把协议写进 memory——memory 是会话经验,不是团队 SSOT;写成 shell 工具——判别本身是人+跑测试的循环,文档+模板合适。

**理由**:7 条现存 override 的归因注释已是事实上的协议雏形,提炼为单一文档 + 模板 = 零新机制,纯收敛。

### D4: Windows 准入扫描 = 文本层 diff 扫描,清单输出

**选择**:脚本对 diff(默认 working tree,可传 commit range)grep `#[cfg(windows)]` / `#[cfg(target_os` / `cfg!(windows)` 新增行,命中即输出 e239 准入清单(farm 命令 + env 注入提醒)。

**备选**:tree-sitter 结构化扫描——对"新增行"这一面,行级 diff 语义已足够准;LSP 面——交叉编译准入在波末收口,LSP daemon 依赖不符合波末单路收尾约束。

**理由**:准入触发面定义就是"新增 Windows 条件编译行"(e239 律原文),文本层精确对应;脚本纯只读。

**注**:此为 diff 增量行扫描(结构性专用面),非源码理解检索——不与 REQ-GSC-75 的"禁 grep 源码理解"冲突,如同 bindings-contract-check.py 先例。

### D5: golden 诚实门并入 triage 协议文档,不加新机器门

**选择**:协议文档中固化"golden 测试红 → 先走 REGEN 诚实重 pin 判别,禁止改期望值凑绿;占位/echo 输出通过 = 假绿缺陷"两条款。

**备选**:机器检测占位输出——需要逐 golden 定义"真实输出形状",引入新格式(违反禁发明格式);目前 golden 假绿两次事故均为人审可查形态。

**理由**:golden 假绿的根治动作是流程纪律(谁改、怎么改),文档条款+波末清单项已够;机器化留待第三次事故再议(无先验格式可依)。

## Risks / Trade-offs

- **[mtime 门误报]** rsync 时间戳漂移/分支切换致假陈旧 → 代价仅一次重构建;门输出明确指引,不静默
- **[门脚本本身被绕过]** 直接敲 cargo 不走 Makefile → 门是引导不是监狱;波末验收清单引用 Makefile 目标,daily-ops 收口消费,绕过面收窄到个人临时调试(可接受,临时调试本就豁免)
- **[quarantine 复审成本]** 7 条现存 override 迁移注释格式 → 一次性机械整理,零语义变更
- **[Windows 清单漏检]** 宏内嵌 cfg(`cfg!(windows)` 在宏展开里)文本层可见性有限 → 扫描覆盖三种惯用写法;漏检兜底=e239 律仍靠人审,本检查是增强非替代

## Migration Plan

1. 落脚本与 Makefile 目标(纯新增,零风险)
2. 迁移 7 条现存 override 注释为带审计元数据格式(注释级变更)
3. triage 协议文档落位 + CLAUDE.md 测试运行纪律节追加指针(单一指向,不复制)
4. 波末验收清单(项目 skill/流程内)追加:windows-admission-check + freshness-gate 消费项
5. 回滚 = 删新增文件,零残留

## Open Questions

(无——全部决策可在现有证据内闭合)
