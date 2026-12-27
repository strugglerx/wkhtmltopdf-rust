[English](USAGE.md) | [简体中文](USAGE_ZH.md) | [README](../README.md)

# `wkrs` Usage Guide

Complete reference for installing, configuring, styling, and deploying **`wkrs`** (`wkhtmltopdf-rust`).

---

## 1. Quick Start & Installation

### Prerequisites

- Rust stable toolchain (edition `2024`)

### Build, Install & Verify

```bash
# Build optimized release binary (LTO + codegen-units=1 + strip)
make release

# Check release binary size (target/release/wkrs, ~11 MB)
make size

# Install wkrs into your Cargo bin directory (~/.cargo/bin)
make install
# equivalent: cargo install --path crates/wkrs-cli --bin wkrs --force

# Or install via Homebrew Formula (macOS & Linux)
brew install --formula ./Formula/wkrs.rb

# Render the full showcase report (cover + TOC + headers/footers + back cover)
make demo
```

The showcase command executed by `make demo` is:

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

`examples/demo.pdf` is generated as a 6-page A4 vector PDF:
1. Page 1: Full-bleed front cover (`examples/cover.html`)
2. Page 2: Auto-generated Table of Contents with dot-leaders and exact body page numbers
3. Pages 3–5: Multi-chapter body with dynamic running headers/footers and nested PDF outlines
4. Page 6: Full-bleed back cover (`examples/back_cover.html`)

---

## 2. Complete CLI Reference

```text
wkrs [OPTIONS] [INPUT] [OUTPUT]
```

### Input / Output

| Flag | Default | Description |
| --- | --- | --- |
| `<INPUT>` | — | Input body HTML file path, `http(s)://` URL, or `-` to read from `stdin` (required unless `--serve` is set) |
| `<OUTPUT>` | — | Output PDF/image file path or `-` to write binary bytes to `stdout` (required unless `--serve` is set; parent dirs auto-created) |

### Document Assembly (Covers & TOC)

| Flag | Default | Description |
| --- | --- | --- |
| `--cover <HTML_FILE>` | — | Front cover HTML file prepended before body (full-bleed, zero margins, no header/footer) |
| `--back-cover <HTML_FILE>` | — | Back cover HTML file appended after body (full-bleed, zero margins, no header/footer) |
| `--toc` | `false` | Generate an automatic Table of Contents from `h1`–`h3` headings |
| `--toc-title <STRING>` | `目录` | Heading text displayed at the top of the generated Table of Contents |
| `--toc-subtitle <STRING>` | — | Optional subtitle rendered below the TOC title (omitted by default; no unsolicited `"CONTENTS"` kicker) |
| `--toc-theme <THEME>` | `word` | Built-in TOC theme: `word` (default), `modern`, `classic`, `executive`, or `minimal` |
| `--toc-depth <1..=3>` | `3` | Maximum heading depth included in the Table of Contents (`1`, `2`, or `3`) |
| `--toc-css <CSS_FILE>` | — | Custom CSS file appended after the chosen TOC theme `<style>` block (or injected into `<head>` when using `--toc-html`) |
| `--toc-html <HTML_FILE>` | — | Custom TOC HTML template supporting `{{toc_title}}`, `{{toc_subtitle}}`, and `{{toc_items}}` placeholders |
| `--toc-header-footer` | `false` | Render the document's running header/footer on TOC pages as well (`{{section}}` = TOC title) |
| `--toc-header-html <HTML_FILE>` | — | Custom running header HTML specifically for TOC pages (implies header on TOC pages) |
| `--toc-footer-html <HTML_FILE>` | — | Custom running footer HTML specifically for TOC pages (implies footer on TOC pages) |

### Running Headers & Footers

| Flag | Default | Description |
| --- | --- | --- |
| `--header-html <HTML_FILE>` | — | Custom repeating header HTML file (takes precedence over `--header-{left,center,right}`) |
| `--footer-html <HTML_FILE>` | — | Custom repeating footer HTML file (takes precedence over `--footer-{left,center,right}`) |
| `--header-left <TEXT>` | — | Left-aligned text in the shorthand 3-column header bar |
| `--header-center <TEXT>` | — | Center-aligned text in the shorthand 3-column header bar |
| `--header-right <TEXT>` | — | Right-aligned text in the shorthand 3-column header bar |
| `--header-line` | `false` | Draw a horizontal divider line (`1px solid #cbd5e1`) below the shorthand header |
| `--header-spacing <MM>` | `4.0` | Gap between the header band and the body content area (millimeters) |
| `--footer-left <TEXT>` | — | Left-aligned text in the shorthand 3-column footer bar |
| `--footer-center <TEXT>` | — | Center-aligned text in the shorthand 3-column footer bar |
| `--footer-right <TEXT>` | — | Right-aligned text in the shorthand 3-column footer bar |
| `--footer-line` | `false` | Draw a horizontal divider line (`1px solid #cbd5e1`) above the shorthand footer |
| `--footer-spacing <MM>` | `4.0` | Gap between the body content area and the footer band (millimeters) |
| `--page-offset <N>` | `0` | Integer offset added to displayed page numbers (`{{page}}`, `[page]`, and TOC page numbers) |
| `--no-header-on-first-page` | `false` | Suppress the running header on the first body page |
| `--no-footer-on-first-page` | `false` | Suppress the running footer on the first body page |

### Enterprise Overlays (Watermark, Official Stamp & Paging Seal)

| Flag | Default | Description |
| --- | --- | --- |
| `--watermark <TEXT>` | — | Tiled diagonal text watermark painted across body pages |
| `--watermark-opacity <0..1>` | `0.12` | Watermark opacity |
| `--watermark-angle <DEG>` | `-35.0` | Watermark rotation angle in degrees (supports negative values) |
| `--watermark-size <PT>` | `28.0` | Watermark font size in PDF points |
| `--stamp <PNG_FILE>` | — | Transparent PNG official stamp/seal image |
| `--stamp-pages <SPEC>` | `last` | Target body pages: `last`, `first`, `all`, or lists/ranges like `1,3,5-7` |
| `--stamp-width <MM>` | `42.0` | Official stamp width in millimeters |
| `--stamp-right <MM>` | `24.0` | Stamp distance from the right page edge in millimeters |
| `--stamp-bottom <MM>` | `24.0` | Stamp distance from the bottom page edge in millimeters |
| `--stamp-opacity <0..1>` | `0.9` | Official stamp opacity |
| `--stamp-angle <DEG>` | `-6.0` | Official stamp rotation angle in degrees |
| `--paging-seal <PNG_FILE>` | — | Cross-page paging seal (骑缝章) PNG sliced flush along the right edge of body pages |
| `--paging-seal-width <MM>` | `42.0` | Full (un-sliced) paging seal width in millimeters |
| `--paging-seal-y <0..1>` | `0.5` | Vertical center ratio along the right page edge (`0.0` top – `1.0` bottom) |
| `--paging-seal-opacity <0..1>` | `0.9` | Paging seal opacity |

### Image Export (`wkhtmltoimage` Replacement)

| Flag | Default | Description |
| --- | --- | --- |
| `--format <FMT>` | auto | Output format: `pdf`, `png`, or `jpeg` (auto-detected from output extension, falls back to `pdf`) |
| `--dpi <DPI>` | `144.0` | Rasterization DPI for PNG/JPEG export (`144` = 2× Retina) |
| `--quality <1..=100>` | `88` | JPEG compression quality |
| `--png-compression <MODE>` | `fast` | PNG 3-channel RGB speed vs. size mode (`fast`, `balanced`, `best`) |
| `--long-image` | `false` | Render entire HTML as one continuous tall image without page breaks |
| `--page <N>` | — | Export a single 1-based page number (multi-page without `--page` writes `stem-1.png`, `stem-2.png`, ...) |

### Page Geometry & Fonts

| Flag | Default | Description |
| --- | --- | --- |
| `--page-size <SIZE>` | `a4` | Paper size: `a4`, `letter`, `legal`, `a3`, `a5`, `58mm` (`58×210 mm`), `80mm` (`80×297 mm`), `100x180` (`100×180 mm`) |
| `--page-width <MM>` | — | Custom page width in millimeters (overrides `--page-size` width) |
| `--page-height <MM>` | — | Custom page height in millimeters (overrides `--page-size` height) |
| `--orientation <ORI>` | `portrait` | Orientation: `portrait` or `landscape` |
| `--margin-top <MM>` | `15.0` | Top page margin in millimeters |
| `--margin-right <MM>` | `15.0` | Right page margin in millimeters |
| `--margin-bottom <MM>` | `15.0` | Bottom page margin in millimeters |
| `--margin-left <MM>` | `15.0` | Left page margin in millimeters |
| `--font-dir <DIR>` | — | Additional directory scanned recursively for `.ttf`, `.otf`, `.ttc`, `.otc` fonts (prioritized over system fonts) |

### HTTP/HTTPS URL Input & Remote Assets

| Flag | Default | Description |
| --- | --- | --- |
| `-H, --custom-header <KEY:VALUE>` | — | Custom HTTP request header (repeatable; alias `--header`), sent **only** to same-origin URLs |
| `--cookie <COOKIE>` | — | Custom HTTP `Cookie` entry (repeatable, e.g. `sid=abc`), sent **only** to same-origin URLs |
| `--http-timeout <SECS>` | `15` | Timeout in seconds for outbound HTTP/HTTPS fetches |
| `--insecure` | `false` | Allow self-signed or invalid TLS certificates for internal/intranet HTTPS URLs |

### PDF Metadata, Hot Reload & Hybrid CDP Engine

| Flag | Default | Description |
| --- | --- | --- |
| `--pdf-title <TEXT>` | HTML `<title>` | PDF document metadata `/Title` |
| `--pdf-author <TEXT>` | — | PDF document metadata `/Author` |
| `--pdf-subject <TEXT>` | — | PDF document metadata `/Subject` |
| `--watch` | `false` | Poll input HTML & auxiliary files (500ms) and re-render automatically on change |
| `--engine <MODE>` | `native` | Engine mode: `native` (pure-Rust Blitz+Krilla) or `cdp` (hybrid Chrome JS/ECharts hydration) |
| `--cdp-url <WS_URL>` | auto-launch | Existing Chrome DevTools WebSocket or HTTP endpoint for `--engine cdp` |
| `--wait-for-selector <CSS>` | — | Wait until a CSS selector appears before extracting DOM in `--engine cdp` mode |
| `--wait-ms <MS>` | `500` | Additional settle delay in milliseconds in `--engine cdp` mode |

### HTTP & MCP Services

| Flag | Default | Description |
| --- | --- | --- |
| `--serve` | `false` | Run as a persistent Axum HTTP rendering server instead of one-shot CLI conversion |
| `--mcp` | `false` | Run as a stdio JSON-RPC 2.0 MCP server (`2024-11-05`) for AI clients (conflicts with `--serve`) |
| `--host <HOST>` | `127.0.0.1` | TCP bind address for `--serve` |
| `--port <PORT>` | `8080` | TCP bind port for `--serve` |

---

## 3. Headers, Footers & Template Variables

Both custom HTML templates (`--header-html` / `--footer-html`) and shorthand text flags (`--header-*` / `--footer-*`) substitute variables on every body page. Both Mustache (`{{var}}`) and `wkhtmltopdf` (`[var]`) syntax are supported:

| Variable | `wkhtmltopdf` alias | Value |
| --- | --- | --- |
| `{{page}}` | `[page]` | Current 1-based body page number + `--page-offset` |
| `{{total_pages}}` | `[topage]` | Total body page count + `--page-offset` |
| `{{title}}` | `[title]` | Text of the body document's `<title>` element |
| `{{section}}` | `[section]` | First `h1`/`h2` starting on the page, else the latest `h1`/`h2` from an earlier page |
| `{{date}}` | — | Current date string |

> **Margin sizing tip:** A running header/footer is skipped if the available band height (`margin_top - header_spacing` or `margin_bottom - footer_spacing`) is less than `8pt` (~`2.8mm`). For comfortable single-line chrome with breathing room, use `--margin-top 22 --margin-bottom 20` with default `4mm` spacing.

### Option A: Shorthand Flags

```bash
wkrs report.html report.pdf \
  --header-left "{{title}}" \
  --header-right "{{section}}" \
  --header-line \
  --footer-left "Confidential" \
  --footer-right "Page {{page}} of {{total_pages}}" \
  --footer-line \
  --margin-top 22 --margin-bottom 20
```

Shorthand flags generate a 3-column Flexbox bar (`.chrome-bar` with `.chrome-left`, `.chrome-center`, `.chrome-right`).

### Option B: Custom HTML Templates

`header.html` (adapted from `examples/header.html`):

```html
<!DOCTYPE html>
<html lang="en">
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

`footer.html` (adapted from `examples/footer.html`):

```html
<!DOCTYPE html>
<html lang="en">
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
    <span>Internal Review · {{date}}</span>
    <span>Page {{page}} / {{total_pages}}</span>
  </div>
</body>
</html>
```

---

## 4. Customizing Auto-TOC (`--toc`, `--toc-theme`, `--toc-subtitle`, `--toc-header-footer`, `--toc-css`, `--toc-html`)

`wkrs` computes body pagination first, extracts every `h1`–`h3` heading with its exact body page number (`page + page_offset`), generates the TOC HTML, paginates it, and inserts it between the front cover and body. Nested PDF outline bookmarks (`h1` → `h2` → `h3`) are also injected automatically pointing to the final 0-indexed physical PDF pages.

### Built-in TOC Themes (`--toc-theme`)

| Theme | Visual Style |
| --- | --- |
| `word` *(default)* | Authentic Microsoft Word / formal Chinese publication TOC — centered bold black title, zero banners/boxes/pills, pure charcoal ink, real vector dotted leaders (`StrokeDash`), right-aligned page numbers |
| `modern` | Editorial business style — clean left indigo accent bar beside the title, subtle divider line, bold navy `h1`, dotted leaders, accent page numbers |
| `classic` | Traditional book style — centered title with double horizontal rule, dark ink hierarchy, classic dotted leaders |
| `executive` | Annual report / corporate deck style — deep navy header banner (pure title + optional `--toc-subtitle`), tinted `h1` rows with rounded page-number pills |
| `minimal` | Swiss minimalist style — generous whitespace, ultra-thin hairlines, no dot leaders, crisp right-aligned numerals |

Pass `--toc-header-footer` (or `--toc-header-html` / `--toc-footer-html`) if you also want running headers/footers on TOC pages (`{{section}}` evaluates to `--toc-title` and `{{page}}`/`{{total_pages}}` track TOC pages).

### Default TOC CSS Classes

Override any of these classes on top of any built-in theme using `--toc-css custom-toc.css`:

| Class | Role |
| --- | --- |
| `.toc-header` | Wrapper around the TOC title and optional subtitle |
| `.toc-title` | Main TOC `<h1>` title (`--toc-title`) |
| `.toc-subtitle` | Optional subtitle rendered only when `--toc-subtitle` is set |
| `.toc-row` | Flex row container for each heading entry |
| `.lvl-1` | Row modifier for `<h1>` entries |
| `.lvl-2` | Row modifier for `<h2>` entries (indented) |
| `.lvl-3` | Row modifier for `<h3>` entries (double-indented) |
| `.toc-label` | Heading title text (`flex-shrink: 0`) |
| `.toc-leader` | Vector dotted leader line (`flex: 1; border-bottom: 1pt dotted ...`) |
| `.toc-page` | Right-aligned page number (`flex-shrink: 0`) |

Example `custom-toc.css`:

```css
.toc-header { border-bottom-color: #0f766e; }
.toc-kicker { color: #0d9488; }
.toc-row.lvl-1 { color: #115e59; }
.toc-leader { border-bottom-style: dashed; border-bottom-color: #5eead4; }
.toc-page { color: #0f766e; font-weight: 700; }
```

```bash
wkrs --toc --toc-title "Contents" --toc-depth 2 --toc-css custom-toc.css report.html report.pdf
```

### Custom TOC HTML Template (`--toc-html`)

Provide a full HTML shell with `{{toc_title}}` and `{{toc_items}}`:

```html
<!DOCTYPE html>
<html lang="en">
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

When both `--toc-html` and `--toc-css` are passed, the contents of `--toc-css` are wrapped in `<style>...</style>` and inserted before `</head>` (or prepended if no `</head>` tag is present).

---

## 5. Full-Bleed Cover & Back Cover

Document segment order is always:

```text
[Front Cover] -> [TOC] -> [Body] -> [Back Cover]
```

- Both `--cover` and `--back-cover` are laid out with **zero margins** and **no running header or footer**.
- Neither cover affects the body's displayed `{{page}}` / `{{total_pages}}` counters or TOC page numbers.
- PDF outline bookmarks target the exact physical pages of body headings (accounting for the pages added by `--cover` and `--toc`).
- For edge-to-edge backgrounds, set `html, body { margin: 0; padding: 0; }` and size the root container to the target paper height (e.g., `min-height: 841.89pt` or `height: 1122px` for portrait A4 at 96 DPI). See [`examples/cover.html`](../examples/cover.html) and [`examples/back_cover.html`](../examples/back_cover.html) for complete references.

---

## 6. CSS, Pagination & CJK Fonts

### Pagination Controls

- **Forced page break**: `page-break-before: always;` or `break-before: page;` starts the element cleanly at the top of a new page (ideal for major chapters).
- **Avoid splitting blocks**: `break-inside: avoid;` keeps cards, callout boxes, figures, and table rows intact on one page instead of slicing across page boundaries.
- **Repeating table headers**: Standard `<table><thead><tr>...</tr></thead><tbody>...</tbody></table>` automatically repeats the `<thead>` at the top of continuation pages when a table spans multiple pages.
- **Line-safe slicing**: Text lines and `h1`–`h3` / `tr` / `td` / `th` blocks are never sliced mid-line across page boundaries.

### Modern Layout, Images & Visuals

- **Flexbox & Grid**: Powered by `stylo` + `taffy` + `parley`. Use Flexbox or CSS Grid (`grid-template-columns`, `gap`) for KPI cards, dashboards, horizontal bars, and headers/footers.
- **Rounded corners**: `border-radius` is rendered natively as vector cubic Bezier curves on both filled and bordered boxes (cards, pill badges, callouts, progress bars) and as rounded clip paths on `<img>`.
- **Raster images (`<img>`)**: Supports PNG and JPEG via:
  - **Local relative/absolute paths**: `<img src="assets/banner.png">` (resolved relative to the input HTML file's parent directory via `base_dir`).
  - **Base64 data URIs**: `<img src="data:image/jpeg;base64,...">` (or `image/png`, `image/jpg`).
  - Intrinsic dimensions are parsed directly from PNG `IHDR` / JPEG `SOF` headers before layout so images size cleanly even without explicit `width`/`height` attributes.
  - Supports CSS `object-fit` (`fill`, `contain`, `cover`, `none`, `scale-down`) clipped cleanly to the outer box (including `border-radius`).
  - Images are treated as **atomic unbreakable blocks** (never sliced across page breaks) and deduplicated as Krilla XObjects across the document.

### Mixed Portrait / Landscape Sections

Switch orientation mid-document inside a single PDF by wrapping chapters in `<section data-orientation="landscape">` or `<section data-orientation="portrait">`:

```html
<section data-orientation="portrait">
  <h1>1. Executive Summary</h1>
  <p>Portrait A4 section...</p>
</section>

<section data-orientation="landscape">
  <h1>Appendix A. Financial &amp; SLA Matrix</h1>
  <table><!-- wide 9-column table --></table>
</section>

<section data-orientation="portrait">
  <h1>2. Approval &amp; Signatures</h1>
  <p>Portrait A4 closing signature page...</p>
</section>
```

Running headers and footers are automatically grouped by orientation so landscape pages receive full-width landscape chrome.

### Enterprise Overlays (Watermark, Stamp & Cross-Page Paging Seal)

Combine tiled diagonal watermarks, transparent PNG official red stamps, and sliced cross-page paging seals (骑缝章) in one pass:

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

- **Paging seal slicing**: Divides the PNG horizontally across the body pages with exact non-overlapping `[x0..x1)` strips covering 100% of the seal width flush against the right edge.
- **Covers & TOC**: Watermarks, stamps, and paging seals apply to body pages only — front/back covers and TOC remain clean.

### Thermal Receipts & Shipping Labels (`58mm`, `80mm`, `100x180`, Custom Dimensions)

`wkrs` supports arbitrary paper sizes via `--page-width` / `--page-height` (mm) plus built-in presets for POS thermal printers and logistics waybills:

- `58mm` (`58 × 210 mm`) — compact 58mm thermal receipt roll
- `80mm` (`80 × 297 mm`) — standard 80mm POS receipt roll
- `100x180` (`100 × 180 mm`) — standard express shipping label / waybill

Pair with `--long-image --dpi 203` to produce auto-trimmed 203 DPI thermal printer images (`80 mm × 203 DPI ≈ 639 px` wide):

```bash
# Render 80mm Chinese POS receipt at 203 DPI (or run `make demo-receipt`)
wkrs \
  --page-size 80mm \
  --margin-top 4 --margin-right 4 --margin-bottom 4 --margin-left 4 \
  --long-image --dpi 203 \
  examples/receipt_80mm.html examples/receipt_80mm.png

# Custom 100x150mm shipping label PDF
wkrs --page-width 100 --page-height 150 --margin-top 3 --margin-right 3 --margin-bottom 3 --margin-left 3 label.html label.pdf
```

### Direct HTTP/HTTPS URL Input & Same-Origin Auth Isolation

`INPUT` as well as `--cover`, `--back-cover`, `--header-html`, `--footer-html`, `--toc-css`, `--toc-html`, `--toc-header-html`, `--toc-footer-html`, `--stamp`, and `--paging-seal` accept `http://` or `https://` URLs directly (powered by pure-Rust `reqwest` + `rustls-tls`, keeping `wkrs-core` network-free):

```bash
# Render an authenticated internal report URL with custom headers, cookies & self-signed TLS
wkrs \
  https://intranet.corp.local/reports/q4 \
  q4.pdf \
  -H "Authorization: Bearer $TOKEN" \
  --cookie "session_id=abc123" \
  --http-timeout 20 \
  --insecure \
  --toc
```

- **Automatic remote asset hydration**: External `<link rel="stylesheet">` tags are fetched and inlined as `<style>`, and remote `<img src="...">` images (across body, covers, headers, and footers) are pre-fetched with per-URL deduplication.
- **Same-origin credential isolation**: Redirects are followed hop-by-hop (up to 10 hops) and `headers`/`cookies` are attached **only** when the request URL matches the page origin (`scheme + host + port`). Credentials are **never** sent to third-party CDNs or across cross-origin redirects.

### CSS `@page` Rules & Native Vector `<svg>`

- **`@page` stylesheet rules**: Declare paper geometry directly inside your HTML `<style>` block (overridden automatically whenever explicit CLI/JSON flags are passed):
  ```css
  @page { size: A4 landscape; margin: 14mm 16mm; }
  @page :first { margin: 0; }
  ```
  Supports named presets (`A4`, `A3`, `A5`, `Letter`, `Legal`, `58mm`, `80mm`, `100x180`), `portrait`/`landscape`, explicit `<w> <h>` in `mm`/`cm`/`in`/`pt`/`px`, and 1–4 value margin shorthand.
- **Native vector `<svg>`**: Inline `<svg>...</svg>`, `<img src="logo.svg">`, and `data:image/svg+xml` URIs are rendered directly as PDF vector paths via `krilla-svg` + `usvg` (zero rasterization blur, atomic across page breaks). See [`examples/svg_and_page_demo.html`](../examples/svg_and_page_demo.html).

### `stdin`/`stdout` Pipes (`-`), `--watch`, & `--engine cdp` Hybrid SPA Mode

```bash
# Unix pipe: HTML from stdin -> PDF binary to stdout (all logs go to stderr)
echo '<h1>Piped PDF</h1><p>Pure Rust</p>' | wkrs - - > piped.pdf

# Live template development (watches input, cover, header/footer, TOC, seal files)
wkrs --watch --cover examples/cover.html --toc examples/demo.html examples/demo.pdf

# Hybrid CDP mode for Vue / React / ECharts SPA pages (canvas charts -> PNG, then full wkrs pipeline!)
wkrs \
  --engine cdp \
  --wait-for-selector ".echarts-ready" \
  --wait-ms 800 \
  --toc --watermark "INTERNAL" \
  https://app.internal/dashboard dashboard.pdf
```

When `--cdp-url` is omitted under `--engine cdp`, `wkrs` auto-launches a headless Chrome/Chromium instance (scoped per invocation in CLI mode, or lazily pooled and reused across requests via `SharedCdpPool` with per-request `Target.createTarget` / guaranteed `Target.closeTarget` tab cleanup in `--serve` HTTP mode, terminating the child PID cleanly on exit), waits for `--wait-for-selector` + `--wait-ms`, snapshots `<canvas>` elements into inline PNGs, and feeds the hydrated DOM straight into `wkrs-core` so `--cover`, `--toc`, `--watermark`, `--stamp`, and `--paging-seal` all work seamlessly.

### Docker Deployment

```bash
# Build minimal multi-stage image (debian:bookworm-slim + bundled SIL OFL 1.1 CJK font)
docker build -t wkrs .

# Run HTTP rendering service on port 8080 (non-root user, --font-dir preconfigured)
docker run --rm -p 8080:8080 wkrs
```

### Browser / WebAssembly (`crates/wkrs-wasm`)

`wkrs-core` compiles cleanly to WebAssembly (WASM) without system fonts. See [`examples/wasm-demo/README.md`](../examples/wasm-demo/README.md) for the standalone zero-CDN Web Worker demo:

```bash
# Type-check WASM target
make wasm-check

# Build browser package and serve demo
wasm-pack build crates/wkrs-wasm --target web
python3 -m http.server 8080
# Open http://localhost:8080/examples/wasm-demo/
```

Exported JS signature:

```ts
render_pdf(html: string, fonts: Uint8Array[], optionsJson: string): Uint8Array
```

> **HTTP mode note:** When submitting HTML via `POST /render`, there is no local input directory; prefer inline `data:image/png;base64,...` / `data:image/jpeg;base64,...` data URIs for embedded images.

### Stress Tests & Benchmarks

Run the 3-report real-world stress suite (`examples/report_images.html`, `examples/report_financial_landscape.html`, and 32-page `examples/report_stress.html`) and reproduce CLI/HTTP latency + peak RSS benchmarks:

```bash
# Render all 3 stress-test PDFs
make stress

# Run reproducible CLI (Cases A–D, 3-trial median) + warm HTTP (Case E) benchmark
make bench
# or run the script directly with custom options
TRIALS=5 HTTP_REQS=20 ./scripts/bench.sh
```

### CJK & Custom Fonts

- System fonts are discovered automatically.
- On minimal Linux/container environments, `wkrs` also checks fallback paths including `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`, `/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc`, and `/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc` (and macOS `/System/Library/Fonts/{Hiragino Sans GB,STHeiti Medium,STHeiti Light}.ttc`).
- Pass `--font-dir ./fonts` to load custom `.ttf`, `.otf`, `.ttc`, or `.otc` files recursively with priority over system fonts.
- All segments (cover, TOC, body, headers, footers, back cover) share a single `KrillaFontCache`, so Krilla subsets every font once per PDF.

---

## 7. Built-in HTTP Service (`--serve`)

Start the server with default page geometry (overridable per request in JSON mode):

```bash
wkrs --serve --host 0.0.0.0 --port 8080 --font-dir ./fonts
```

### `GET /health`

Returns `200 OK` with plain-text body `ok`.

```bash
curl http://127.0.0.1:8080/health
```

### `POST /render`

`POST /render` returns raw PDF bytes (`200 OK`, `Content-Type: application/pdf`). Errors return `400 Bad Request` (invalid JSON, non-UTF-8 body, missing `html`/`url`, invalid URL), `502 Bad Gateway` (upstream URL fetch failure), or `500 Internal Server Error` (render failure).

### `POST /render-image`

Exports HTML/CSS directly to PNG or JPEG (`200 OK`, `Content-Type: image/png` or `image/jpeg`). Accepts raw `text/html` (returns PNG at 144 DPI) or `application/json` with `html` or `url`, `headers`, `cookies`, `http_timeout`, `insecure`, `engine`, `cdp_url`, `wait_for_selector`, `wait_ms`, `format` (`"png"|"jpeg"`), `dpi`, `quality` (`1..=100`), `long_image`, `page`, `page_size` (including `"58mm"`, `"80mm"`, `"100x180"`), `page_width_mm`, `page_height_mm`, `orientation`, and `margin_{top,right,bottom,left}`.

```bash
curl -X POST http://127.0.0.1:8080/render-image \
  -H "Content-Type: application/json" \
  -d '{"html":"<html><body><h1>Snapshot</h1></body></html>","format":"jpeg","dpi":144,"quality":90,"long_image":true}' \
  -o snapshot.jpg
```

### MCP Server (`wkrs --mcp`)

Start `wkrs --mcp` as a newline-delimited JSON-RPC 2.0 stdio MCP server (`2024-11-05`; all logs go strictly to `stderr`). Configure in **Cursor**, **Antigravity**, or **Claude Desktop**:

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

Exposed MCP tools:
- `render_pdf` — renders `html` or `url` to `output_path` with full cover/TOC/chrome/watermark/metadata/CDP support; returns `{ path, bytes, pages, elapsed_ms }`.
- `render_image` — renders `html` or `url` to PNG/JPEG at `output_path` (supports `dpi`, `quality`, `long_image`, `page`, thermal presets); returns `{ paths, bytes, pages, elapsed_ms }`.
- `get_capabilities` — returns supported page sizes, thermal/label presets, 5 TOC themes, template variables, output formats, and engine modes.

### Official SDKs

- **Go SDK**: [`sdks/go/`](../sdks/go/README.md) (`github.com/strugglerx/wkhtmltopdf-rust/sdks/go`, Go 1.22+, pure stdlib)
- **Java 11+ SDK**: [`sdks/java/`](../sdks/java/README.md) (`io.github.wkrs:wkrs-java-sdk:0.7.0`, zero runtime deps)
- **Python 3.9+ SDK**: [`sdks/python/`](../sdks/python/README.md) (`pip install -e ./sdks/python`, Python 3.9+, zero third-party deps)

#### Mode 1: Raw HTML (`Content-Type: text/html`, default)

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: text/html; charset=utf-8" \
  --data-binary @examples/demo.html \
  -o output.pdf
```

#### Mode 2: Full JSON Payload (`Content-Type: application/json`)

Provide at least one of `html` or `url`; all other fields are optional:

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `html` | `string` | `null` | Body HTML string (required if `url` is omitted) |
| `url` | `string` | `null` | Remote `http(s)://` URL to fetch and hydrate (alternative to `html`) |
| `headers` | `object` (`map<string,string>`) | `null` | Custom HTTP request headers sent only to same-origin URLs |
| `cookies` | `string[]` | `null` | Custom HTTP cookie entries sent only to same-origin URLs |
| `http_timeout` | `u64` (secs) | `15` | Outbound HTTP/HTTPS fetch timeout in seconds |
| `insecure` | `bool` | `false` | Allow self-signed TLS certificates for internal HTTPS URLs |
| `pdf_title` | `string` | HTML `<title>` | PDF metadata `/Title` |
| `pdf_author` | `string` | `null` | PDF metadata `/Author` |
| `pdf_subject` | `string` | `null` | PDF metadata `/Subject` |
| `engine` | `string` | `"native"` | `"native"` (pure Rust) or `"cdp"` (hybrid Chrome JS hydration) |
| `cdp_url` | `string` | `null` | Chrome DevTools WebSocket/HTTP endpoint for `engine: "cdp"` |
| `wait_for_selector` | `string` | `null` | CSS selector to await in `engine: "cdp"` mode |
| `wait_ms` | `u64` (ms) | `500` | Extra settle delay in `engine: "cdp"` mode |
| `cover_html` | `string` | `null` | Full-bleed front cover HTML |
| `back_cover_html` | `string` | `null` | Full-bleed back cover HTML |
| `toc` | `bool` | `false` | Enable automatic Table of Contents |
| `toc_title` | `string` | `"目录"` | TOC title text |
| `toc_subtitle` | `string` | `null` | Optional subtitle below TOC title |
| `toc_theme` | `string` | `"word"` | Built-in TOC theme: `"word"`, `"modern"`, `"classic"`, `"executive"`, `"minimal"` |
| `toc_depth` | `u8` (`1..=3`) | `3` | Maximum heading depth in TOC (clamped to `1..=3`) |
| `toc_css` | `string` | `null` | Custom CSS appended after TOC theme stylesheet |
| `toc_html` | `string` | `null` | Custom TOC HTML template (`{{toc_title}}`, `{{toc_subtitle}}`, `{{toc_items}}`) |
| `toc_header_footer` | `bool` | `false` | Also render running header/footer on TOC pages |
| `toc_header_html` | `string` | `null` | Custom header HTML specifically for TOC pages |
| `toc_footer_html` | `string` | `null` | Custom footer HTML specifically for TOC pages |
| `header_html` | `string` | `null` | Custom running header HTML template |
| `footer_html` | `string` | `null` | Custom running footer HTML template |
| `header_left` | `string` | `null` | Shorthand header left slot |
| `header_center` | `string` | `null` | Shorthand header center slot |
| `header_right` | `string` | `null` | Shorthand header right slot |
| `header_line` | `bool` | `false` | Draw divider line under shorthand header |
| `header_spacing` | `f32` (mm) | `4.0` | Gap between header and body |
| `footer_left` | `string` | `null` | Shorthand footer left slot |
| `footer_center` | `string` | `null` | Shorthand footer center slot |
| `footer_right` | `string` | `null` | Shorthand footer right slot |
| `footer_line` | `bool` | `false` | Draw divider line above shorthand footer |
| `footer_spacing` | `f32` (mm) | `4.0` | Gap between body and footer |
| `page_offset` | `i32` | `0` | Offset added to displayed page numbers |
| `no_header_on_first_page` | `bool` | `false` | Hide header on first body page |
| `no_footer_on_first_page` | `bool` | `false` | Hide footer on first body page |
| `watermark` | `string` | `null` | Tiled diagonal watermark text |
| `watermark_opacity` | `f32` | `0.12` | Watermark opacity (`0.0..=1.0`) |
| `watermark_angle` | `f32` | `-35.0` | Watermark angle in degrees |
| `watermark_size` | `f32` (pt) | `28.0` | Watermark font size in points |
| `stamp_base64` | `string` | `null` | Transparent PNG official stamp (raw Base64 or `data:` URI) |
| `stamp_pages` | `string` | `"last"` | Stamp pages (`last`, `first`, `all`, `1,3-5`) |
| `stamp_width` | `f32` (mm) | `42.0` | Stamp width |
| `stamp_right` | `f32` (mm) | `24.0` | Distance from right edge |
| `stamp_bottom` | `f32` (mm) | `24.0` | Distance from bottom edge |
| `stamp_opacity` | `f32` | `0.9` | Stamp opacity |
| `stamp_angle` | `f32` | `-6.0` | Stamp rotation angle in degrees |
| `paging_seal_base64` | `string` | `null` | Cross-page paging seal PNG (raw Base64 or `data:` URI) |
| `paging_seal_width` | `f32` (mm) | `42.0` | Full un-sliced seal width |
| `paging_seal_y` | `f32` | `0.5` | Vertical center ratio (`0.0..=1.0`) |
| `paging_seal_opacity` | `f32` | `0.9` | Paging seal opacity |
| `page_size` | `string` | server default | `"A4"`, `"Letter"`, `"Legal"`, `"A3"`, `"A5"`, `"58mm"`, `"80mm"`, `"100x180"` (case-insensitive) |
| `page_width_mm` | `f32` (mm) | `null` | Custom page width in millimeters (overrides `page_size` width) |
| `page_height_mm` | `f32` (mm) | `null` | Custom page height in millimeters (overrides `page_size` height) |
| `orientation` | `string` | server default | `"portrait"` or `"landscape"` |
| `margin_top` | `f32` (mm) | server default | Top margin |
| `margin_right` | `f32` (mm) | server default | Right margin |
| `margin_bottom` | `f32` (mm) | server default | Bottom margin |
| `margin_left` | `f32` (mm) | server default | Left margin |

Example request:

```bash
curl -X POST http://127.0.0.1:8080/render \
  -H "Content-Type: application/json" \
  -d '{
    "html": "<html><head><title>Annual Report</title></head><body><h1>1. Summary</h1><p>Generated by wkrs.</p></body></html>",
    "cover_html": "<html><body style=\"margin:0;background:#0f172a;color:#fff;padding:80px;\"><h1>Annual Report</h1></body></html>",
    "back_cover_html": "<html><body style=\"margin:0;background:#0f172a;color:#94a3b8;padding:80px;\"><p>Thank you</p></body></html>",
    "toc": true,
    "toc_title": "Contents",
    "toc_depth": 2,
    "header_left": "{{title}}",
    "header_right": "{{section}}",
    "header_line": true,
    "footer_left": "Confidential",
    "footer_right": "Page {{page}} / {{total_pages}}",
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

## 8. `wkhtmltopdf` → `wkrs` Migration Cheat Sheet

| `wkhtmltopdf` | `wkrs` | Notes |
| --- | --- | --- |
| `wkhtmltopdf in.html out.pdf` | `wkrs in.html out.pdf` | Direct drop-in positional syntax |
| `cover cover.html` | `--cover cover.html` | Flag instead of subcommand; full-bleed with no chrome |
| *(manual PDF merge)* | `--back-cover back.html` | Native full-bleed back cover appended cleanly |
| `toc` | `--toc` | Built-in two-pass HTML TOC + nested PDF outlines |
| `--toc-header-text "Title"` | `--toc-title "Title"` | Sets TOC `<h1>` heading |
| `--xsl-style-sheet toc.xsl` | `--toc-css toc.css` / `--toc-html toc.html` | Plain CSS/HTML instead of XSLT |
| `--toc-level-indentation` | `--toc-css` (`.lvl-2`, `.lvl-3`) | Standard CSS `padding-left` |
| `--header-html h.html` | `--header-html h.html` | Supports `{{var}}` and `[var]` placeholders |
| `--footer-html f.html` | `--footer-html f.html` | Supports `{{var}}` and `[var]` placeholders |
| `--header-left/center/right` | `--header-left/center/right` | Same flag names |
| `--footer-left/center/right` | `--footer-left/center/right` | Same flag names |
| `--header-line` / `--footer-line` | `--header-line` / `--footer-line` | Same flag names |
| `--header-spacing` / `--footer-spacing` | `--header-spacing` / `--footer-spacing` | Millimeters (default `4.0`) |
| `--page-offset N` | `--page-offset N` | Same flag name |
| `--page-size A4` | `--page-size a4` | Supports `a4`, `letter`, `legal`, `a3`, `a5` |
| `--orientation Landscape` | `--orientation landscape` | `portrait` or `landscape` |
| `-T/-R/-B/-L` (`--margin-*`) | `--margin-top/right/bottom/left` | Millimeters (default `15.0`) |
| `[page]` / `[topage]` | `{{page}}` / `{{total_pages}}` (or `[page]` / `[topage]`) | Both syntaxes work |
| `[title]` / `[section]` | `{{title}}` / `{{section}}` (or `[title]` / `[section]`) | Both syntaxes work |
| *(external wrapper service)* | `--serve --host 0.0.0.0 --port 8080` | Built-in Axum HTTP server |
