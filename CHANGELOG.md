# Changelog

All notable changes to **`wkhtmltopdf-rust` (`wkrs`)** are documented in this file.

## [0.7.7] - 2026-12-29

### Added
- **CSS `box-shadow` & `text-decoration` (`crates/wkrs-core`)**: Added layered vector rounded-rect outer drop shadows (`DisplayItem::BoxShadow`) and crisp `underline` / `line-through` decorations with `text-decoration-color` inheritance.
- **Container `overflow: hidden` Clipping (`engine/{layout,paginate,pdf}.rs`)**: Added balanced `PushClip` / `PopClip` primitives and resolved `<style>` stylesheet `linear-gradient(...)` rules so rounded cards with gradient headers and overflowing text clip cleanly without leaking across page slices.
- **PDF Clickable Link Annotations (`engine/{layout,pdf}.rs`, `pipeline/toc.rs`)**: Emits real PDF `/Link` URI annotations for external `<a href>` links and internal page-jump destinations for TOC entries.

### Improved
- **Multi-Page Raster Buffer Reuse (`engine/raster.rs`)**: Reuses per-worker RGB scratch buffers and pre-sizes PNG/JPEG output allocations (cutting 17-page JPEG export time by ~23.7% and peak RSS by ~21–32 MB with byte-identical output).

## [0.7.6] - 2026-12-28

### Changed
- **Faster Native Releases (`Cargo.toml`)**: Switched `[profile.release]` to `lto = "thin"` for faster multi-core release linking across Linux, macOS, and Windows while preserving `[profile.wasm-release]` (`opt-level = "z"`, `lto = true`) for compact WebAssembly bundles.
- **Automated Homebrew Tap Sync (`.github/workflows/release.yml`, `scripts/update_formula.py`)**: Automatically pushes the verified `Formula/wkrs.rb` to `strugglerx/homebrew-tap` after all 4 platform checksums are attached (when `HOMEBREW_TAP_TOKEN` is configured), and fixed `sha256` line indentation in `update_formula.py`.

## [0.7.5] - 2026-12-28

### Fixed
- **Release Pipeline Reliability (`.github/workflows/release.yml`)**: Switched `linux-arm64` to native `ubuntu-24.04-arm` and `windows-amd64` to native `windows-latest` inside the 4-way parallel `build` matrix (eliminating cross-compilation `ring` C-header errors), fixed the artifact upload glob (`wkrs-*-${{ matrix.name }}.*`), and gated `attach-macos` on `needs.build-macos.outputs.built == 'true'`.

## [0.7.4] - 2026-12-28

### Changed
- **Parallel Non-Blocking Release Pipeline (`.github/workflows/release.yml`, `scripts/update_formula.py`)**: Split `build-ubuntu` into a 4-way parallel `ubuntu-latest` matrix (`linux-amd64`, `linux-arm64`, `windows-amd64`, `wasm`) and decoupled `release` from `build-macos` so releases publish immediately once Ubuntu builds finish (~4–5 min), while `attach-macos` automatically uploads macOS binaries and updates `SHA256SUMS.txt` + `wkrs.rb` once the `macos-latest` queue completes.

## [0.7.3] - 2026-12-28

### Changed
- **Consolidated 2-Runner Release Pipeline (`.github/workflows/release.yml`)**: Merged `linux-amd64`, `linux-arm64`, `windows-amd64` (`cargo-xwin`), and `wasm` into a single `ubuntu-latest` cross-build job alongside a single `macos-latest` universal job (`macos-arm64` + `macos-amd64`), cutting runner contention and eliminating redundant VM queues.

## [0.7.2] - 2026-12-28

### Fixed
- **Single-Page Paging Seal Guard (`crates/wkrs-core/src/engine/overlay.rs`)**: Automatically skips painting `--paging-seal` (骑缝章) when a document has only 1 body page (`total_slices <= 1`), since single-page documents have no page seam.

## [0.7.1] - 2026-12-27

### Fixed
- **Non-Table `display: table` Heading Visibility (`crates/wkrs-core/src/engine/layout.rs`)**: Added `normalize_non_table_display_table` so non-`<table>` elements styled with `display: table` (widely emitted by `mdnice`, `doocs/md`, and WeChat article formatters on centered `<h2>` headings) render cleanly as normal block headings instead of disappearing during table layout, backed by a dedicated regression test.

## [0.7.0] - 2026-12-27

### Added & Improved
- **Pure-Rust WebP & GIF (First-Frame) Image Support (`crates/wkrs-core/src/engine/images.rs`)**: Added `image-webp` and `gif` decoding (WASM-portable) plus `data:image/webp;base64,...` and `data:image/gif;base64,...` support so modern web and WeChat images render with zero missing-image warnings.
- **Native Vector CSS `linear-gradient(...)` (`crates/wkrs-core/src/engine/gradient.rs` + `pdf.rs`)**: Renders CSS linear gradients directly as vector `krilla::paint::LinearGradient` paths clipped to rounded box bounds.
- **Smart Web & WeChat Article Hydration (`crates/wkrs-cli/src/fetch.rs` + `--user-agent`)**: Defaults to a modern desktop Chrome `User-Agent` (overridable via `--user-agent` / `user_agent` while preserving strict same-origin credential isolation), promotes `<img data-src>` / `data-original` lazy-load images, fetches remote images concurrently (`buffer_unordered(8)`), and extracts clean print-ready `#js_content` HTML on `mp.weixin.qq.com` (normalizing `viewbox` -> `viewBox` for inline SVGs and wrapping `<pre><code>` blocks cleanly).
- **Compact Card & Heading Orphan Pagination + Monospace CJK Fallback**: Protects compact bordered/backgrounded cards (`24pt ..= 0.45 * content_height`) from splitting across page breaks, prevents orphaned `h1`–`h3` headings at page bottoms, and appends system CJK fallbacks to `GenericFamily::Monospace` so code blocks render Chinese comments/strings with zero tofu.
- **3-Channel RGB Fast PNG Encoding (`--png-compression <fast|balanced|best>`)**: Strips redundant opaque alpha channels and pre-allocates output buffers (**8.9 ms** warm HTTP `fast` / **17.0 ms** `balanced` at half the PNG size).

## [0.6.1] - 2026-12-27

### Added & Improved
- **Persistent CDP Browser Reuse in `--serve` Mode (`crates/wkrs-cli/src/{cdp,server}.rs`)**: Added `SharedCdpPool` in `AppState` so `engine: "cdp"` requests lazily launch Chrome once, reuse the warm WebSocket across subsequent requests (auto-respawning if disconnected), open an isolated tab per request (`Target.createTarget`), always close the tab (`Target.closeTarget`) on completion or error, and terminate the child PID cleanly on server shutdown.
- **Automated Homebrew Formula SHA256 Sync (`scripts/update_formula.py` + `.github/workflows/release.yml`)**: Automatically populates `version` and all 4 platform SHA-256 checksums (`macos-arm64`, `macos-amd64`, `linux-arm64`, `linux-amd64`) from `SHA256SUMS.txt` and publishes a ready-to-install `wkrs.rb` asset alongside every GitHub Release.
- **Electronic Filing Receipt & Promo Poster Showcases**: Added `examples/receipt_ack.html` (`make demo-ack`, `docs/assets/preview_receipt_ack.jpg` with official red seal & vector QR) and `examples/poster_promo.html` (`make demo-poster`, `docs/assets/preview_poster.jpg` with inline SVG gradient wave backdrop & Flexbox cards).
- **Version `0.6.1` Sync**: Updated workspace crates, Java SDK (`sdks/java/`), Python SDK (`sdks/python/`), and `Formula/wkrs.rb` to `0.6.1`.

## [0.6.0] - 2026-12-27

### Added
- **Native Stdio MCP Server (`wkrs --mcp`, `crates/wkrs-cli/src/mcp.rs`)**: Zero-extra-dependency JSON-RPC 2.0 Model Context Protocol server (`2024-11-05`) over `stdin`/`stdout` (logs strictly on `stderr`), ready for Cursor, Antigravity, and Claude Desktop with 3 focused tools:
  - `render_pdf` — renders HTML or authenticated URLs to vector PDF (full cover, TOC, headers/footers, watermark, metadata, and `native`/`cdp` engine support), returning `{ path, bytes, pages, elapsed_ms }`.
  - `render_image` — exports PNG/JPEG snapshots or continuous `--long-image` rolls (`58mm`/`80mm`/`100x180`/custom mm), returning `{ paths, bytes, pages, elapsed_ms }`.
  - `get_capabilities` — reports all supported page sizes, thermal/label presets, 5 TOC themes, template variables, output formats, and engine modes.
- **Official Zero-Dependency Python 3.9+ SDK (`sdks/python/`)**: Pure-stdlib PEP 621 package (`wkrs` v0.6.0) with typed `RenderOptions` / `ImageOptions` dataclasses (100% JSON parity with `server.rs`), `WkrsHttpClient` (`urllib.request`), `WkrsCliClient` (`subprocess.run` + temp cleanup), 13 `unittest` tests, and FastAPI integration guide.
- **Homebrew Formula (`Formula/wkrs.rb`)**: Multi-platform Homebrew formula covering macOS (`macos-arm64`, `macos-amd64`) and Linux (`linux-amd64`, `linux-arm64`) GitHub Release tarballs.
- **Version `0.6.0` Sync**: Bumped workspace crates (`wkrs-core`, `wkrs-cli`, `wkrs-wasm`), Python SDK (`sdks/python/`), Java SDK (`sdks/java/`), and `Formula/wkrs.rb` to `0.6.0`.

## [0.5.1] - 2026-12-27

### Performance & Memory
- **Global SVG FontDB Cache (`crates/wkrs-core/src/engine/svg.rs`)**: Cached `OnceLock<Arc<usvg::fontdb::Database>>` so system fonts are scanned once per process across all `<svg>` elements (**2.3× faster** SVG rendering: `107.1 ms` → `46.4 ms`).
- **Zero-Copy `Arc<Vec<u8>>` Image Sharing**: Shared preloaded and repeated images via `Arc<Vec<u8>>` across `DisplayItem::Image` and `pdf.rs` XObject deduplication.
- **Process-Wide System Font Blob Cache (`crates/wkrs-core/src/engine/fonts.rs`)**: Keyed shared system font blobs by content fingerprint `(len, hash)`, eliminating cross-request `.ttc` re-allocation in `--serve` mode (**2.1× faster** warm HTTP `22.2 ms` avg / `80.3 MB` steady RSS; **3.0× lower** 32-page stress RSS `72.2 MB` at `153.7 ms`).
- **Parallel Multi-Page Image Rasterization (`crates/wkrs-core/src/engine/raster.rs`)**: Multi-core `std::thread::scope` rasterization + PNG/JPEG encoding (**2.5× faster** 6-page PNG export: `284.8 ms` → `112.5 ms`).

### Examples
- **Word-Style Mixed-Orientation Safety Inspection Report (`examples/safety_report.html` + `make demo-safety`)**: Added a sanitized 9-page enterprise report template (cover, Word-style TOC with `--toc-header-footer`, double-hairline running headers, centered page numbers, mobile-app card, repeating `<thead>`, and mid-document Landscape wide table).

## [0.5.0] - 2026-12-27

### Added
- **CSS `@page` Rules (`crates/wkrs-core/src/engine/css_page.rs`)**: Native parsing of `@page { size: ...; margin: ...; }` (named presets `A4`/`A3`/`A5`/`Letter`/`Legal`/`58mm`/`80mm`/`100x180`, `portrait`/`landscape`, explicit `<w> <h>` in `mm`/`cm`/`in`/`pt`/`px`, and 1–4 value margin shorthand) plus `@page :first` margin override and chrome suppression. Explicit CLI/JSON flags retain precedence.
- **Native Vector `<svg>` & `<img src="...svg">` (`crates/wkrs-core/src/engine/svg.rs`)**: Powered by `krilla-svg` + `usvg` (WASM-compatible), rendering inline `<svg>...</svg>`, local/remote `.svg` files, and `data:image/svg+xml` URIs directly as crisp PDF vector paths (zero rasterization blur, atomic across page breaks).
- **`stdin`/`stdout` (`-`), `--watch` Hot Reload & PDF Metadata**:
  - Pipe HTML from `stdin` (`wkrs - out.pdf`) and write binary PDF/image bytes to `stdout` (`wkrs in.html -`, logs routed cleanly to `stderr`).
  - Live template development via `--watch` (500ms mtime polling across input, cover, back-cover, header/footer, TOC, and seal files).
  - PDF document metadata via `--pdf-title`, `--pdf-author`, `--pdf-subject` (CLI, HTTP JSON `pdf_title`/`pdf_author`/`pdf_subject`, WASM, Go & Java SDKs) wired to `/Title`, `/Author`, `/Subject`.
- **Optional `--engine cdp` Hybrid Mode (`crates/wkrs-cli/src/cdp.rs`)**: Keep zero-browser `native` mode as default, or opt into `--engine cdp` (`--cdp-url`, `--wait-for-selector`, `--wait-ms`) to hydrate dynamic Vue / React / ECharts SPAs (converting `<canvas>` charts into embedded PNGs) and pipe the rendered DOM directly into `wkrs-core` for full `--cover`, `--toc`, `--watermark`, `--stamp`, and `--paging-seal` support.
- **Production Multi-Stage `Dockerfile`**: Minimal `debian:bookworm-slim` runtime image (`ca-certificates`, non-root `wkrs` user, bundled SIL OFL 1.1 CJK font pre-configured via `--font-dir /usr/share/fonts/noto`) exposing `8080`.
- **Vector SVG + `@page` Showcase**: Added `examples/svg_and_page_demo.html` and `docs/assets/preview_svg_page.jpg`, and bumped workspace crates and Java SDK (`sdks/java/`) to `0.5.0`.

## [0.4.0] - 2026-12-27

### Added
- **Direct HTTP/HTTPS URL Input (`wkrs https://... out.pdf`)**: `INPUT` and auxiliary flags (`--cover`, `--back-cover`, `--header-html`, `--footer-html`, `--toc-css`, `--toc-html`, `--toc-header-html`, `--toc-footer-html`, `--stamp`, `--paging-seal`) now accept `http://` and `https://` URLs directly using a pure-Rust `reqwest` (`rustls-tls`) fetcher in `crates/wkrs-cli/src/fetch.rs`, keeping `wkrs-core` 100% network-free and Browser WebAssembly compatible.
- **Custom Auth Headers, Cookies & Intranet TLS Controls**: Added `-H` / `--custom-header <KEY:VALUE>` (alias `--header`), `--cookie <COOKIE>`, `--http-timeout <SECS>` (default `15`), and `--insecure` (self-signed intranet TLS) on CLI, plus `url`, `headers`, `cookies`, `http_timeout`, and `insecure` on both `POST /render` and `POST /render-image`.
- **Same-Origin Credential Isolation**: Every redirect hop and subresource fetch verifies same-origin (`scheme + host + port`) against the page origin so `Authorization`, `Cookie`, and custom tokens are **never leaked** to third-party CDNs or cross-origin redirects.
- **Remote CSS & Image Hydration**: Automatically fetches and inlines `<link rel="stylesheet">` stylesheets and preloads remote `<img src="...">` assets into `RenderOptions.preloaded_images` (with per-URL deduplication) across body, covers, headers, and footers.
- **Full Go & Java SDK Parity**: Added `URL`, `Headers`, `Cookies`, `HTTPTimeout`, and `Insecure` support to both HTTP and CLI clients in `sdks/go/` and `sdks/java/` (bumped to `0.4.0`).

## [0.3.0] - 2026-12-27

### Added
- **Custom Page Dimensions (`--page-width` / `--page-height`)**: Override either or both paper dimensions in millimeters (`--page-width <MM>`, `--page-height <MM>` on CLI; `page_width_mm` / `page_height_mm` in HTTP `POST /render`, `POST /render-image`, and Browser WebAssembly `options_json`).
- **Thermal Receipt & Shipping Label Presets (`--page-size`)**: Added `58mm` (`58 × 210 mm`, `Receipt58`), `80mm` (`80 × 297 mm`, `Receipt80`), and `100x180` (`100 × 180 mm`, `Label100x180`) presets designed for POS thermal printers and express waybills.
- **Auto-Trimmed 203 DPI Roll Output**: Combined with `--long-image --dpi 203`, `wkrs` renders pixel-accurate thermal receipt images (`80 mm × 203 DPI ≈ 639 px` wide) tightly trimmed to content height with zero trailing paper waste.
- **Realistic 80mm POS Receipt Showcase**: Added `examples/receipt_80mm.html`, `make demo-receipt`, and visual preview `docs/assets/preview_receipt.jpg`.
- **Full SDK & WASM Parity**: Mirrored `58mm`/`80mm`/`100x180` presets and `page_width_mm`/`page_height_mm` across `crates/wkrs-wasm`, Go SDK (`sdks/go/`), and Java 11+ SDK (`sdks/java/`, bumped to `0.3.0`).

## [0.2.1] - 2026-12-27

### Added & Improved
- **Native ARM64 Linux Release Binary (`linux-arm64`)**: Added native ARM64 Linux builds on GitHub's `ubuntu-24.04-arm` runner.
- **Clean Platform Artifact Filenames**: Replaced raw Rust target triples in release archive names with concise, friendly platform identifiers (`linux-amd64`, `linux-arm64`, `macos-arm64`, `macos-amd64`, `windows-amd64`, `wasm`) while keeping `SHA256SUMS.txt` verification and automated `CHANGELOG.md` release notes.

## [0.2.0] - 2026-12-27

### Added
- **5 Built-in Auto-TOC Themes (`--toc-theme`)**: `word` *(default — standard Microsoft Word / Chinese formal report style with centered bold `目录`, uniform `font-weight: 400` across Levels 1–3 & page numbers, real vector dotted leaders, zero banners/pills/boxes, zero hardcoded `"CONTENTS"`)*, `modern`, `classic`, `executive`, and `minimal`, plus optional `--toc-subtitle`.
- **Optional TOC Running Headers & Footers**: Added `--toc-header-footer`, `--toc-header-html`, and `--toc-footer-html` with full parity across CLI, Axum `POST /render` JSON, Go SDK (`sdks/go/`), and Java SDK (`sdks/java/`).
- **True CSS `border-style: dotted` / `dashed`**: Vector dashed & round-cap dotted stroke rendering via `krilla::paint::StrokeDash` (powering crisp dotted TOC leaders and CSS borders).
- **Automated Release Notes**: `.github/workflows/release.yml` automatically extracts the current tag's section from `CHANGELOG.md` and appends the multi-platform Artifacts & Quick Start table.

### Improved
- **36% Smaller WASM Bundle**: Dedicated `[profile.wasm-release]` (`opt-level = "z"`, `panic = "abort"`, LTO), `wasm-opt -Oz`, and trimming unused `blitz-dom` features shrink `wkrs_wasm_bg.wasm` from `8.40 MiB` (`3.06 MiB` gzip) down to **`5.40 MiB` raw / `2.06 MiB` gzip-9**.
- **Pure-Chinese Demo Showcase & Previews**: Refined `examples/demo.html` headings to authentic pure Chinese and refreshed `docs/assets/preview_toc.jpg` & `docs/assets/preview_body.jpg`.
- **CI Formatting & Clean Packaging**: Formatted the full workspace with `cargo fmt --all` so CI `cargo fmt --check` passes cleanly, and bumped Java SDK (`io.github.wkrs:wkrs-java-sdk`) to `0.2.0` to match the Rust workspace crates.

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
- **WASM Target (`crates/wkrs-wasm`)**: Compiles cleanly to Browser WebAssembly (WASM) via `wasm-pack build crates/wkrs-wasm --target web --release` (`8.4 MiB` `.wasm`), with zero-CDN Web Worker demo in `examples/wasm-demo/` (auto-preloading a 1.21 MiB SIL OFL 1.1 `NotoSansSC` subset font) and guides in `docs/WASM_GUIDE.md` & `docs/WASM_GUIDE_ZH.md`.
- **Official Go SDK (`sdks/go/`)**: Go 1.22+ pure stdlib SDK supporting HTTP & CLI modes for PDF and image export.
- **Official Java 11+ SDK (`sdks/java/`)**: Zero-runtime-dependency Maven SDK (`io.github.wkrs:wkrs-java-sdk:0.1.0`) supporting HTTP & CLI modes for PDF and image export.

### Performance & Quality
- **Shared Font State & Batched Chrome Layout**: Cut 32-page stress report wall time from `1,119.5 ms` to **`207.5 ms` (5.4× faster)** and peak RSS from `1,551.6 MB` to **`216.2 MB` (7.2× less memory)**, with warm HTTP `--serve` averaging **`46.0 ms`** for 6-page showcase PDFs.
- **Benchmarks & Documentation**: Visual benchmark SVG (`docs/assets/benchmark.svg`), reproducible `scripts/bench.sh`, bilingual `README.md`/`README_ZH.md`, `docs/USAGE.md`/`docs/USAGE_ZH.md`, and `docs/WASM_GUIDE.md`/`docs/WASM_GUIDE_ZH.md`.
- **License**: Released under the source-available **MIT + NO CLAUDE License (MITNC-1.0)** (`LicenseRef-MITNC-1.0`).
