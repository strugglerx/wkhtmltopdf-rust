# AGENTS.md — `wkhtmltopdf-rust` (`wkrs`) Engineering & Release Constitution

Authoritative project rules, architectural invariants, aesthetic standards, and CI/release conventions for all AI coding agents working in this repository.

---

## 1. Project Identity & License

- **Repository**: `https://github.com/strugglerx/wkhtmltopdf-rust` (binary: `wkrs`).
- **Scope**: Pure-Rust, zero-headless-browser HTML/CSS → Vector PDF & PNG/JPEG engine (`wkhtmltopdf` + `wkhtmltoimage` replacement), built-in Axum HTTP server, Browser WebAssembly (`wkrs-wasm`), and zero-dependency Go / Java 11+ SDKs.
- **License (Non-Negotiable)**: **MIT + NO CLAUDE License (`MITNC-1.0`, `LicenseRef-MITNC-1.0`)** in root [`LICENSE`](LICENSE), inherited by all crates via `license-file = "../../LICENSE"`.
  - Never revert `LICENSE` or crate metadata to plain `MIT`.
  - Never bundle proprietary OS fonts (`PingFang`, `Arial Unicode`, `Hiragino`, `Songti`, `STHeiti`, `Microsoft YaHei`) in the repo or WASM demo. Only genuine **SIL OFL 1.1** open-source fonts (with `OFL-LICENSE.txt`) may be committed under `examples/wasm-demo/fonts/`.

---

## 2. Architecture & Performance Invariants

### Cargo Workspace & Module Boundaries
Never collapse modules into monolithic "God files". Keep `crates/wkrs-cli/src/main.rs` ultra-thin (tracing init + CLI/HTTP dispatch only).

```text
crates/
├── wkrs-core/   # Platform-agnostic engine; zero CLI/Axum deps
│   └── src/
│       ├── types.rs            # PageSize, Orientation, Margins, TocTheme, RenderOptions
│       ├── engine/
│       │   ├── mod.rs          # Backend-agnostic DisplayList IR façade
│       │   ├── fonts.rs        # SharedFontState, --font-dir, in-memory custom_fonts
│       │   ├── images.rs       # Zero-decode PNG/JPEG sizing, Base64, CSS object-fit
│       │   ├── layout.rs       # Blitz HTML/CSS -> DisplayList IR & h1~h3 anchors
│       │   ├── paginate.rs     # Line/row/image-safe slicing & repeating <thead>
│       │   ├── chrome.rs       # Batched running header/footer templating
│       │   ├── overlay.rs      # Watermark, transparent PNG stamp & paging seal (骑缝章)
│       │   ├── pdf.rs          # Pure Krilla vector PDF + /Outlines (zero Blitz coupling)
│       │   └── raster.rs       # Pure-Rust Hayro + PNG/JPEG rasterizer (feature = "raster")
│       └── pipeline/{mod,toc,merge}.rs
├── wkrs-cli/    # Native `wkrs` binary + Axum HTTP server (100% CLI/HTTP flag parity)
└── wkrs-wasm/   # `cdylib` exporting `render_pdf(html, fonts, options_json)` (no system-fonts/raster)
```

- **Strict IR Decoupling**: `pdf.rs` and `raster.rs` must never import Blitz DOM or Parley types; all communication goes through `DisplayList` / `DisplayItem`.
- **WASM Portability**: Gate native-only filesystem/font/raster dependencies behind `wkrs-core` features (`system-fonts`, `raster`) so `wkrs-wasm` compiles cleanly for `wasm32-unknown-unknown` with `default-features = false`. Whenever `custom_fonts` are registered in `fonts.rs`, always append their `FamilyId`s to `GenericFamily::{SansSerif, Serif, Monospace, SystemUi}` so CSS fallbacks work in browser sandboxes.

### Performance, RSS & Build Profiles
- **Always reuse `SharedFontState`** across Cover, TOC, Body, Headers/Footers, and Back Cover; never instantiate a fresh `FontContext` per page.
- **Always batch chrome layout** via `render_all_header_bands` / `render_all_footer_bands` (1 `HtmlDocument` for all headers, 1 for all footers); never spawn one `HtmlDocument` per page.
- Preserve build profiles in root `Cargo.toml`:
  - `[profile.release]`: `lto = "thin"`, `codegen-units = 1`, `strip = true`.
  - `[profile.wasm-release]`: `inherits = "release"`, `opt-level = "z"`, `panic = "abort"`, `lto = true`, `codegen-units = 1`, `strip = false` (required so `wasm-bindgen` preserves `target_features`), paired with `wasm-opt = ["-Oz", "--enable-bulk-memory", "--enable-nontrapping-float-to-int"]` in `crates/wkrs-wasm/Cargo.toml`.

---

## 3. Typography, Layout & Aesthetic Standards

- **Auto-TOC (`crates/wkrs-core/src/pipeline/toc.rs`)**:
  - Default theme is **`word` (`TocTheme::Word`)** — authentic Microsoft Word / Chinese formal report style:
    - Centered bold `目录` title only; **uniform `font-weight: 400`** across Level 1, Level 2, Level 3, and all page numbers (never create jarring thick-vs-thin weight jumps between `lvl-1` and `lvl-2/3`).
    - Pure dark ink (`#111111` / `#222222`), clean indentation (`0px` / `22px` / `44px`), real vector dotted leaders (`krilla::paint::StrokeDash`), zero banners, zero colored pills, zero background boxes.
  - **NEVER inject a hardcoded `"CONTENTS"` kicker**. Render a subtitle only when `--toc-subtitle` is explicitly provided.
  - Chinese demo/report headings must be **pure Chinese** (no clunky parenthetical English like `(Executive Summary)`).
  - Keep all 5 themes (`word`, `modern`, `classic`, `executive`, `minimal`) and full customization flags (`--toc-title`, `--toc-subtitle`, `--toc-depth`, `--toc-css`, `--toc-html`, `--toc-header-footer`, `--toc-header-html`, `--toc-footer-html`) working together (`--toc-css` appends after theme CSS; `--toc-html` is full override).
- **Images & Tables**:
  - Always honor CSS `object-fit` (`fill`, `contain`, `cover`, `none`, `scale-down`) with outer-box + `border-radius` clipping — never distort circular charts or photos.
  - Treat `DisplayItem::Image` as an atomic unbreakable block across page breaks.
  - Preserve `border-collapse: collapse` single-line interior edge deduplication, `colspan`/`rowspan` layout, real `dotted`/`dashed` `StrokeDash` borders, and automatic repeating `<thead>` across page breaks.
- **Enterprise Document Features**:
  - Full-bleed `--cover` / `--back-cover` (zero margins, no chrome, zero shift to body page numbers or PDF outline targets).
  - Dynamic `--header-html` / `--footer-html` & shorthand bars (`{{page}}`, `{{total_pages}}`, `{{title}}`, `{{section}}`, `{{date}}`, `[page]`, `[topage]`, `[title]`, `[section]`).
  - Mixed Portrait/Landscape sections (`<section data-orientation="landscape|portrait">`) with orientation-grouped chrome.
  - Enterprise overlays (`--watermark*`, `--stamp*` with transparent RGBA PNG, `--paging-seal*` 骑缝章 sliced 100% flush along right edge) and pure-Rust PNG/JPEG export (`--format`, `--dpi`, `--quality`, `--long-image`, `--page`, `POST /render-image`).

---

## 4. SDKs, Documentation & Testing Rules

- **SDK Parity**: Every new CLI / `POST /render` / `POST /render-image` option must be mirrored in:
  - `sdks/go/` (`module github.com/strugglerx/wkhtmltopdf-rust/sdks/go`, Go 1.22+, **zero third-party deps**).
  - `sdks/java/` (`io.github.wkrs:wkrs-java-sdk`, Java 11+, **zero runtime deps**, JUnit 5 test scope only).
  - `sdks/python/` (`wkrs`, Python 3.9+, **zero third-party deps**, stdlib `unittest` tests).
- **Bilingual Docs & Visual Previews**: Keep `README.md`, `README_ZH.md`, `docs/USAGE.md`, `docs/USAGE_ZH.md`, `docs/WASM_GUIDE.md`, `docs/WASM_GUIDE_ZH.md`, `CHANGELOG.md`, `Makefile`, and `docs/assets/` (`preview_*.jpg`, `architecture.svg`, `benchmark.svg`) in sync with code changes.
- **No Raw `unknown` Triples in User-Facing Docs**: Never expose raw Rust/LLVM target triples containing `unknown` (e.g., `wasm32-unknown-unknown`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`) in user-facing prose, feature lists, or release names — use friendly labels (`Browser WebAssembly` / `WebAssembly (WASM)` / `ARM64 Linux` / `linux-amd64` / `linux-arm64`), reserving raw triples strictly for literal `rustup`/`cargo` CLI commands.

### Mandatory Pre-Commit Verification Checklist
Before any commit or PR, run and verify all relevant checks pass with zero warnings:
```bash
cargo fmt --all && cargo fmt --all -- --check          # Prevents CI formatting failures!
cargo clippy --all-targets -- -D warnings
cargo test
cargo check --target wasm32-unknown-unknown -p wkrs-wasm
(cd sdks/go && go test ./... && go vet ./...)
mvn -f sdks/java/pom.xml -B test
python3 -m unittest discover -s sdks/python/tests -v
```
For any layout, font, TOC, border, image, or overlay change, **always visually inspect** the rendered PDF/JPEG pages (via `read_file` on images/PDFs) before claiming done.

---

## 5. Git, `.gitignore` & Release Conventions

- **Release Artifacts (`.github/workflows/release.yml`)**:
  - Always use **clean, friendly platform names with NO `unknown`**:
    - `wkrs-<tag>-linux-amd64.tar.gz` (`x86_64-unknown-linux-gnu`, `ubuntu-latest`)
    - `wkrs-<tag>-linux-arm64.tar.gz` (`aarch64-unknown-linux-gnu`, `ubuntu-24.04-arm`)
    - `wkrs-<tag>-macos-arm64.tar.gz` (`aarch64-apple-darwin`, `macos-latest`)
    - `wkrs-<tag>-macos-amd64.tar.gz` (`x86_64-apple-darwin`, `macos-latest`)
    - `wkrs-<tag>-windows-amd64.zip` (`x86_64-pc-windows-msvc`, `windows-latest`)
    - `wkrs-<tag>-wasm.tar.gz` (`wasm-pack build crates/wkrs-wasm --target web --profile wasm-release`)
    - `SHA256SUMS.txt`
  - Every release tag `vX.Y.Z` must have a matching `## [X.Y.Z] - YYYY-MM-DD` section at the top of `CHANGELOG.md` so `release.yml` extracts release notes automatically.
  - **Release Bump & Tagging Workflow** (standard habit for every minor/patch release):
    1. Sync `version = "X.Y.Z"` across `crates/wkrs-{core,cli,wasm}/Cargo.toml`, `sdks/java/pom.xml`, `sdks/java/README.md`, `sdks/python/pyproject.toml`, `Formula/wkrs.rb`, `README.md`, `README_ZH.md`, `docs/USAGE.md`, and `docs/USAGE_ZH.md` (so `wkrs --version` == Java/Python SDK == Formula == Git tag `vX.Y.Z`).
    2. Prepend `## [X.Y.Z] - YYYY-MM-DD` to `CHANGELOG.md` with concise performance/feature/example highlights.
    3. Run the full Pre-Commit Verification Checklist above (`fmt`, `clippy -D warnings`, `cargo test`, `wasm32` check, Go SDK, Java SDK).
    4. Commit cleanly (`chore(release): prepare vX.Y.Z`), push `origin main`, create annotated tag `git tag -a vX.Y.Z -m "Release vX.Y.Z"`, and `git push origin vX.Y.Z` to trigger `.github/workflows/release.yml`.
  - **Never force-push tags or rewrite published history**; cut a new patch tag (`vX.Y.Z+1`) instead.
- **`.gitignore` Hygiene**: Never commit `/target`, `crates/wkrs-wasm/pkg/`, `/crates/LICENSE` (recreated by `wasm-pack`), `sdks/java/target/`, `*.class`, `sdks/go/*.test`, or generated `examples/*.{pdf,png,jpg,jpeg}` (keep `examples/assets/**` and `docs/assets/**` tracked).
