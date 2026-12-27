"""Comprehensive unittest suite for the zero-dependency ``wkrs`` Python SDK."""

from __future__ import annotations

import base64
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import stat
import sys
import tempfile
import threading
from typing import Any
import unittest

# Ensure ``sdks/python`` is importable when running unittest from repo root.
_SDK_ROOT = Path(__file__).resolve().parents[1]
if str(_SDK_ROOT) not in sys.path:
    sys.path.insert(0, str(_SDK_ROOT))

from wkrs import (  # noqa: E402
    ImageOptions,
    RenderOptions,
    WkrsCliClient,
    WkrsClient,
    WkrsError,
    WkrsHttpClient,
)

# Valid 1x1 transparent PNG
_PNG_1X1_BYTES = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="
)
_PNG_1X1_B64 = base64.b64encode(_PNG_1X1_BYTES).decode("ascii")
_FAKE_PDF_BYTES = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n%%EOF\n"
_FAKE_JPEG_BYTES = b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00\xff\xd9"


class _MockServerState:
    def __init__(self) -> None:
        self.last_method: str | None = None
        self.last_path: str | None = None
        self.last_headers: dict[str, str] = {}
        self.last_json: dict[str, Any] | None = None
        self.health_status: int = 200
        self.render_status: int = 200
        self.render_error_body: str = ""
        self.image_status: int = 200
        self.image_error_body: str = ""


def _start_mock_server() -> tuple[ThreadingHTTPServer, threading.Thread, _MockServerState]:
    state = _MockServerState()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
            return

        def _capture_headers(self) -> None:
            state.last_headers = {k.lower(): v for k, v in self.headers.items()}

        def do_GET(self) -> None:
            state.last_method = "GET"
            state.last_path = self.path
            self._capture_headers()
            if self.path == "/health":
                body = b"ok" if state.health_status == 200 else b"unhealthy"
                self.send_response(state.health_status)
                self.send_header("Content-Type", "text/plain")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
            self.send_response(404)
            self.end_headers()

        def do_POST(self) -> None:
            state.last_method = "POST"
            state.last_path = self.path
            self._capture_headers()
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(length) if length > 0 else b""
            state.last_json = json.loads(raw.decode("utf-8")) if raw else None

            if self.path == "/render":
                if state.render_status != 200:
                    err = state.render_error_body.encode("utf-8")
                    self.send_response(state.render_status)
                    self.send_header("Content-Type", "text/plain; charset=utf-8")
                    self.send_header("Content-Length", str(len(err)))
                    self.end_headers()
                    self.wfile.write(err)
                    return
                self.send_response(200)
                self.send_header("Content-Type", "application/pdf")
                self.send_header("Content-Length", str(len(_FAKE_PDF_BYTES)))
                self.end_headers()
                self.wfile.write(_FAKE_PDF_BYTES)
                return

            if self.path == "/render-image":
                if state.image_status != 200:
                    err = state.image_error_body.encode("utf-8")
                    self.send_response(state.image_status)
                    self.send_header("Content-Type", "text/plain; charset=utf-8")
                    self.send_header("Content-Length", str(len(err)))
                    self.end_headers()
                    self.wfile.write(err)
                    return
                fmt = (state.last_json or {}).get("format", "png")
                if fmt == "jpeg":
                    body = _FAKE_JPEG_BYTES
                    ctype = "image/jpeg"
                else:
                    body = _PNG_1X1_BYTES
                    ctype = "image/png"
                self.send_response(200)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return

            self.send_response(404)
            self.end_headers()

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(
        target=server.serve_forever, kwargs={"poll_interval": 0.05}, daemon=True
    )
    thread.start()
    return server, thread, state


class TestOptionsTypes(unittest.TestCase):
    def test_render_options_to_payload_omits_none_and_preserves_fields(self) -> None:
        opts = RenderOptions(
            html="<h1>年度财务报告</h1>",
            page_size="A4",
            page_width_mm=210.0,
            page_height_mm=297.0,
            orientation="portrait",
            margin_top=15.0,
            margin_right=12.5,
            margin_bottom=15.0,
            margin_left=12.5,
            toc=True,
            toc_title="目录",
            toc_theme="word",
            toc_depth=2,
            header_left="机密文档",
            header_line=True,
            footer_right="{{page}} / {{total_pages}}",
            watermark="内部资料",
            watermark_opacity=0.15,
            watermark_angle=-30.0,
            stamp_base64=_PNG_1X1_B64,
            stamp_pages="last",
            paging_seal_base64=_PNG_1X1_B64,
            pdf_title="年度报告",
            pdf_author="平台研发组",
            pdf_subject="财务汇总",
            engine="cdp",
            cdp_url="ws://127.0.0.1:9222/devtools/browser/abc",
            wait_for_selector="#chart-ready",
            wait_ms=800,
            headers={"X-Tenant": "acme"},
            cookies=["sid=xyz"],
        )
        opts.validate()
        payload = opts.to_payload()

        self.assertEqual(payload["html"], "<h1>年度财务报告</h1>")
        self.assertEqual(payload["page_size"], "A4")
        self.assertEqual(payload["margin_right"], 12.5)
        self.assertEqual(payload["toc"], True)
        self.assertEqual(payload["toc_depth"], 2)
        self.assertEqual(payload["watermark_angle"], -30.0)
        self.assertEqual(payload["engine"], "cdp")
        self.assertEqual(payload["wait_ms"], 800)
        self.assertNotIn("url", payload)
        self.assertNotIn("cover_html", payload)
        self.assertNotIn("toc_subtitle", payload)

    def test_options_validation_errors(self) -> None:
        with self.assertRaises(ValueError):
            RenderOptions().validate()
        with self.assertRaises(ValueError):
            RenderOptions(html="<p>x</p>", toc_depth=4).validate()
        with self.assertRaises(ValueError):
            RenderOptions(html="<p>x</p>", page_width_mm=0).validate()
        with self.assertRaises(ValueError):
            RenderOptions(html="<p>x</p>", http_timeout=0).validate()
        with self.assertRaises(ValueError):
            ImageOptions(html="<p>x</p>", format="bmp").validate()
        with self.assertRaises(ValueError):
            ImageOptions(html="<p>x</p>", quality=101).validate()
        with self.assertRaises(ValueError):
            ImageOptions(html="<p>x</p>", page=0).validate()
        with self.assertRaises(ValueError):
            ImageOptions(html="<p>x</p>", dpi=-72).validate()

    def test_image_options_normalizes_jpg_to_jpeg(self) -> None:
        opts = ImageOptions(html="<h1>Hi</h1>", format="JPG", quality=85)
        opts.validate()
        self.assertEqual(opts.resolved_format(), "jpeg")
        self.assertEqual(opts.to_payload()["format"], "jpeg")


class TestWkrsHttpClient(unittest.TestCase):
    def setUp(self) -> None:
        self.server, self.thread, self.state = _start_mock_server()
        host, port = self.server.server_address
        self.base_url = f"http://{host}:{port}"

    def tearDown(self) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=2.0)

    def test_protocol_conformance(self) -> None:
        client = WkrsHttpClient(self.base_url)
        self.assertIsInstance(client, WkrsClient)

    def test_health_ok_and_unhealthy(self) -> None:
        client = WkrsHttpClient(
            self.base_url,
            headers={"X-Client": "py-sdk"},
            bearer_token="secret-token",
        )
        self.assertTrue(client.health())
        self.assertEqual(self.state.last_method, "GET")
        self.assertEqual(self.state.last_path, "/health")
        self.assertEqual(self.state.last_headers.get("authorization"), "Bearer secret-token")
        self.assertEqual(self.state.last_headers.get("x-client"), "py-sdk")

        self.state.health_status = 503
        self.assertFalse(client.health())

    def test_render_pdf_with_cjk_and_full_payload(self) -> None:
        client = WkrsHttpClient(self.base_url, timeout=10.0, bearer_token="tok")
        pdf = client.render_pdf(
            RenderOptions(
                html="<h1>中文标题</h1><p>纯 Rust 矢量 PDF 引擎测试</p>",
                page_size="A4",
                orientation="landscape",
                margin_top=12.0,
                toc=True,
                toc_title="目录",
                watermark="机密",
                pdf_title="季度报告",
                pdf_author="小莫",
                engine="native",
            )
        )
        self.assertEqual(pdf, _FAKE_PDF_BYTES)
        self.assertEqual(self.state.last_method, "POST")
        self.assertEqual(self.state.last_path, "/render")
        self.assertIn("application/json", self.state.last_headers.get("content-type", ""))
        self.assertEqual(self.state.last_headers.get("authorization"), "Bearer tok")
        assert self.state.last_json is not None
        self.assertEqual(
            self.state.last_json["html"],
            "<h1>中文标题</h1><p>纯 Rust 矢量 PDF 引擎测试</p>",
        )
        self.assertEqual(self.state.last_json["toc_title"], "目录")
        self.assertEqual(self.state.last_json["watermark"], "机密")
        self.assertEqual(self.state.last_json["pdf_author"], "小莫")
        self.assertEqual(self.state.last_json["orientation"], "landscape")

    def test_render_image_png_and_jpeg(self) -> None:
        client = WkrsHttpClient(self.base_url)

        png = client.render_image(
            ImageOptions(
                html="<h1>小票</h1>",
                page_size="80mm",
                dpi=203.0,
                long_image=True,
            )
        )
        self.assertEqual(png, _PNG_1X1_BYTES)
        self.assertEqual(self.state.last_path, "/render-image")
        assert self.state.last_json is not None
        self.assertEqual(self.state.last_json["page_size"], "80mm")
        self.assertEqual(self.state.last_json["dpi"], 203.0)
        self.assertTrue(self.state.last_json["long_image"])

        jpg = client.render_image(
            ImageOptions(
                url="https://example.com/invoice",
                format="jpg",
                quality=90,
                page=1,
            )
        )
        self.assertEqual(jpg, _FAKE_JPEG_BYTES)
        assert self.state.last_json is not None
        self.assertEqual(self.state.last_json["format"], "jpeg")
        self.assertEqual(self.state.last_json["quality"], 90)
        self.assertEqual(self.state.last_json["page"], 1)

    def test_http_error_raises_wkrs_error_with_status_code(self) -> None:
        self.state.render_status = 400
        self.state.render_error_body = "empty HTML input"
        client = WkrsHttpClient(self.base_url)

        with self.assertRaises(WkrsError) as ctx:
            client.render_pdf(RenderOptions(html="<p>bad</p>"))
        self.assertEqual(ctx.exception.status_code, 400)
        self.assertEqual(ctx.exception.body, "empty HTML input")
        self.assertIn("400", str(ctx.exception))
        self.assertIn("empty HTML input", str(ctx.exception))

        self.state.image_status = 500
        self.state.image_error_body = "Image rendering failed"
        with self.assertRaises(WkrsError) as img_ctx:
            client.render_image(ImageOptions(html="<p>boom</p>"))
        self.assertEqual(img_ctx.exception.status_code, 500)
        self.assertIn("Image rendering failed", str(img_ctx.exception))

    def test_invalid_base_url_raises(self) -> None:
        with self.assertRaises(ValueError):
            WkrsHttpClient("")
        with self.assertRaises(ValueError):
            WkrsHttpClient("ftp://127.0.0.1:8080")


class TestWkrsCliClient(unittest.TestCase):
    def _create_fake_wkrs(self, directory: Path, script_body: str) -> Path:
        script = directory / "fake_wkrs.py"
        script.write_text(f"#!{sys.executable}\n{script_body}\n", encoding="utf-8")
        script.chmod(script.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        return script

    def test_protocol_conformance(self) -> None:
        client = WkrsCliClient()
        self.assertIsInstance(client, WkrsClient)

    def test_build_pdf_args_flags_and_temp_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = Path(tmp)
            client = WkrsCliClient("/usr/local/bin/wkrs", font_dir="/opt/fonts")
            opts = RenderOptions(
                html="<h1>正文</h1>",
                cover_html="<h1>封面</h1>",
                back_cover_html="<h1>封底</h1>",
                toc=True,
                toc_title="目录",
                toc_subtitle="2026 年度",
                toc_theme="Word",
                toc_depth=2,
                toc_css=".toc { color: #111; }",
                toc_html="<div>{{toc_items}}</div>",
                toc_header_footer=True,
                toc_header_html="<div>TOC Header</div>",
                toc_footer_html="<div>TOC Footer</div>",
                header_html="<div>Header</div>",
                footer_html="<div>Footer</div>",
                header_left="Left",
                header_center="Center",
                header_right="Right",
                header_line=True,
                header_spacing=5.5,
                footer_left="FLeft",
                footer_center="FCenter",
                footer_right="FRight",
                footer_line=True,
                footer_spacing=3.0,
                page_offset=-1,
                no_header_on_first_page=True,
                no_footer_on_first_page=True,
                watermark="机密",
                watermark_opacity=0.2,
                watermark_angle=-35.0,
                watermark_size=24.0,
                stamp_base64=f"data:image/png;base64,{_PNG_1X1_B64}",
                stamp_pages="1,3",
                stamp_width=40.0,
                stamp_right=20.0,
                stamp_bottom=18.0,
                stamp_opacity=0.85,
                stamp_angle=-8.0,
                paging_seal_base64=_PNG_1X1_B64,
                paging_seal_width=42.0,
                paging_seal_y=0.5,
                paging_seal_opacity=0.9,
                pdf_title="Title",
                pdf_author="Author",
                pdf_subject="Subject",
                engine="CDP",
                cdp_url="ws://127.0.0.1:9222",
                wait_for_selector=".done",
                wait_ms=1000,
                headers={"B-Key": "2", "A-Key": "1"},
                cookies=["sid=abc", "lang=zh"],
                http_timeout=25,
                insecure=True,
                page_size="A4",
                page_width_mm=210.0,
                page_height_mm=297.0,
                orientation="Landscape",
                margin_top=10.0,
                margin_right=11.0,
                margin_bottom=12.0,
                margin_left=13.0,
            )

            args = client.build_pdf_args(
                opts, tmp_dir, str(tmp_dir / "input.html"), tmp_dir / "output.pdf"
            )

            # Verify core flags
            self.assertIn("--toc", args)
            self.assertIn("--toc-theme", args)
            self.assertEqual(args[args.index("--toc-theme") + 1], "word")
            self.assertEqual(args[args.index("--toc-depth") + 1], "2")
            self.assertIn("--header-line", args)
            self.assertIn("--footer-line", args)
            self.assertIn("--page-offset=-1", args)
            self.assertIn("--no-header-on-first-page", args)
            self.assertIn("--no-footer-on-first-page", args)
            self.assertEqual(args[args.index("--watermark-angle") + 1], "-35")
            self.assertEqual(args[args.index("--engine") + 1], "cdp")
            self.assertEqual(args[args.index("--cdp-url") + 1], "ws://127.0.0.1:9222")
            self.assertEqual(args[args.index("--wait-for-selector") + 1], ".done")
            self.assertEqual(args[args.index("--wait-ms") + 1], "1000")
            self.assertEqual(args[args.index("--http-timeout") + 1], "25")
            self.assertIn("--insecure", args)
            self.assertEqual(args[args.index("--page-size") + 1], "a4")
            self.assertEqual(args[args.index("--page-width") + 1], "210")
            self.assertEqual(args[args.index("--page-height") + 1], "297")
            self.assertEqual(args[args.index("--orientation") + 1], "landscape")
            self.assertEqual(args[args.index("--font-dir") + 1], "/opt/fonts")

            # Custom headers must be deterministic (sorted by key)
            header_flags = [
                args[i + 1] for i, tok in enumerate(args) if tok == "--custom-header"
            ]
            self.assertEqual(header_flags, ["A-Key: 1", "B-Key: 2"])

            # Verify decoded base64 stamp & paging seal PNGs were written intact
            stamp_file = Path(args[args.index("--stamp") + 1])
            seal_file = Path(args[args.index("--paging-seal") + 1])
            self.assertEqual(stamp_file.read_bytes(), _PNG_1X1_BYTES)
            self.assertEqual(seal_file.read_bytes(), _PNG_1X1_BYTES)

            # Verify auxiliary HTML/CSS files exist
            self.assertEqual(
                Path(args[args.index("--cover") + 1]).read_text(encoding="utf-8"),
                "<h1>封面</h1>",
            )
            self.assertEqual(
                Path(args[args.index("--toc-css") + 1]).read_text(encoding="utf-8"),
                ".toc { color: #111; }",
            )

    def test_fake_binary_execution_pdf_image_multipage_and_errors(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = Path(tmp)
            record_path = tmp_dir / "recorded_args.json"
            fake_bin = self._create_fake_wkrs(
                tmp_dir,
                f"""
import json, pathlib, sys

args = sys.argv[1:]
if args == ["--version"]:
    print("wkrs 0.6.0")
    sys.exit(0)

if "--watermark" in args and args[args.index("--watermark") + 1] == "FAIL":
    sys.stderr.write("simulated render failure\\n")
    sys.exit(2)

pathlib.Path({str(record_path)!r}).write_text(json.dumps(args), encoding="utf-8")
out_path = pathlib.Path(args[-1])

if out_path.suffix == ".pdf":
    out_path.write_bytes({_FAKE_PDF_BYTES!r})
elif "--page" not in args and "--long-image" not in args:
    # Simulate multi-page wkrs fallback: stem-1.<ext>
    page1 = out_path.with_name(f"{{out_path.stem}}-1{{out_path.suffix}}")
    page1.write_bytes({_PNG_1X1_BYTES!r})
else:
    out_path.write_bytes({_FAKE_JPEG_BYTES!r})
""",
            )

            client = WkrsCliClient(fake_bin, font_dir="/tmp/fonts", timeout=15.0)
            self.assertTrue(client.health())

            # 1) PDF render + stamp base64
            pdf = client.render_pdf(
                RenderOptions(
                    html="<h1>CLI 测试</h1>",
                    page_size="A4",
                    stamp_base64=_PNG_1X1_B64,
                )
            )
            self.assertEqual(pdf, _FAKE_PDF_BYTES)
            recorded = json.loads(record_path.read_text(encoding="utf-8"))
            self.assertIn("--stamp", recorded)
            self.assertIn("--font-dir", recorded)

            # 2) Image render triggering multi-page output-1.png fallback
            png = client.render_image(
                ImageOptions(
                    html="<h1>Multi-page</h1>",
                    format="png",
                    dpi=144.0,
                )
            )
            self.assertEqual(png, _PNG_1X1_BYTES)

            # 3) Single-page JPEG render via URL input
            jpg = client.render_image(
                ImageOptions(
                    url="https://example.com/page",
                    format="jpeg",
                    quality=88,
                    page=1,
                )
            )
            self.assertEqual(jpg, _FAKE_JPEG_BYTES)
            recorded_img = json.loads(record_path.read_text(encoding="utf-8"))
            self.assertEqual(recorded_img[-2], "https://example.com/page")
            self.assertIn("--quality", recorded_img)

            # 4) Non-zero CLI exit raises WkrsError with exit_code
            with self.assertRaises(WkrsError) as err_ctx:
                client.render_pdf(RenderOptions(html="<p>err</p>", watermark="FAIL"))
            self.assertEqual(err_ctx.exception.exit_code, 2)
            self.assertIn("simulated render failure", str(err_ctx.exception))

            # 5) Invalid base64 stamp fails fast
            with self.assertRaises(WkrsError):
                client.render_pdf(
                    RenderOptions(html="<p>bad stamp</p>", stamp_base64="not-base64!!!")
                )

    def test_missing_binary_health_is_false(self) -> None:
        client = WkrsCliClient("/nonexistent/path/to/wkrs-binary-does-not-exist")
        self.assertFalse(client.health())
        with self.assertRaises(WkrsError):
            client.render_pdf(RenderOptions(html="<p>hello</p>"))


if __name__ == "__main__":
    unittest.main()
