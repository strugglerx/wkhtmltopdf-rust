# wkrs Python SDK

Zero-dependency Python 3.9+ client SDK for [`wkhtmltopdf-rust` (`wkrs`)](../../README.md), supporting both:

- **HTTP mode** (`wkrs --serve`): `GET /health`, `POST /render`, `POST /render-image` via stdlib `urllib.request`
- **CLI mode** (local `wkrs` binary): subprocess execution via stdlib `subprocess.run` with automatic temporary file cleanup

Both `WkrsHttpClient` and `WkrsCliClient` implement the shared `WkrsClient` protocol.

## Installation

Install editable from a local checkout (zero third-party runtime dependencies):

```bash
pip install -e ./sdks/python
```

Or install directly without editable mode:

```bash
pip install ./sdks/python
```

## HTTP Mode (Recommended for Web Services)

Start the persistent rendering server:

```bash
wkrs --serve --host 127.0.0.1 --port 8080
```

Render PDF and PNG/JPEG images:

```python
from pathlib import Path
from wkrs import ImageOptions, RenderOptions, WkrsError, WkrsHttpClient

client = WkrsHttpClient(
    "http://127.0.0.1:8080",
    timeout=30.0,
    # bearer_token="optional-token",
    # headers={"X-Request-Id": "req-1"},
)

assert client.health()

# Vector PDF export with TOC, headers/footers, and watermark
pdf_bytes = client.render_pdf(
    RenderOptions(
        html="<h1>季度报告</h1><p>Hello wkrs</p>",
        page_size="A4",
        orientation="portrait",
        margin_top=15.0,
        margin_right=15.0,
        margin_bottom=15.0,
        margin_left=15.0,
        toc=True,
        toc_title="目录",
        header_left="Acme Corp",
        header_line=True,
        footer_right="{{page}} / {{total_pages}}",
        watermark="CONFIDENTIAL",
        pdf_title="季度报告",
    )
)
Path("report.pdf").write_bytes(pdf_bytes)

# Long-image PNG export (including 58mm / 80mm thermal receipts)
png_bytes = client.render_image(
    ImageOptions(
        html="<h1>小票预览</h1><p>203 DPI thermal receipt</p>",
        page_size="80mm",
        format="png",
        dpi=203.0,
        long_image=True,
    )
)
Path("receipt.png").write_bytes(png_bytes)

# Render an authenticated URL (optionally with hybrid CDP JS hydration)
remote_pdf = client.render_pdf(
    RenderOptions(
        url="https://intranet.corp.local/reports/q4",
        headers={"Authorization": "Bearer secret"},
        cookies=["sid=abc123"],
        http_timeout=20,
        insecure=True,
        engine="native",  # or "cdp" with wait_for_selector / wait_ms
    )
)
Path("remote.pdf").write_bytes(remote_pdf)
```

HTTP and CLI failures raise `WkrsError` with `status_code` (HTTP) or `exit_code` (CLI) and `body`.

## CLI Mode

```python
from pathlib import Path
from wkrs import ImageOptions, RenderOptions, WkrsCliClient

client = WkrsCliClient(
    bin_path="wkrs",          # or "/usr/local/bin/wkrs"
    font_dir="/usr/share/fonts",
    timeout=60.0,
)

pdf_bytes = client.render_pdf(
    RenderOptions(html="<h1>Local CLI Render</h1>", page_size="A4")
)
Path("local.pdf").write_bytes(pdf_bytes)

jpeg_bytes = client.render_image(
    ImageOptions(
        html="<h1>Page 1 Preview</h1>",
        format="jpeg",
        dpi=144.0,
        quality=88,
        page=1,
    )
)
Path("preview.jpg").write_bytes(jpeg_bytes)
```

## FastAPI Integration Snippet

Offload synchronous `WkrsHttpClient` calls to FastAPI's threadpool via `run_in_threadpool` (or a regular `def` route) so the async event loop stays non-blocking:

```python
from fastapi import FastAPI, HTTPException, Response
from fastapi.concurrency import run_in_threadpool
from wkrs import RenderOptions, WkrsError, WkrsHttpClient

app = FastAPI()
wkrs_client = WkrsHttpClient("http://127.0.0.1:8080", timeout=30.0)


@app.post("/export/pdf")
async def export_pdf(html: str) -> Response:
    try:
        pdf_bytes = await run_in_threadpool(
            wkrs_client.render_pdf,
            RenderOptions(html=html, page_size="A4", toc=True),
        )
    except WkrsError as exc:
        raise HTTPException(status_code=exc.status_code or 502, detail=str(exc)) from exc
    return Response(content=pdf_bytes, media_type="application/pdf")
```

## Run Tests & Example

```bash
python3 -m unittest discover -s sdks/python/tests -v
python3 sdks/python/examples/demo.py cli
```
