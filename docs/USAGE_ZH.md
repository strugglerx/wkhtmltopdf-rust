[English](USAGE.md) | [简体中文](USAGE_ZH.md) | [README](../README_ZH.md)

# `wkrs` 使用指南

**`wkrs`**（`wkhtmltopdf-rust`）安装、参数配置、样式定制与 HTTP 服务部署的完整参考手册。

---

## 1. 快速开始与安装

### 环境要求

- Rust stable 工具链（`2024` edition）

### 构建、安装与验证

```bash
# 构建优化后的 Release 二进制（LTO + codegen-units=1 + strip）
make release

# 查看 Release 二进制体积（target/release/wkrs，约 11 MB）
make size

# 安装 wkrs 到 Cargo bin 目录（~/.cargo/bin）
make install
# 等价命令：cargo install --path crates/wkrs-cli --bin wkrs --force

# 或通过 Homebrew Formula 安装（macOS 与 Linux）
brew install --formula ./Formula/wkrs.rb

# 渲染完整示例报告（封面 + 目录 + 动态页眉页脚 + 封底）
make demo
```

`make demo` 实际执行的完整命令为：

```bash
wkrs \
  --cover examples/cover.html \
  --back-cover examples/back_cover.html \
  --toc \
  --header-html examples/header.html \
  --footer-html examples/footer.html \
  --margin-top 22 \
  --margin-bottom 20 \
  examples/demo.html \
  examples/demo.pdf
```

生成的 `examples/demo.pdf` 为 6 页 A4 矢量 PDF：
1. 第 1 页：全出血封面（`examples/cover.html`）
2. 第 2 页：自动生成的目录页（点划线 + 与正文严格对齐的页码）
3. 第 3–5 页：多章节正文（动态页眉/页脚、圆角卡片、跨页重复 `<thead>` 表格与嵌套 PDF 书签）
4. 第 6 页：全出血封底（`examples/back_cover.html`）

---

## 2. 完整 CLI 参数参考

```text
wkrs [OPTIONS] [INPUT] [OUTPUT]
```

### 输入与输出

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `<INPUT>` | — | 正文输入 HTML 文件路径、`http(s)://` URL 或 `-`（从 `stdin` 读取；未指定 `--serve` 时必填） |
| `<OUTPUT>` | — | 输出 PDF/图片文件路径或 `-`（向 `stdout` 输出二进制字节；未指定 `--serve` 时必填，会自动创建父目录） |

### 多文档组装（封面 / 封底 / 目录）

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--cover <HTML_FILE>` | — | 封面 HTML 文件路径（置于正文前，全出血、零边距、无页眉/页脚） |
| `--back-cover <HTML_FILE>` | — | 封底 HTML 文件路径（置于正文后，全出血、零边距、无页眉/页脚） |
| `--toc` | `false` | 基于 `h1`–`h3` 标题自动生成目录页 |
| `--toc-title <STRING>` | `目录` | 自动生成目录顶部的标题文本 |
| `--toc-subtitle <STRING>` | — | 目录标题下方可选副标题（默认不输出，绝不注入多余的 `"CONTENTS"`） |
| `--toc-theme <THEME>` | `word` | 内置目录主题：`word`（默认）、`modern`、`classic`、`executive` 或 `minimal` |
| `--toc-depth <1..=3>` | `3` | 纳入目录的最大标题层级（`1`、`2` 或 `3`） |
| `--toc-css <CSS_FILE>` | — | 追加到目录主题 `<style>` 之后的自定义 CSS 文件（配合 `--toc-html` 时注入 `</head>` 前） |
| `--toc-html <HTML_FILE>` | — | 自定义目录 HTML 模板文件，支持 `{{toc_title}}`、`{{toc_subtitle}}` 与 `{{toc_items}}` 占位符 |
| `--toc-header-footer` | `false` | 在目录页同时渲染页眉与页脚（`{{section}}` 取目录标题） |
| `--toc-header-html <HTML_FILE>` | — | 目录页专用页眉 HTML（指定后自动在目录页启用页眉） |
| `--toc-footer-html <HTML_FILE>` | — | 目录页专用页脚 HTML（指定后自动在目录页启用页脚） |

### 动态页眉与页脚

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--header-html <HTML_FILE>` | — | 自定义重复页眉 HTML 文件（优先级高于 `--header-{left,center,right}`） |
| `--footer-html <HTML_FILE>` | — | 自定义重复页脚 HTML 文件（优先级高于 `--footer-{left,center,right}`） |
| `--header-left <TEXT>` | — | 简写三栏页眉左侧文本 |
| `--header-center <TEXT>` | — | 简写三栏页眉居中文本 |
| `--header-right <TEXT>` | — | 简写三栏页眉右侧文本 |
| `--header-line` | `false` | 在简写页眉下方绘制水平分隔线（`1px solid #cbd5e1`） |
| `--header-spacing <MM>` | `4.0` | 页眉与正文区域之间的间距（毫米） |
| `--footer-left <TEXT>` | — | 简写三栏页脚左侧文本 |
| `--footer-center <TEXT>` | — | 简写三栏页脚居中文本 |
| `--footer-right <TEXT>` | — | 简写三栏页脚右侧文本 |
| `--footer-line` | `false` | 在简写页脚上方绘制水平分隔线（`1px solid #cbd5e1`） |
| `--footer-spacing <MM>` | `4.0` | 正文区域与页脚之间的间距（毫米） |
| `--page-offset <N>` | `0` | 显示页码的整数偏移量（同时作用于 `{{page}}`、`[page]` 与目录页码） |
| `--no-header-on-first-page` | `false` | 在正文第一页隐藏页眉 |
| `--no-footer-on-first-page` | `false` | 在正文第一页隐藏页脚 |

### 企业级水印、公章与骑缝章

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--watermark <TEXT>` | — | 正文页倾斜平铺文字水印 |
| `--watermark-opacity <0..1>` | `0.12` | 水印透明度 |
| `--watermark-angle <DEG>` | `-35.0` | 水印旋转角度（支持负角） |
| `--watermark-size <PT>` | `28.0` | 水印字号（pt） |
| `--stamp <PNG_FILE>` | — | 透明背景 PNG 公章图片路径 |
| `--stamp-pages <SPEC>` | `last` | 盖章目标页：`last`、`first`、`all` 或页码/区间如 `1,3,5-7` |
| `--stamp-width <MM>` | `42.0` | 公章宽度（毫米） |
| `--stamp-right <MM>` | `24.0` | 公章距页面右边缘距离（毫米） |
| `--stamp-bottom <MM>` | `24.0` | 公章距页面底边缘距离（毫米） |
| `--stamp-opacity <0..1>` | `0.9` | 公章透明度 |
| `--stamp-angle <DEG>` | `-6.0` | 公章旋转角度 |
| `--paging-seal <PNG_FILE>` | — | 跨页**骑缝章** PNG，自动垂直切片并贴齐正文右边缘 |
| `--paging-seal-width <MM>` | `42.0` | 骑缝章未切片原始总宽度（毫米） |
| `--paging-seal-y <0..1>` | `0.5` | 骑缝章在右边缘的垂直居中比例（`0.0` 顶部 – `1.0` 底部） |
| `--paging-seal-opacity <0..1>` | `0.9` | 骑缝章透明度 |

### 图片导出（`wkhtmltoimage` 替代）

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--format <FMT>` | 自动识别 | 输出格式：`pdf`、`png` 或 `jpeg`（默认按输出后缀推断，兜底为 `pdf`） |
| `--dpi <DPI>` | `144.0` | PNG/JPEG 导出分辨率（`144` = 2× Retina） |
| `--quality <1..=100>` | `88` | JPEG 压缩质量 |
| `--png-compression <MODE>` | `fast` | PNG 3 通道 RGB 压缩与滤波模式（`fast`、`balanced`、`best`） |
| `--long-image` | `false` | 将整份 HTML 导出为无分页连续长图 |
| `--page <N>` | — | 仅导出指定的 1-based 页码（多页且未指定时输出 `stem-1.png`、`stem-2.png`...） |

### 页面尺寸与字体

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--page-size <SIZE>` | `a4` | 纸张尺寸：`a4`、`letter`、`legal`、`a3`、`a5`、`58mm`（`58×210 mm`）、`80mm`（`80×297 mm`）、`100x180`（`100×180 mm`） |
| `--page-width <MM>` | — | 自定义页面宽度（毫米，覆盖 `--page-size` 宽度） |
| `--page-height <MM>` | — | 自定义页面高度（毫米，覆盖 `--page-size` 高度） |
| `--orientation <ORI>` | `portrait` | 页面方向：`portrait`（纵向）或 `landscape`（横向） |
| `--margin-top <MM>` | `15.0` | 上边距（毫米） |
| `--margin-right <MM>` | `15.0` | 右边距（毫米） |
| `--margin-bottom <MM>` | `15.0` | 下边距（毫米） |
| `--margin-left <MM>` | `15.0` | 左边距（毫米） |
| `--font-dir <DIR>` | — | 额外字体目录（递归扫描 `.ttf`、`.otf`、`.ttc`、`.otc`，优先级高于系统字体） |

### HTTP/HTTPS URL 输入与远程资源抓取

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-H, --custom-header <KEY:VALUE>` | — | 自定义 HTTP 请求头（可重复；别名 `--header`），**仅**发送到同源 URL |
| `--cookie <COOKIE>` | — | 自定义 HTTP `Cookie` 条目（可重复，如 `sid=abc`），**仅**发送到同源 URL |
| `--http-timeout <SECS>` | `15` | 抓取远程 URL 与子资源的超时时间（秒） |
| `--insecure` | `false` | 允许内网 HTTPS 自签名证书 |

### PDF 元数据、热重载与混合 CDP 引擎

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--pdf-title <TEXT>` | HTML `<title>` | PDF 文档元数据 `/Title` |
| `--pdf-author <TEXT>` | — | PDF 文档元数据 `/Author` |
| `--pdf-subject <TEXT>` | — | PDF 文档元数据 `/Subject` |
| `--watch` | `false` | 每 500ms 轮询输入及关联模板文件改动并自动重新渲染 |
| `--engine <MODE>` | `native` | 渲染引擎：`native`（默认纯 Rust Blitz+Krilla）或 `cdp`（无头 Chrome JS/ECharts 混合水合） |
| `--cdp-url <WS_URL>` | 自动拉起 | `--engine cdp` 模式下连接的 Chrome DevTools WebSocket 或 HTTP 地址 |
| `--wait-for-selector <CSS>` | — | `--engine cdp` 模式下等待 CSS 选择器出现后再抓取 DOM |
| `--wait-ms <MS>` | `500` | `--engine cdp` 模式下页面/选择器就绪后的额外等待毫秒数 |

### HTTP 与 MCP 服务

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--serve` | `false` | 以常驻 Axum HTTP 渲染服务模式运行 |
| `--mcp` | `false` | 以 stdio JSON-RPC 2.0 MCP 服务器模式运行（协议 `2024-11-05`，与 `--serve` 互斥） |
| `--host <HOST>` | `127.0.0.1` | `--serve` 模式监听地址 |
| `--port <PORT>` | `8080` | `--serve` 模式监听端口 |

---

## 3. 页眉、页脚与模板变量

自定义 HTML 模板（`--header-html` / `--footer-html`）与简写参数（`--header-*` / `--footer-*`）均会在每一页正文渲染前执行变量替换，同时兼容 Mustache（`{{var}}`）与 `wkhtmltopdf`（`[var]`）两种占位符格式：

| 变量 | `wkhtmltopdf` 别名 | 含义 |
| --- | --- | --- |
| `{{page}}` | `[page]` | 当前正文页码（从 1 开始 + `--page-offset`） |
| `{{total_pages}}` | `[topage]` | 正文总页数（+ `--page-offset`） |
| `{{title}}` | `[title]` | 正文 HTML `<title>` 标签文本 |
| `{{section}}` | `[section]` | 当前页首个出现的 `h1`/`h2` 标题，若本页无标题则沿用上一页最近的 `h1`/`h2` |
| `{{date}}` | — | 当前日期字符串 |

> **边距提示：** 当页眉或页脚可用高度（`margin_top - header_spacing` 或 `margin_bottom - footer_spacing`）小于 `8pt`（约 `2.8mm`）时，对应页眉/页脚会被跳过渲染。建议使用 `--margin-top 22 --margin-bottom 20` 搭配默认 `4mm` 间距，确保视觉呼吸感充足。

### 方式一：简写参数

```bash
wkrs report.html report.pdf \
  --header-left "{{title}}" \
  --header-right "{{section}}" \
  --header-line \
  --footer-left "机密文件 · 内部评审版" \
  --footer-right "第 {{page}} 页 / 共 {{total_pages}} 页" \
  --footer-line \
  --margin-top 22 --margin-bottom 20
```

简写参数会自动生成三栏 Flexbox 横条（`.chrome-bar` 包含 `.chrome-left`、`.chrome-center`、`.chrome-right`）。

### 方式二：自定义 HTML 模板

`header.html`（节选自 `examples/header.html`）：

```html
<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <style>
    * { box-sizing: border-box; }
    body { margin: 0; font-size: 10px; color: #64748b; }
    .hdr {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding-bottom: 5px;
      border-bottom: 1px solid #cbd5e1;
    }
    .hdr-left { font-weight: 700; color: #1e3a8a; }
  </style>
</head>
<body>
  <div class="hdr">
    <span class="hdr-left">{{title}}</span>
    <span>{{section}}</span>
  </div>
</body>
</html>
```

`footer.html`（节选自 `examples/footer.html`）：

```html
<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <style>
    * { box-sizing: border-box; }
    body { margin: 0; font-size: 10px; color: #64748b; }
    .ftr {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding-top: 5px;
      border-top: 1px solid #cbd5e1;
    }
  </style>
</head>
<body>
  <div class="ftr">
    <span>机密文件 · {{date}}</span>
    <span>第 {{page}} 页 / 共 {{total_pages}} 页</span>
  </div>
</body>
</html>
```

---

## 4. 自定义目录样式（`--toc`、`--toc-theme`、`--toc-subtitle`、`--toc-header-footer`、`--toc-css`、`--toc-html`）

`wkrs` 采用双遍管线：先完成正文排版分页并提取所有 `h1`–`h3` 标题及其精确页码（`page + page_offset`），再渲染目录页并插入封面与正文之间。同时会自动向最终 PDF 写入嵌套书签大纲（`h1` → `h2` → `h3`），跳转目标严格对应物理页索引。

### 5 套内置目录主题（`--toc-theme`）

| 主题 | 风格说明 |
| --- | --- |
| `word` *（默认）* | 经典 Microsoft Word / 中文正式报告风 — 居中黑体粗标题、无多余横幅/色块/胶囊、纯黑墨色层级、真实矢量点划线（`StrokeDash`）、右对齐页码 |
| `modern` | 现代商务编辑风 — 标题左侧靛蓝竖条与细分隔线、深蓝一级标题、点划线与强调色页码 |
| `classic` | 传统出版/公文书卷风 — 居中标题配双横线、沉稳深墨层级与经典点划线 |
| `executive` | 年度报告/高管汇报风 — 深海军蓝标题横幅（仅含标题与可选 `--toc-subtitle`）、柔和底纹一级章条与圆角页码胶囊 |
| `minimal` | 瑞士极简画廊风 — 大留白、超细发丝线、无点划线、清爽右对齐数字 |

传入 `--toc-header-footer`（或目录专用 `--toc-header-html` / `--toc-footer-html`）即可在目录页同步渲染页眉与页脚（其中 `{{section}}` 自动取 `--toc-title`，`{{page}}`/`{{total_pages}}` 按目录页计数）。

### 默认目录 CSS 类名表

通过 `--toc-css custom-toc.css` 可在任意内置主题之上继续覆盖以下样式类：

| 类名 | 作用 |
| --- | --- |
| `.toc-header` | 目录顶部标题与可选副标题容器 |
| `.toc-title` | 目录主标题 `<h1>`（由 `--toc-title` 控制） |
| `.toc-subtitle` | 可选副标题（仅在传入 `--toc-subtitle` 时渲染） |
| `.toc-row` | 单条目录项的 Flex 容器 |
| `.lvl-1` | `<h1>` 目录项修饰类 |
| `.lvl-2` | `<h2>` 目录项修饰类（一级缩进） |
| `.lvl-3` | `<h3>` 目录项修饰类（二级缩进） |
| `.toc-label` | 标题文本（`flex-shrink: 0`） |
| `.toc-leader` | 真实矢量点划线引导符（`flex: 1; border-bottom: 1pt dotted ...`） |
| `.toc-page` | 右侧对齐页码（`flex-shrink: 0`） |

示例 `custom-toc.css`：

```css
.toc-header { border-bottom-color: #0f766e; }
.toc-kicker { color: #0d9488; }
.toc-row.lvl-1 { color: #115e59; }
.toc-leader { border-bottom-style: dashed; border-bottom-color: #5eead4; }
.toc-page { color: #0f766e; font-weight: 700; }
```

```bash
wkrs --toc --toc-title "报告目录" --toc-depth 2 --toc-css custom-toc.css report.html report.pdf
```

### 自定义目录 HTML 模板（`--toc-html`）

提供包含 `{{toc_title}}` 和 `{{toc_items}}` 占位符的完整 HTML 模板：

```html
<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <style>
    body { font-family: sans-serif; color: #0f172a; }
    .toc-row { display: flex; align-items: baseline; margin: 6px 0; }
    .lvl-2 { padding-left: 20px; color: #334155; }
    .toc-leader { flex: 1; border-bottom: 1px dotted #cbd5e1; margin: 0 8px; }
    .toc-page { font-weight: 700; }
  </style>
</head>
<body>
  <h1>{{toc_title}}</h1>
  <div class="my-toc">{{toc_items}}</div>
</body>
</html>
```

若同时传入 `--toc-html` 与 `--toc-css`，`--toc-css` 的内容会被包裹在 `<style>...</style>` 中并插入到 `</head>` 之前（无 `</head>` 时则前置拼接）。

---

## 5. 全出血封面与封底编写指南

文档分段装配顺序固定为：

```text
[封面 Cover] -> [目录 TOC] -> [正文 Body] -> [封底 Back Cover]
```

- `--cover` 与 `--back-cover` 均采用**零边距全出血排版**，且**不会**渲染页眉或页脚。
- 封面和封底不会影响正文的 `{{page}}` / `{{total_pages}}` 页码显示，也不会偏移目录页码。
- PDF 书签大纲会自动叠加封面与目录所占的物理页数，精准跳转到对应正文标题位置。
- 制作满版深色/渐变背景时，请设置 `html, body { margin: 0; padding: 0; }`，并让根容器高度匹配纸张尺寸。完整范例请参考 [`examples/cover.html`](../examples/cover.html) 与 [`examples/back_cover.html`](../examples/back_cover.html)。

---

## 6. CSS、分页与中文字体最佳实践

### 分页控制

- **强制分页**：使用 `page-break-before: always;` 或 `break-before: page;` 让新章节从新页面顶部开始。
- **避免元素跨页被切断**：对卡片、提示框、图表或表格行设置 `break-inside: avoid;`。
- **跨页表格自动重复表头**：标准 `<table><thead><tr>...</tr></thead><tbody>...</tbody></table>` 在跨页拆分时会自动在新页顶部重复绘制 `<thead>`。
- **行级保护**：正文文本行以及 `h1`–`h3`、`tr`、`td`、`th` 不会被从中间横切。

### 现代布局、图片嵌入与视觉样式

- **Flexbox 与 Grid**：底层基于 `stylo` + `taffy` + `parley`，支持 Flexbox 与 CSS Grid（`grid-template-columns`、`gap`），适合构建 KPI 指标卡、仪表盘、横向条形图与页眉页脚。
- **圆角边框**：`border-radius` 会渲染为原生矢量三次贝塞尔曲线，同时支持填充/描边盒体（卡片、胶囊徽章、提示框、进度条）以及 `<img>` 圆角裁剪。
- **位图图片（`<img>`）**：原生支持 PNG 与 JPEG：
  - **本地相对/绝对路径**：`<img src="assets/banner.png">`（基于输入 HTML 所在目录 `base_dir` 解析）。
  - **Base64 Data URI**：`<img src="data:image/jpeg;base64,...">`（支持 `image/png`、`image/jpeg`、`image/jpg`）。
  - 排版前直接解析 PNG `IHDR` / JPEG `SOF` 头获取固有宽高，即使不写 `width`/`height` 属性也能保持正确宽高比。
  - 原生支持 CSS `object-fit`（`fill`、`contain`、`cover`、`none`、`scale-down`），并按外层盒体（含 `border-radius`）裁剪。
  - 图片作为**原子不可分割块**参与分页（绝不跨页切片），并通过 Krilla XObject 缓存实现跨页复用去重。

### 混排纵向 / 横向章节

在同一个 HTML 中通过 `<section data-orientation="landscape">` 与 `<section data-orientation="portrait">` 即可实现 PDF 中途自动切换页面方向：

```html
<section data-orientation="portrait">
  <h1>一、执行摘要</h1>
  <p>纵向 A4 章节...</p>
</section>

<section data-orientation="landscape">
  <h1>附录 A：财务与 SLA 矩阵</h1>
  <table><!-- 9 列宽表格 --></table>
</section>

<section data-orientation="portrait">
  <h1>二、审批与签章</h1>
  <p>纵向 A4 结尾签章页...</p>
</section>
```

页眉与页脚会自动按页面方向分组批量排版，横向页可获得满宽横向页眉/页脚。

### 企业级水印、公章与骑缝章示例

在一次渲染中同时叠加倾斜平铺水印、透明红色公章与右边缘对齐骑缝章：

```bash
wkrs \
  --toc \
  --header-html examples/header.html \
  --footer-html examples/footer.html \
  --margin-top 22 --margin-bottom 20 \
  --watermark "星辰架构 · 机密评审版" \
  --stamp examples/assets/official_seal.png \
  --stamp-pages last \
  --stamp-width 42 --stamp-right 34 --stamp-bottom 88 \
  --paging-seal examples/assets/official_seal.png \
  --paging-seal-width 42 --paging-seal-y 0.5 \
  examples/report_enterprise_mixed.html \
  examples/report_enterprise_mixed.pdf
```

- **骑缝章切片**：将原图按正文页数做 100% 覆盖、无间隙无重叠的 `[x0..x1)` 垂直切片，贴齐每一页右边缘。
- **封面与目录隔离**：水印、公章与骑缝章仅作用于正文页，封面、封底与目录页保持干净。

### 热敏小票与电子面单（`58mm`、`80mm`、`100x180` 及自定义尺寸）

`wkrs` 支持通过 `--page-width` / `--page-height`（单位毫米）指定任意纸张尺寸，并内置 POS 热敏小票与快递电子面单预设：

- `58mm`（`58 × 210 mm`）— 58mm 窄幅热敏小票卷纸
- `80mm`（`80 × 297 mm`）— 80mm 标准餐饮/零售热敏小票卷纸
- `100x180`（`100 × 180 mm`）— 标准一联电子快递面单

搭配 `--long-image --dpi 203` 可直接导出按内容高度自动裁切的 203 DPI 热敏打印位图（80mm 宽度精确为 `639 px`，无尾部空白浪费）：

```bash
# 导出 80mm 餐饮小票 203 DPI 位图（等价于 `make demo-receipt`）
wkrs \
  --page-size 80mm \
  --margin-top 4 --margin-right 4 --margin-bottom 4 --margin-left 4 \
  --long-image --dpi 203 \
  examples/receipt_80mm.html examples/receipt_80mm.png

# 自定义 100×150 mm 物流标签 PDF
wkrs --page-width 100 --page-height 150 --margin-top 3 --margin-right 3 --margin-bottom 3 --margin-left 3 label.html label.pdf
```

### 直接渲染 HTTP/HTTPS URL 与同源凭证隔离

`INPUT` 以及 `--cover`、`--back-cover`、`--header-html`、`--footer-html`、`--toc-css`、`--toc-html`、`--toc-header-html`、`--toc-footer-html`、`--stamp`、`--paging-seal` 均支持直接传入 `http://` 或 `https://` URL（底层采用纯 Rust `reqwest` + `rustls-tls`，`wkrs-core` 保持零网络依赖）：

```bash
# 直接渲染带鉴权的内网报表 URL（支持自定义 Header、Cookie 与自签名证书）
wkrs \
  https://intranet.corp.local/reports/q4 \
  q4.pdf \
  -H "Authorization: Bearer $TOKEN" \
  --cookie "session_id=abc123" \
  --http-timeout 20 \
  --insecure \
  --toc
```

- **自动远程资源水合**：自动抓取外部 `<link rel="stylesheet">` 并内联为 `<style>`，同时预抓取正文、封面、页眉与页脚中的远程 `<img src="...">`（按 URL 自动去重）。
- **严格同源凭证隔离**：重定向按跳手动校验（最多 10 跳），仅当目标与页面同源（`scheme + host + port`）时才附加自定义 `headers`/`cookies`，绝不将鉴权 Token 泄露给第三方 CDN 或跨源跳转目标。

### CSS `@page` 规则与原生矢量 `<svg>`

- **`@page` 样式规则**：可直接在 HTML `<style>` 中声明纸张尺寸、方向与页边距（显式传入 CLI/JSON 参数时优先生效）：
  ```css
  @page { size: A4 landscape; margin: 14mm 16mm; }
  @page :first { margin: 0; }
  ```
  支持命名预设（`A4`、`A3`、`A5`、`Letter`、`Legal`、`58mm`、`80mm`、`100x180`）、`portrait`/`landscape`、`mm`/`cm`/`in`/`pt`/`px` 显式宽高及 1–4 值边距简写。
- **原生矢量 `<svg>`**：内联 `<svg>...</svg>`、`<img src="logo.svg">` 与 `data:image/svg+xml` 均通过 `krilla-svg` + `usvg` 直绘为 PDF 矢量路径（无限缩放锐利无锯齿，跨页原子保护）。示例见 [`examples/svg_and_page_demo.html`](../examples/svg_and_page_demo.html)。

### `stdin`/`stdout` 管道（`-`）、`--watch` 与 `--engine cdp` 混合模式

```bash
# Unix 管道：从 stdin 读入 HTML -> 向 stdout 输出纯净 PDF 二进制（日志统一走 stderr）
echo '<h1>管道输出 PDF</h1><p>纯 Rust 渲染</p>' | wkrs - - > piped.pdf

# 模板热重载开发（自动监听正文、封面、页眉页脚、目录与印章文件变更）
wkrs --watch --cover examples/cover.html --toc examples/demo.html examples/demo.pdf

# 面向 Vue / React / ECharts 动态页面的混合 CDP 模式（自动转换 <canvas> 后无缝叠加封面/目录/水印/公章）
wkrs \
  --engine cdp \
  --wait-for-selector ".echarts-ready" \
  --wait-ms 800 \
  --toc --watermark "内部评审" \
  https://app.internal/dashboard dashboard.pdf
```

使用 `--engine cdp` 且未指定 `--cdp-url` 时，`wkrs` 会自动拉起无头 Chrome/Chromium（CLI 模式下单次运行后销毁；`--serve` HTTP 模式下通过 `SharedCdpPool` 懒加载常驻复用，每次请求创建独立标签页并在结束/报错时严格调用 `Target.closeTarget` 关闭，服务退出时按子进程 PID 精确清理），等待 `--wait-for-selector` + `--wait-ms` 并将 `<canvas>` 图表转为内联 PNG，随后将水合后的完整 DOM 送入 `wkrs-core`，完整保留 `--cover`、`--toc`、`--watermark`、`--stamp` 与 `--paging-seal` 能力。

### Docker 容器部署

```bash
# 构建精简多阶段镜像（debian:bookworm-slim + 内置 SIL OFL 1.1 中文字体）
docker build -t wkrs .

# 启动 8080 端口 HTTP 渲染服务（非 root 运行，已预配置 --font-dir）
docker run --rm -p 8080:8080 wkrs
```

### 浏览器 / WebAssembly（`crates/wkrs-wasm`）

`wkrs-core` 可在无系统字体依赖下直接编译至浏览器 WebAssembly（WASM）。零 CDN 浏览器 Web Worker 示例见 [`examples/wasm-demo/README.md`](../examples/wasm-demo/README.md)：

```bash
# 检查 WASM 目标编译
make wasm-check

# 构建浏览器包并启动本地静态服务
wasm-pack build crates/wkrs-wasm --target web
python3 -m http.server 8080
# 打开 http://localhost:8080/examples/wasm-demo/
```

导出的 JS 函数签名：

```js
render_pdf(html, fonts, optionsJson) // -> Uint8Array
```

> **HTTP 模式提示：** 通过 `POST /render` 提交 HTML 时没有本地输入目录上下文，建议直接内联 `data:image/png;base64,...` 或 `data:image/jpeg;base64,...` Data URI。

### 压测报告与基准测试

项目内置 3 份真实场景压测报告（`examples/report_images.html`、`examples/report_financial_landscape.html` 与 32 页 `examples/report_stress.html`），并提供可复现的 CLI/HTTP 耗时与峰值 RSS 基准脚本：

```bash
# 渲染全部 3 份压测报告 PDF
make stress

# 运行可复现基准测试（CLI 场景 A–D 取 3 次中位数 + 热态 HTTP 场景 E）
make bench
# 也可直接传参执行脚本
TRIALS=5 HTTP_REQS=20 ./scripts/bench.sh
```

### CJK 中文字体配置

- 自动发现系统已安装字体。
- 在精简 Linux 容器环境中，还会检查 `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`、`/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc`、`/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc` 等回退路径（macOS 下包含 `/System/Library/Fonts/{Hiragino Sans GB,STHeiti Medium,STHeiti Light}.ttc`）。
- 使用 `--font-dir ./fonts` 可递归加载自定义 `.ttf`、`.otf`、`.ttc`、`.otc` 字体文件，且优先级高于系统字体。
- 封面、目录、正文、页眉、页脚、封底共享同一个 `KrillaFontCache`，每种字体在整个 PDF 中仅执行一次子集化。

---

## 7. 内置 HTTP 服务（`--serve`）

启动服务时设置的纸张/边距/字体目录会作为默认配置（JSON 请求中可按次覆盖）：

```bash
wkrs --serve --host 0.0.0.0 --port 8080 --font-dir ./fonts
```

### `GET /health`

返回 `200 OK`，响应体为纯文本 `ok`。

```bash
curl http://127.0.0.1:8080/health
```

### `POST /render`

`POST /render` 成功时返回 `200 OK` 及二进制 PDF（`Content-Type: application/pdf`）。非法 JSON、非 UTF-8 请求体、缺少 `html`/`url` 或无效 URL 返回 `400 Bad Request`；上游 URL 抓取失败返回 `502 Bad Gateway`；渲染异常返回 `500 Internal Server Error`。

### `POST /render-image`

直接将 HTML/CSS 导出为 PNG 或 JPEG（`200 OK`，`Content-Type: image/png` 或 `image/jpeg`）。支持原始 `text/html`（默认 144 DPI PNG）或 `application/json`（字段：`html` 或 `url`、`headers`、`cookies`、`http_timeout`、`insecure`、`engine`、`cdp_url`、`wait_for_selector`、`wait_ms`、`format` `"png"|"jpeg"`、`dpi`、`quality` `1..=100`、`long_image`、`page`、`page_size` 含 `"58mm"`/`"80mm"`/`"100x180"`、`page_width_mm`、`page_height_mm`、`orientation`、`margin_{top,right,bottom,left}`）。

```bash
curl -X POST http://127.0.0.1:8080/render-image \
  -H "Content-Type: application/json" \
  -d '{"html":"<html><body><h1>快照</h1></body></html>","format":"jpeg","dpi":144,"quality":90,"long_image":true}' \
  -o snapshot.jpg
```

### MCP 服务器（`wkrs --mcp`）

`wkrs --mcp` 启动基于换行分隔 JSON-RPC 2.0 的 stdio MCP 服务（协议 `2024-11-05`，所有日志严格输出到 `stderr`）。可直接配置在 **Cursor**、**Antigravity** 或 **Claude Desktop**：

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

暴露的 3 个 MCP 工具：
- `render_pdf` — 将 `html` 或 `url` 渲染并写入 `output_path`（支持封面/目录/页眉页脚/水印/元数据/CDP 模式），返回 `{ path, bytes, pages, elapsed_ms }`。
- `render_image` — 将 `html` 或 `url` 导出为 PNG/JPEG 并写入 `output_path`（支持 `dpi`、`quality`、`long_image`、`page`、热敏预设），返回 `{ paths, bytes, pages, elapsed_ms }`。
- `get_capabilities` — 返回支持的纸张尺寸、热敏/面单预设、5 套目录主题、模板变量、输出格式与引擎模式。

### 官方 SDK

- **Go SDK**：[`sdks/go/`](../sdks/go/README.md)（`github.com/strugglerx/wkhtmltopdf-rust/sdks/go`，Go 1.22+，纯标准库）
- **Java 11+ SDK**：[`sdks/java/`](../sdks/java/README.md)（`io.github.wkrs:wkrs-java-sdk:0.7.0`，零运行时依赖）
- **Python 3.9+ SDK**：[`sdks/python/`](../sdks/python/README.md)（`pip install -e ./sdks/python`，Python 3.9+，零第三方依赖）

#### 模式一：原始 HTML（`Content-Type: text/html`，默认）

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: text/html; charset=utf-8" \
  --data-binary @examples/demo.html \
  -o output.pdf
```

#### 模式二：完整 JSON 请求（`Content-Type: application/json`）

至少提供 `html` 或 `url` 之一，其余均为可选字段：

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `html` | `string` | `null` | 正文 HTML 字符串（未提供 `url` 时必填） |
| `url` | `string` | `null` | 远程 `http(s)://` URL，自动抓取页面并预加载远程 CSS/图片 |
| `headers` | `object`（`map<string,string>`） | `null` | 自定义 HTTP 请求头，仅发送到同源 URL |
| `cookies` | `string[]` | `null` | 自定义 HTTP Cookie 列表，仅发送到同源 URL |
| `http_timeout` | `u64`（秒） | `15` | 抓取远程 URL 与资源的超时时间 |
| `insecure` | `bool` | `false` | 是否允许内网 HTTPS 自签名证书 |
| `pdf_title` | `string` | HTML `<title>` | PDF 文档元数据 `/Title` |
| `pdf_author` | `string` | `null` | PDF 文档元数据 `/Author` |
| `pdf_subject` | `string` | `null` | PDF 文档元数据 `/Subject` |
| `engine` | `string` | `"native"` | `"native"`（纯 Rust）或 `"cdp"`（无头 Chrome JS 混合水合） |
| `cdp_url` | `string` | `null` | `engine: "cdp"` 模式下的 Chrome DevTools 地址 |
| `wait_for_selector` | `string` | `null` | `engine: "cdp"` 模式下等待的 CSS 选择器 |
| `wait_ms` | `u64`（ms） | `500` | `engine: "cdp"` 模式下的额外等待毫秒数 |
| `cover_html` | `string` | `null` | 全出血封面 HTML |
| `back_cover_html` | `string` | `null` | 全出血封底 HTML |
| `toc` | `bool` | `false` | 是否启用自动目录 |
| `toc_title` | `string` | `"目录"` | 目录标题文本 |
| `toc_subtitle` | `string` | `null` | 目录标题下方可选副标题 |
| `toc_theme` | `string` | `"word"` | 内置目录主题：`"word"`、`"modern"`、`"classic"`、`"executive"`、`"minimal"` |
| `toc_depth` | `u8`（`1..=3`） | `3` | 目录最大标题层级（限制在 `1..=3`） |
| `toc_css` | `string` | `null` | 追加到目录主题样式表之后的自定义 CSS |
| `toc_html` | `string` | `null` | 自定义目录 HTML 模板（`{{toc_title}}`、`{{toc_subtitle}}`、`{{toc_items}}`） |
| `toc_header_footer` | `bool` | `false` | 是否在目录页同时渲染页眉与页脚 |
| `toc_header_html` | `string` | `null` | 目录页专用页眉 HTML |
| `toc_footer_html` | `string` | `null` | 目录页专用页脚 HTML |
| `header_html` | `string` | `null` | 自定义页眉 HTML 模板 |
| `footer_html` | `string` | `null` | 自定义页脚 HTML 模板 |
| `header_left` | `string` | `null` | 简写页眉左侧文本 |
| `header_center` | `string` | `null` | 简写页眉居中文本 |
| `header_right` | `string` | `null` | 简写页眉右侧文本 |
| `header_line` | `bool` | `false` | 简写页眉下方是否绘制分隔线 |
| `header_spacing` | `f32`（mm） | `4.0` | 页眉与正文间距 |
| `footer_left` | `string` | `null` | 简写页脚左侧文本 |
| `footer_center` | `string` | `null` | 简写页脚居中文本 |
| `footer_right` | `string` | `null` | 简写页脚右侧文本 |
| `footer_line` | `bool` | `false` | 简写页脚上方是否绘制分隔线 |
| `footer_spacing` | `f32`（mm） | `4.0` | 正文与页脚间距 |
| `page_offset` | `i32` | `0` | 显示页码偏移量 |
| `no_header_on_first_page` | `bool` | `false` | 正文第一页隐藏页眉 |
| `no_footer_on_first_page` | `bool` | `false` | 正文第一页隐藏页脚 |
| `watermark` | `string` | `null` | 倾斜平铺文字水印 |
| `watermark_opacity` | `f32` | `0.12` | 水印透明度（`0.0..=1.0`） |
| `watermark_angle` | `f32` | `-35.0` | 水印旋转角度 |
| `watermark_size` | `f32`（pt） | `28.0` | 水印字号（pt） |
| `stamp_base64` | `string` | `null` | 透明 PNG 公章（纯 Base64 或 `data:` URI） |
| `stamp_pages` | `string` | `"last"` | 盖章目标页（`last`、`first`、`all`、`1,3-5`） |
| `stamp_width` | `f32`（mm） | `42.0` | 公章宽度 |
| `stamp_right` | `f32`（mm） | `24.0` | 距右边缘距离 |
| `stamp_bottom` | `f32`（mm） | `24.0` | 距底边缘距离 |
| `stamp_opacity` | `f32` | `0.9` | 公章透明度 |
| `stamp_angle` | `f32` | `-6.0` | 公章旋转角度 |
| `paging_seal_base64` | `string` | `null` | 骑缝章 PNG（纯 Base64 或 `data:` URI） |
| `paging_seal_width` | `f32`（mm） | `42.0` | 未切片总宽度 |
| `paging_seal_y` | `f32` | `0.5` | 右边缘垂直居中比例（`0.0..=1.0`） |
| `paging_seal_opacity` | `f32` | `0.9` | 骑缝章透明度 |
| `page_size` | `string` | 服务端默认值 | `"A4"`、`"Letter"`、`"Legal"`、`"A3"`、`"A5"`、`"58mm"`、`"80mm"`、`"100x180"`（不区分大小写） |
| `page_width_mm` | `f32`（mm） | `null` | 自定义页面宽度（毫米，覆盖 `page_size` 宽度） |
| `page_height_mm` | `f32`（mm） | `null` | 自定义页面高度（毫米，覆盖 `page_size` 高度） |
| `orientation` | `string` | 服务端默认值 | `"portrait"` 或 `"landscape"` |
| `margin_top` | `f32`（mm） | 服务端默认值 | 上边距 |
| `margin_right` | `f32`（mm） | 服务端默认值 | 右边距 |
| `margin_bottom` | `f32`（mm） | 服务端默认值 | 下边距 |
| `margin_left` | `f32`（mm） | 服务端默认值 | 左边距 |

示例请求：

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: application/json" \
  -d '{
    "html": "<html><head><title>年度报告</title></head><body><h1>1. 摘要</h1><p>由 wkrs 渲染生成。</p></body></html>",
    "cover_html": "<html><body style=\"margin:0;background:#0f172a;color:#fff;padding:80px;\"><h1>年度报告</h1></body></html>",
    "back_cover_html": "<html><body style=\"margin:0;background:#0f172a;color:#94a3b8;padding:80px;\"><p>感谢阅读</p></body></html>",
    "toc": true,
    "toc_title": "目录",
    "toc_depth": 2,
    "header_left": "{{title}}",
    "header_right": "{{section}}",
    "header_line": true,
    "footer_left": "机密文件",
    "footer_right": "第 {{page}} 页 / 共 {{total_pages}} 页",
    "footer_line": true,
    "page_size": "A4",
    "orientation": "portrait",
    "margin_top": 22,
    "margin_right": 15,
    "margin_bottom": 20,
    "margin_left": 15
  }' \
  -o report.pdf
```

---

## 8. `wkhtmltopdf` → `wkrs` 迁移速查表

| `wkhtmltopdf` | `wkrs` | 说明 |
| --- | --- | --- |
| `wkhtmltopdf in.html out.pdf` | `wkrs in.html out.pdf` | 位置参数直接兼容 |
| `cover cover.html` | `--cover cover.html` | 改为选项标志，全出血且无页眉页脚 |
| *（需外部工具合并）* | `--back-cover back.html` | 原生支持全出血封底追加 |
| `toc` | `--toc` | 内置双遍目录与嵌套 PDF 书签 |
| `--toc-header-text "标题"` | `--toc-title "标题"` | 设置目录顶部 `<h1>` 标题 |
| `--xsl-style-sheet toc.xsl` | `--toc-css toc.css` / `--toc-html toc.html` | 用标准 CSS/HTML 替代 XSLT |
| `--toc-level-indentation` | `--toc-css`（`.lvl-2`、`.lvl-3`） | 直接用 CSS `padding-left` 控制 |
| `--header-html h.html` | `--header-html h.html` | 支持 `{{var}}` 与 `[var]` 占位符 |
| `--footer-html f.html` | `--footer-html f.html` | 支持 `{{var}}` 与 `[var]` 占位符 |
| `--header-left/center/right` | `--header-left/center/right` | 同名参数 |
| `--footer-left/center/right` | `--footer-left/center/right` | 同名参数 |
| `--header-line` / `--footer-line` | `--header-line` / `--footer-line` | 同名参数 |
| `--header-spacing` / `--footer-spacing` | `--header-spacing` / `--footer-spacing` | 单位毫米（默认 `4.0`） |
| `--page-offset N` | `--page-offset N` | 同名参数 |
| `--page-size A4` | `--page-size a4` | 支持 `a4`、`letter`、`legal`、`a3`、`a5` |
| `--orientation Landscape` | `--orientation landscape` | `portrait` 或 `landscape` |
| `-T/-R/-B/-L`（`--margin-*`） | `--margin-top/right/bottom/left` | 单位毫米（默认 `15.0`） |
| `[page]` / `[topage]` | `{{page}}` / `{{total_pages}}`（或 `[page]` / `[topage]`） | 两种写法均支持 |
| `[title]` / `[section]` | `{{title}}` / `{{section}}`（或 `[title]` / `[section]`） | 两种写法均支持 |
| *（需额外封装 HTTP 服务）* | `--serve --host 0.0.0.0 --port 8080` | 内置 Axum HTTP 服务 |
