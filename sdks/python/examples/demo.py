"""Runnable example demonstrating HTTP and CLI modes of the ``wkrs`` Python SDK.

Usage:
    # HTTP mode (start `wkrs --serve --host 127.0.0.1 --port 8080` first):
    python3 sdks/python/examples/demo.py http

    # CLI mode (uses local `wkrs` binary on PATH or WKRS_BIN):
    python3 sdks/python/examples/demo.py cli
"""

from __future__ import annotations

import os
from pathlib import Path
import sys

# Allow running directly from the repository checkout without pip install.
_SDK_ROOT = Path(__file__).resolve().parents[1]
if str(_SDK_ROOT) not in sys.path:
    sys.path.insert(0, str(_SDK_ROOT))

from wkrs import ImageOptions, RenderOptions, WkrsCliClient, WkrsClient, WkrsHttpClient

SAMPLE_HTML = """<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="utf-8" />
  <style>
    body { font-family: sans-serif; color: #1f2937; line-height: 1.6; }
    h1 { color: #0f172a; border-bottom: 2px solid #2563eb; padding-bottom: 6px; }
    table { width: 100%; border-collapse: collapse; margin-top: 12px; }
    th, td { border: 1px solid #cbd5e1; padding: 8px; text-align: left; }
    th { background: #f8fafc; }
  </style>
</head>
<body>
  <h1>季度业务汇总报告</h1>
  <p>由纯 Rust 渲染引擎 <strong>wkrs</strong> 与零依赖 Python SDK 生成。</p>
  <h2>关键指标</h2>
  <table>
    <thead><tr><th>指标</th><th>数值</th><th>同比</th></tr></thead>
    <tbody>
      <tr><td>PDF 生成耗时</td><td>~18 ms</td><td>-92%</td></tr>
      <tr><td>内存峰值</td><td>~24 MB</td><td>-95%</td></tr>
    </tbody>
  </table>
</body>
</html>
"""


def run_demo(client: WkrsClient, output_dir: Path) -> None:
    if not client.health():
        raise SystemExit("wkrs target is not healthy / reachable.")

    pdf_bytes = client.render_pdf(
        RenderOptions(
            html=SAMPLE_HTML,
            page_size="A4",
            orientation="portrait",
            margin_top=15.0,
            margin_right=15.0,
            margin_bottom=15.0,
            margin_left=15.0,
            toc=True,
            toc_title="目录",
            header_left="wkrs Python SDK",
            header_line=True,
            footer_right="{{page}} / {{total_pages}}",
            watermark="示例文档",
            pdf_title="季度业务汇总报告",
        )
    )
    pdf_path = output_dir / "wkrs_python_demo.pdf"
    pdf_path.write_bytes(pdf_bytes)
    print(f"Wrote PDF: {pdf_path} ({len(pdf_bytes)} bytes)")

    png_bytes = client.render_image(
        ImageOptions(
            html=SAMPLE_HTML,
            format="png",
            dpi=144.0,
            long_image=True,
            page_size="A4",
        )
    )
    png_path = output_dir / "wkrs_python_demo.png"
    png_path.write_bytes(png_bytes)
    print(f"Wrote PNG: {png_path} ({len(png_bytes)} bytes)")


def main() -> None:
    mode = sys.argv[1].lower() if len(sys.argv) > 1 else "cli"
    output_dir = Path(os.environ.get("WKRS_DEMO_OUT", "."))
    output_dir.mkdir(parents=True, exist_ok=True)

    if mode == "http":
        base_url = os.environ.get("WKRS_URL", "http://127.0.0.1:8080")
        client: WkrsClient = WkrsHttpClient(base_url, timeout=30.0)
    elif mode == "cli":
        bin_path = os.environ.get("WKRS_BIN", "wkrs")
        client = WkrsCliClient(bin_path=bin_path, timeout=60.0)
    else:
        raise SystemExit("Usage: python3 demo.py [http|cli]")

    run_demo(client, output_dir)


if __name__ == "__main__":
    main()
