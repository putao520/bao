# raster-poc — FreeType 光栅化 → swash / fontdue / skrifa-swash 逐像素对拍载体(REQ-PURE-014 / AC2)

独立 cargo 工程(`[workspace]` 空表),零触碰 bao 生产 crate,零系统库改动。
**本波禁构建**(REQ-PURE-014 AC4):本目录的所有代码只经过文本层检查
(`rustfmt --check` 解析通过),未执行 `cargo build/test/check/clippy`,
未产生任何对拍结果。构建与执行归主会话波末 farm 单路。

## 结构

| 文件 | 职责 |
|------|------|
| `src/fonts.rs` | 真实字体输入(DejaVu Sans / FreeSerif / Droid Sans Fallback);`BAO_FONT_*` 覆盖;缺失或非 SFNT → 显式失败(exit 2) |
| `src/corpus.rs` | 16 个字形 × 6 个字号(8/12/16/24/32/48 ppem),覆盖竖干/曲线/对角/重心/下伸部/复合轮廓/CJK |
| `src/bitmap.rs` | 规范位图(含原始 `source_pitch`/`source_flow` 记录)、ABGR 画布、逐字节 diff(counts + `first_differing_pixel`)、SHA-256、PNG 输出、负例单测 |
| `src/judge.rs` | 配对判定(`identical` / `pixel_diff` / `placement_only` / `shape_mismatch` / `render_error`)与 hinting 差异登记表(字体 SHA-256、逐引擎 glyph id、字号、canvas 哈希、diff);负例单测 |
| `src/freetype_engine.rs` | incumbent:`freetype-sys 0.23.0`,`FT_LOAD_NO_BITMAP` + 默认 hinting / `FT_LOAD_NO_HINTING`,`FT_RENDER_MODE_NORMAL` 8-bit 覆盖 |
| `src/swash_engine.rs` | 候选:`swash 0.2.10`,`ScaleContext::size(ppem).hint(bool)`,`Render::format(Format::Alpha)`,`Source::Outline` |
| `src/fontdue_engine.rs` | 候选:`fontdue 0.9.5`,`FontSettings { scale: ppem, load_substitutions: false }`,`rasterize_indexed` |
| `src/skrifa_swash_engine.rs` | 候选:`skrifa 0.50.0` outline + swash `zeno::Mask` rasterizer,`HintOptions::interpreter()` / `force_unhinted` |
| `src/main.rs` | `--list` / `--run [--dump-dir DIR]`,JSON 报告与退出码 |

## 同一输入与坐标系归一

1. **同一字体字节**:四个引擎共用同一份 `FontInput.bytes`(`freetype` / `swash` / `fontdue` / `skrifa-swash`),resolved exactly once;
2. **同一字形**:每个引擎用自己的 charmap 解析字符到 glyph id,报告逐引擎 glyph id;
   charmap 不一致不会被吞掉——各引擎的 glyph id 与位图一起登记;
3. **同一基线坐标系**:FreeType `bitmap_left/bitmap_top`、swash
   `Placement{left,top}`(zeno `Origin::BottomLeft`)、fontdue
   `Metrics{xmin, ymin}` 的 `top = ymin + height` 统一为
   「左边界距原点 / 顶边距基线的高度」;
4. **同一画布**:每个 case 的七个渲染结果(`ft hint/no-hint`、`swash hint/no-hint`、`fontdue native`、`skrifa-swash hint/no-hint`)先取 **union canvas**,再按各自的 baseline placement blit 到同一画布,然后比较;
5. **ABGR 逐字节 diff**:canonical buffer 为 ABGR8888 内存序 `[a,b,g,r]`,
   coverage 同时写入四个通道(灰度掩码),因此一个通道差异 = 一个 coverage 差异;
   PNG 输出使用 png 编码器要求的 RGBA 通道序。

## 判据表

| # | 判据 | 严格度 | 状态 |
|---|------|--------|------|
| 1 | **同形 hinting 对照组**(`freetype(no-hinting)` vs `swash(no-hinting)`;`freetype(no-hinting)` vs `fontdue(native)`;`freetype(no-hinting)` vs `skrifa-swash(no-hinting)`):对齐后 ABGR 逐字节相等 | 硬门 | needs_oracle_run |
| 2 | **相异 hinting 对照组**(`freetype(default-hinting)` vs `swash(hinting)`;`freetype(default-hinting)` vs `skrifa-swash(hinting)`):逐字节差异必须先被计算并登记到 hinting 表(字体 SHA-256、字形索引、字号、双引擎 canvas 哈希、byte diff、max delta、首个差异像素);登记齐全即通过,完全相等也通过 | 硬门=登记完整性 | needs_oracle_run |
| 3 | **差异必算必录**:任一对都必须产出 `PixelDiff`(counts + `first_differing_pixel`),不得因 shape 不一致而跳过像素比较;shape 不一致同时保留 `shape_mismatch` 判定 | 硬门 | needs_oracle_run |
| 4 | placement `left/top` 相等登记;不相等 → `pixel_diff` 或 `shape_mismatch`,不判等 | 严格 | needs_oracle_run |
| 5 | hinting 差异登记:`ft(default) vs ft(no-hinting)`、`swash(hint) vs swash(no-hinting)`、`skrifa-swash(hint) vs skrifa-swash(no-hinting)`、各引擎 canvas/bitmap SHA-256 全量入表 | 记录制 | needs_oracle_run |
| 6 | PNG + 原始缓冲 SHA-256:`--dump-dir DIR` 输出每个非空渲染 PNG,报告始终包含 bitmap/画布哈希与逐引擎 glyph id;每条 `renders` 记录绑 `case_id`/`font_sha256`/`ppem`/`glyph`/`engine`/`hinting`/`glyph_id` 和结构化 `png` 状态(`not_requested`/`empty_bitmap`/`written{path}`/`failed{path,error}`) | 复现载体 | needs_oracle_run |

**报告联表**:`pairs` 的 `case_id`/`font_sha256`/`ppem`/`glyph` 与
`oracle_render`/`candidate_render` 的 `{engine,hinting}` 共同精确定位 `renders`
记录(六元组与 render 的 identity+variant 同形);任一侧渲染缺失时对应联表引用为
`null`。每条 render 自带字符、glyph id、bitmap/画布哈希及 PNG 状态/路径。
`dump_dir` 是本次 `--dump-dir` 的路径字符串;`written` 的路径是执行时传给编码器
的路径,若 dump 目录是相对路径,该路径也相对于执行时的工作目录。PNG 文件只承载
局部 bitmap,不承载 union canvas;`canvas_sha256` 对应的是共同画布上的 ABGR 缓冲。

**不过门定义**:同形对照组出现任何非 `identical`(含 `pixel_diff` /
`placement_only` / `shape_mismatch` / `render_error` / `identity_mismatch`)→
不过门,并计入 `summary.same_form_pairs_failed`;相异 hinting 对照组出现
`pixel_diff` 但 hinting 表缺该 case/ppem/字形的登记 → 不过门;任何一对缺
`PixelDiff` 计算 → 不过门。不得以方差/阈值/「已知差异」宽判。同形/相异判定
按 `oracle_render`/`candidate_render` 的结构化 `{engine,hinting}` 进行,不依赖
展示字符串。

## 运行与退出码

```bash
cargo run -- --list                          # 字体/env/语料清单
cargo run -- --run                           # 执行,打印 JSON 报告
cargo run -- --run --dump-dir /tmp/font-rast # 另存 PNG
```

退出码:`0` = 同形对照组全 `identical` 且相异对照组差异全部登记;`1` = 存在未登记
或同形差异;`2` = 字体/引擎失败或报告含错误;`3` = 参数非法。

## 边界与诚实声明

- **hinting 语义不同源**:FreeType 默认 hinting 走其原生 hinter/TrueType
  bytecode;swash 的 `hint(true)` 走 skrifa 的 hinting instance+`swash::Render`;skrifa-swash 的 `hint(true)` 用 skrifa `HintOptions::interpreter()` 生成 outline 再经 swash `zeno::Mask` 光栅化;fontdue 的 `rasterize_indexed` 路径没有 hinting 步骤。四者不是同一算法的实现,差异通过判据 5 逐项登记,不预设相等。
- **FreeType 链接形态**:本工程使用 registry `freetype-sys 0.23.0` 的默认
  Linux 路径(pkg-config `freetype2`),与生产 `bao-servo-fonts` 的 Linux
  依赖形态一致;Android/OHOS 的 `bundled` 形态不在本 PoC 范围。
- **字体 provenance**:默认路径经开发主机 `fc-list` 核验(2026-12-08);
  farm 镜像路径未在本波核验,若不同请用 `BAO_FONT_*` 覆盖,缺失即 exit 2。
- **未验证项**:本波零构建、零运行;`Bitmap`/`Canvas` 的行序与 placement
  约定、FreeType 负 pitch(--> 已按符号感知遍历并记录原始 pitch/flow,
  仍未真跑验证)、swash/fontdue 的 top 公式均以官方源码静态核对为依据,
  真值由 V 阶段 farm 运行确认。判据 4/6 的覆盖以实际字体字形为准。
- **负例**:`src/bitmap.rs` 与 `src/judge.rs` 的单测覆盖单字节突变、placement
  平移、shape 不一致、字形数不同的检测能力;这些单测尚未运行。