"""HTTP and CLI clients for ``wkhtmltopdf-rust`` (``wkrs``)."""

from __future__ import annotations

import base64
import binascii
import json
import os
from pathlib import Path
import subprocess
import tempfile
from typing import Mapping, Protocol, runtime_checkable
import urllib.error
import urllib.parse
import urllib.request

from .types import ImageOptions, RenderOptions, WkrsError

_MAX_ERROR_BODY_BYTES = 64 * 1024


@runtime_checkable
class WkrsClient(Protocol):
    """Common rendering protocol implemented by HTTP and CLI clients."""

    def health(self) -> bool:
        """Return ``True`` when the underlying ``wkrs`` service or binary is healthy."""
        ...

    def render_pdf(self, options: RenderOptions) -> bytes:
        """Render HTML or a URL into vector PDF bytes."""
        ...

    def render_image(self, options: ImageOptions) -> bytes:
        """Render HTML or a URL into PNG or JPEG bytes."""
        ...


class WkrsHttpClient:
    """Zero-dependency HTTP client for a running ``wkrs --serve`` instance."""

    def __init__(
        self,
        base_url: str,
        timeout: float = 30.0,
        headers: Mapping[str, str] | None = None,
        bearer_token: str | None = None,
    ) -> None:
        self.base_url = _normalize_base_url(base_url)
        if isinstance(timeout, bool) or timeout <= 0:
            raise ValueError(f"wkrs: timeout must be positive, got {timeout!r}")
        self.timeout = float(timeout)

        merged_headers: dict[str, str] = {}
        if headers:
            for key, value in headers.items():
                merged_headers[str(key)] = str(value)
        if bearer_token:
            merged_headers["Authorization"] = f"Bearer {bearer_token}"
        self._headers = merged_headers

    def health(self) -> bool:
        """Send ``GET /health`` and return ``True`` on any 2xx response."""
        req = urllib.request.Request(
            f"{self.base_url}/health",
            headers=dict(self._headers),
            method="GET",
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                status = getattr(resp, "status", resp.getcode())
                return 200 <= int(status) < 300
        except (urllib.error.URLError, TimeoutError, OSError):
            return False

    def render_pdf(self, options: RenderOptions) -> bytes:
        """Send ``POST /render`` with JSON options and return PDF bytes."""
        if not isinstance(options, RenderOptions):
            raise TypeError(
                f"wkrs: expected RenderOptions, got {type(options).__name__}"
            )
        options.validate()
        payload = json.dumps(options.to_payload(), ensure_ascii=False).encode("utf-8")
        return self._post_json("/render", payload, accept="application/pdf")

    def render_image(self, options: ImageOptions) -> bytes:
        """Send ``POST /render-image`` with JSON options and return PNG/JPEG bytes."""
        if not isinstance(options, ImageOptions):
            raise TypeError(
                f"wkrs: expected ImageOptions, got {type(options).__name__}"
            )
        options.validate()
        fmt = options.resolved_format()
        accept = "image/jpeg" if fmt == "jpeg" else "image/png"
        payload = json.dumps(options.to_payload(), ensure_ascii=False).encode("utf-8")
        return self._post_json("/render-image", payload, accept=accept)

    def _post_json(self, path: str, body: bytes, *, accept: str) -> bytes:
        headers = dict(self._headers)
        headers["Content-Type"] = "application/json; charset=utf-8"
        headers.setdefault("Accept", accept)
        req = urllib.request.Request(
            f"{self.base_url}{path}",
            data=body,
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                status = getattr(resp, "status", resp.getcode())
                data = resp.read()
                if status is not None and not (200 <= int(status) < 300):
                    text = data[:_MAX_ERROR_BODY_BYTES].decode(
                        "utf-8", errors="replace"
                    )
                    raise WkrsError(
                        _format_http_error("POST", path, int(status), text),
                        status_code=int(status),
                        body=text,
                    )
                return data
        except urllib.error.HTTPError as exc:
            raw_err = b""
            try:
                raw_err = exc.read(_MAX_ERROR_BODY_BYTES)
            except OSError:
                pass
            text = raw_err.decode("utf-8", errors="replace").strip()
            raise WkrsError(
                _format_http_error("POST", path, exc.code, text),
                status_code=exc.code,
                body=text,
            ) from exc
        except urllib.error.URLError as exc:
            raise WkrsError(
                f"wkrs: POST {path} request failed: {exc.reason}"
            ) from exc
        except (TimeoutError, OSError) as exc:
            raise WkrsError(f"wkrs: POST {path} request failed: {exc}") from exc


class WkrsCliClient:
    """Zero-dependency local CLI client wrapping the ``wkrs`` binary."""

    def __init__(
        self,
        bin_path: str | os.PathLike[str] = "wkrs",
        font_dir: str | os.PathLike[str] | None = None,
        timeout: float = 60.0,
    ) -> None:
        raw_bin = os.fspath(bin_path).strip()
        self.bin_path = raw_bin or "wkrs"
        self.font_dir = os.fspath(font_dir) if font_dir is not None else None
        if isinstance(timeout, bool) or timeout <= 0:
            raise ValueError(f"wkrs: timeout must be positive, got {timeout!r}")
        self.timeout = float(timeout)

    def health(self) -> bool:
        """Run ``wkrs --version`` and return ``True`` if it exits cleanly."""
        try:
            proc = subprocess.run(
                [self.bin_path, "--version"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=self.timeout,
                check=False,
            )
        except (OSError, subprocess.SubprocessError):
            return False
        return proc.returncode == 0

    def render_pdf(self, options: RenderOptions) -> bytes:
        """Invoke the local ``wkrs`` binary to render HTML/URL to PDF bytes."""
        if not isinstance(options, RenderOptions):
            raise TypeError(
                f"wkrs: expected RenderOptions, got {type(options).__name__}"
            )
        options.validate()

        with tempfile.TemporaryDirectory(prefix="wkrs-py-") as tmp:
            tmp_dir = Path(tmp)
            input_source = _prepare_input_source(options.html, options.url, tmp_dir)
            output_path = tmp_dir / "output.pdf"
            args = self.build_pdf_args(options, tmp_dir, input_source, output_path)
            self._run(args)
            try:
                return output_path.read_bytes()
            except OSError as exc:
                raise WkrsError(
                    f"wkrs: failed to read rendered PDF from {output_path}: {exc}"
                ) from exc

    def render_image(self, options: ImageOptions) -> bytes:
        """Invoke the local ``wkrs`` binary to render HTML/URL to PNG or JPEG bytes."""
        if not isinstance(options, ImageOptions):
            raise TypeError(
                f"wkrs: expected ImageOptions, got {type(options).__name__}"
            )
        options.validate()
        fmt = options.resolved_format()

        with tempfile.TemporaryDirectory(prefix="wkrs-py-") as tmp:
            tmp_dir = Path(tmp)
            input_source = _prepare_input_source(options.html, options.url, tmp_dir)
            output_path = tmp_dir / f"output.{fmt}"
            args = self.build_image_args(options, input_source, output_path, fmt=fmt)
            self._run(args)

            # Multi-page renders without --page / --long-image write output-1.<ext>.
            candidates = [output_path, tmp_dir / f"output-1.{fmt}"]
            if fmt == "jpeg":
                candidates.append(tmp_dir / "output-1.jpg")
            for candidate in candidates:
                if candidate.is_file():
                    try:
                        return candidate.read_bytes()
                    except OSError as exc:
                        raise WkrsError(
                            f"wkrs: failed to read rendered image from {candidate}: {exc}"
                        ) from exc

            raise WkrsError(
                f"wkrs: rendered image not found at {output_path} or output-1.{fmt}"
            )

    def build_pdf_args(
        self,
        options: RenderOptions,
        tmp_dir: Path,
        input_source: str,
        output_path: Path,
    ) -> list[str]:
        """Build ``wkrs`` CLI arguments for PDF rendering, writing auxiliary temp files."""
        args: list[str] = []

        if options.cover_html:
            args.extend(
                ["--cover", _write_temp_text(tmp_dir, "cover.html", options.cover_html)]
            )
        if options.back_cover_html:
            args.extend(
                [
                    "--back-cover",
                    _write_temp_text(
                        tmp_dir, "back_cover.html", options.back_cover_html
                    ),
                ]
            )

        if options.toc:
            args.append("--toc")
        if options.toc_title:
            args.extend(["--toc-title", options.toc_title])
        if options.toc_subtitle:
            args.extend(["--toc-subtitle", options.toc_subtitle])
        if options.toc_theme:
            args.extend(["--toc-theme", options.toc_theme.strip().lower()])
        if options.toc_depth is not None:
            args.extend(["--toc-depth", str(options.toc_depth)])
        if options.toc_css:
            args.extend(
                ["--toc-css", _write_temp_text(tmp_dir, "toc.css", options.toc_css)]
            )
        if options.toc_html:
            args.extend(
                ["--toc-html", _write_temp_text(tmp_dir, "toc.html", options.toc_html)]
            )
        if options.toc_header_footer:
            args.append("--toc-header-footer")
        if options.toc_header_html:
            args.extend(
                [
                    "--toc-header-html",
                    _write_temp_text(
                        tmp_dir, "toc_header.html", options.toc_header_html
                    ),
                ]
            )
        if options.toc_footer_html:
            args.extend(
                [
                    "--toc-footer-html",
                    _write_temp_text(
                        tmp_dir, "toc_footer.html", options.toc_footer_html
                    ),
                ]
            )

        if options.header_html:
            args.extend(
                [
                    "--header-html",
                    _write_temp_text(tmp_dir, "header.html", options.header_html),
                ]
            )
        if options.footer_html:
            args.extend(
                [
                    "--footer-html",
                    _write_temp_text(tmp_dir, "footer.html", options.footer_html),
                ]
            )
        if options.header_left:
            args.extend(["--header-left", options.header_left])
        if options.header_center:
            args.extend(["--header-center", options.header_center])
        if options.header_right:
            args.extend(["--header-right", options.header_right])
        if options.header_line:
            args.append("--header-line")
        if options.header_spacing is not None:
            args.extend(["--header-spacing", _format_number(options.header_spacing)])
        if options.footer_left:
            args.extend(["--footer-left", options.footer_left])
        if options.footer_center:
            args.extend(["--footer-center", options.footer_center])
        if options.footer_right:
            args.extend(["--footer-right", options.footer_right])
        if options.footer_line:
            args.append("--footer-line")
        if options.footer_spacing is not None:
            args.extend(["--footer-spacing", _format_number(options.footer_spacing)])
        if options.page_offset is not None and options.page_offset != 0:
            if options.page_offset < 0:
                args.append(f"--page-offset={options.page_offset}")
            else:
                args.extend(["--page-offset", str(options.page_offset)])
        if options.no_header_on_first_page:
            args.append("--no-header-on-first-page")
        if options.no_footer_on_first_page:
            args.append("--no-footer-on-first-page")

        if options.watermark:
            args.extend(["--watermark", options.watermark])
        if options.watermark_opacity is not None:
            args.extend(
                ["--watermark-opacity", _format_number(options.watermark_opacity)]
            )
        if options.watermark_angle is not None:
            args.extend(["--watermark-angle", _format_number(options.watermark_angle)])
        if options.watermark_size is not None:
            args.extend(["--watermark-size", _format_number(options.watermark_size)])

        if options.stamp_base64:
            args.extend(
                [
                    "--stamp",
                    _write_base64_png(tmp_dir, "stamp.png", options.stamp_base64),
                ]
            )
        if options.stamp_pages:
            args.extend(["--stamp-pages", options.stamp_pages])
        if options.stamp_width is not None:
            args.extend(["--stamp-width", _format_number(options.stamp_width)])
        if options.stamp_right is not None:
            args.extend(["--stamp-right", _format_number(options.stamp_right)])
        if options.stamp_bottom is not None:
            args.extend(["--stamp-bottom", _format_number(options.stamp_bottom)])
        if options.stamp_opacity is not None:
            args.extend(["--stamp-opacity", _format_number(options.stamp_opacity)])
        if options.stamp_angle is not None:
            args.extend(["--stamp-angle", _format_number(options.stamp_angle)])

        if options.paging_seal_base64:
            args.extend(
                [
                    "--paging-seal",
                    _write_base64_png(
                        tmp_dir, "paging_seal.png", options.paging_seal_base64
                    ),
                ]
            )
        if options.paging_seal_width is not None:
            args.extend(
                ["--paging-seal-width", _format_number(options.paging_seal_width)]
            )
        if options.paging_seal_y is not None:
            args.extend(["--paging-seal-y", _format_number(options.paging_seal_y)])
        if options.paging_seal_opacity is not None:
            args.extend(
                ["--paging-seal-opacity", _format_number(options.paging_seal_opacity)]
            )

        if options.pdf_title:
            args.extend(["--pdf-title", options.pdf_title])
        if options.pdf_author:
            args.extend(["--pdf-author", options.pdf_author])
        if options.pdf_subject:
            args.extend(["--pdf-subject", options.pdf_subject])

        _append_engine_args(
            args,
            options.engine,
            options.cdp_url,
            options.wait_for_selector,
            options.wait_ms,
        )
        _append_http_args(
            args,
            options.headers,
            options.cookies,
            options.http_timeout,
            options.insecure,
        )
        self._append_page_args(
            args,
            options.page_size,
            options.page_width_mm,
            options.page_height_mm,
            options.orientation,
            options.margin_top,
            options.margin_right,
            options.margin_bottom,
            options.margin_left,
        )
        args.extend([input_source, str(output_path)])
        return args

    def build_image_args(
        self,
        options: ImageOptions,
        input_source: str,
        output_path: Path,
        *,
        fmt: str | None = None,
    ) -> list[str]:
        """Build ``wkrs`` CLI arguments for PNG/JPEG raster rendering."""
        resolved = fmt or options.resolved_format()
        args: list[str] = ["--format", resolved]
        if options.dpi is not None:
            args.extend(["--dpi", _format_number(options.dpi)])
        if options.quality is not None:
            args.extend(["--quality", str(options.quality)])
        if options.png_compression:
            args.extend(["--png-compression", options.png_compression.strip().lower()])
        if options.long_image:
            args.append("--long-image")
        if options.page is not None:
            args.extend(["--page", str(options.page)])

        _append_engine_args(
            args,
            options.engine,
            options.cdp_url,
            options.wait_for_selector,
            options.wait_ms,
        )
        _append_http_args(
            args,
            options.headers,
            options.cookies,
            options.http_timeout,
            options.insecure,
        )
        self._append_page_args(
            args,
            options.page_size,
            options.page_width_mm,
            options.page_height_mm,
            options.orientation,
            options.margin_top,
            options.margin_right,
            options.margin_bottom,
            options.margin_left,
        )
        args.extend([input_source, str(output_path)])
        return args

    def _append_page_args(
        self,
        args: list[str],
        page_size: str | None,
        page_width_mm: float | None,
        page_height_mm: float | None,
        orientation: str | None,
        margin_top: float | None,
        margin_right: float | None,
        margin_bottom: float | None,
        margin_left: float | None,
    ) -> None:
        if page_size:
            args.extend(["--page-size", page_size.strip().lower()])
        if page_width_mm is not None:
            args.extend(["--page-width", _format_number(page_width_mm)])
        if page_height_mm is not None:
            args.extend(["--page-height", _format_number(page_height_mm)])
        if orientation:
            args.extend(["--orientation", orientation.strip().lower()])
        if margin_top is not None:
            args.extend(["--margin-top", _format_number(margin_top)])
        if margin_right is not None:
            args.extend(["--margin-right", _format_number(margin_right)])
        if margin_bottom is not None:
            args.extend(["--margin-bottom", _format_number(margin_bottom)])
        if margin_left is not None:
            args.extend(["--margin-left", _format_number(margin_left)])
        if self.font_dir:
            args.extend(["--font-dir", self.font_dir])

    def _run(self, args: list[str]) -> None:
        cmd = [self.bin_path, *args]
        try:
            proc = subprocess.run(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=self.timeout,
                check=False,
            )
        except subprocess.TimeoutExpired as exc:
            raise WkrsError(
                f"wkrs: CLI timed out after {self.timeout:g}s ({self.bin_path})"
            ) from exc
        except OSError as exc:
            raise WkrsError(
                f"wkrs: failed to execute {self.bin_path!r}: {exc}"
            ) from exc

        if proc.returncode != 0:
            stderr = proc.stderr[:_MAX_ERROR_BODY_BYTES].decode(
                "utf-8", errors="replace"
            ).strip()
            msg = f"wkrs: CLI exited with status {proc.returncode}"
            if stderr:
                msg = f"{msg}: {stderr}"
            raise WkrsError(msg, exit_code=proc.returncode, body=stderr)


def _normalize_base_url(raw: str) -> str:
    if not isinstance(raw, str) or not raw.strip():
        raise ValueError("wkrs: base_url must not be empty")
    trimmed = raw.strip().rstrip("/")
    parsed = urllib.parse.urlparse(trimmed)
    if parsed.scheme not in ("http", "https") or not parsed.netloc:
        raise ValueError(
            f"wkrs: base_url must include http:// or https:// scheme and host, got {raw!r}"
        )
    return trimmed


def _format_http_error(method: str, path: str, status_code: int, body: str) -> str:
    if body:
        return f"wkrs: {method} {path} failed with status {status_code}: {body}"
    return f"wkrs: {method} {path} failed with status {status_code}"


def _prepare_input_source(
    html: str | None, url: str | None, tmp_dir: Path
) -> str:
    if url and url.strip():
        return url.strip()
    assert html is not None
    return _write_temp_text(tmp_dir, "input.html", html)


def _write_temp_text(tmp_dir: Path, filename: str, content: str) -> str:
    target = tmp_dir / filename
    target.write_text(content, encoding="utf-8")
    return str(target)


def _write_base64_png(tmp_dir: Path, filename: str, encoded: str) -> str:
    payload = encoded.strip()
    if "," in payload:
        _, payload = payload.split(",", 1)
    try:
        raw = base64.b64decode(payload.strip(), validate=True)
    except (binascii.Error, ValueError) as exc:
        raise WkrsError(f"wkrs: invalid base64 payload for {filename}: {exc}") from exc
    target = tmp_dir / filename
    target.write_bytes(raw)
    return str(target)


def _append_engine_args(
    args: list[str],
    engine: str | None,
    cdp_url: str | None,
    wait_for_selector: str | None,
    wait_ms: int | None,
) -> None:
    if engine and engine.strip():
        args.extend(["--engine", engine.strip().lower()])
    if cdp_url and cdp_url.strip():
        args.extend(["--cdp-url", cdp_url.strip()])
    if wait_for_selector and wait_for_selector.strip():
        args.extend(["--wait-for-selector", wait_for_selector])
    if wait_ms is not None:
        args.extend(["--wait-ms", str(wait_ms)])


def _append_http_args(
    args: list[str],
    headers: Mapping[str, str] | None,
    cookies: list[str] | None,
    http_timeout: int | None,
    insecure: bool | None,
) -> None:
    if headers:
        for key in sorted(headers):
            args.extend(["--custom-header", f"{key}: {headers[key]}"])
    if cookies:
        for cookie in cookies:
            if cookie and cookie.strip():
                args.extend(["--cookie", cookie])
    if http_timeout is not None:
        args.extend(["--http-timeout", str(http_timeout)])
    if insecure:
        args.append("--insecure")


def _format_number(value: float | int) -> str:
    if isinstance(value, int) and not isinstance(value, bool):
        return str(value)
    formatted = f"{float(value):.6f}".rstrip("0").rstrip(".")
    return "0" if formatted in ("", "-0") else formatted
