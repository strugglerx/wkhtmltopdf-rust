"""Request option dataclasses and error types for the ``wkrs`` Python SDK."""

from __future__ import annotations

from dataclasses import dataclass, fields
import math
from typing import Any


class WkrsError(RuntimeError):
    """Raised when a ``wkrs`` HTTP or CLI rendering operation fails."""

    def __init__(
        self,
        message: str,
        *,
        status_code: int | None = None,
        exit_code: int | None = None,
        body: str | None = None,
    ) -> None:
        super().__init__(message)
        self.status_code = status_code
        self.exit_code = exit_code
        self.body = body


def _validate_positive_number(name: str, value: float | int | None) -> None:
    if value is None:
        return
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError(f"wkrs: {name} must be a positive number, got {value!r}")
    if not math.isfinite(value) or value <= 0:
        raise ValueError(f"wkrs: {name} must be positive, got {value}")


def _validate_non_negative_int(name: str, value: int | None) -> None:
    if value is None:
        return
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ValueError(f"wkrs: {name} must be a non-negative integer, got {value!r}")


def _validate_input_source(html: str | None, url: str | None) -> None:
    has_html = bool(html and html.strip())
    has_url = bool(url and url.strip())
    if not has_html and not has_url:
        raise ValueError("wkrs: either html or url must be provided")


def _serialize_dataclass(instance: Any) -> dict[str, Any]:
    payload: dict[str, Any] = {}
    for field in fields(instance):
        value = getattr(instance, field.name)
        if value is None:
            continue
        if isinstance(value, dict):
            payload[field.name] = dict(value)
        elif isinstance(value, list):
            payload[field.name] = list(value)
        else:
            payload[field.name] = value
    return payload


@dataclass
class RenderOptions:
    """Options for ``POST /render`` and CLI PDF rendering.

    Field names match ``RenderJsonRequest`` in ``crates/wkrs-cli/src/server.rs``
    1-to-1. ``None`` fields are omitted from the serialized JSON payload.
    """

    html: str | None = None
    url: str | None = None
    headers: dict[str, str] | None = None
    cookies: list[str] | None = None
    http_timeout: int | None = None
    insecure: bool | None = None

    pdf_title: str | None = None
    pdf_author: str | None = None
    pdf_subject: str | None = None

    engine: str | None = None
    cdp_url: str | None = None
    wait_for_selector: str | None = None
    wait_ms: int | None = None

    cover_html: str | None = None
    back_cover_html: str | None = None

    toc: bool | None = None
    toc_title: str | None = None
    toc_subtitle: str | None = None
    toc_theme: str | None = None
    toc_depth: int | None = None
    toc_css: str | None = None
    toc_html: str | None = None
    toc_header_footer: bool | None = None
    toc_header_html: str | None = None
    toc_footer_html: str | None = None

    header_html: str | None = None
    footer_html: str | None = None
    header_left: str | None = None
    header_center: str | None = None
    header_right: str | None = None
    header_line: bool | None = None
    header_spacing: float | None = None
    footer_left: str | None = None
    footer_center: str | None = None
    footer_right: str | None = None
    footer_line: bool | None = None
    footer_spacing: float | None = None

    page_offset: int | None = None
    no_header_on_first_page: bool | None = None
    no_footer_on_first_page: bool | None = None

    watermark: str | None = None
    watermark_opacity: float | None = None
    watermark_angle: float | None = None
    watermark_size: float | None = None

    stamp_base64: str | None = None
    stamp_pages: str | None = None
    stamp_width: float | None = None
    stamp_right: float | None = None
    stamp_bottom: float | None = None
    stamp_opacity: float | None = None
    stamp_angle: float | None = None

    paging_seal_base64: str | None = None
    paging_seal_width: float | None = None
    paging_seal_y: float | None = None
    paging_seal_opacity: float | None = None

    page_size: str | None = None
    page_width_mm: float | None = None
    page_height_mm: float | None = None
    orientation: str | None = None
    margin_top: float | None = None
    margin_right: float | None = None
    margin_bottom: float | None = None
    margin_left: float | None = None

    def validate(self) -> None:
        """Validate option invariants before sending a request."""
        _validate_input_source(self.html, self.url)
        if self.http_timeout is not None:
            if (
                isinstance(self.http_timeout, bool)
                or not isinstance(self.http_timeout, int)
                or self.http_timeout <= 0
            ):
                raise ValueError(
                    f"wkrs: http_timeout must be a positive integer, got {self.http_timeout!r}"
                )
        _validate_non_negative_int("wait_ms", self.wait_ms)
        if self.toc_depth is not None:
            if (
                isinstance(self.toc_depth, bool)
                or not isinstance(self.toc_depth, int)
                or not (1 <= self.toc_depth <= 3)
            ):
                raise ValueError(
                    f"wkrs: toc_depth must be between 1 and 3, got {self.toc_depth!r}"
                )
        _validate_positive_number("page_width_mm", self.page_width_mm)
        _validate_positive_number("page_height_mm", self.page_height_mm)

    def to_payload(self) -> dict[str, Any]:
        """Serialize non-``None`` fields to a ``POST /render`` JSON dict."""
        return _serialize_dataclass(self)


@dataclass
class ImageOptions:
    """Options for ``POST /render-image`` and CLI PNG/JPEG rendering.

    Field names match ``RenderImageJsonRequest`` in
    ``crates/wkrs-cli/src/server.rs`` 1-to-1. ``None`` fields are omitted from
    the serialized JSON payload.
    """

    html: str | None = None
    url: str | None = None
    headers: dict[str, str] | None = None
    cookies: list[str] | None = None
    http_timeout: int | None = None
    insecure: bool | None = None

    engine: str | None = None
    cdp_url: str | None = None
    wait_for_selector: str | None = None
    wait_ms: int | None = None

    format: str | None = None
    dpi: float | None = None
    quality: int | None = None
    png_compression: str | None = None
    long_image: bool | None = None
    page: int | None = None

    page_size: str | None = None
    page_width_mm: float | None = None
    page_height_mm: float | None = None
    orientation: str | None = None
    margin_top: float | None = None
    margin_right: float | None = None
    margin_bottom: float | None = None
    margin_left: float | None = None

    def resolved_format(self) -> str:
        """Return normalized output format (``'png'`` or ``'jpeg'``)."""
        if self.format is None or self.format.strip() == "":
            return "png"
        normalized = self.format.strip().lower()
        if normalized == "png":
            return "png"
        if normalized in ("jpeg", "jpg"):
            return "jpeg"
        raise ValueError(
            f"wkrs: unsupported image format {self.format!r} (expected 'png' or 'jpeg')"
        )

    def validate(self) -> None:
        """Validate option invariants before sending a request."""
        _validate_input_source(self.html, self.url)
        if self.http_timeout is not None:
            if (
                isinstance(self.http_timeout, bool)
                or not isinstance(self.http_timeout, int)
                or self.http_timeout <= 0
            ):
                raise ValueError(
                    f"wkrs: http_timeout must be a positive integer, got {self.http_timeout!r}"
                )
        _validate_non_negative_int("wait_ms", self.wait_ms)
        self.resolved_format()
        _validate_positive_number("dpi", self.dpi)
        if self.quality is not None:
            if (
                isinstance(self.quality, bool)
                or not isinstance(self.quality, int)
                or not (1 <= self.quality <= 100)
            ):
                raise ValueError(
                    f"wkrs: quality must be between 1 and 100, got {self.quality!r}"
                )
        if self.page is not None:
            if (
                isinstance(self.page, bool)
                or not isinstance(self.page, int)
                or self.page < 1
            ):
                raise ValueError(f"wkrs: page must be >= 1, got {self.page!r}")
        _validate_positive_number("page_width_mm", self.page_width_mm)
        _validate_positive_number("page_height_mm", self.page_height_mm)

    def to_payload(self) -> dict[str, Any]:
        """Serialize non-``None`` fields to a ``POST /render-image`` JSON dict."""
        payload = _serialize_dataclass(self)
        if self.format is not None:
            payload["format"] = self.resolved_format()
        return payload
