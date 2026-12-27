"""Zero-dependency Python 3.9+ SDK for wkhtmltopdf-rust (``wkrs``)."""

from __future__ import annotations

from .client import WkrsCliClient, WkrsClient, WkrsHttpClient
from .types import ImageOptions, RenderOptions, WkrsError

__version__ = "0.6.0"

__all__ = [
    "__version__",
    "ImageOptions",
    "RenderOptions",
    "WkrsCliClient",
    "WkrsClient",
    "WkrsError",
    "WkrsHttpClient",
]
