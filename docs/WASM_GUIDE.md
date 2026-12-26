[English](WASM_GUIDE.md) | [简体中文](WASM_GUIDE_ZH.md) | [README](../README.md)

# `wkrs-wasm` Browser Guide

Complete guide for building, running locally, and loading CJK fonts into **`wkrs-wasm`** — running `wkhtmltopdf-rust` entirely inside the browser via WebAssembly with zero backend and zero CDN calls.

> **Live Online Playground (GitHub Pages):** [**https://strugglerx.github.io/wkhtmltopdf-rust/**](https://strugglerx.github.io/wkhtmltopdf-rust/)  
> Automatically preloads the bundled 1.21 MiB SIL OFL 1.1 Chinese font (`examples/wasm-demo/fonts/noto-sans-sc-subset.ttf`) — zero setup required!

---

## 1. Prerequisites

```bash
# 1. Add the WebAssembly compilation target (one-time)
rustup target add wasm32-unknown-unknown

# 2. Install wasm-pack (one-time)
cargo install wasm-pack
```

Verify both tools are ready:

```bash
rustup target list --installed | grep wasm32-unknown-unknown
wasm-pack --version
```

> Quick type-check without `wasm-pack`: `make wasm-check` runs `cargo check --target wasm32-unknown-unknown -p wkrs-wasm`.

---

## 2. Build the WASM Package

Build the size-optimized **wasm-release** WebAssembly bundle (`--profile wasm-release` uses `opt-level = "z"`, `panic = "abort"`, LTO, and `wasm-opt -Oz`, producing a **`5.40 MiB` raw / `2.06 MiB` gzip-9** `.wasm` module):

```bash
make wasm-build
# equivalent:
wasm-pack build crates/wkrs-wasm --target web --profile wasm-release
```

Generated output lives in `crates/wkrs-wasm/pkg/`:

```text
crates/wkrs-wasm/pkg/
├── wkrs_wasm.js       # ES module loader & JS glue
├── wkrs_wasm.d.ts     # TypeScript declarations
└── wkrs_wasm_bg.wasm  # Compiled WebAssembly module
```

---

## 3. Run the Local Browser Demo

Serve the **repository root** over HTTP (not `examples/wasm-demo/` alone, because `worker.js` imports `../../crates/wkrs-wasm/pkg/wkrs_wasm.js`):

```bash
make wasm-demo
# equivalent:
python3 -m http.server 8080
```

Then open in your browser:

```text
http://localhost:8080/examples/wasm-demo/
```

> **Why `file://` fails:** Modern browsers block both ES module Web Workers (`new Worker(..., { type: 'module' })`) and `WebAssembly.instantiateStreaming()` on `file://` URLs due to CORS and opaque-origin restrictions. Always serve over `http://` or `https://`.

---

## 4. Loading CJK Fonts in the Browser Sandbox

Browsers cannot read OS system fonts directly from disk. `wkrs-wasm` exposes in-memory font registration: you pass font file bytes (`Uint8Array[]`) into `render_pdf(html, fonts, optionsJson)`.

### In the Local Demo (`examples/wasm-demo/`)

**Zero-config Chinese rendering out of the box:** On startup, `examples/wasm-demo/index.html` automatically fetches the bundled **SIL OFL 1.1** subsetted font [`examples/wasm-demo/fonts/noto-sans-sc-subset.ttf`](../examples/wasm-demo/fonts/noto-sans-sc-subset.ttf) (~1.21 MiB, 4,691 codepoints covering ASCII, Latin-1, punctuation, symbols, and GB2312 Level-1 Simplified Chinese; license in [`OFL-LICENSE.txt`](../examples/wasm-demo/fonts/OFL-LICENSE.txt)) and shows a **`Built-in CJK (OFL)`** chip.

To add extra weights, serif styles, or rare characters, click **+ Load Font (.ttf / .otf / .ttc)** and pick any local font file:

- **macOS** (Finder: press `Cmd + Shift + G` to jump directly to these paths):
  - `/System/Library/Fonts/Supplemental/Arial Unicode.ttf` (single TTF, broad CJK coverage)
  - `/System/Library/Fonts/Hiragino Sans GB.ttc` (crisp Simplified Chinese sans-serif)
  - `/System/Library/Fonts/STHeiti Medium.ttc` / `/System/Library/Fonts/STHeiti Light.ttc`
  - `/System/Library/Fonts/Supplemental/Songti.ttc` (serif / editorial Chinese)
- **Linux**:
  - `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`
  - `/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc`
  - `/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc`

Loaded fonts stay in memory inside the demo session so you can tweak HTML and re-render without re-selecting the font file.

### Production Frontend Pattern

In a real web app, host a **subsetted** `.woff2` / `.ttf` font (e.g., 1–3 MB) on your own origin or intranet static server, cache the `ArrayBuffer` in the Cache API or IndexedDB, and pass it to the Web Worker:

```js
// main.js (production sketch)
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

Exported Rust / JS contract (`crates/wkrs-wasm/src/lib.rs`):

```js
import initWasm, { render_pdf } from './pkg/wkrs_wasm.js';

await initWasm();
const pdfBytes = render_pdf(html, [fontUint8Array], JSON.stringify(options));
// pdfBytes is a Uint8Array containing the generated %PDF-1.7 document
```

Supported `options` JSON keys in `wkrs-wasm`:
`page_size` (`"a4"|"letter"|"legal"|"a3"|"a5"`), `orientation` (`"portrait"|"landscape"`), `margin_top`, `margin_right`, `margin_bottom`, `margin_left` (mm), `toc` (bool), `toc_title`, `toc_depth` (`1..=3`), `watermark`.

---

## 5. Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `CompileError: WebAssembly.instantiateStreaming ... MIME type` | Server returned `application/octet-stream` instead of `application/wasm` | Use Python 3.10+ `http.server` or add `AddType application/wasm .wasm` / Nginx `types { application/wasm wasm; }` |
| `Failed to fetch ../../crates/wkrs-wasm/pkg/wkrs_wasm.js` | Server started inside `examples/wasm-demo/` instead of repo root, or `pkg/` not built yet | Run `make wasm-build` and start `make wasm-demo` from the repository root |
| Worker blocked / CORS error | Opened `index.html` via `file://` | Always open `http://localhost:8080/examples/wasm-demo/` |
| Chinese text renders blank / tofu boxes | Built-in font failed to load or character is outside the 4,691-codepoint subset | Verify you served the repo root (`make wasm-demo`) so `./fonts/noto-sans-sc-subset.ttf` loads, or attach a full local `.ttf`/`.otf`/`.ttc` CJK font (Section 4) |
| Huge `.wasm` file (~100+ MB) | Built in debug mode instead of `--profile wasm-release` | Rebuild with `make wasm-build` (`wasm-pack build crates/wkrs-wasm --target web --profile wasm-release`) |
| Slow initial font fetch / high tab memory | Full system `.ttc` collection (50+ MB) loaded over HTTP | Subset your CJK font (e.g. with `pyftsubset` / `fonttools`) and cache it in IndexedDB or Cache API |
