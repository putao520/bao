# Tasks

## 1. Triage 协议文档(D3,基础依赖)

- [x] 1.1 创建 `scripts/test-rel/TRIAGE.md`:三态判别协议(隔离绿+舰队红=调度饥饿 / 隔离红=真回归 / 双红+多跑分布漂移=环境时序)、证据记录模板(每臂 ≥3 跑计数)、golden 诚实条款(REGEN 诚实重 pin,禁改期望值凑绿;占位输出通过=假绿缺陷)、引用 memory 归档(golden-double-coincidence-fakegreen / test-binary-staleness-class / nextest-runbook-pitfalls)。验证:文档存在且四节齐备,memory 引用锚正确
- [x] 1.2 CLAUDE.md「测试运行纪律」节追加 TRIAGE.md 指针(单一指向,不复制内容)。验证:CLAUDE.md 中 grep 到指针行

## 2. 运行模式机器门(D1)

- [x] 2.1 创建 `scripts/test-rel/run-mode-gate.py`:`python3 -I` 可运行,校验两类误用——(a) plain `cargo test` 作用于 7 个重引擎 crate(bao_runtime/bao_browser/bao_stealth/cdp-server/bao_engine/bao_cdp/bao_cdp_client)且未带 `--test-threads=1`;(b) WPT campaign 二进制未用 test-ci profile(profile 目录判定)。fail-closed 非零退出+纠正指引。验证:误用形态探针(模拟命令行参数)→ 非零退出且消息含纠正指引;合规形态 → 退出 0
- [x] 2.2 Makefile 增加门禁目标(包装 run-mode-gate),既有 bce-check 目标零触碰。验证:`make -n <新目标>` 输出预期命令序列;`make -n bce-check` 输出与变更前逐字一致

## 3. 二进制新鲜度门(D2)

- [x] 3.1 创建 `scripts/test-rel/freshness-gate.py`:对给定 crate 列表解析真实 CARGO_TARGET_DIR(env 注入,/var/cargo-builds 面)下测试二进制构建时间戳,与该 crate 源树最新 mtime 比较;陈旧 → 非零退出并列出陈旧二进制+更新的源文件+重构建指引;新鲜 → 退出 0。验证:touch 一个源文件后探针 → 非零且列出该文件;还原后 → 退出 0
- [x] 3.2 Makefile 增加 freshness-gate 目标。验证:`make -n` 输出预期命令序列

## 4. Quarantine 生命周期(spec: Quarantine entry lifecycle)

- [x] 4.1 迁移 `.config/nextest.toml` 现存 7 条 threads-required override 注释为带审计元数据格式(诊断日期/判别证据锚/任务号),沿用各条既有归因内容填充,零语义变更(仅注释)。验证:7 条 override 每条注释块含三个元数据字段;override 的 filter/threads-required 行逐字未变
- [x] 4.2 `.config/nextest.toml` 头部注释追加元数据约定说明(新建 override 必带三字段;复审解除判据=保留线程配置下全舰队跑绿)。验证:约定文本存在且与 TRIAGE.md 判据一致

## 5. Windows 交叉编译准入检查(D4)

- [x] 5.1 创建 `scripts/test-rel/windows-admission.py`:扫描 diff(缺省 working tree,可选 commit range 参数)新增行中的 `#[cfg(windows)]` / `#[cfg(target_os` / `cfg!(windows)` 三种写法;命中 → 输出文件+行清单 + e239 准入清单(farm 交叉编译命令 + `source scripts/win-cross-env.sh` env 注入提醒);零命中 → 显式输出空发现。验证:合成探针 diff(临时文件注入 cfg(windows) 行)→ 输出清单;干净 diff → 显式空发现;真实当前树 → 预期结果(现有 cfg(windows) 面命中)
- [x] 5.2 Makefile 增加 windows-admission 目标。验证:`make -n` 输出预期命令序列

## 6. 波末集成消费

- [x] 6.1 波末验收清单(tester skill 内波末门禁段)追加两个消费项:windows-admission-check 与 freshness-gate(与既有 commit_gate/BCE 项同列)。验证:清单文档 grep 到两项且位置正确
- [x] 6.2 门链全量冒烟:按 Makefile 目标依次执行 run-mode-gate(compliance 形态)→ freshness-gate → windows-admission,全部退出 0(或按树态产出预期清单)。验证:终端记录三轮退出码;门输出无 traceback

## Workflow follow-up

- Archive the change after the project's review requirements are satisfied.
- Verify the archived result.
