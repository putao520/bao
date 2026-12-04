# Bao (包子) — 顶层 Makefile
# 仅承载 lint / BCE 门禁等开发者工具 target,真正的构建由 cargo 驱动。

.PHONY: bce-check bce-gc-unsafe bce-gc-unsafe-ast bce-gc-unsafe-py bce-ast-catch-fallback bce-spec-id test-rel-cargo-gate test-rel-wpt-gate test-rel-freshness test-rel-windows

# BCE 防复发门禁集合 —— 未来新增的 BCE 扫描器在这里追加依赖
# @trace REQ-SPEC-002
# 本门禁集合体现 REQ-SPEC-002 的契约:确定性批量任务(模式扫描/id 校验等
# 纯机械化、无架构决策的工作)用 Makefile target + Python/Rust 脚本一次性
# 完成,而非启动 six-node-dev.js 多 epoch loop 流程(那是为需要需求讨论/
# 方案对比/架构决策的复杂任务设计的)。每个 bce-* target 都是一次性脚本门禁。
bce-check: bce-gc-unsafe bce-ast-catch-fallback bce-spec-id
	@echo "BCE gate: all scans clean"

# BCE-20260619-012: GC-unsafe Handle 门禁
# 主门禁用 AST 检测器 (bao_lints, 格式免疫, syn 解析); Python 行扫描器作交叉验证。
# 任一残留 >0 退出码非 0,阻断本地 commit / CI 合并。
bce-gc-unsafe: bce-gc-unsafe-ast bce-gc-unsafe-py
	@echo "BCE-012 gate: AST + py both clean"

# 主门禁: syn-AST 检测器 (SSOT, 格式免疫)
bce-gc-unsafe-ast:
	@cargo run -p bao_lints -- --check src/

# 交叉验证: Python 行扫描器
bce-gc-unsafe-py:
	@python3 scripts/bce_scan_gc_unsafe.py src/

# BCE-20260621-014: AST 扫描 catch 块吞错不回退 grep 门禁
# 检测 gsc MCP 源码 (~/code/claude/gsc) 的 processChunk catch 块是否有 grep 兜底。
# 残留 >0 阻断（AST→grep 兜底链断裂会导致 scanReqRefs 返回 0 → req_coverage Code=N/A）。
bce-ast-catch-fallback:
	@python3 scripts/bce_scan_ast_catch_no_fallback.py

# REQ-SPEC-001: SPEC API element id 格式门禁 (method-path 退化防复发)
# @trace REQ-SPEC-001
# 扫描 .spec/*.html 中带 data-api= 的 <section>/<div>,校验 id 是否符合
# API-{DOMAIN}-{N} 格式。--baseline 抑制 .github/baseline-spec-id.txt 中列出的
# 历史技术债务,只对「新增违规」(回归) 失败。新增 API 必须用 spec_write 让
# id-registry 分配 API-{DOMAIN}-{N},禁止手写 method-path id,禁止追加 baseline。
bce-spec-id:
	@cargo run -p bao_lints -- spec-id .spec/ --baseline .github/baseline-spec-id.txt

# 测试可靠性机器门 (OpenSpec change: improve-test-reliability)
# 三个 fail-closed 薄门,协议 SSOT 见 scripts/test-rel/TRIAGE.md:
#   test-rel-cargo-gate / test-rel-wpt-gate — 运行模式门(plain cargo test 多线程 /
#     WPT 非 test-ci profile 二进制,两类已证实的误用形态)
#   test-rel-freshness — 测试二进制新鲜度门(陈旧二进制假绿类;CARGO_TARGET_DIR 由环境注入)
#   test-rel-windows — Windows 交叉编译准入检查(e239 准入律;命中即输出准入清单)
# 门只拦错误调用形态/报告发现,不改变任何测试语义。

# 用法: make test-rel-cargo-gate CARGO_TEST_ARGS="cargo test -p bao_browser ..."
test-rel-cargo-gate:
	@python3 -I scripts/test-rel/run-mode-gate.py cargo-test $(CARGO_TEST_ARGS)

# 用法: make test-rel-wpt-gate WPT_BINARY=/path/to/bao
test-rel-wpt-gate:
	@python3 -I scripts/test-rel/run-mode-gate.py wpt-binary $(WPT_BINARY)

# 用法: make test-rel-freshness FRESHNESS_ARGS="--binary <test-bin> <src-dirs...>"
test-rel-freshness:
	@python3 -I scripts/test-rel/freshness-gate.py $(FRESHNESS_ARGS)

# 用法: make test-rel-windows RANGE=<commit-range>(缺省扫 working tree)
test-rel-windows:
	@python3 -I scripts/test-rel/windows-admission.py $(RANGE)
