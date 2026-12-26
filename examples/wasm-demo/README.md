# wkrs WASM Browser Demo

Zero-build, zero-CDN standalone HTML + Web Worker demo that renders HTML/CSS into vector PDFs entirely inside the browser via WebAssembly (`wkrs-wasm`).

## Quick Start (3 Steps)

### 1. Build the WASM package

```bash
wasm-pack build crates/wkrs-wasm --target web
```

> Prerequisites: `rustup target add wasm32-unknown-unknown` and `cargo install wasm-pack` (if not already installed).

### 2. Serve the repository root over HTTP

ES module Web Workers and `.wasm` streaming compilation require `http://` (not `file://`).

```bash
python3 -m http.server 8080
```

### 3. Open in your browser

Visit:

```text
http://localhost:8080/examples/wasm-demo/
```

## Notes

- **Fonts in the browser sandbox**: Browsers cannot read OS system fonts. Use the **+ Load Font (.ttf / .otf / .ttc)** picker to attach local font files (e.g. a CJK font such as `NotoSansCJK` / `PingFang` / `Hiragino Sans GB` for the Chinese sample preset).
- **Worker contract**: `worker.js` imports `../../crates/wkrs-wasm/pkg/wkrs_wasm.js`, initializes WASM once, accepts `{ type: 'render', html, fontBytes, options }`, invokes `render_pdf(html, fonts, optionsJson)`, and transfers the resulting `Uint8Array` back to the main thread without blocking the UI.
- **No external network calls**: All styles, scripts, and PDF generation run locally with zero CDN dependencies.
