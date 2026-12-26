# wkhtmltopdf-rust (`wkrs`) v0.1.0

Pure-Rust HTML/CSS to Vector PDF & Image rendering engine — a lightweight, modern replacement for `wkhtmltopdf` and `wkhtmltoimage` with **zero Chromium and zero Qt WebKit**.

纯 Rust 编写的 HTML/CSS 转矢量 PDF 与高清图片渲染引擎，零无头浏览器、单二进制交付，面向企业级报表、电子合同与浏览器端 WebAssembly 场景。

---

## Highlights / 核心亮点

- **Zero Headless Browser / 零无头浏览器**：Single native binary (`wkrs`, LTO + strip), fast cold starts, low memory footprint.
- **Modern CSS Layout (Blitz) / 现代 CSS 排版**：Flexbox, CSS Grid, HTML tables (`border-collapse: collapse`, `colspan`/`rowspan`, automatic repeating `<thead>`), rounded corners (`border-radius`), `page-break-before: always`, `break-inside: avoid`.
- **Vector PDF & CJK Subsetting (Krilla) / 矢量 PDF 与中文字体子集化**：Crisp selectable text (ToUnicode CMap), single-pass shared font subsetting, recursive `--font-dir` discovery.
- **Full Report Pipeline / 完整企业报告管线**：Full-bleed `--cover` & `--back-cover`, two-pass `--toc` (customizable via `--toc-title`, `--toc-depth`, `--toc-css`, `--toc-html`) + nested `/Outlines` PDF bookmarks, batched running headers/footers (`{{page}}`/`{{total_pages}}`/`{{section}}`/`[page]`/`[topage]`), and mid-document mixed Portrait/Landscape (`<section data-orientation="landscape|portrait">`).
- **Enterprise Overlays / 企业水印、公章与骑缝章**：Tiled diagonal watermarks (`--watermark*`), transparent RGBA PNG official red stamps (`--stamp*`), and right-edge sliced cross-page paging seals / 骑缝章 (`--paging-seal*`).
- **Image Export (`wkhtmltoimage` Replacement) / 图片导出**：Pure-Rust PNG & JPEG export (`hayro` + `jpeg-encoder`) with `--format`, `--dpi` (2× Retina), `--quality`, continuous `--long-image`, `--page`, and `POST /render-image`.
- **Built-in Axum HTTP Service & Official SDKs / 内置 HTTP 服务与多语言 SDK**：`--serve` (`GET /health`, `POST /render`, `POST /render-image`), pure-stdlib Go 1.22+ SDK (`sdks/go/`), and zero-runtime-dep Java 11+ SDK (`sdks/java/`).
- **Browser WebAssembly / 浏览器端 WASM**：`crates/wkrs-wasm` compiles cleanly to `wasm32-unknown-unknown`, paired with a zero-CDN Web Worker demo (`examples/wasm-demo/`) auto-preloading a 1.21 MiB SIL OFL 1.1 Noto Sans SC subset font.

---

## Benchmark Highlights (Apple M1 Pro · macOS 15.8.3 · `rustc 1.99.1`)

| Case | Scenario | Pages | PDF Size | Median Wall Time | Peak RSS |
| --- | --- | ---: | ---: | ---: | ---: |
| **A** | `examples/demo.html` (Cover + TOC + 3 body + Back Cover) | 6 | 219.7 KB | **81.2 ms** | **192.9 MB** |
| **B** | `examples/report_images.html` (Local PNG + Base64 JPEG + CSS Grid) | 2 | 204.0 KB | **68.1 ms** | **116.6 MB** |
| **C** | `examples/report_financial_landscape.html` (Landscape A4, 96-row table) | 5 | 103.2 KB | **68.6 ms** | **120.7 MB** |
| **D** | `examples/report_stress.html` (32p: Cover + 2p TOC + 294 rows + 14 imgs + Back) | 32 | 413.5 KB | **207.5 ms** *(5.4× faster)* | **216.2 MB** *(7.2× less)* |
| **E** | Warm HTTP `--serve` (`POST /render` JSON, 6p `demo.html`, 10 reqs) | 6 | 219.7 KB | **46.0 ms avg** *(p95 48.2 ms)* | **207.5 MB** |

---

## Release Artifacts / 发布产物

| Platform / Target | Artifact | Notes |
| --- | --- | --- |
| **Linux x86_64** | `wkrs-v0.1.0-x86_64-unknown-linux-gnu.tar.gz` | Native `wkrs` CLI + HTTP server |
| **macOS Apple Silicon (arm64)** | `wkrs-v0.1.0-aarch64-apple-darwin.tar.gz` | Native `wkrs` CLI + HTTP server |
| **macOS Intel (x86_64)** | `wkrs-v0.1.0-x86_64-apple-darwin.tar.gz` | Native `wkrs` CLI + HTTP server |
| **Windows x86_64** | `wkrs-v0.1.0-x86_64-pc-windows-msvc.zip` | Native `wkrs.exe` CLI + HTTP server |
| **Browser WebAssembly** | `wkrs-wasm-v0.1.0.tar.gz` | `crates/wkrs-wasm/pkg/` ES module bundle |
| **Checksums** | `SHA256SUMS.txt` | SHA-256 verification for all archives |

---

## Quick Start / 快速上手

```bash
# Verify archive checksum
sha256sum -c SHA256SUMS.txt --ignore-missing

# Convert HTML to vector PDF with Cover, TOC, Header/Footer & Back Cover
./wkrs \
  --cover examples/cover.html \
  --back-cover examples/back_cover.html \
  --toc \
  --header-html examples/header.html \
  --footer-html examples/footer.html \
  --margin-top 22 --margin-bottom 20 \
  examples/demo.html examples/demo.pdf

# Export 2x Retina continuous PNG long-image
./wkrs --long-image --dpi 144 examples/report_images.html report.png

# Start persistent HTTP rendering service
./wkrs --serve --host 0.0.0.0 --port 8080
```

### Documentation / 完整文档

- [README (English)](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/README.md) · [中文说明](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/README_ZH.md)
- [Usage Guide](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/docs/USAGE.md) · [使用指南](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/docs/USAGE_ZH.md)
- [WASM Browser Guide](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/docs/WASM_GUIDE.md) · [WASM 浏览器指南](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/docs/WASM_GUIDE_ZH.md)
- [Go SDK](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/sdks/go/README.md) · [Java SDK](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/sdks/java/README.md)

**License / 许可证**: [MIT + NO CLAUDE License (MITNC-1.0)](https://github.com/strugglerx/wkhtmltopdf-rust/blob/v0.1.0/LICENSE) (`LicenseRef-MITNC-1.0`)
