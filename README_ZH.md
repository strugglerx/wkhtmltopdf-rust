[English](README.md) | [简体中文](README_ZH.md)

# wkhtmltopdf-rust (`wkrs`)

[![License: MIT-NoClaude (MITNC-1.0)](https://img.shields.io/badge/License-MIT--NoClaude%20(MITNC--1.0)-red.svg)](LICENSE)
[![CI](https://github.com/strugglerx/wkhtmltopdf-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/strugglerx/wkhtmltopdf-rust/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/strugglerx/wkhtmltopdf-rust)](https://github.com/strugglerx/wkhtmltopdf-rust/releases)
[![WASM Playground](https://img.shields.io/badge/在线体验-WASM%20Playground-0ea5e9.svg)](https://strugglerx.github.io/wkhtmltopdf-rust/)

纯 Rust 编写的 HTML/CSS 转矢量 PDF 渲染引擎，旨在作为 `wkhtmltopdf` 的轻量级现代化替代方案。

无 Chromium，无 Qt WebKit，无无头浏览器进程开销。

> **在线体验与文档：** [**WASM 浏览器在线体验**](https://strugglerx.github.io/wkhtmltopdf-rust/) · [使用指南（中文）](docs/USAGE_ZH.md) · [Usage Guide (English)](docs/USAGE.md) · [WASM 浏览器指南](docs/WASM_GUIDE_ZH.md) · [更新日志](CHANGELOG.md)

## 效果预览

*以下预览图全部由 `wkrs` 自身直接渲染导出（`--format jpeg --dpi 120 --quality 88`），零无头浏览器依赖。*

<table>
  <tr>
    <td align="center" width="33%">
      <img src="docs/assets/preview_cover.jpg" alt="全出血高管封面" width="100%" /><br/>
      <sub><b>全出血封面（--cover）</b><br/>零边距深色版式 · 圆角 KPI 卡片 · 高清中文</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_toc.jpg" alt="双遍自动目录" width="100%" /><br/>
      <sub><b>双遍自动目录（--toc）</b><br/>h1–h3 缩进 · 点划线 · 精确页码 + PDF 书签</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_body.jpg" alt="Flexbox 指标卡与单线表格" width="100%" /><br/>
      <sub><b>Flexbox 卡片与单线表格</b><br/><code>border-collapse</code> 单细线 · 动态页眉页脚</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="33%">
      <img src="docs/assets/preview_landscape.jpg" alt="中途自动切换横向宽表与水印骑缝章" width="100%" /><br/>
      <sub><b>纵横混排 · 自动横向 A4 宽表</b><br/>9 列财务矩阵 · 跨页重复 <code>&lt;thead&gt;</code> · 水印 · 骑缝章</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_seal.jpg" alt="电子红章与骑缝章签章页" width="100%" /><br/>
      <sub><b>透明电子红章 &amp; 骑缝章</b><br/>RGBA 透明公章精准落位 · <code>--stamp-pages last</code></sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_receipt.jpg" alt="80mm 热敏小票预览" width="72%" /><br/>
      <sub><b>80mm 热敏小票（POS）</b><br/><code>--page-size 80mm --long-image --dpi 203</code> · 自适应裁切</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="33%">
      <img src="docs/assets/preview_svg_page.jpg" alt="CSS @page 横向布局与原生矢量 SVG 图表" width="100%" /><br/>
      <sub><b>CSS <code>@page</code> + 原生矢量 <code>&lt;svg&gt;</code></b><br/><code>krilla-svg</code> 内联柱状/环形图与矢量二维码</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_receipt_ack.jpg" alt="电子备案回执单与红章验真码" width="100%" /><br/>
      <sub><b>电子备案回执单</b><br/><code>examples/receipt_ack.html</code> · 电子红章 + 矢量验真码</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_poster.jpg" alt="120x210mm 活动宣传长图海报" width="76%" /><br/>
      <sub><b>营销活动长图海报</b><br/><code>--page-width 120 --long-image</code> · SVG 渐变波浪头图</sub>
    </td>
  </tr>
</table>

## 为什么选择 `wkrs`？（量化优势与典型场景）

### 核心指标对比

| 对比维度 | `wkrs`（纯 Rust） | 传统 `wkhtmltopdf`（QtWebKit） | Headless Chromium / Puppeteer / Gotenberg |
| --- | --- | --- | --- |
| **部署与镜像体积** | 单一 **~15 MB** 原生二进制（内置 PDF + PNG/JPEG，零浏览器） | 已归档停更的 QtWebKit + 脆弱的 `.so` / Xvfb 依赖 | **300–500 MB** Chromium + 大量系统图形/字体库 |
| **现代 CSS 能力** | 原生支持 **Flexbox、CSS Grid、`border-radius`、`object-fit`、`border-collapse`、跨页重复 `<thead>`** | 老旧内核，不支持现代 Flexbox/Grid | 完整浏览器 CSS |
| **渲染速度与峰值内存** | **81.2 ms** 冷启动 CLI（6 页）· **46.0 ms** 热态 HTTP（`--serve`）· 32 页 294 行压测仅 **207.5 ms / 216.2 MB 峰值 RSS** | 冷启动慢，复杂现代页面易错位或崩溃 | 秒级冷启动，单页签/浏览器池常驻 **300 MB–1 GB+** |
| **浏览器零服务端模式（WASM）** | **`5.40 MiB` 原始 / `2.06 MiB` `gzip -9`**，纯前端 Web Worker 离线渲染 | 不支持 | 不支持 |
| **企业报告原生管线** | 内置 Word 风格目录 + PDF 书签、全出血封面/封底、纵横混排、水印 + 透明电子红章 + 骑缝章、PNG/JPEG 长图及 Go/Java SDK | 仅支持 XSLT 目录；无印章/骑缝章、无纵横混排与官方 SDK | 需自行拼装脚本并额外引入 PDF 合并/盖章工具 |

### 典型落地场景

1. **高并发微服务 / K8s 账单、发票与 SaaS 报表导出** — 用单一 `wkrs --serve` 替代笨重的 Chromium 容器（热态均值 `46.0 ms`），大幅压缩容器内存与 P95 延迟。
2. **政企、金融、招投标与电子合同归档** — 一次渲染完成封面、Word 风目录与书签、中途自动切换横向宽表、透明红色电子公章及右缘跨页**骑缝章**。
3. **高隐私 / 离线内网浏览器端直出 PDF（WASM）** — 病历、成绩单、保单等敏感数据直接在浏览器 Web Worker 中渲染成 PDF（`2.06 MiB` gzip-9），**数据不出端、零服务端算力开销**。
4. **POS 热敏小票、快递电子面单与运营长图（替代 `wkhtmltoimage`）** — 原生支持 `58mm` / `80mm` 热敏卷纸（`--long-image --dpi 203` 自动贴合内容高度）、`100×180 mm` 物流面单、自定义 `--page-width`/`--page-height` 票据与 2× Retina 高清 PNG/JPEG 海报。
5. **Go / Java / 存量 `wkhtmltopdf` 平滑迁移** — 原生提供 `linux-amd64` / `linux-arm64`（信创/ARM 服务器）/ macOS / Windows 发行包与零依赖 Go 1.22+ / Java 11+ SDK。

## 核心特性

- **零无头浏览器**：编译为单个原生二进制文件（`wkrs`，内置 PDF + PNG/JPEG 光栅化，Release LTO + strip 约 **15 MB**；v0.1.0 为 `15.4 MiB`，v0.2.x 精简至 `14.4 MiB`），冷启动快、内存占用低。
- **图片导出（完整替代 `wkhtmltoimage`）**：基于纯 Rust（`hayro` + `jpeg-encoder`）输出高清 PNG/JPEG，支持 `--dpi`、`--quality`、连续长图 `--long-image`、指定单页 `--page` 及 `POST /render-image`。
- **官方 Go / Java / Python SDK**：零第三方依赖 Go SDK（[`sdks/go/`](sdks/go/README.md)）、零运行时依赖 Java 11+ SDK（[`sdks/java/`](sdks/java/README.md)）与纯标准库 Python 3.9+ SDK（[`sdks/python/`](sdks/python/README.md)），均同时支持 HTTP 与 CLI 模式。
- **原生 MCP 服务器（`wkrs --mcp`）**：内置零依赖 stdio Model Context Protocol 服务（`render_pdf`、`render_image`、`get_capabilities`），开箱接入 Cursor、Antigravity 与 Claude Desktop。
- **基于 Blitz 的现代 CSS 排版**：使用 [`blitz-html`](https://crates.io/crates/blitz-html) 与 [`blitz-dom`](https://crates.io/crates/blitz-dom)（底层集成 `stylo`、`taffy` 与 `parley`），支持 Flexbox、Grid、CSS `@page`（`size`、`margin`、`:first`）、原生矢量 `<svg>`（`krilla-svg` + `usvg`）、圆角边框（`border-radius`）、强制分页（`page-break-before: always` / `break-before: page`）、`break-inside: avoid`，以及跨页表格自动重复 `<thead>`。
- **工程化与动态页面支持**：支持 `stdin`/`stdout` 管道（`wkrs - -`）、`--watch` 热重载、PDF 文档元数据（`--pdf-title`/`--pdf-author`/`--pdf-subject`）、开箱即用的多阶段 `Dockerfile`，以及面向 Vue / React / ECharts 的可选 `--engine cdp` 混合模式。
- **基于 Krilla 的矢量 PDF 与 CJK 子集化**：使用 [`krilla`](https://crates.io/crates/krilla) 直接输出可选择、可缩放的矢量 PDF，全局共享字体缓存实现单次子集化（支持 TTF/OTF/TTC 字体集合及中文排版），并写入真实的嵌套 PDF 书签大纲（Outline）。
- **原生多文档报告管线**：将全出血封面（`--cover`）、双遍自动目录（`--toc`，内置 5 套主题：`word` 默认、`modern`、`classic`、`executive`、`minimal`，支持 `--toc-subtitle`、`--toc-header-footer`、`--toc-depth` / `--toc-css` / `--toc-html`）、动态页眉/页脚、混排纵向/横向章节（`<section data-orientation="landscape|portrait">`）、正文以及全出血封底（`--back-cover`）统一合成到单个 PDF 文档中。
- **企业级印章与水印**：内置倾斜平铺文字水印（`--watermark`）、透明 PNG 公章（`--stamp`，支持 `--stamp-pages last|first|all|1,3-5`）以及沿正文右边缘切分对齐的跨页**骑缝章**（`--paging-seal`）。
- **直接渲染 HTTP/HTTPS URL 与远程资源**：直接传入网址渲染（`wkrs https://... out.pdf`），支持 `-H` / `--custom-header`、`--cookie`、`--http-timeout` 与 `--insecure`，自动内联远程样式表并预加载远程图片，同时实施**严格同源凭证隔离**（鉴权头与 Cookie 绝不泄露给第三方 CDN 或跨源跳转）。
- **WebAssembly 与内置 HTTP 服务**：支持编译至浏览器 WebAssembly（`crates/wkrs-wasm` 与零 CDN 在线浏览器演练场 [**strugglerx.github.io/wkhtmltopdf-rust**](https://strugglerx.github.io/wkhtmltopdf-rust/)，自动预加载 1.21 MiB SIL OFL 1.1 中文字体，详见 [WASM 浏览器指南](docs/WASM_GUIDE_ZH.md)），并内置功能完全对齐的 Axum HTTP 服务（`--serve`、`POST /render`、`POST /render-image`、`GET /health`）。

## 项目结构（Cargo Workspace）

![wkrs Pure-Rust Architecture](docs/assets/architecture.svg)

```text
crates/
├── wkrs-core/             # 平台无关的 HTML/CSS -> 矢量 PDF 核心引擎库
│   └── src/
│       ├── lib.rs         # 核心库导出
│       ├── types.rs       # PageSize、Orientation、Margins、RenderOptions 与 IR
│       ├── engine/
│       │   ├── mod.rs     # 引擎对外门面
│       │   ├── css_page.rs# CSS @page { size; margin; } 与 @page :first 解析器
│       │   ├── fonts.rs   # SharedFontState、系统/--font-dir 与内存字体加载
│       │   ├── images.rs  # PNG/JPEG 头尺寸、Base64 与 object-fit 几何计算
│       │   ├── svg.rs     # 内联 <svg> 与 data:image/svg+xml 矢量解析（usvg）
│       │   ├── layout.rs  # Blitz HTML/CSS 布局 -> DisplayList IR 与 h1~h3 锚点
│       │   ├── paginate.rs# 行/表格行/图片保护分页与重复 <thead>
│       │   ├── chrome.rs  # 批量页眉/页脚模板渲染
│       │   ├── overlay.rs # 水印、公章与 PNG 切片骑缝章绘制
│       │   ├── pdf.rs     # 纯 Krilla 矢量 PDF + SVG + 元数据 + 书签大纲写入
│       │   └── raster.rs  # 纯 Rust Hayro PNG/JPEG 光栅化
│       └── pipeline/
│           ├── mod.rs     # 统一 render_document() 管线
│           ├── toc.rs     # 双遍 h1~h3 目录生成与当前章节追踪
│           └── merge.rs   # 混排横竖向章节切分与分段装配
├── wkrs-cli/              # 原生 `wkrs` 命令行二进制与 Axum HTTP 服务
│   └── src/
│       ├── lib.rs         # CLI crate 导出
│       ├── main.rs        # tracing 初始化、stdin/stdout、--watch 与模式分发
│       ├── cli.rs         # clap 参数定义
│       ├── fetch.rs       # 纯 Rust (rustls) HTTP/HTTPS 抓取与同源远程资源预加载
│       ├── cdp.rs         # 可选 --engine cdp 无头 Chrome WebSocket 动态页面水合
│       ├── mcp.rs         # 原生 stdio JSON-RPC 2.0 MCP 服务（wkrs --mcp）
│       └── server.rs      # Axum HTTP 服务（GET /health、POST /render、POST /render-image）
└── wkrs-wasm/             # 浏览器 WebAssembly cdylib（`render_pdf`）
    └── src/
        └── lib.rs         # wasm-bindgen 入口（零系统字体依赖）
```

## 快速开始

### 环境要求

- Rust stable 工具链（`2024` edition）

### 构建与运行示例报告

`examples/` 目录内置了一套完整的多页中文企业报告示例：`cover.html`、`back_cover.html`、`header.html`、`footer.html` 与 `demo.html`。

```bash
# 构建 Debug 版本
make build

# 渲染完整示例 PDF（封面 + 目录 + 动态页眉页脚 + 封底 -> examples/demo.pdf）
make demo

# 构建优化后的 Release 版本（启用 LTO + strip）并查看体积
make release
make size

# 安装 wkrs 到 Cargo bin 目录
make install

# 通过 Homebrew Formula 安装（支持 macOS arm64/amd64 与 Linux amd64/arm64）
brew install --formula ./Formula/wkrs.rb

# 或通过 Docker 一键构建运行（已内置 SIL OFL 1.1 中文字体）
docker build -t wkrs .
docker run --rm -p 8080:8080 wkrs
```

执行 `make help` 可查看全部命令（`build`、`release`、`demo`、`demo-image`、`demo-receipt`、`demo-safety`、`demo-ack`、`demo-poster`、`stress`、`bench`、`wasm-check`、`wasm-build`、`wasm-demo`、`serve`、`check`、`test`、`fmt`、`lint`、`size`、`install`、`clean`）。

## 支持的 CSS 与媒体能力矩阵

| 类别 | 已验证支持特性 |
| --- | --- |
| **布局** | CSS Flexbox、CSS Grid（`grid-template-columns`、`gap`）、HTML 表格（列宽、边框、斑马纹、跨页自动重复 `<thead>`） |
| **视觉样式** | 圆角（`border-radius`，覆盖卡片、徽章、进度条与图片圆角裁剪）、背景填充、分边边框、文字与框体配色 |
| **图片（`<img>`）、SVG 与远程资源** | 本地相对/绝对路径 PNG/JPEG/SVG、内联 `<svg>` 与 `data:image/svg+xml` 原生矢量路径（`krilla-svg` + `usvg`）、Base64 PNG/JPEG、远程 `http(s)://` URL 与同源凭证隔离、CSS `object-fit`（`fill`/`contain`/`cover`/`none`/`scale-down`）、跨页原子不切断保护 |
| **分页与组装** | CSS `@page`（`size`、`margin`、`:first`）、行级与表格行保护分页、`page-break-before: always` / `break-before: page`、`break-inside: avoid`、混排纵向/横向章节（`<section data-orientation="landscape|portrait">`）、自定义 `--page-width`/`--page-height` 与 `58mm`/`80mm`/`100x180` 热敏/面单预设、全出血 `--cover` / `--back-cover`、双遍 `--toc`（`--toc-theme word\|modern\|classic\|executive\|minimal`、`--toc-subtitle`、`--toc-header-footer`、`--toc-title`/`--toc-depth`/`--toc-css`/`--toc-html`）、真实 `dotted`/`dashed` CSS 虚线/点划线边框、PDF 元数据（`/Title`、`/Author`、`/Subject`）、嵌套 `/Outlines` 书签 |
| **开发流与 SPA 混合模式** | `stdin`/`stdout` 管道（`-`）、`--watch` 热重载、多阶段 `Dockerfile`、可选 `--engine cdp`（`--cdp-url`、`--wait-for-selector`、`--wait-ms`）支持 Vue / React / ECharts `<canvas>` 水合 |
| **企业级印章与水印** | 倾斜平铺文字水印（`--watermark*`）、透明 PNG 红色公章（`--stamp*`）、跨页右边缘对齐**骑缝章**（`--paging-seal*`） |
| **页眉与页脚** | 批量排版动态 `--header-html` / `--footer-html` 与简写三栏横条（`{{page}}`、`{{total_pages}}`、`{{title}}`、`{{section}}`、`{{date}}`、`[page]`、`[topage]`、`[title]`、`[section]`） |
| **图片导出** | 纯 Rust PNG/JPEG 光栅化（`--format`、`--dpi`、`--quality`、`--long-image`、`--page`、`POST /render-image`） |
| **官方 SDK** | Go 1.22+（[`sdks/go/`](sdks/go/README.md)，纯标准库）· Java 11+（[`sdks/java/`](sdks/java/README.md)，零运行时依赖）· Python 3.9+（[`sdks/python/`](sdks/python/README.md)，纯标准库） |
| **AI / MCP 集成** | 原生 stdio MCP 服务器（`wkrs --mcp`：`render_pdf`、`render_image`、`get_capabilities`） |
| **字体与多端目标** | 系统字体 + `--font-dir` 递归扫描 TTF/OTF/TTC/OTC，自动 CJK 子集化与 ToUnicode CMap 文本提取，原生 CLI/HTTP + WebAssembly（`crates/wkrs-wasm`，`5.40 MiB` 原始 / `2.06 MiB` gzip-9 `.wasm`） |

## 基准测试与压测结果

![wkrs Benchmark Report](docs/assets/benchmark.svg)

测试环境：**Apple M1 Pro · macOS 15.8.3 (arm64) · `rustc 1.99.1`**，Release 二进制 `./target/release/wkrs`（**11.34 MiB** / `11,889,872` 字节，`lto = true`、`codegen-units = 1`、`strip = true`，启用 `SharedFontState` 与页眉/页脚批量排版）。CLI 场景通过 `/usr/bin/time -l` 连续执行 3 次取中位数。

| 编号 | 场景 | 页数 | PDF 体积 | 耗时中位数 | 峰值 RSS |
| --- | --- | ---: | ---: | ---: | ---: |
| **A** | `examples/demo.html`（封面 + 目录 + 3 页正文 + 封底） | 6 | 219.7 KB | **81.2 ms** *（原 188.6 ms）* | **192.9 MB** *（原 293.0 MB）* |
| **B** | `examples/report_images.html`（本地 PNG + Base64 JPEG + CSS Grid） | 2 | 204.0 KB | **68.1 ms** *（原 126.6 ms）* | **116.6 MB** *（原 168.5 MB）* |
| **C** | `examples/report_financial_landscape.html`（横向 A4，96 行账务表） | 5 | 103.2 KB | **68.6 ms** *（原 214.7 ms）* | **120.7 MB** *（原 320.0 MB）* |
| **D** | `examples/report_stress.html`（32 页：封面 + 2 页目录 + 294 行 + 14 图 + 封底） | 32 | 413.5 KB | **207.5 ms** *（原 1,119.5 ms — **快 5.4×**）* | **216.2 MB** *（原 1,551.6 MB — **省 7.2×**）* |
| **E** | 热态 HTTP `--serve`（`POST /render` JSON，6 页 `demo.html`，预热后 10 次） | 6 | 219.7 KB | **46.0 ms 均值** *（中位 45.9 ms / p95 48.2 ms / 最小 44.2 ms）* | **207.5 MB** *（服务 RSS）* |

本地复现：

```bash
make stress   # 渲染 report_images.pdf、report_financial_landscape.pdf、report_stress.pdf
make bench    # 运行 ./scripts/bench.sh（场景 A–E）
```

## CLI 使用说明

```text
wkrs [OPTIONS] [INPUT] [OUTPUT]
```

### 参数一览

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `<INPUT>` | — | 输入 HTML 文件路径、`http(s)://` URL 或 `-`（从 `stdin` 读取；未指定 `--serve` 时必填） |
| `<OUTPUT>` | — | 输出 PDF/图片文件路径或 `-`（写入 `stdout`；未指定 `--serve` 时必填） |
| `--cover <HTML_FILE>` | — | 封面 HTML 文件路径（全出血、零边距、无页眉/页脚） |
| `--back-cover <HTML_FILE>` | — | 封底 HTML 文件路径（追加至正文后，全出血、零边距、无页眉/页脚） |
| `--toc` | `false` | 从 `h1`–`h3` 自动生成目录页 |
| `--toc-title <STRING>` | `目录` | 自动生成目录的顶部标题 |
| `--toc-subtitle <STRING>` | — | 目录标题下方可选副标题（默认不输出，绝不注入多余的 `"CONTENTS"`） |
| `--toc-theme <THEME>` | `word` | 内置目录主题：`word`（默认常规 Word 风）、`modern`、`classic`、`executive`、`minimal` |
| `--toc-depth <1..=3>` | `3` | 纳入目录的最大标题层级（`1`..=`3`） |
| `--toc-css <CSS_FILE>` | — | 追加到所选目录主题样式表后的自定义 CSS 文件 |
| `--toc-html <HTML_FILE>` | — | 自定义目录 HTML 模板（`{{toc_title}}`、`{{toc_subtitle}}`、`{{toc_items}}`） |
| `--toc-header-footer` | `false` | 在目录页同时渲染页眉与页脚（`{{section}}` 取目录标题） |
| `--toc-header-html <FILE>` | — | 目录页专用页眉 HTML（覆盖目录页的 `--header-html`） |
| `--toc-footer-html <FILE>` | — | 目录页专用页脚 HTML（覆盖目录页的 `--footer-html`） |
| `--header-html <HTML_FILE>` | — | 重复页眉 HTML 文件路径（渲染于上边距区域） |
| `--footer-html <HTML_FILE>` | — | 重复页脚 HTML 文件路径（渲染于下边距区域） |
| `--header-left <TEXT>` | — | 简写页眉左侧文本（未指定 `--header-html` 时生效） |
| `--header-center <TEXT>` | — | 简写页眉居中文本（未指定 `--header-html` 时生效） |
| `--header-right <TEXT>` | — | 简写页眉右侧文本（未指定 `--header-html` 时生效） |
| `--header-line` | `false` | 在简写页眉下方绘制水平分隔线 |
| `--header-spacing <MM>` | `4.0` | 页眉与正文之间的间距（毫米） |
| `--footer-left <TEXT>` | — | 简写页脚左侧文本（未指定 `--footer-html` 时生效） |
| `--footer-center <TEXT>` | — | 简写页脚居中文本（未指定 `--footer-html` 时生效） |
| `--footer-right <TEXT>` | — | 简写页脚右侧文本（未指定 `--footer-html` 时生效） |
| `--footer-line` | `false` | 在简写页脚上方绘制水平分隔线 |
| `--footer-spacing <MM>` | `4.0` | 正文与页脚之间的间距（毫米） |
| `--page-offset <N>` | `0` | 显示页码的偏移量 |
| `--no-header-on-first-page` | `false` | 在正文第一页隐藏页眉 |
| `--no-footer-on-first-page` | `false` | 在正文第一页隐藏页脚 |
| `--watermark <TEXT>` | — | 正文页倾斜平铺文字水印 |
| `--stamp <PNG_FILE>` | — | 透明 PNG 公章（配合 `--stamp-pages`、`--stamp-width`、`--stamp-right`、`--stamp-bottom`、`--stamp-opacity`、`--stamp-angle`） |
| `--paging-seal <PNG_FILE>` | — | 跨页**骑缝章** PNG，自动切片贴齐正文右边缘（配合 `--paging-seal-width`、`--paging-seal-y`、`--paging-seal-opacity`） |
| `--format <FMT>` | 自动识别 | 输出格式：`pdf`、`png`、`jpeg`（默认按输出文件后缀自动推断） |
| `--dpi <DPI>` | `144.0` | PNG/JPEG 导出分辨率（144 = 2× Retina） |
| `--quality <1..=100>` | `88` | JPEG 压缩质量 |
| `--png-compression <MODE>` | `fast` | PNG 3 通道 RGB 压缩与滤波模式（`fast` / `balanced` / `best`） |
| `--long-image` | `false` | 将整份 HTML 导出为无分页连续长图 |
| `--page <N>` | — | 仅导出指定的单个页码（从 1 开始） |
| `--page-size <SIZE>` | `a4` | 页面尺寸：`a4`、`letter`、`legal`、`a3`、`a5`、`58mm`、`80mm`、`100x180` |
| `--page-width <MM>` | — | 自定义页面宽度（毫米，覆盖 `--page-size` 宽度） |
| `--page-height <MM>` | — | 自定义页面高度（毫米，覆盖 `--page-size` 高度） |
| `--orientation <ORI>` | `portrait` | 页面方向：`portrait`（纵向）或 `landscape`（横向） |
| `--margin-top <MM>` | `15.0` | 上边距（毫米） |
| `--margin-right <MM>` | `15.0` | 右边距（毫米） |
| `--margin-bottom <MM>` | `15.0` | 下边距（毫米） |
| `--margin-left <MM>` | `15.0` | 左边距（毫米） |
| `--font-dir <DIR>` | — | 额外字体目录（扫描 TTF/OTF/TTC，优先级高于系统字体） |
| `-H, --custom-header <K:V>` | — | 可重复自定义 HTTP 请求头（别名 `--header`），仅向同源 URL 发送 |
| `--cookie <COOKIE>` | — | 可重复 HTTP Cookie 条目（如 `sid=abc`），仅向同源 URL 发送 |
| `--http-timeout <SECS>` | `15` | 抓取远程 URL 与资源的超时时间（秒） |
| `--insecure` | `false` | 允许内网 HTTPS 自签名证书 |
| `--pdf-title <TEXT>` | HTML `<title>` | PDF 文档元数据 `/Title` |
| `--pdf-author <TEXT>` | — | PDF 文档元数据 `/Author` |
| `--pdf-subject <TEXT>` | — | PDF 文档元数据 `/Subject` |
| `--watch` | `false` | 监听输入及关联模板文件改动并自动重新渲染 |
| `--engine <MODE>` | `native` | 渲染引擎：`native`（纯 Rust Blitz+Krilla）或 `cdp`（无头 Chrome JS/ECharts 混合水合） |
| `--cdp-url <WS_URL>` | 自动拉起 | `--engine cdp` 模式下连接的 Chrome DevTools WebSocket/HTTP 地址 |
| `--wait-for-selector <CSS>` | — | `--engine cdp` 模式下等待指定 CSS 选择器出现后再抓取 DOM |
| `--wait-ms <MS>` | `500` | `--engine cdp` 模式下页面/选择器就绪后的额外等待毫秒数 |
| `--serve` | `false` | 以常驻 HTTP 服务模式启动 |
| `--mcp` | `false` | 以 stdio JSON-RPC 2.0 MCP 服务器模式启动（`render_pdf`、`render_image`、`get_capabilities`） |
| `--host <HOST>` | `127.0.0.1` | `--serve` 模式监听地址 |
| `--port <PORT>` | `8080` | `--serve` 模式监听端口 |

### 页眉与页脚模板变量

HTML 模板（`--header-html` / `--footer-html`）与简写参数（`--header-*` / `--footer-*`）均支持逐页动态替换：

- `{{page}}` / `[page]` — 当前正文页码（应用 `--page-offset` 偏移）
- `{{total_pages}}` / `[topage]` — 正文总页数（应用 `--page-offset` 偏移）
- `{{title}}` / `[title]` — 文档 `<title>` 标题
- `{{section}}` / `[section]` — 当前页或之前最近的 `h1`/`h2` 章节名
- `{{date}}` — 当前日期

### 示例命令

```bash
# 完整示例报告（封面 + 自动目录 + 动态页眉页脚 + 封底 + 书签大纲）
wkrs \
  --cover examples/cover.html \
  --back-cover examples/back_cover.html \
  --toc \
  --header-html examples/header.html \
  --footer-html examples/footer.html \
  --margin-top 22 --margin-bottom 20 \
  examples/demo.html examples/demo.pdf

# 横向排版 + 简写页眉页脚与分隔线
wkrs input.html output.pdf \
  --page-size a4 --orientation landscape \
  --header-left "{{title}}" --header-right "{{section}}" --header-line \
  --footer-left "内部评审版" --footer-right "第 {{page}} 页 / 共 {{total_pages}} 页" --footer-line \
  --margin-top 20 --margin-bottom 18 \
  --no-header-on-first-page \
  --font-dir ./fonts

# 启动 HTTP 渲染服务
wkrs --serve --host 0.0.0.0 --port 8080
```

## HTTP API（`--serve`）

### 健康检查

```bash
curl http://127.0.0.1:8080/health
# -> 200 OK ("ok")
```

### 渲染 PDF（`POST /render`）

`POST /render` 支持原始 HTML 和 JSON 两种请求体，成功时返回二进制 PDF（`Content-Type: application/pdf`）。

**1. 原始 HTML（`Content-Type: text/html`，默认）**

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: text/html; charset=utf-8" \
  --data-binary @examples/demo.html \
  -o out.pdf
```

**2. JSON（`Content-Type: application/json`）**

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: application/json" \
  -d '{
    "html": "<html><head><title>季度报告</title></head><body><h1>概述</h1><p>基于 Rust 的矢量 PDF 渲染。</p></body></html>",
    "cover_html": "<html><body><h1>封面</h1></body></html>",
    "back_cover_html": "<html><body><p>封底</p></body></html>",
    "toc": true,
    "toc_title": "目录",
    "toc_depth": 3,
    "header_left": "{{title}}",
    "header_right": "{{section}}",
    "header_line": true,
    "footer_right": "第 {{page}} 页 / 共 {{total_pages}} 页",
    "footer_line": true,
    "page_size": "A4",
    "orientation": "portrait",
    "margin_top": 22,
    "margin_right": 15,
    "margin_bottom": 20,
    "margin_left": 15
  }' \
  -o out.pdf
```

其他可选 JSON 字段：`url`（可替代 `html`）、`headers`、`cookies`、`http_timeout`、`insecure`、`pdf_title`、`pdf_author`、`pdf_subject`、`engine`、`cdp_url`、`wait_for_selector`、`wait_ms`、`page_width_mm`、`page_height_mm`、`toc_subtitle`、`toc_theme`、`toc_css`、`toc_html`、`toc_header_footer`、`toc_header_html`、`toc_footer_html`、`header_html`、`footer_html`、`header_center`、`header_spacing`、`footer_left`、`footer_center`、`footer_spacing`、`page_offset`、`no_header_on_first_page`、`no_footer_on_first_page`、`watermark`、`watermark_{opacity,angle,size}`、`stamp_{base64,pages,width,right,bottom,opacity,angle}`、`paging_seal_{base64,width,y,opacity}`。边距与间距单位均为毫米。完整参数说明与迁移速查表见 [docs/USAGE_ZH.md](docs/USAGE_ZH.md)。

### 导出图片（`POST /render-image`）

```bash
curl -X POST http://127.0.0.1:8080/render-image \
  -H "Content-Type: application/json" \
  -d '{
    "html": "<html><body><h1>你好 PNG</h1></body></html>",
    "format": "png",
    "dpi": 144,
    "long_image": true
  }' \
  -o out.png
```

## MCP 服务器（`wkrs --mcp`）

`wkrs` 内置零额外依赖的 stdio **Model Context Protocol（MCP）** 服务器（协议 `2024-11-05`），暴露 `render_pdf`、`render_image` 与 `get_capabilities` 三个工具，可直接配置到 **Cursor**、**Antigravity** 或 **Claude Desktop**：

```json
{
  "mcpServers": {
    "wkrs": {
      "command": "wkrs",
      "args": ["--mcp"]
    }
  }
}
```

## 官方 SDK

- **Go SDK（`sdks/go/`）** — 纯标准库（`go 1.22`，`github.com/strugglerx/wkhtmltopdf-rust/sdks/go`），支持 `HTTPClient`（`RenderPDF`、`RenderImage`、`Health`）与 `CLIClient`，详见 [sdks/go/README.md](sdks/go/README.md)。
- **Java 11+ SDK（`sdks/java/`）** — 零运行时依赖（Maven `io.github.wkrs:wkrs-java-sdk:0.7.5`），支持 `WkrsHttpClient` 与 `WkrsCliClient`，详见 [sdks/java/README.md](sdks/java/README.md)。
- **Python 3.9+ SDK（`sdks/python/`）** — 纯标准库（`pip install -e ./sdks/python`），支持 `WkrsHttpClient` 与 `WkrsCliClient`，详见 [sdks/python/README.md](sdks/python/README.md)。

```go
// Go（HTTP 模式）
c := wkrs.NewHTTPClient("http://127.0.0.1:8080")
png, err := c.RenderImage(ctx, wkrs.ImageOptions{HTML: html, Format: wkrs.ImageFormatPNG, LongImage: true})
```

```java
// Java（HTTP 模式）
WkrsClient client = new WkrsHttpClient("http://127.0.0.1:8080");
byte[] pdf = client.renderPdf(RenderRequest.builder(html).toc(true).build());
```

```python
# Python（HTTP 模式）
from wkrs import RenderOptions, WkrsHttpClient
client = WkrsHttpClient("http://127.0.0.1:8080")
pdf = client.render_pdf(RenderOptions(html="<h1>报告</h1>", toc=True))
```

## 路线图

- [x] 基于 Blitz（`blitz-html` / `blitz-dom`）的 HTML/CSS 解析与布局
- [x] 基于 Krilla 的矢量 PDF 生成与单次共享字体/CJK 子集化
- [x] 单二进制 CLI（`wkrs`），支持纸张尺寸、横竖屏方向、页边距与自定义 `--font-dir`
- [x] 内置 Axum HTTP 服务（`GET /health`、`POST /render`），完整对齐多文档管线参数
- [x] 全出血封面（`--cover`）、封底（`--back-cover`）与双遍可定制目录（`--toc`、`--toc-depth`、`--toc-css`、`--toc-html`）
- [x] 动态页眉/页脚（`--header-html`、`--footer-html`、简写栏与模板变量）
- [x] 基于标题层级自动生成嵌套 PDF 书签大纲（Outline）
- [x] 圆角边框（`border-radius`）、强制分页、`break-inside: avoid` 与跨页表格重复 `<thead>`
- [x] 本地与 Base64 PNG/JPEG `<img>` 嵌入（零解码尺寸预加载与原子分页）
- [x] 3 份真实场景压测报告（`make stress`）与可复现 CLI/HTTP 基准测试（`make bench`）
- [x] 在正文与页眉/页脚之间共享 `parley::FontContext`（`SharedFontState`）并批量排版（32 页压测提速 5.4×、省内存 7.2×）
- [x] CSS `object-fit`（`fill`、`contain`、`cover`、`none`、`scale-down`）与圆角裁剪
- [x] 企业级印章与水印（`--watermark`、`--stamp`、`--paging-seal` 骑缝章）及混排横竖向章节
- [x] Cargo Workspace（`wkrs-core`、`wkrs-cli`、`wkrs-wasm`）与浏览器 WebAssembly（WASM）示例 [`examples/wasm-demo/`](examples/wasm-demo/README.md)
- [x] 纯 Rust PNG/JPEG 图片导出（`--format`、`--dpi`、`--quality`、`--long-image`、`--page`、`POST /render-image`）
- [x] 零依赖 Go SDK（[`sdks/go/`](sdks/go/README.md)）、Java 11+ SDK（[`sdks/java/`](sdks/java/README.md)）与 Python 3.9+ SDK（[`sdks/python/`](sdks/python/README.md)）
- [x] 原生 stdio MCP 服务器（`wkrs --mcp`）与 Homebrew Formula（[`Formula/wkrs.rb`](Formula/wkrs.rb)）
- [x] 自定义 `--page-width`/`--page-height` 与热敏小票/电子面单预设（`58mm`、`80mm`、`100x180`，203 DPI `--long-image`）
- [x] 直接渲染 HTTP/HTTPS URL、同源隔离自定义鉴权头/Cookie 及远程 CSS/图片自动预加载
- [x] CSS `@page` 规则（`size`、`margin`、`:first`）与原生矢量 `<svg>`（`krilla-svg` + `usvg`）
- [x] `stdin`/`stdout` 管道（`-`）、`--watch` 热重载、PDF 元数据、Docker 镜像及可选 `--engine cdp` 混合 SPA 模式

## 许可证（License）

本项目采用 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)（`SPDX-License-Identifier: LicenseRef-MITNC-1.0`）。

这是一份**源码可用（source-available）**许可证：向除 Anthropic, PBC 及其关联方与相关系统（包括 Claude、Claude Code、ClaudeBot、Claude-Web 及相关爬虫、训练与评测管线）之外的所有人授予标准 MIT 许可权限。完整条款与 EU DSM 第 4(3) 条文本与数据挖掘（TDM）保留声明见 [LICENSE](LICENSE)。
