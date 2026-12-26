# Changelog

All notable changes to **`wkhtmltopdf-rust` (`wkrs`)** are documented in this file.

## [Unreleased]

### Added
- **5 Built-in Auto-TOC Themes (`--toc-theme`)**: `word` *(default — authentic Microsoft Word style with centered title, real vector dotted leaders, zero banners/pills/boxes)*, `modern`, `classic`, `executive`, and `minimal`, plus optional `--toc-subtitle` (removed hardcoded `"CONTENTS"` kicker).
- **TOC Running Headers & Footers**: Added `--toc-header-footer`, `--toc-header-html`, and `--toc-footer-html` across CLI, Axum `POST /render`, Go SDK, and Java SDK.
- **True CSS `border-style`**: Added `dotted` and `dashed` vector stroke patterns (`krilla::paint::StrokeDash`) in addition to `solid`.
- **Rich GitHub Release Notes**: `.github/workflows/release.yml` now extracts release notes from `CHANGELOG.md` and appends an Artifacts & Quick Start table.

### Improved
- **Smaller WASM Bundle**: Dedicated `[profile.wasm-release]` (`opt-level = "z"`, `panic = "abort"`, `wasm-opt -Oz`) and trimmed unused `blitz-dom` features shrink `wkrs_wasm_bg.wasm` from `8.40 MiB` to **`5.40 MiB` raw (`2.06 MiB` gzip-9)**.
- **Pure-Chinese Demo Showcase**: Cleaned `examples/demo.html` headings to authentic pure Chinese and refreshed `docs/assets/preview_toc.jpg` & `preview_body.jpg`.

## [0.1.0] - 2026-12-27

Initial public release of `wkrs` — a pure-Rust HTML/CSS to vector PDF & image rendering engine replacing `wkhtmltopdf` and `wkhtmltoimage` with zero headless browser overhead.

### Core Engine & Architecture
- **Cargo Workspace**: Cleanly split into `crates/wkrs-core` (platform-agnostic engine), `crates/wkrs-cli` (`wkrs` binary & Axum HTTP server), and `crates/wkrs-wasm` (browser WebAssembly `cdylib`).
- **Modern CSS Layout**: Powered by Blitz (`blitz-html` / `blitz-dom`, `stylo`, `taffy`, `parley`) supporting Flexbox, CSS Grid, HTML tables (zebra striping, automatic repeating `<thead>`, `border-collapse: collapse`, `colspan`/`rowspan`), rounded corners (`border-radius`), `page-break-before: always` / `break-before: page`, and `break-inside: avoid`.
- **Vector PDF & CJK Subsetting**: Emits selectable vector PDFs via `krilla` with ToUnicode CMap text extraction, single-pass shared font subsetting, system + recursive `--font-dir` discovery (`.ttf`/`.otf`/`.ttc`/`.otc`), and automatic `GenericFamily` registration for in-memory custom fonts.
- **Raster Images (`<img>`)**: Zero-decode PNG `IHDR` / JPEG `SOF` header sizing, local relative paths & Base64 data URIs, CSS `object-fit` (`fill`, `contain`, `cover`, `none`, `scale-down`) with rounded clipping, Krilla XObject deduplication, and atomic unbreakable pagination.

### Report Assembly & Enterprise Features
- **Front/Back Covers & Two-Pass Auto-TOC**: Full-bleed `--cover` and `--back-cover` (zero margins, no chrome), two-pass `--toc` with indented `h1`–`h3` dot-leaders and exact matching page numbers, customizable via `--toc-title`, `--toc-depth`, `--toc-css`, and `--toc-html`, plus nested PDF outline bookmarks (`/Outlines`).
- **Dynamic Running Headers & Footers**: Batched HTML templates (`--header-html` / `--footer-html`) and 3-column shorthand bars (`--header-*` / `--footer-*`, `--header-line` / `--footer-line`, `--header-spacing` / `--footer-spacing`, `--page-offset`, `--no-header-on-first-page`, `--no-footer-on-first-page`) supporting `{{page}}`, `{{total_pages}}`, `{{title}}`, `{{section}}`, `{{date}}`, and `wkhtmltopdf` `[page]`/`[topage]`/`[title]`/`[section]`.
- **Mixed Portrait / Landscape Sections**: Mid-document orientation switching via `<section data-orientation="landscape|portrait">` with orientation-grouped running headers/footers.
- **Enterprise Overlays**: Tiled diagonal text watermarks (`--watermark*`), transparent PNG official red stamps (`--stamp*` with `--stamp-pages last|first|all|1,3-5`), and cross-page paging seals / 骑缝章 (`--paging-seal*`) sliced flush along the right edge of body pages.

### Image Export (`wkhtmltoimage` Replacement)
- **Pure-Rust PNG & JPEG Export**: Powered by `hayro` + `png` + `jpeg-encoder` via `--format pdf|png|jpeg` (auto-detected from extension), `--dpi` (default `144`), `--quality` (default `88`), continuous `--long-image`, and single `--page` export.
- **HTTP Service (`--serve`)**: Built-in Axum server exposing `GET /health`, `POST /render` (full PDF pipeline parity), and `POST /render-image` (`image/png` or `image/jpeg`).

### Browser WebAssembly & Official SDKs
- **WASM Target (`crates/wkrs-wasm`)**: Compiles cleanly to `wasm32-unknown-unknown` via `wasm-pack build crates/wkrs-wasm --target web --release` (`8.4 MiB` `.wasm`), with zero-CDN Web Worker demo in `examples/wasm-demo/` (auto-preloading a 1.21 MiB SIL OFL 1.1 `NotoSansSC` subset font) and guides in `docs/WASM_GUIDE.md` & `docs/WASM_GUIDE_ZH.md`.
- **Official Go SDK (`sdks/go/`)**: Go 1.22+ pure stdlib SDK supporting HTTP & CLI modes for PDF and image export.
- **Official Java 11+ SDK (`sdks/java/`)**: Zero-runtime-dependency Maven SDK (`io.github.wkrs:wkrs-java-sdk:0.1.0`) supporting HTTP & CLI modes for PDF and image export.

### Performance & Quality
- **Shared Font State & Batched Chrome Layout**: Cut 32-page stress report wall time from `1,119.5 ms` to **`207.5 ms` (5.4× faster)** and peak RSS from `1,551.6 MB` to **`216.2 MB` (7.2× less memory)**, with warm HTTP `--serve` averaging **`46.0 ms`** for 6-page showcase PDFs.
- **Benchmarks & Documentation**: Visual benchmark SVG (`docs/assets/benchmark.svg`), reproducible `scripts/bench.sh`, bilingual `README.md`/`README_ZH.md`, `docs/USAGE.md`/`docs/USAGE_ZH.md`, and `docs/WASM_GUIDE.md`/`docs/WASM_GUIDE_ZH.md`.
- **License**: Released under the source-available **MIT + NO CLAUDE License (MITNC-1.0)** (`LicenseRef-MITNC-1.0`).
