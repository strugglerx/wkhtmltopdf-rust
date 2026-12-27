use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use wkrs_core::{Orientation, PageSize, TocTheme};

/// Pure-Rust HTML/CSS to Vector PDF rendering engine (`wkrs`).
#[derive(Debug, Parser)]
#[command(
    name = "wkrs",
    version,
    about = "Pure-Rust HTML/CSS to Vector PDF rendering engine (wkhtmltopdf replacement)"
)]
pub struct Cli {
    /// Input HTML file path, http(s):// URL, or "-" for stdin (required unless --serve is set)
    #[arg(value_name = "INPUT")]
    pub input: Option<String>,

    /// Output PDF/PNG/JPEG file path, or "-" for stdout (required unless --serve is set)
    #[arg(value_name = "OUTPUT")]
    pub output: Option<PathBuf>,

    /// Optional cover HTML file or http(s):// URL to prepend before the document body (full-bleed, no header/footer)
    #[arg(long, value_name = "HTML_OR_URL")]
    pub cover: Option<String>,

    /// Optional back cover HTML file or http(s):// URL to append after the document body (full-bleed, no header/footer)
    #[arg(long, value_name = "HTML_OR_URL")]
    pub back_cover: Option<String>,

    /// Generate an automatic Table of Contents from h1~h3 headings
    #[arg(long, alias = "toc")]
    pub toc: bool,

    /// Title displayed at the top of the generated Table of Contents
    #[arg(long, default_value = "目录")]
    pub toc_title: String,

    /// Optional subtitle displayed below the Table of Contents title (omitted by default)
    #[arg(long, value_name = "TEXT")]
    pub toc_subtitle: Option<String>,

    /// Built-in visual theme for the generated Table of Contents
    #[arg(long, value_enum, default_value_t = CliTocTheme::Word)]
    pub toc_theme: CliTocTheme,

    /// Maximum heading depth included in the Table of Contents (1..=3)
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=3))]
    pub toc_depth: u8,

    /// Custom CSS file or http(s):// URL appended to the generated Table of Contents stylesheet
    #[arg(long, value_name = "CSS_OR_URL")]
    pub toc_css: Option<String>,

    /// Custom TOC HTML template file or http(s):// URL supporting {{toc_title}} and {{toc_items}} placeholders
    #[arg(long, value_name = "HTML_OR_URL")]
    pub toc_html: Option<String>,

    /// Render the configured running header/footer on Table of Contents pages as well
    #[arg(long)]
    pub toc_header_footer: bool,

    /// Optional custom running header HTML file or http(s):// URL used only on TOC pages (implies --toc-header-footer)
    #[arg(long, value_name = "HTML_OR_URL")]
    pub toc_header_html: Option<String>,

    /// Optional custom running footer HTML file or http(s):// URL used only on TOC pages (implies --toc-header-footer)
    #[arg(long, value_name = "HTML_OR_URL")]
    pub toc_footer_html: Option<String>,

    /// Optional repeating header HTML file or http(s):// URL
    #[arg(long, value_name = "HTML_OR_URL")]
    pub header_html: Option<String>,

    /// Optional repeating footer HTML file or http(s):// URL
    #[arg(long, value_name = "HTML_OR_URL")]
    pub footer_html: Option<String>,

    /// Left-aligned header text (used when --header-html is not set)
    #[arg(long)]
    pub header_left: Option<String>,

    /// Center-aligned header text (used when --header-html is not set)
    #[arg(long)]
    pub header_center: Option<String>,

    /// Right-aligned header text (used when --header-html is not set)
    #[arg(long)]
    pub header_right: Option<String>,

    /// Draw a horizontal divider line below the shorthand header
    #[arg(long)]
    pub header_line: bool,

    /// Spacing between header band and body content in millimeters
    #[arg(long, default_value_t = 4.0)]
    pub header_spacing: f32,

    /// Left-aligned footer text (used when --footer-html is not set)
    #[arg(long)]
    pub footer_left: Option<String>,

    /// Center-aligned footer text (used when --footer-html is not set)
    #[arg(long)]
    pub footer_center: Option<String>,

    /// Right-aligned footer text (used when --footer-html is not set)
    #[arg(long)]
    pub footer_right: Option<String>,

    /// Draw a horizontal divider line above the shorthand footer
    #[arg(long)]
    pub footer_line: bool,

    /// Spacing between body content and footer band in millimeters
    #[arg(long, default_value_t = 4.0)]
    pub footer_spacing: f32,

    /// Offset added to displayed page numbers (default 0)
    #[arg(long, default_value_t = 0)]
    pub page_offset: i32,

    /// Suppress the running header on the first body page
    #[arg(long)]
    pub no_header_on_first_page: bool,

    /// Suppress the running footer on the first body page
    #[arg(long)]
    pub no_footer_on_first_page: bool,

    /// Tiled diagonal text watermark painted across body pages
    #[arg(long, value_name = "TEXT")]
    pub watermark: Option<String>,

    /// Watermark opacity in [0.0, 1.0]
    #[arg(long, default_value_t = 0.12)]
    pub watermark_opacity: f32,

    /// Watermark rotation angle in degrees
    #[arg(long, default_value_t = -35.0, allow_hyphen_values = true)]
    pub watermark_angle: f32,

    /// Watermark font size in PDF points
    #[arg(long, default_value_t = 28.0)]
    pub watermark_size: f32,

    /// Transparent PNG official stamp/seal image file or http(s):// URL
    #[arg(long, value_name = "PNG_OR_URL")]
    pub stamp: Option<String>,

    /// Pages receiving the official stamp (last, first, all, or 1,3,5-7)
    #[arg(long, default_value = "last")]
    pub stamp_pages: String,

    /// Official stamp width in millimeters
    #[arg(long, default_value_t = 42.0)]
    pub stamp_width: f32,

    /// Stamp distance from the right page edge in millimeters
    #[arg(long, default_value_t = 24.0)]
    pub stamp_right: f32,

    /// Stamp distance from the bottom page edge in millimeters
    #[arg(long, default_value_t = 24.0)]
    pub stamp_bottom: f32,

    /// Official stamp opacity in [0.0, 1.0]
    #[arg(long, default_value_t = 0.9)]
    pub stamp_opacity: f32,

    /// Official stamp rotation angle in degrees
    #[arg(long, default_value_t = -6.0, allow_hyphen_values = true)]
    pub stamp_angle: f32,

    /// Cross-page paging seal (骑缝章) PNG image file or http(s):// URL sliced across the right edge of body pages
    #[arg(long, value_name = "PNG_OR_URL")]
    pub paging_seal: Option<String>,

    /// Full (un-sliced) paging seal width in millimeters
    #[arg(long, default_value_t = 42.0)]
    pub paging_seal_width: f32,

    /// Vertical center ratio [0.0..=1.0] for the paging seal along the right edge
    #[arg(long, default_value_t = 0.5)]
    pub paging_seal_y: f32,

    /// Paging seal opacity in [0.0, 1.0]
    #[arg(long, default_value_t = 0.9)]
    pub paging_seal_opacity: f32,

    /// Output format (pdf, png, jpeg). Defaults to auto-detection from OUTPUT file extension
    #[arg(long, value_enum)]
    pub format: Option<CliOutputFormat>,

    /// Target rasterization DPI for PNG/JPEG image export (default 144.0 = 2x Retina)
    #[arg(long, default_value_t = 144.0)]
    pub dpi: f32,

    /// JPEG encoding quality in 1..=100 (ignored for PDF/PNG)
    #[arg(long, default_value_t = 88, value_parser = clap::value_parser!(u8).range(1..=100))]
    pub quality: u8,

    /// PNG compression/filter mode (fast, balanced, best)
    #[arg(long, value_enum, default_value_t = CliPngCompression::Fast)]
    pub png_compression: CliPngCompression,

    /// Render entire HTML as one continuous tall image without page breaks (wkhtmltoimage mode)
    #[arg(long)]
    pub long_image: bool,

    /// Export only a specific 1-based page number when rendering PNG/JPEG images
    #[arg(long, value_name = "PAGE")]
    pub page: Option<usize>,

    /// Target page size (A4, Letter, Legal, A3, A5, 58mm, 80mm, 100x180)
    #[arg(long, value_enum, default_value_t = CliPageSize::A4)]
    pub page_size: CliPageSize,

    /// Explicit custom page width in millimeters (overrides --page-size width)
    #[arg(long, value_name = "MM")]
    pub page_width: Option<f32>,

    /// Explicit custom page height in millimeters (overrides --page-size height)
    #[arg(long, value_name = "MM")]
    pub page_height: Option<f32>,

    /// Page orientation (portrait or landscape)
    #[arg(long, value_enum, default_value_t = CliOrientation::Portrait)]
    pub orientation: CliOrientation,

    /// Top page margin in millimeters
    #[arg(long, default_value_t = 15.0)]
    pub margin_top: f32,

    /// Right page margin in millimeters
    #[arg(long, default_value_t = 15.0)]
    pub margin_right: f32,

    /// Bottom page margin in millimeters
    #[arg(long, default_value_t = 15.0)]
    pub margin_bottom: f32,

    /// Left page margin in millimeters
    #[arg(long, default_value_t = 15.0)]
    pub margin_left: f32,

    /// Additional directory to scan for TTF/OTF/TTC fonts (takes priority over system fonts)
    #[arg(long, value_name = "DIR")]
    pub font_dir: Option<PathBuf>,

    /// Custom HTTP request header (repeatable, "Name: Value") sent only to same-origin URLs
    #[arg(
        short = 'H',
        long = "custom-header",
        alias = "header",
        value_name = "KEY:VALUE"
    )]
    pub custom_headers: Vec<String>,

    /// Custom HTTP Cookie header entry (repeatable, e.g. "sid=abc") sent only to same-origin URLs
    #[arg(long = "cookie", value_name = "COOKIE")]
    pub cookies: Vec<String>,

    /// Timeout in seconds for outbound HTTP/HTTPS fetches when rendering URLs or remote assets
    #[arg(long = "http-timeout", default_value_t = 15, value_name = "SECS")]
    pub http_timeout: u64,

    /// Allow self-signed or invalid TLS certificates for internal/intranet HTTPS URLs
    #[arg(long = "insecure")]
    pub insecure: bool,

    /// Custom HTTP User-Agent header for outbound URL/asset fetches (defaults to desktop Chrome UA)
    #[arg(long = "user-agent", value_name = "UA")]
    pub user_agent: Option<String>,

    /// PDF metadata /Title (falls back to HTML <title> when omitted)
    #[arg(long = "pdf-title", value_name = "TEXT")]
    pub pdf_title: Option<String>,

    /// PDF metadata /Author
    #[arg(long = "pdf-author", value_name = "TEXT")]
    pub pdf_author: Option<String>,

    /// PDF metadata /Subject
    #[arg(long = "pdf-subject", value_name = "TEXT")]
    pub pdf_subject: Option<String>,

    /// Watch input HTML (and cover/header/footer files) for changes and re-render automatically
    #[arg(long = "watch")]
    pub watch: bool,

    /// Rendering engine mode: native (default pure-Rust Blitz+Krilla) or cdp (hybrid Chrome JS hydration)
    #[arg(long = "engine", value_enum, default_value_t = CliEngine::Native)]
    pub engine: CliEngine,

    /// Optional Chrome DevTools Protocol WebSocket or HTTP endpoint URL (used with --engine cdp)
    #[arg(long = "cdp-url", value_name = "WS_URL")]
    pub cdp_url: Option<String>,

    /// Wait for a CSS selector to appear before extracting hydrated DOM in --engine cdp mode
    #[arg(long = "wait-for-selector", value_name = "CSS")]
    pub wait_for_selector: Option<String>,

    /// Additional wait delay in milliseconds after load/selector ready in --engine cdp mode
    #[arg(long = "wait-ms", default_value_t = 500, value_name = "MS")]
    pub wait_ms: u64,

    /// Run as a stdio JSON-RPC 2.0 MCP server (exposes render_pdf, render_image, get_capabilities)
    #[arg(long, conflicts_with = "serve")]
    pub mcp: bool,

    /// Run as a persistent HTTP rendering server instead of one-shot CLI conversion
    #[arg(long)]
    pub serve: bool,

    /// Bind host address when running with --serve
    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,

    /// Bind TCP port when running with --serve
    #[arg(long, default_value_t = 8080)]
    pub port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliEngine {
    Native,
    Cdp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliOutputFormat {
    Pdf,
    Png,
    #[value(alias = "jpg")]
    Jpeg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliPageSize {
    A4,
    Letter,
    Legal,
    A3,
    A5,
    #[value(name = "58mm", alias = "receipt58")]
    Receipt58,
    #[value(name = "80mm", alias = "receipt80")]
    Receipt80,
    #[value(name = "100x180", alias = "label100x180")]
    Label100x180,
}

impl From<CliPageSize> for PageSize {
    fn from(v: CliPageSize) -> Self {
        match v {
            CliPageSize::A4 => PageSize::A4,
            CliPageSize::Letter => PageSize::Letter,
            CliPageSize::Legal => PageSize::Legal,
            CliPageSize::A3 => PageSize::A3,
            CliPageSize::A5 => PageSize::A5,
            CliPageSize::Receipt58 => PageSize::Receipt58,
            CliPageSize::Receipt80 => PageSize::Receipt80,
            CliPageSize::Label100x180 => PageSize::Label100x180,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliTocTheme {
    Word,
    Modern,
    Classic,
    Executive,
    Minimal,
}

impl From<CliTocTheme> for TocTheme {
    fn from(v: CliTocTheme) -> Self {
        match v {
            CliTocTheme::Word => TocTheme::Word,
            CliTocTheme::Modern => TocTheme::Modern,
            CliTocTheme::Classic => TocTheme::Classic,
            CliTocTheme::Executive => TocTheme::Executive,
            CliTocTheme::Minimal => TocTheme::Minimal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliPngCompression {
    Fast,
    #[value(alias = "default")]
    Balanced,
    #[value(alias = "compact")]
    Best,
}

impl From<CliPngCompression> for wkrs_core::engine::raster::PngCompression {
    fn from(v: CliPngCompression) -> Self {
        match v {
            CliPngCompression::Fast => Self::Fast,
            CliPngCompression::Balanced => Self::Balanced,
            CliPngCompression::Best => Self::Best,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliOrientation {
    Portrait,
    Landscape,
}

impl From<CliOrientation> for Orientation {
    fn from(v: CliOrientation) -> Self {
        match v {
            CliOrientation::Portrait => Orientation::Portrait,
            CliOrientation::Landscape => Orientation::Landscape,
        }
    }
}
