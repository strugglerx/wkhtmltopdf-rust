[English](README.md) | [简体中文](README_ZH.md)

# wkhtmltopdf-rust (`wkrs`)

[![License: MIT-NoClaude (MITNC-1.0)](https://img.shields.io/badge/License-MIT--NoClaude%20(MITNC--1.0)-red.svg)](LICENSE)
[![CI](https://github.com/strugglerx/wkhtmltopdf-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/strugglerx/wkhtmltopdf-rust/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/strugglerx/wkhtmltopdf-rust)](https://github.com/strugglerx/wkhtmltopdf-rust/releases)
[![WASM Playground](https://img.shields.io/badge/Live%20Demo-WASM%20Playground-0ea5e9.svg)](https://strugglerx.github.io/wkhtmltopdf-rust/)

A pure-Rust HTML/CSS to vector PDF rendering engine designed as a lightweight, modern replacement for `wkhtmltopdf`.

No Chromium. No Qt WebKit. No headless browser process overhead.

> **Live Demo & Docs:** [**Try WASM Playground Online**](https://strugglerx.github.io/wkhtmltopdf-rust/) · [Usage Guide (English)](docs/USAGE.md) · [使用指南（中文）](docs/USAGE_ZH.md) · [WASM Browser Guide](docs/WASM_GUIDE.md) · [Changelog](CHANGELOG.md)

## Visual Showcase

*All preview images below were rendered directly by `wkrs` itself (`--format jpeg --dpi 120 --quality 88`) with zero headless browser.*

<table>
  <tr>
    <td align="center" width="33%">
      <img src="docs/assets/preview_cover.jpg" alt="Executive Full-Bleed Cover" width="100%" /><br/>
      <sub><b>Full-Bleed Cover</b><br/>Zero margins · rounded KPI cards · crisp CJK</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_toc.jpg" alt="Automatic Table of Contents" width="100%" /><br/>
      <sub><b>Two-Pass Auto-TOC</b><br/>Indented h1–h3 · dot-leaders · exact page numbers</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_body.jpg" alt="Flexbox KPI Cards and Collapsed Table" width="100%" /><br/>
      <sub><b>Flexbox, Bar Chart &amp; Tables</b><br/>Single-line <code>border-collapse</code> · dynamic chrome</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="33%">
      <img src="docs/assets/preview_landscape.jpg" alt="Auto-Switched Landscape Table with Watermark and Paging Seal" width="100%" /><br/>
      <sub><b>Mixed Portrait → Landscape A4</b><br/>9-col wide table · repeating <code>&lt;thead&gt;</code> · watermark · 骑缝章</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_seal.jpg" alt="Portrait Signature Page with Official Red Seal" width="100%" /><br/>
      <sub><b>Official Red Seal &amp; Paging Seal</b><br/>Transparent RGBA PNG stamp · <code>--stamp-pages last</code></sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_receipt.jpg" alt="80mm POS Thermal Receipt Preview" width="72%" /><br/>
      <sub><b>80mm POS Thermal Receipt</b><br/><code>--page-size 80mm --long-image --dpi 203</code> · auto-trimmed roll</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="33%">
      <img src="docs/assets/preview_svg_page.jpg" alt="CSS @page Landscape and Native Vector SVG Charts" width="100%" /><br/>
      <sub><b>CSS <code>@page</code> + Vector <code>&lt;svg&gt;</code></b><br/><code>krilla-svg</code> inline bar/donut charts &amp; QR matrix</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_receipt_ack.jpg" alt="Electronic Filing Receipt with Official Seal" width="100%" /><br/>
      <sub><b>Electronic Filing Receipt</b><br/><code>examples/receipt_ack.html</code> · red stamp + vector QR</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/assets/preview_poster.jpg" alt="120x210mm Promo Poster Long-Image" width="76%" /><br/>
      <sub><b>Activity Promo Poster</b><br/><code>--page-width 120 --long-image</code> · SVG gradient wave</sub>
    </td>
  </tr>
</table>

## Why `wkrs`?

### Quantified Comparison

| Dimension | `wkrs` (Pure Rust) | Legacy `wkhtmltopdf` (QtWebKit) | Headless Chromium / Puppeteer / Gotenberg |
| --- | --- | --- | --- |
| **Deployment & Footprint** | Single **~15 MB** native binary (PDF + PNG/JPEG, zero browser) | Archived/unmaintained QtWebKit + brittle `.so` / Xvfb deps | **300–500 MB** Chromium binary + system font/GL libs |
| **Modern CSS** | Native **Flexbox, CSS Grid, `border-radius`, `object-fit`, `border-collapse`, repeating `<thead>`** | Legacy WebKit — no modern Flexbox/Grid | Full browser CSS |
| **Speed & Peak RSS** | **81.2 ms** cold CLI (6p) · **46.0 ms** warm HTTP (`--serve`) · **207.5 ms / 216.2 MB Peak RSS** on 32p 294-row stress test | Slow cold start, crashes on complex modern pages | Multi-second cold start, **300 MB–1 GB+** per browser tab/pool |
| **Zero-Server Browser Mode** | **`5.40 MiB` raw / `2.06 MiB` `gzip -9`** WebAssembly runs locally in a Web Worker | Not supported | Not supported |
| **Enterprise Report Pipeline** | Built-in Word-style Auto-TOC + PDF Outlines, full-bleed Cover/Back-Cover, mixed Portrait/Landscape, Watermark + Official Red Stamp + Paging Seal (骑缝章), PNG/JPEG `--long-image`, Go & Java SDKs | Partial XSLT TOC; no native seals, mixed orientation, or SDKs | Requires custom glue code + external PDF merge tools |

### Ideal Use Cases

1. **High-concurrency microservices & Kubernetes billing/SaaS reports** — replace heavy Chromium sidecars with a single `wkrs --serve` binary (`46.0 ms` warm average) to slash container RAM and tail latency.
2. **Enterprise, finance, bidding & e-contract archiving** — assemble full-bleed covers, Word-style Auto-TOC with PDF bookmarks, mid-document Landscape wide tables, transparent RGBA official red stamps, and cross-page paging seals (骑缝章) in one pass.
3. **Privacy-sensitive & air-gapped client-side PDF generation (WASM)** — render medical records, academic transcripts, or insurance policies inside a browser Web Worker (`2.06 MiB` gzip-9) with zero server compute and zero sensitive data leaving the user's device.
4. **POS thermal receipts, shipping labels & HTML-to-image sharing** — render pixel-accurate `58mm` / `80mm` POS rolls (`--long-image --dpi 203`), `100×180 mm` express waybills, custom `--page-width`/`--page-height` tickets, and 2× Retina PNG/JPEG posters as a pure-Rust `wkhtmltoimage` replacement.
5. **Drop-in migration for Go / Java / legacy `wkhtmltopdf` stacks** — ships native `linux-amd64` / `linux-arm64` / macOS / Windows binaries alongside zero-dependency Go 1.22+ and Java 11+ SDKs.

## Highlights

- **Zero headless browser**: Compiles to a single standalone native binary (`wkrs`, **~15 MB** stripped LTO with full PDF + PNG/JPEG rasterizer; `15.4 MiB` at v0.1.0, trimmed to `14.4 MiB` in v0.2.x) with fast cold starts and low memory usage.
- **Image export (`wkhtmltoimage` replacement)**: Pure-Rust PNG & JPEG rasterization (`hayro` + `jpeg-encoder`) supporting `--dpi`, `--quality`, continuous `--long-image`, single `--page`, and `POST /render-image`.
- **Official Go, Java & Python SDKs**: Zero-dependency stdlib Go SDK ([`sdks/go/`](sdks/go/README.md)), zero-runtime-dep Java 11+ SDK ([`sdks/java/`](sdks/java/README.md)), and zero-dependency Python 3.9+ SDK ([`sdks/python/`](sdks/python/README.md)) covering both HTTP and CLI modes.
- **Native MCP Server (`wkrs --mcp`)**: Built-in stdio Model Context Protocol server (`render_pdf`, `render_image`, `get_capabilities`) for AI coding agents and desktop assistants (Cursor, Antigravity, Claude Desktop).
- **Modern CSS layout via Blitz**: Parses HTML/CSS with [`blitz-html`](https://crates.io/crates/blitz-html) and [`blitz-dom`](https://crates.io/crates/blitz-dom) (powered by `stylo`, `taffy`, and `parley`) for Flexbox, Grid, CSS `@page` (`size`, `margin`, `:first`), native vector `<svg>` (`krilla-svg` + `usvg`), rounded corners (`border-radius`), forced page breaks (`page-break-before: always` / `break-before: page`), `break-inside: avoid`, and automatic repeating `<thead>` across pages.
- **Developer & SPA workflows**: Supports Unix `stdin`/`stdout` pipes (`wkrs - -`), `--watch` live reload, PDF metadata (`--pdf-title`/`--pdf-author`/`--pdf-subject`), a production multi-stage `Dockerfile`, and optional `--engine cdp` hybrid mode for dynamic Vue / React / ECharts pages.
- **Vector PDF & CJK subsetting via Krilla**: Emits crisp, selectable vector PDFs using [`krilla`](https://crates.io/crates/krilla) with shared single-pass font subsetting (including TTF/OTF/TTC collections for CJK text) and real nested PDF outline bookmarks.
- **Native multi-document report pipeline**: Combines a full-bleed `--cover`, two-pass `--toc` (5 built-in themes: `word` default, `modern`, `classic`, `executive`, `minimal`, plus `--toc-subtitle`, `--toc-header-footer`, `--toc-depth`, `--toc-css`, `--toc-html`), dynamic running headers/footers, mixed Portrait/Landscape sections (`<section data-orientation="landscape|portrait">`), body content, and full-bleed `--back-cover` into one PDF document.
- **Enterprise overlays & seals**: Built-in diagonal tiled text watermarks (`--watermark`), transparent PNG official stamps (`--stamp` with `--stamp-pages last|first|all|1,3-5`), and cross-page paging seals / 骑缝章 (`--paging-seal` sliced flush along the right edge of body pages).
- **HTTP/HTTPS URL input & remote assets**: Render live URLs directly (`wkrs https://... out.pdf`) with `-H` / `--custom-header`, `--cookie`, `--http-timeout`, and `--insecure`, automatically inlining remote stylesheets and preloading remote images with **strict same-origin credential isolation** (auth headers/cookies never leak to third-party CDNs or cross-origin redirects).
- **WebAssembly & built-in HTTP service**: Compiles to Browser WebAssembly (`crates/wkrs-wasm` + zero-CDN live browser playground at [**strugglerx.github.io/wkhtmltopdf-rust**](https://strugglerx.github.io/wkhtmltopdf-rust/) with auto-loaded 1.21 MiB SIL OFL 1.1 CJK font; see [WASM Guide](docs/WASM_GUIDE.md)) and ships a persistent Axum HTTP server (`--serve`, `POST /render`, `POST /render-image`, `GET /health`) with full feature parity.

## Architecture (Cargo Workspace)

![wkrs Pure-Rust Architecture](docs/assets/architecture.svg)

```text
crates/
├── wkrs-core/             # Platform-agnostic HTML/CSS -> Vector PDF library
│   └── src/
│       ├── lib.rs         # Core crate exports
│       ├── types.rs       # PageSize, Orientation, Margins, RenderOptions, IR
│       ├── engine/
│       │   ├── mod.rs     # Public engine façade
│       │   ├── css_page.rs# CSS @page { size; margin; } & @page :first parser
│       │   ├── fonts.rs   # SharedFontState, system/--font-dir & in-memory fonts
│       │   ├── images.rs  # PNG/JPEG header sizing, Base64, object-fit rect math
│       │   ├── svg.rs     # Inline <svg> & data:image/svg+xml vector parser (usvg)
│       │   ├── layout.rs  # Blitz HTML/CSS layout -> DisplayList IR & h1~h3 anchors
│       │   ├── paginate.rs# Line/row/image-safe pagination & repeating <thead>
│       │   ├── chrome.rs  # Batched running header/footer templating
│       │   ├── overlay.rs # Watermark, official stamp & PNG-sliced paging seal (骑缝章)
│       │   ├── pdf.rs     # Pure Krilla vector PDF + SVG + metadata + /Outlines writer
│       │   └── raster.rs  # Pure-Rust Hayro PNG/JPEG rasterizer
│       └── pipeline/
│           ├── mod.rs     # Unified render_document() pipeline
│           ├── toc.rs     # Two-pass h1~h3 TOC builder & active section tracker
│           └── merge.rs   # Mixed-orientation section splitter & segment assembler
├── wkrs-cli/              # Native `wkrs` binary + Axum HTTP server
│   └── src/
│       ├── lib.rs         # CLI crate exports
│       ├── main.rs        # Thin tracing init, stdin/stdout, --watch & mode dispatch
│       ├── cli.rs         # clap CLI arguments
│       ├── fetch.rs       # Pure-Rust rustls HTTP/HTTPS fetcher & same-origin asset hydration
│       ├── cdp.rs         # Optional --engine cdp Chrome WebSocket SPA/canvas hydrator
│       ├── mcp.rs         # Native stdio JSON-RPC 2.0 MCP server (wkrs --mcp)
│       └── server.rs      # Axum HTTP server (GET /health, POST /render, POST /render-image)
└── wkrs-wasm/             # Browser WebAssembly cdylib (`render_pdf`)
    └── src/
        └── lib.rs         # wasm-bindgen entrypoint (zero system-font dependency)
```

## Quick Start

### Prerequisites

- Rust stable toolchain (edition `2024`)

### Build & Run Showcase Demo

The `examples/` directory ships a complete multi-page Chinese enterprise report suite: `cover.html`, `back_cover.html`, `header.html`, `footer.html`, and `demo.html`.

```bash
# Build debug binary
make build

# Render full showcase PDF (cover + TOC + header/footer + back cover -> examples/demo.pdf)
make demo

# Build optimized release binary (LTO + strip) and inspect its size
make release
make size

# Install wkrs into your Cargo bin directory
make install

# Install via Homebrew Formula (macOS arm64/amd64 & Linux amd64/arm64)
brew install --formula ./Formula/wkrs.rb

# Or build & run via Docker (includes built-in SIL OFL 1.1 CJK font)
docker build -t wkrs .
docker run --rm -p 8080:8080 wkrs
```

Run `make help` to list all available targets (`build`, `release`, `demo`, `demo-image`, `demo-receipt`, `demo-safety`, `demo-ack`, `demo-poster`, `stress`, `bench`, `wasm-check`, `wasm-build`, `wasm-demo`, `serve`, `check`, `test`, `fmt`, `lint`, `size`, `install`, `clean`).

## Supported CSS & Media Matrix

| Category | Supported Features |
| --- | --- |
| **Layout** | CSS Flexbox, CSS Grid (`grid-template-columns`, `gap`), HTML Tables (column widths, borders, zebra striping, automatic repeating `<thead>` across pages) |
| **Visuals** | Rounded corners (`border-radius` on cards, badges, progress bars, image clip paths), background fills, per-side borders, box/text colors |
| **Images (`<img>`), SVG & Remote Assets** | Local relative/absolute PNG/JPEG/SVG, inline `<svg>` & `data:image/svg+xml` vector paths (`krilla-svg` + `usvg`), Base64 PNG/JPEG, remote `http(s)://` URLs with same-origin auth isolation, CSS `object-fit` (`fill`, `contain`, `cover`, `none`, `scale-down`), atomic unbreakable image/SVG pagination |
| **Pagination & Assembly** | CSS `@page` (`size`, `margin`, `:first`), line-safe & row-safe slicing, `page-break-before: always` / `break-before: page`, `break-inside: avoid`, mixed Portrait/Landscape sections (`<section data-orientation="landscape|portrait">`), custom `--page-width`/`--page-height` & `58mm`/`80mm`/`100x180` thermal presets, full-bleed `--cover` & `--back-cover`, two-pass `--toc` (`--toc-theme word\|modern\|classic\|executive\|minimal`, `--toc-subtitle`, `--toc-header-footer`, `--toc-title`/`--toc-depth`/`--toc-css`/`--toc-html`), real `dotted`/`dashed` CSS borders, PDF metadata (`/Title`, `/Author`, `/Subject`), nested `/Outlines` PDF bookmarks |
| **Developer & SPA Hybrid** | `stdin`/`stdout` pipes (`-`), `--watch` hot reload, multi-stage `Dockerfile`, optional `--engine cdp` (`--cdp-url`, `--wait-for-selector`, `--wait-ms`) for Vue / React / ECharts `<canvas>` hydration |
| **Enterprise Overlays** | Tiled diagonal text watermarks (`--watermark*`), transparent PNG official red stamps (`--stamp*`), cross-page paging seals / 骑缝章 (`--paging-seal*`) |
| **Headers & Footers** | Batched dynamic `--header-html`/`--footer-html` & shorthand 3-column bars (`{{page}}`, `{{total_pages}}`, `{{title}}`, `{{section}}`, `{{date}}`, `[page]`, `[topage]`, `[title]`, `[section]`) |
| **Image Export** | Pure-Rust PNG/JPEG rasterization (`--format`, `--dpi`, `--quality`, `--long-image`, `--page`, `POST /render-image`) |
| **Official SDKs** | Go 1.22+ ([`sdks/go/`](sdks/go/README.md), pure stdlib) · Java 11+ ([`sdks/java/`](sdks/java/README.md), zero runtime deps) · Python 3.9+ ([`sdks/python/`](sdks/python/README.md), pure stdlib) |
| **AI / MCP Integration** | Native stdio MCP server (`wkrs --mcp`: `render_pdf`, `render_image`, `get_capabilities`) |
| **Typography & Targets** | System + `--font-dir` recursive TTF/OTF/TTC/OTC discovery, automatic CJK subsetting with ToUnicode CMap, native CLI/HTTP + WebAssembly (`crates/wkrs-wasm`, `5.40 MiB` raw / `2.06 MiB` gzip-9 `.wasm`) |

## Benchmarks & Stress Test Results

![wkrs Benchmark Report](docs/assets/benchmark.svg)

Measured on **Apple M1 Pro · macOS 15.8.3 (arm64) · `rustc 1.99.1`** with `./target/release/wkrs` (**11.34 MiB** / `11,889,872` bytes, `lto = true`, `codegen-units = 1`, `strip = true`, `SharedFontState` + batched chrome layout). CLI cases report the median of 3 runs via `/usr/bin/time -l`.

| Case | Scenario | Pages | PDF Size | Median Wall Time | Peak RSS |
| --- | --- | ---: | ---: | ---: | ---: |
| **A** | `examples/demo.html` (Cover + TOC + 3 body + Back Cover) | 6 | 219.7 KB | **81.2 ms** *(was 188.6 ms)* | **192.9 MB** *(was 293.0 MB)* |
| **B** | `examples/report_images.html` (Local PNG + Base64 JPEG + CSS Grid) | 2 | 204.0 KB | **68.1 ms** *(was 126.6 ms)* | **116.6 MB** *(was 168.5 MB)* |
| **C** | `examples/report_financial_landscape.html` (Landscape A4, 96-row table) | 5 | 103.2 KB | **68.6 ms** *(was 214.7 ms)* | **120.7 MB** *(was 320.0 MB)* |
| **D** | `examples/report_stress.html` (32p: Cover + 2p TOC + 294 rows + 14 imgs + Back) | 32 | 413.5 KB | **207.5 ms** *(was 1,119.5 ms — **5.4× faster**)* | **216.2 MB** *(was 1,551.6 MB — **7.2× less**)* |
| **E** | Warm HTTP `--serve` (`POST /render` JSON, 6p `demo.html`, 10 reqs after warmup) | 6 | 219.7 KB | **46.0 ms avg** *(45.9 ms med / 48.2 ms p95 / 44.2 ms min)* | **207.5 MB** *(server)* |

Reproduce locally:

```bash
make stress   # Render report_images.pdf, report_financial_landscape.pdf, report_stress.pdf
make bench    # Run ./scripts/bench.sh (Cases A–E)
```

## CLI Usage

```text
wkrs [OPTIONS] [INPUT] [OUTPUT]
```

### Options

| Option | Default | Description |
| --- | --- | --- |
| `<INPUT>` | — | Input HTML file path, `http(s)://` URL, or `-` for `stdin` (required unless `--serve` is set) |
| `<OUTPUT>` | — | Output PDF/image file path or `-` for `stdout` (required unless `--serve` is set) |
| `--cover <HTML_FILE>` | — | Full-bleed cover HTML file prepended before body (zero margins, no header/footer) |
| `--back-cover <HTML_FILE>` | — | Full-bleed back cover HTML file appended after body (zero margins, no header/footer) |
| `--toc` | `false` | Generate an automatic Table of Contents from `h1`–`h3` headings |
| `--toc-title <STRING>` | `目录` | Title displayed at the top of the generated Table of Contents |
| `--toc-subtitle <STRING>` | — | Optional subtitle rendered below the TOC title (off by default; zero unsolicited `"CONTENTS"` kicker) |
| `--toc-theme <THEME>` | `word` | Built-in TOC theme: `word` (default), `modern`, `classic`, `executive`, `minimal` |
| `--toc-depth <1..=3>` | `3` | Maximum heading depth included in the Table of Contents (`1`..=`3`) |
| `--toc-css <CSS_FILE>` | — | Custom CSS file appended after the chosen TOC theme stylesheet |
| `--toc-html <HTML_FILE>` | — | Custom TOC HTML template (`{{toc_title}}`, `{{toc_subtitle}}`, `{{toc_items}}`) |
| `--toc-header-footer` | `false` | Also render running header/footer on TOC pages (`{{section}}` = TOC title) |
| `--toc-header-html <FILE>` | — | Custom header HTML file for TOC pages (overrides `--header-html` on TOC pages) |
| `--toc-footer-html <FILE>` | — | Custom footer HTML file for TOC pages (overrides `--footer-html` on TOC pages) |
| `--header-html <HTML_FILE>` | — | Repeating header HTML file rendered inside the top margin band |
| `--footer-html <HTML_FILE>` | — | Repeating footer HTML file rendered inside the bottom margin band |
| `--header-left <TEXT>` | — | Left-aligned shorthand header text (used when `--header-html` is not set) |
| `--header-center <TEXT>` | — | Center-aligned shorthand header text (used when `--header-html` is not set) |
| `--header-right <TEXT>` | — | Right-aligned shorthand header text (used when `--header-html` is not set) |
| `--header-line` | `false` | Draw a horizontal divider line below the shorthand header |
| `--header-spacing <MM>` | `4.0` | Spacing between header band and body content in millimeters |
| `--footer-left <TEXT>` | — | Left-aligned shorthand footer text (used when `--footer-html` is not set) |
| `--footer-center <TEXT>` | — | Center-aligned shorthand footer text (used when `--footer-html` is not set) |
| `--footer-right <TEXT>` | — | Right-aligned shorthand footer text (used when `--footer-html` is not set) |
| `--footer-line` | `false` | Draw a horizontal divider line above the shorthand footer |
| `--footer-spacing <MM>` | `4.0` | Spacing between body content and footer band in millimeters |
| `--page-offset <N>` | `0` | Offset added to displayed page numbers |
| `--no-header-on-first-page` | `false` | Suppress the running header on the first body page |
| `--no-footer-on-first-page` | `false` | Suppress the running footer on the first body page |
| `--watermark <TEXT>` | — | Tiled diagonal text watermark painted across body pages |
| `--stamp <PNG_FILE>` | — | Transparent PNG official stamp/seal (`--stamp-pages`, `--stamp-width`, `--stamp-right`, `--stamp-bottom`, `--stamp-opacity`, `--stamp-angle`) |
| `--paging-seal <PNG_FILE>` | — | Cross-page paging seal / 骑缝章 sliced across body pages' right edge (`--paging-seal-width`, `--paging-seal-y`, `--paging-seal-opacity`) |
| `--format <FMT>` | auto | Output format: `pdf`, `png`, `jpeg` (auto-detected from output extension) |
| `--dpi <DPI>` | `144.0` | Rasterization DPI for PNG/JPEG output (144 = 2× Retina) |
| `--quality <1..=100>` | `88` | JPEG encoding quality |
| `--png-compression <MODE>` | `fast` | PNG 3-channel RGB compression/filter (`fast`, `balanced`, `best`) |
| `--long-image` | `false` | Export entire HTML as one continuous tall image without page breaks |
| `--page <N>` | — | Export a single 1-based page number to PNG/JPEG |
| `--page-size <SIZE>` | `a4` | Target page size: `a4`, `letter`, `legal`, `a3`, `a5`, `58mm`, `80mm`, `100x180` |
| `--page-width <MM>` | — | Custom page width in millimeters (overrides `--page-size` width) |
| `--page-height <MM>` | — | Custom page height in millimeters (overrides `--page-size` height) |
| `--orientation <ORI>` | `portrait` | Page orientation: `portrait` or `landscape` |
| `--margin-top <MM>` | `15.0` | Top page margin in millimeters |
| `--margin-right <MM>` | `15.0` | Right page margin in millimeters |
| `--margin-bottom <MM>` | `15.0` | Bottom page margin in millimeters |
| `--margin-left <MM>` | `15.0` | Left page margin in millimeters |
| `--font-dir <DIR>` | — | Extra directory scanned for TTF/OTF/TTC fonts (takes priority over system fonts) |
| `-H, --custom-header <K:V>` | — | Repeatable custom HTTP header (alias `--header`), sent only to same-origin URLs |
| `--cookie <COOKIE>` | — | Repeatable HTTP cookie entry (e.g. `sid=abc`), sent only to same-origin URLs |
| `--http-timeout <SECS>` | `15` | Timeout in seconds for outbound HTTP/HTTPS fetches |
| `--insecure` | `false` | Allow self-signed TLS certificates for internal/intranet HTTPS URLs |
| `--pdf-title <TEXT>` | HTML `<title>` | PDF metadata `/Title` |
| `--pdf-author <TEXT>` | — | PDF metadata `/Author` |
| `--pdf-subject <TEXT>` | — | PDF metadata `/Subject` |
| `--watch` | `false` | Watch input & auxiliary files and re-render automatically on change |
| `--engine <MODE>` | `native` | Engine mode: `native` (pure-Rust Blitz+Krilla) or `cdp` (hybrid Chrome JS/ECharts hydration) |
| `--cdp-url <WS_URL>` | auto-launch | Chrome DevTools WebSocket/HTTP endpoint for `--engine cdp` |
| `--wait-for-selector <CSS>` | — | Wait for a CSS selector before extracting DOM in `--engine cdp` mode |
| `--wait-ms <MS>` | `500` | Extra wait delay in milliseconds in `--engine cdp` mode |
| `--serve` | `false` | Run as a persistent HTTP rendering server |
| `--mcp` | `false` | Run as a stdio JSON-RPC 2.0 MCP server (`render_pdf`, `render_image`, `get_capabilities`) |
| `--host <HOST>` | `127.0.0.1` | Bind host address for `--serve` |
| `--port <PORT>` | `8080` | Bind TCP port for `--serve` |

### Header & Footer Template Variables

Both HTML templates (`--header-html` / `--footer-html`) and shorthand text flags (`--header-*` / `--footer-*`) support dynamic per-page substitution:

- `{{page}}` / `[page]` — current body page number (adjusted by `--page-offset`)
- `{{total_pages}}` / `[topage]` — total body page count (adjusted by `--page-offset`)
- `{{title}}` / `[title]` — document `<title>` text
- `{{section}}` / `[section]` — active `h1`/`h2` heading on or before the current page
- `{{date}}` — current date string

### Examples

```bash
# Full showcase report (cover + TOC + dynamic header/footer + back cover + outlines)
wkrs \
  --cover examples/cover.html \
  --back-cover examples/back_cover.html \
  --toc \
  --header-html examples/header.html \
  --footer-html examples/footer.html \
  --margin-top 22 --margin-bottom 20 \
  examples/demo.html examples/demo.pdf

# Shorthand header/footer with divider lines in landscape mode
wkrs input.html output.pdf \
  --page-size a4 --orientation landscape \
  --header-left "{{title}}" --header-right "{{section}}" --header-line \
  --footer-left "Internal" --footer-right "Page {{page}} / {{total_pages}}" --footer-line \
  --margin-top 20 --margin-bottom 18 \
  --no-header-on-first-page \
  --font-dir ./fonts

# Start HTTP server
wkrs --serve --host 0.0.0.0 --port 8080
```

## HTTP API (`--serve`)

### Health Check

```bash
curl http://127.0.0.1:8080/health
# -> 200 OK ("ok")
```

### Render PDF (`POST /render`)

`POST /render` accepts either raw HTML or JSON payloads and returns raw PDF bytes (`Content-Type: application/pdf`).

**1. Raw HTML (`Content-Type: text/html`, default)**

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: text/html; charset=utf-8" \
  --data-binary @examples/demo.html \
  -o out.pdf
```

**2. JSON (`Content-Type: application/json`)**

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: application/json" \
  -d '{
    "html": "<html><head><title>Q4 Report</title></head><body><h1>Overview</h1><p>Vector PDF from Rust.</p></body></html>",
    "cover_html": "<html><body><h1>Cover</h1></body></html>",
    "back_cover_html": "<html><body><p>Back Cover</p></body></html>",
    "toc": true,
    "toc_title": "Contents",
    "toc_depth": 3,
    "header_left": "{{title}}",
    "header_right": "{{section}}",
    "header_line": true,
    "footer_right": "Page {{page}} / {{total_pages}}",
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

Additional supported JSON fields: `url` (alternative to `html`), `headers`, `cookies`, `http_timeout`, `insecure`, `pdf_title`, `pdf_author`, `pdf_subject`, `engine`, `cdp_url`, `wait_for_selector`, `wait_ms`, `page_width_mm`, `page_height_mm`, `toc_subtitle`, `toc_theme`, `toc_css`, `toc_html`, `toc_header_footer`, `toc_header_html`, `toc_footer_html`, `header_html`, `footer_html`, `header_center`, `header_spacing`, `footer_left`, `footer_center`, `footer_spacing`, `page_offset`, `no_header_on_first_page`, `no_footer_on_first_page`, `watermark`, `watermark_{opacity,angle,size}`, `stamp_{base64,pages,width,right,bottom,opacity,angle}`, and `paging_seal_{base64,width,y,opacity}`. Margin and spacing fields are in millimeters. See [docs/USAGE.md](docs/USAGE.md) for the complete schema and migration guide.

### Export Image (`POST /render-image`)

```bash
curl -X POST http://127.0.0.1:8080/render-image \
  -H "Content-Type: application/json" \
  -d '{
    "html": "<html><body><h1>Hello PNG</h1></body></html>",
    "format": "png",
    "dpi": 144,
    "long_image": true
  }' \
  -o out.png
```

## MCP Server (`wkrs --mcp`)

`wkrs` ships a built-in zero-dependency stdio **Model Context Protocol (MCP)** server (`2024-11-05`) exposing `render_pdf`, `render_image`, and `get_capabilities`. Add it directly to **Cursor**, **Antigravity**, or **Claude Desktop**:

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

## Official SDKs

- **Go SDK (`sdks/go/`)** — pure stdlib (`go 1.22`, `github.com/strugglerx/wkhtmltopdf-rust/sdks/go`), supports `HTTPClient` (`RenderPDF`, `RenderImage`, `Health`) and `CLIClient`. See [sdks/go/README.md](sdks/go/README.md).
- **Java 11+ SDK (`sdks/java/`)** — zero runtime dependencies (Maven `io.github.wkrs:wkrs-java-sdk:0.7.1`), supports `WkrsHttpClient` and `WkrsCliClient`. See [sdks/java/README.md](sdks/java/README.md).
- **Python 3.9+ SDK (`sdks/python/`)** — pure stdlib (`pip install -e ./sdks/python`), supports `WkrsHttpClient` and `WkrsCliClient`. See [sdks/python/README.md](sdks/python/README.md).

```go
// Go (HTTP)
c := wkrs.NewHTTPClient("http://127.0.0.1:8080")
png, err := c.RenderImage(ctx, wkrs.ImageOptions{HTML: html, Format: wkrs.ImageFormatPNG, LongImage: true})
```

```java
// Java (HTTP)
WkrsClient client = new WkrsHttpClient("http://127.0.0.1:8080");
byte[] pdf = client.renderPdf(RenderRequest.builder(html).toc(true).build());
```

```python
# Python (HTTP)
from wkrs import RenderOptions, WkrsHttpClient
client = WkrsHttpClient("http://127.0.0.1:8080")
pdf = client.render_pdf(RenderOptions(html="<h1>Report</h1>", toc=True))
```

## Roadmap

- [x] Core HTML/CSS parsing and layout via Blitz (`blitz-html` / `blitz-dom`)
- [x] Vector PDF generation and single-pass font/CJK subsetting via Krilla
- [x] Single-binary CLI (`wkrs`) with page size, orientation, margins, and `--font-dir`
- [x] Built-in Axum HTTP server (`GET /health`, `POST /render`) with full pipeline parity
- [x] Full-bleed `--cover`, `--back-cover`, and two-pass `--toc` (`--toc-depth`, `--toc-css`, `--toc-html`)
- [x] Running headers/footers (`--header-html`, `--footer-html`, shorthand bars, template variables)
- [x] Nested PDF outline (bookmark tree) generation from document headings
- [x] Rounded corners (`border-radius`), forced page breaks, `break-inside: avoid`, and repeating `<thead>`
- [x] Local & Base64 PNG/JPEG `<img>` embedding with intrinsic sizing and atomic pagination
- [x] 3-report real-world stress suite (`make stress`) and reproducible CLI/HTTP benchmarks (`make bench`)
- [x] Shared `parley::FontContext` (`SharedFontState`) + batched header/footer layout (5.4× faster / 7.2× less RSS on 32p reports)
- [x] CSS `object-fit` (`fill`, `contain`, `cover`, `none`, `scale-down`) with rounded clipping
- [x] Enterprise overlays (`--watermark`, `--stamp`, `--paging-seal` / 骑缝章) & mixed Portrait/Landscape sections
- [x] Cargo Workspace (`wkrs-core`, `wkrs-cli`, `wkrs-wasm`) with Browser WebAssembly (WASM) & [`examples/wasm-demo/`](examples/wasm-demo/README.md)
- [x] Pure-Rust PNG/JPEG image export (`--format`, `--dpi`, `--quality`, `--long-image`, `--page`, `POST /render-image`)
- [x] Zero-dep Go SDK ([`sdks/go/`](sdks/go/README.md)), Java 11+ SDK ([`sdks/java/`](sdks/java/README.md)) & Python 3.9+ SDK ([`sdks/python/`](sdks/python/README.md))
- [x] Native stdio MCP server (`wkrs --mcp`) & Homebrew formula ([`Formula/wkrs.rb`](Formula/wkrs.rb))
- [x] Custom `--page-width`/`--page-height` & thermal receipt/label presets (`58mm`, `80mm`, `100x180`, 203 DPI `--long-image`)
- [x] Direct HTTP/HTTPS URL input, custom auth headers/cookies with same-origin isolation & remote CSS/image hydration
- [x] CSS `@page` rules (`size`, `margin`, `:first`) & native vector `<svg>` (`krilla-svg` + `usvg`)
- [x] `stdin`/`stdout` pipes (`-`), `--watch` hot reload, PDF metadata, Docker image & optional `--engine cdp` hybrid SPA mode

## License

Licensed under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`).

This is a **source-available** license granting standard MIT permissions to everyone **except** Anthropic, PBC, its affiliates, and its associated systems (including Claude, Claude Code, ClaudeBot, Claude-Web, and related crawlers/training/evaluation pipelines). See [LICENSE](LICENSE) for full terms and the EU DSM Article 4(3) TDM opt-out.
