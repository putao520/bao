# Proposal

## Why

测试舰队的可靠性机制目前全部是**事后反应式**的:flaky 测试在认证批次中变红后才逐个诊断、手动追加 nextest override(现存 7 条,每条都是一次独立事故的补丁);运行纪律(profile 选择 / `--test-threads=1` / 二进制新鲜度)只存在于 CLAUDE.md 文字记载,无机器强制门,靠人记必漏;golden 测试假绿(双巧合)与陈旧二进制假绿已多次实际发生(memory 归档:golden-double-coincidence-fakegreen / test-binary-staleness-class / nextest-runbook-pitfalls)。结果同三类事故反复发生、每次都重新归因一遍。需要把已验证的判别方法固化为可执行的机器门与结构化协议。

## What Changes

- **Flake 三态判别协议固化**:把项目已实证的"隔离绿→舰队红=调度饥饿 / 隔离红=真回归 / 多跑分布漂移=环境时序"判别律固化为结构化 triage SOP 文档 + 判别证据模板,新增 flaky 候选必须先过协议再入 quarantine
- **nextest quarantine 生命周期治理**:7 条现存 override 追加审计字段(归因日期/证据/复审周期);新增 override 必须携带判别证据;定期复审已隔离测试是否可解除
- **运行模式机器门**:新增薄脚本门(Makefile 目标)封禁两类已证实的误用——plain `cargo test` 无 `--test-threads=1`、WPT campaign 用非 test-ci profile 二进制;门禁只拦错误调用形态,不改变任何测试语义
- **测试二进制新鲜度检查**:批量跑测试前校验测试二进制 mtime ≥ 源码树最新 mtime(陈旧二进制假绿类根治;不满足时 fail-closed 报错并给出重构建指引,非静默放行)
- **Windows 交叉编译准入自动化**:把 CLAUDE.md e239 准入律从"手动纪律"变为可执行检查(检测 diff 中新增 `#[cfg(windows)]`/`target_os` 面并输出准入检查清单),接入波末验证流程

**不做**(out of scope):不改变任何测试用例本身与断言语义;不动 suite 单 harness 结构(已验证可靠);不做全量 CI 矩阵扩展(超范围,另行立项);不追求"100% 覆盖率"指标(与可靠性正交)。

## Capabilities

### New Capabilities

- `test-reliability`:测试证据可信度保障机制——flake 三态判别与 quarantine 生命周期、运行模式机器门、二进制新鲜度门、Windows 交叉编译准入检查。该 capability 拥有"一次绿灯 = 可信证据"这一系统行为的全部需求。

### Modified Capabilities

(无——现有 6 个 spec 均为依赖/发布域,与本变更零交集)

## Impact

- 新增:`scripts/test-rel/` 下若干薄检查脚本(纯 Python/Rust 侧零 cargo);Makefile 若干门禁目标;`.config/nextest.toml` 注释区追加审计元数据约定;`.claude/skills/tester` 或项目内 SOP 文档承载 triage 协议
- 修改:Makefile(加门禁目标);可能触碰 daily-ops 波末验证清单(追加 Windows 准入检查项)
- 零影响:所有测试二进制语义、suite 结构、测试用例断言、vendor 面
