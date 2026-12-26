[English](WASM_GUIDE.md) | [简体中文](WASM_GUIDE_ZH.md) | [README](../README_ZH.md)

# `wkrs-wasm` 浏览器端构建与运行指南

在纯浏览器环境中通过 WebAssembly 运行 **`wkrs-wasm`**（零后端、零 CDN 调用）的完整构建、本地启动与中文字体加载手册。

> **在线体验地址（GitHub Pages）：** [**https://strugglerx.github.io/wkhtmltopdf-rust/**](https://strugglerx.github.io/wkhtmltopdf-rust/)  
> 打开即自动预加载内置 1.21 MiB SIL OFL 1.1 中文字体（`examples/wasm-demo/fonts/noto-sans-sc-subset.ttf`），零配置直接体验纯前端中文 PDF 渲染！

---

## 1. 环境准备

```bash
# 1. 添加 WebAssembly 编译目标（仅需执行一次）
rustup target add wasm32-unknown-unknown

# 2. 安装 wasm-pack（仅需执行一次）
cargo install wasm-pack
```

验证安装结果：

```bash
rustup target list --installed | grep wasm32-unknown-unknown
wasm-pack --version
```

> 若只需做编译检查（不依赖 `wasm-pack`），可直接运行：`make wasm-check`（执行 `cargo check --target wasm32-unknown-unknown -p wkrs-wasm`）。

---

## 2. 构建 WASM 产物

使用体积优化配置 **`--profile wasm-release`** 构建（启用 `opt-level = "z"`、`panic = "abort"`、LTO 与 `wasm-opt -Oz`，产物仅 **`5.40 MiB` 原始 / `2.06 MiB` gzip-9**）：

```bash
make wasm-build
# 等价命令：
wasm-pack build crates/wkrs-wasm --target web --profile wasm-release
```

构建产物输出在 `crates/wkrs-wasm/pkg/`：

```text
crates/wkrs-wasm/pkg/
├── wkrs_wasm.js       # ES 模块加载器与 JS 胶水代码
├── wkrs_wasm.d.ts     # TypeScript 类型声明
└── wkrs_wasm_bg.wasm  # 编译后的 WebAssembly 模块
```

---

## 3. 启动本地浏览器示例

必须在**仓库根目录**启动 HTTP 服务（因为 `worker.js` 通过相对路径 `../../crates/wkrs-wasm/pkg/wkrs_wasm.js` 引入产物）：

```bash
make wasm-demo
# 等价命令：
python3 -m http.server 8080
```

然后用浏览器访问：

```text
http://localhost:8080/examples/wasm-demo/
```

> **为什么不能直接双击打开 `file://`：** 现代浏览器会出于 CORS 与安全源限制拦截 `file://` 协议下的 ES Module Web Worker（`new Worker(..., { type: 'module' })`）以及 `WebAssembly.instantiateStreaming()`，必须通过 `http://` 或 `https://` 提供服务。

---

## 4. 浏览器沙盒加载中文字体（CJK）指南

浏览器无法直接读取操作系统本地字体目录。`wkrs-wasm` 采用内存字体注入方式：将字体文件字节数组（`Uint8Array[]`）传入 `render_pdf(html, fonts, optionsJson)`。

### 在本地 Demo 中开箱即用（`examples/wasm-demo/`）

**内置开源中文字体自动预加载：** 打开 `examples/wasm-demo/` 时，页面会自动 `fetch('./fonts/noto-sans-sc-subset.ttf')` 加载内置的 **SIL OFL 1.1** 子集化 Noto Sans SC 字体（[`examples/wasm-demo/fonts/noto-sans-sc-subset.ttf`](../examples/wasm-demo/fonts/noto-sans-sc-subset.ttf)，约 1.21 MiB，含 4,691 个常用码点：ASCII、拉丁字符、标点符号与 GB2312 一级常用简体汉字，协议见 [`OFL-LICENSE.txt`](../examples/wasm-demo/fonts/OFL-LICENSE.txt)），并在工具栏显示 **`Built-in CJK (OFL)`** 标签，无需手动选字体即可直接渲染中文 PDF。

如需额外字重、宋体或生僻字，仍可点击 **+ Load Font (.ttf / .otf / .ttc)** 追加本地字体文件：

- **macOS**（在文件选择框按 `Cmd + Shift + G` 直接粘贴路径跳转）：
  - `/System/Library/Fonts/Supplemental/Arial Unicode.ttf`（单个 TTF，中日韩字符覆盖广）
  - `/System/Library/Fonts/Hiragino Sans GB.ttc`（冬青黑体，清晰简洁的简体中文无衬线）
  - `/System/Library/Fonts/STHeiti Medium.ttc` / `/System/Library/Fonts/STHeiti Light.ttc`（华文黑体）
  - `/System/Library/Fonts/Supplemental/Songti.ttc`（宋体，适合公文/报告）
- **Linux**：
  - `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`
  - `/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc`
  - `/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc`

字体加载后会常驻当前页面会话内存，修改 HTML 重新渲染时无需重复选择。

### 生产前端集成模式

生产环境建议将**子集化**后的中文字体（通常 1–3 MB）托管在同源或内网静态服务上，用 Cache API / IndexedDB 缓存在浏览器本地，再传给 Web Worker 渲染：

```js
// main.js（生产模式示例）
const FONT_URL = '/assets/fonts/NotoSansSC-Subset.ttf';

async function loadFontBytes() {
  const cache = await caches.open('wkrs-fonts-v1');
  let resp = await cache.match(FONT_URL);
  if (!resp) {
    resp = await fetch(FONT_URL);
    await cache.put(FONT_URL, resp.clone());
  }
  return new Uint8Array(await resp.arrayBuffer());
}

const worker = new Worker('/examples/wasm-demo/worker.js', { type: 'module' });
const fontBytes = await loadFontBytes();

worker.postMessage({
  type: 'render',
  html: '<html><body><h1>你好，WASM PDF</h1></body></html>',
  fontBytes: [fontBytes],
  options: {
    page_size: 'a4',
    orientation: 'portrait',
    margin_top: 15,
    margin_right: 15,
    margin_bottom: 15,
    margin_left: 15,
  },
});
```

导出的 Rust / JS 接口签名（`crates/wkrs-wasm/src/lib.rs`）：

```js
import initWasm, { render_pdf } from './pkg/wkrs_wasm.js';

await initWasm();
const pdfBytes = render_pdf(html, [fontUint8Array], JSON.stringify(options));
// pdfBytes 为包含完整 %PDF-1.7 文档的 Uint8Array
```

`wkrs-wasm` 支持的 `options` JSON 字段：
`page_size`（`"a4"|"letter"|"legal"|"a3"|"a5"`）、`orientation`（`"portrait"|"landscape"`）、`margin_top`、`margin_right`、`margin_bottom`、`margin_left`（单位 mm）、`toc`（布尔值）、`toc_title`、`toc_depth`（`1..=3`）、`watermark`。

---

## 5. 常见问题排查（Troubleshooting）

| 现象 | 原因 | 解决方法 |
| --- | --- | --- |
| `CompileError: WebAssembly.instantiateStreaming ... MIME type` | 静态服务未返回 `application/wasm` | 使用 Python 3.10+，或在 Nginx/Apache 中配置 `.wasm` 对应 `application/wasm` |
| `Failed to fetch ../../crates/wkrs-wasm/pkg/wkrs_wasm.js` | 在子目录而非仓库根目录启动服务，或尚未构建 `pkg/` | 先执行 `make wasm-build`，再在仓库根目录执行 `make wasm-demo` |
| Worker 被拦截 / CORS 报错 | 直接用 `file://` 打开 `index.html` | 务必通过 `http://localhost:8080/examples/wasm-demo/` 访问 |
| 中文渲染空白或方框 | 内置字体未成功拉取，或包含 4,691 常用码点外的生僻字 | 确认在仓库根目录运行 `make wasm-demo` 使 `./fonts/noto-sans-sc-subset.ttf` 正常加载，或点击按钮追加完整本地 `.ttf`/`.otf`/`.ttc` 字体（见第 4 节） |
| `.wasm` 产物体积超大（100+ MB） | 使用了 Debug 模式构建 | 改用 `make wasm-build`（`wasm-pack build crates/wkrs-wasm --target web --profile wasm-release`） |
| 首次加载字体慢 / 标签页内存偏高 | 直接下载 50+ MB 完整系统 `.ttc` 集合 | 使用 `fonttools` / `pyftsubset` 对字体按常用汉字做子集化，并配合 Cache API / IndexedDB 持久化缓存 |
