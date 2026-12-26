/* global self */
// wkrs-wasm Web Worker
// Loads the wasm-pack ES module output once and renders HTML -> PDF off the main thread.

import initWasm, { render_pdf } from '../../crates/wkrs-wasm/pkg/wkrs_wasm.js';

let wasmInitPromise = null;

async function ensureWasmReady() {
  if (!wasmInitPromise) {
    wasmInitPromise = initWasm().catch((err) => {
      wasmInitPromise = null;
      throw err;
    });
  }
  return wasmInitPromise;
}

function normalizeFontBytes(input) {
  if (!input) return [];
  const list = Array.isArray(input) ? input : [input];
  const out = [];
  for (const item of list) {
    if (item instanceof Uint8Array) {
      out.push(item);
    } else if (item instanceof ArrayBuffer) {
      out.push(new Uint8Array(item));
    } else if (item && ArrayBuffer.isView(item)) {
      out.push(new Uint8Array(item.buffer, item.byteOffset, item.byteLength));
    } else if (item && item.bytes) {
      const b = item.bytes;
      if (b instanceof Uint8Array) out.push(b);
      else if (b instanceof ArrayBuffer) out.push(new Uint8Array(b));
    }
  }
  return out;
}

function toTransferableUint8Array(value) {
  if (!(value instanceof Uint8Array)) {
    return new Uint8Array(value);
  }
  // Transfer only when the view owns its entire backing ArrayBuffer.
  if (value.byteOffset === 0 && value.byteLength === value.buffer.byteLength) {
    return value;
  }
  return value.slice();
}

self.addEventListener('message', async (event) => {
  const data = event.data || {};
  const { id, type } = data;

  if (type === 'init') {
    const t0 = performance.now();
    try {
      await ensureWasmReady();
      self.postMessage({
        id,
        type: 'ready',
        ok: true,
        initMs: Math.round(performance.now() - t0),
      });
    } catch (err) {
      self.postMessage({
        id,
        type: 'error',
        ok: false,
        stage: 'init',
        error: err instanceof Error ? err.message : String(err),
      });
    }
    return;
  }

  if (type === 'render') {
    const { html = '', fontBytes = [], options = {} } = data;
    const t0 = performance.now();
    try {
      await ensureWasmReady();
      const tRenderStart = performance.now();
      const fonts = normalizeFontBytes(fontBytes);
      const optionsJson =
        typeof options === 'string' ? options : JSON.stringify(options || {});

      const rawPdf = render_pdf(html, fonts, optionsJson);
      const pdfBytes = toTransferableUint8Array(rawPdf);
      const renderMs = performance.now() - tRenderStart;
      const totalMs = performance.now() - t0;

      self.postMessage(
        {
          id,
          type: 'rendered',
          ok: true,
          pdfBytes,
          byteLength: pdfBytes.byteLength,
          renderMs: Number(renderMs.toFixed(1)),
          totalMs: Number(totalMs.toFixed(1)),
        },
        [pdfBytes.buffer]
      );
    } catch (err) {
      self.postMessage({
        id,
        type: 'error',
        ok: false,
        stage: 'render',
        error: err instanceof Error ? err.message : String(err),
      });
    }
  }
});
