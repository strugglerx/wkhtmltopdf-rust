//! Zero-dependency native stdio MCP (Model Context Protocol, `2024-11-05`) server for `wkrs`.
//!
//! Reads newline-delimited JSON-RPC 2.0 messages from `stdin` and writes JSON-RPC responses
//! to `stdout`. All `tracing` logs are routed to `stderr`, keeping `stdout` strictly pure JSON.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use url::Url;

use wkrs_core::TocTheme;
use wkrs_core::engine::chrome::ChromeConfig;
use wkrs_core::engine::raster::{
    OutputImageFormat, PngCompression, RasterOptions, rasterize_pdf_pages,
};
use wkrs_core::engine::{Margins, Orientation, PageSize, PdfMetadata, RenderOptions, mm_to_pt};
use wkrs_core::pipeline::{DocumentPipelineRequest, render_document, render_long_image_pdf};

use crate::cdp::{CdpOptions, render_via_cdp};
use crate::fetch::{HttpClientOptions, HttpFetcher, is_http_url};

const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Runs the stdio JSON-RPC 2.0 MCP server loop until `stdin` reaches EOF.
pub async fn run_mcp_server(default_options: RenderOptions) -> Result<()> {
    let stdin = tokio::io::stdin();
    let mut lines = BufReader::new(stdin).lines();

    while let Some(line) = lines
        .next_line()
        .await
        .context("failed to read MCP stdin")?
    {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(reply) = handle_jsonrpc_message(trimmed, &default_options).await {
            let mut stdout = io::stdout().lock();
            stdout
                .write_all(reply.as_bytes())
                .and_then(|()| stdout.write_all(b"\n"))
                .and_then(|()| stdout.flush())
                .context("failed to write MCP response to stdout")?;
        }
    }

    Ok(())
}

/// Handles a single JSON-RPC 2.0 message line and returns an optional serialized response.
/// Returns `None` for notifications (messages without an `"id"` field).
pub async fn handle_jsonrpc_message(
    raw_line: &str,
    default_options: &RenderOptions,
) -> Option<String> {
    let msg: Value = match serde_json::from_str(raw_line) {
        Ok(v) => v,
        Err(err) => {
            return Some(
                json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {
                        "code": -32700,
                        "message": format!("Parse error: {err}")
                    }
                })
                .to_string(),
            );
        }
    };

    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

    // JSON-RPC notifications carry no `id` and expect no reply.
    let req_id = id?;

    let response = match method {
        "initialize" => ok_response(
            req_id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "wkrs",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        ),
        "ping" => ok_response(req_id, json!({})),
        "tools/list" => ok_response(req_id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call_tool(tool_name, &args, default_options).await {
                Ok(summary) => {
                    let pretty = serde_json::to_string_pretty(&summary)
                        .unwrap_or_else(|_| summary.to_string());
                    ok_response(
                        req_id,
                        json!({
                            "content": [{ "type": "text", "text": pretty }],
                            "structuredContent": summary,
                            "isError": false
                        }),
                    )
                }
                Err(err) => ok_response(
                    req_id,
                    json!({
                        "content": [{ "type": "text", "text": format!("{err:#}") }],
                        "isError": true
                    }),
                ),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        }),
    };

    Some(response.to_string())
}

fn ok_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn tool_definitions() -> Value {
    json!([
        render_pdf_tool_def(),
        render_image_tool_def(),
        get_capabilities_tool_def(),
    ])
}

fn render_pdf_tool_def() -> Value {
    json!({
        "name": "render_pdf",
        "description": "Render HTML content or an HTTP(S) URL into a crisp vector PDF file using wkrs (supports Flexbox, Grid, CSS @page, native vector SVG, CJK fonts, Auto-TOC, covers, headers/footers, watermarks, and optional CDP JS hydration).",
        "inputSchema": {
            "type": "object",
            "required": ["output_path"],
            "properties": {
                "html": { "type": "string", "description": "Raw HTML document string (provide either html or url)." },
                "url": { "type": "string", "description": "HTTP/HTTPS URL to fetch and render (provide either html or url)." },
                "output_path": { "type": "string", "description": "Destination PDF file path on disk." },
                "page_size": { "type": "string", "enum": ["A4", "Letter", "Legal", "A3", "A5", "58mm", "80mm", "100x180"], "default": "A4" },
                "page_width_mm": { "type": "number", "description": "Custom page width in millimeters." },
                "page_height_mm": { "type": "number", "description": "Custom page height in millimeters." },
                "orientation": { "type": "string", "enum": ["portrait", "landscape"], "default": "portrait" },
                "margin_top": { "type": "number", "description": "Top margin in mm." },
                "margin_right": { "type": "number", "description": "Right margin in mm." },
                "margin_bottom": { "type": "number", "description": "Bottom margin in mm." },
                "margin_left": { "type": "number", "description": "Left margin in mm." },
                "toc": { "type": "boolean", "description": "Generate an automatic Table of Contents from h1-h3 headings." },
                "toc_title": { "type": "string", "description": "TOC heading text (default: 目录)." },
                "toc_subtitle": { "type": "string", "description": "Optional subtitle beneath TOC heading." },
                "toc_theme": { "type": "string", "enum": ["word", "modern", "classic", "executive", "minimal"], "default": "word" },
                "cover_html": { "type": "string", "description": "Optional full-bleed cover HTML." },
                "back_cover_html": { "type": "string", "description": "Optional full-bleed back cover HTML." },
                "header_html": { "type": "string", "description": "Optional running header HTML." },
                "footer_html": { "type": "string", "description": "Optional running footer HTML." },
                "watermark": { "type": "string", "description": "Optional tiled diagonal watermark text." },
                "pdf_title": { "type": "string", "description": "PDF /Title metadata." },
                "pdf_author": { "type": "string", "description": "PDF /Author metadata." },
                "pdf_subject": { "type": "string", "description": "PDF /Subject metadata." },
                "headers": { "type": "object", "additionalProperties": { "type": "string" }, "description": "Custom HTTP headers (same-origin scoped)." },
                "cookies": { "type": "array", "items": { "type": "string" }, "description": "Custom HTTP Cookie entries (same-origin scoped)." },
                "http_timeout": { "type": "integer", "description": "Outbound HTTP timeout in seconds (default 15)." },
                "insecure": { "type": "boolean", "description": "Allow self-signed TLS certs for internal HTTPS URLs." },
                "user_agent": { "type": "string", "description": "Custom HTTP User-Agent header (defaults to desktop Chrome UA)." },
                "engine": { "type": "string", "enum": ["native", "cdp"], "default": "native" },
                "cdp_url": { "type": "string", "description": "Optional CDP WebSocket/HTTP endpoint for --engine cdp." },
                "wait_for_selector": { "type": "string", "description": "CSS selector to await in CDP mode." },
                "wait_ms": { "type": "integer", "description": "Extra settle delay in ms in CDP mode (default 500)." }
            }
        }
    })
}

fn render_image_tool_def() -> Value {
    json!({
        "name": "render_image",
        "description": "Render HTML content or an HTTP(S) URL into PNG or JPEG raster image(s) using wkrs (supports --long-image roll mode, thermal 58mm/80mm receipts at 203 DPI, and multi-core parallel page export).",
        "inputSchema": {
            "type": "object",
            "required": ["output_path"],
            "properties": {
                "html": { "type": "string", "description": "Raw HTML document string (provide either html or url)." },
                "url": { "type": "string", "description": "HTTP/HTTPS URL to fetch and render (provide either html or url)." },
                "output_path": { "type": "string", "description": "Destination PNG or JPEG file path on disk." },
                "format": { "type": "string", "enum": ["png", "jpeg"], "default": "png" },
                "dpi": { "type": "number", "default": 144.0 },
                "quality": { "type": "integer", "minimum": 1, "maximum": 100, "default": 88 },
                "png_compression": { "type": "string", "enum": ["fast", "balanced", "best"], "default": "fast" },
                "long_image": { "type": "boolean", "default": false },
                "page": { "type": "integer", "minimum": 1, "description": "Optional 1-based page number to export." },
                "page_size": { "type": "string", "enum": ["A4", "Letter", "Legal", "A3", "A5", "58mm", "80mm", "100x180"], "default": "A4" },
                "page_width_mm": { "type": "number" },
                "page_height_mm": { "type": "number" },
                "orientation": { "type": "string", "enum": ["portrait", "landscape"], "default": "portrait" },
                "margin_top": { "type": "number" },
                "margin_right": { "type": "number" },
                "margin_bottom": { "type": "number" },
                "margin_left": { "type": "number" },
                "headers": { "type": "object", "additionalProperties": { "type": "string" } },
                "cookies": { "type": "array", "items": { "type": "string" } },
                "http_timeout": { "type": "integer" },
                "insecure": { "type": "boolean" },
                "user_agent": { "type": "string" },
                "engine": { "type": "string", "enum": ["native", "cdp"], "default": "native" },
                "cdp_url": { "type": "string" },
                "wait_for_selector": { "type": "string" },
                "wait_ms": { "type": "integer" }
            }
        }
    })
}

fn get_capabilities_tool_def() -> Value {
    json!({
        "name": "get_capabilities",
        "description": "List wkrs supported page sizes, thermal/label presets, TOC themes, header/footer template variables, output formats, and rendering engines.",
        "inputSchema": {
            "type": "object",
            "properties": {}
        }
    })
}

async fn call_tool(name: &str, args: &Value, default_options: &RenderOptions) -> Result<Value> {
    match name {
        "get_capabilities" => Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "protocol_version": MCP_PROTOCOL_VERSION,
            "page_sizes": ["A4", "Letter", "Legal", "A3", "A5", "58mm", "80mm", "100x180", "custom (page_width_mm, page_height_mm)"],
            "orientations": ["portrait", "landscape"],
            "toc_themes": ["word", "modern", "classic", "executive", "minimal"],
            "output_formats": ["pdf", "png", "jpeg"],
            "engines": ["native", "cdp"],
            "template_variables": ["{{page}}", "{{total_pages}}", "{{title}}", "{{section}}", "{{date}}", "[page]", "[topage]", "[title]", "[section]"],
            "features": ["flexbox", "css_grid", "css_at_page", "vector_svg", "auto_toc", "pdf_outlines", "covers", "watermarks", "official_stamp", "paging_seal", "pdf_metadata", "long_image", "http_auth_same_origin"]
        })),
        "render_pdf" => tool_render_pdf(args, default_options).await,
        "render_image" => tool_render_image(args, default_options).await,
        other => bail!("unknown MCP tool: {other}"),
    }
}

async fn tool_render_pdf(args: &Value, default_options: &RenderOptions) -> Result<Value> {
    let started = Instant::now();
    let output_path = require_string(args, "output_path")?;
    let mut opts = build_render_options(args, default_options)?;

    let (body_html, preloaded_images) = fetch_and_hydrate(args).await?;
    if !preloaded_images.is_empty() {
        opts.preloaded_images = Arc::new(preloaded_images);
    }

    let toc_theme = match opt_string(args, "toc_theme") {
        Some(t) => serde_json::from_value::<TocTheme>(Value::String(t.to_string()))
            .with_context(|| format!("invalid toc_theme {t:?}"))?,
        None => TocTheme::default(),
    };

    let watermark = opt_string(args, "watermark")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|text| wkrs_core::engine::WatermarkConfig {
            text: text.to_string(),
            ..Default::default()
        });

    let req = DocumentPipelineRequest {
        body_html,
        cover_html: opt_string(args, "cover_html").map(str::to_string),
        back_cover_html: opt_string(args, "back_cover_html").map(str::to_string),
        toc: args.get("toc").and_then(Value::as_bool).unwrap_or(false),
        toc_title: opt_string(args, "toc_title").unwrap_or("目录").to_string(),
        toc_subtitle: opt_string(args, "toc_subtitle").map(str::to_string),
        toc_theme,
        toc_depth: 3,
        toc_css: None,
        toc_html: None,
        toc_header_footer: false,
        toc_header_html: None,
        toc_footer_html: None,
        options: opts,
        chrome: ChromeConfig {
            header_html: opt_string(args, "header_html").map(str::to_string),
            footer_html: opt_string(args, "footer_html").map(str::to_string),
            ..Default::default()
        },
        watermark,
        stamp: None,
        paging_seal: None,
    };

    let pdf_bytes = tokio::task::spawn_blocking(move || render_document(&req))
        .await
        .context("PDF render worker panicked")??;

    let out_file = PathBuf::from(&output_path);
    ensure_parent_dir(&out_file)?;
    fs::write(&out_file, &pdf_bytes)
        .with_context(|| format!("failed to write PDF to {}", out_file.display()))?;

    let pages = wkrs_core::engine::raster::hayro_page_count(&pdf_bytes);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

    Ok(json!({
        "path": output_path,
        "bytes": pdf_bytes.len(),
        "pages": pages,
        "elapsed_ms": (elapsed_ms * 10.0).round() / 10.0
    }))
}

async fn tool_render_image(args: &Value, default_options: &RenderOptions) -> Result<Value> {
    let started = Instant::now();
    let output_path = require_string(args, "output_path")?;
    let mut opts = build_render_options(args, default_options)?;

    let (body_html, preloaded_images) = fetch_and_hydrate(args).await?;
    if !preloaded_images.is_empty() {
        opts.preloaded_images = Arc::new(preloaded_images);
    }

    let format = match opt_string(args, "format").map(|s| s.to_ascii_lowercase()) {
        None => OutputImageFormat::Png,
        Some(ref s) if s == "png" => OutputImageFormat::Png,
        Some(ref s) if s == "jpeg" || s == "jpg" => OutputImageFormat::Jpeg,
        Some(other) => bail!("unsupported image format {other:?}: expected 'png' or 'jpeg'"),
    };
    let dpi = opt_f32(args, "dpi").unwrap_or(144.0);
    let quality = args
        .get("quality")
        .and_then(Value::as_u64)
        .map(|q| q.clamp(1, 100) as u8)
        .unwrap_or(88);
    let png_compression = match opt_string(args, "png_compression").map(|s| s.to_ascii_lowercase())
    {
        None => PngCompression::Fast,
        Some(ref s) if s == "fast" => PngCompression::Fast,
        Some(ref s) if s == "balanced" || s == "default" => PngCompression::Balanced,
        Some(ref s) if s == "best" || s == "compact" => PngCompression::Best,
        Some(other) => {
            bail!("unsupported png_compression {other:?}: expected 'fast', 'balanced', or 'best'")
        }
    };
    let long_image = args
        .get("long_image")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let page = if long_image {
        Some(1)
    } else {
        args.get("page").and_then(Value::as_u64).map(|p| p as usize)
    };

    let req = DocumentPipelineRequest {
        body_html,
        cover_html: None,
        back_cover_html: None,
        toc: false,
        toc_title: "目录".to_string(),
        toc_subtitle: None,
        toc_theme: TocTheme::default(),
        toc_depth: 3,
        toc_css: None,
        toc_html: None,
        toc_header_footer: false,
        toc_header_html: None,
        toc_footer_html: None,
        options: opts,
        chrome: ChromeConfig::default(),
        watermark: None,
        stamp: None,
        paging_seal: None,
    };
    let raster_opts = RasterOptions {
        format,
        dpi,
        quality,
        png_compression,
        page,
    };

    let rendered_pages = tokio::task::spawn_blocking(move || -> Result<_> {
        let pdf_bytes = if long_image {
            render_long_image_pdf(&req)?
        } else {
            render_document(&req)?
        };
        rasterize_pdf_pages(pdf_bytes, &raster_opts)
    })
    .await
    .context("image render worker panicked")??;

    let out_base = PathBuf::from(&output_path);
    ensure_parent_dir(&out_base)?;

    let mut written_paths = Vec::with_capacity(rendered_pages.len());
    let mut total_bytes: usize = 0;

    if rendered_pages.len() == 1 {
        let p = &rendered_pages[0];
        fs::write(&out_base, &p.bytes)
            .with_context(|| format!("failed to write image to {}", out_base.display()))?;
        written_paths.push(output_path);
        total_bytes = p.bytes.len();
    } else {
        let parent = out_base.parent().unwrap_or_else(|| Path::new(""));
        let stem = out_base
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("page");
        let ext = out_base
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or(format.extension());
        for p in &rendered_pages {
            let page_path = parent.join(format!("{stem}-{}.{ext}", p.page_number));
            fs::write(&page_path, &p.bytes)
                .with_context(|| format!("failed to write image to {}", page_path.display()))?;
            written_paths.push(page_path.display().to_string());
            total_bytes += p.bytes.len();
        }
    }

    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(json!({
        "paths": written_paths,
        "bytes": total_bytes,
        "pages": rendered_pages.len(),
        "elapsed_ms": (elapsed_ms * 10.0).round() / 10.0
    }))
}

fn build_render_options(args: &Value, default_options: &RenderOptions) -> Result<RenderOptions> {
    let mut opts = default_options.clone();
    if let Some(ps_str) = opt_string(args, "page_size") {
        opts.page_size = serde_json::from_value::<PageSize>(Value::String(ps_str.to_string()))
            .with_context(|| format!("invalid page_size {ps_str:?}"))?;
    }
    let w_mm = opt_f32(args, "page_width_mm");
    let h_mm = opt_f32(args, "page_height_mm");
    if let Some(w) = w_mm
        && (!w.is_finite() || w <= 0.0)
    {
        bail!("page_width_mm must be positive and finite, got {w}");
    }
    if let Some(h) = h_mm
        && (!h.is_finite() || h <= 0.0)
    {
        bail!("page_height_mm must be positive and finite, got {h}");
    }
    opts.page_size = opts.page_size.resolve_custom(w_mm, h_mm);

    if let Some(ori_str) = opt_string(args, "orientation") {
        opts.orientation =
            serde_json::from_value::<Orientation>(Value::String(ori_str.to_string()))
                .with_context(|| format!("invalid orientation {ori_str:?}"))?;
    }
    if opt_f32(args, "margin_top").is_some()
        || opt_f32(args, "margin_right").is_some()
        || opt_f32(args, "margin_bottom").is_some()
        || opt_f32(args, "margin_left").is_some()
    {
        let mut m = Margins::default();
        if let Some(v) = opt_f32(args, "margin_top") {
            m.top_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = opt_f32(args, "margin_right") {
            m.right_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = opt_f32(args, "margin_bottom") {
            m.bottom_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = opt_f32(args, "margin_left") {
            m.left_pt = mm_to_pt(v).max(0.0);
        }
        opts.margins = m;
    }

    if opt_string(args, "pdf_title").is_some()
        || opt_string(args, "pdf_author").is_some()
        || opt_string(args, "pdf_subject").is_some()
    {
        opts.metadata = PdfMetadata {
            title: opt_string(args, "pdf_title").map(str::to_string),
            author: opt_string(args, "pdf_author").map(str::to_string),
            subject: opt_string(args, "pdf_subject").map(str::to_string),
        };
    }

    Ok(opts)
}

async fn fetch_and_hydrate(args: &Value) -> Result<(String, HashMap<String, Arc<Vec<u8>>>)> {
    let html_arg = opt_string(args, "html").map(str::to_string);
    let url_arg = opt_string(args, "url")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut headers = Vec::new();
    if let Some(obj) = args.get("headers").and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(vs) = v.as_str() {
                headers.push((k.clone(), vs.to_string()));
            }
        }
    }
    let cookies: Vec<String> = args
        .get("cookies")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let timeout_secs = args
        .get("http_timeout")
        .and_then(Value::as_u64)
        .unwrap_or(15);
    let insecure = args
        .get("insecure")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let http_opts = HttpClientOptions {
        headers: headers.clone(),
        cookies,
        timeout_secs,
        insecure,
        user_agent: opt_string(args, "user_agent").map(str::to_string),
    };
    let fetcher = HttpFetcher::new(&http_opts)?;

    let use_cdp = match opt_string(args, "engine").map(|s| s.to_ascii_lowercase()) {
        None => false,
        Some(ref e) if e.is_empty() || e == "native" => false,
        Some(ref e) if e == "cdp" => true,
        Some(other) => bail!("unsupported engine {other:?}: expected 'native' or 'cdp'"),
    };

    let (raw_html, base_url) = if use_cdp {
        if let Some(ref u) = url_arg
            && !is_http_url(u)
        {
            bail!("url must start with http:// or https://, got {u:?}");
        }
        if url_arg.is_none() && html_arg.is_none() {
            bail!("provide either 'html' or 'url'");
        }
        let cdp_opts = CdpOptions {
            cdp_url: opt_string(args, "cdp_url").map(str::to_string),
            wait_for_selector: opt_string(args, "wait_for_selector").map(str::to_string),
            wait_ms: args.get("wait_ms").and_then(Value::as_u64).unwrap_or(500),
            extra_headers: headers,
            timeout_secs: timeout_secs.max(15),
        };
        let hydrated = render_via_cdp(url_arg.as_deref(), html_arg.as_deref(), &cdp_opts).await?;
        let base = url_arg.as_deref().and_then(|u| Url::parse(u).ok());
        (hydrated, base)
    } else if let Some(ref u) = url_arg {
        if !is_http_url(u) {
            bail!("url must start with http:// or https://, got {u:?}");
        }
        let (fetched, final_url) = fetcher.fetch_text(u).await?;
        (fetched, Some(final_url))
    } else if let Some(h) = html_arg {
        (h, None)
    } else {
        bail!("provide either 'html' or 'url'");
    };

    if raw_html.trim().is_empty() {
        bail!("empty HTML input");
    }

    let lower = raw_html.to_ascii_lowercase();
    if base_url.is_some() || lower.contains("http://") || lower.contains("https://") {
        let hydrated = fetcher
            .hydrate_remote_assets(&raw_html, base_url.as_ref(), None)
            .await;
        Ok((hydrated.html, hydrated.images))
    } else {
        Ok((raw_html, HashMap::new()))
    }
}

fn require_string(args: &Value, key: &str) -> Result<String> {
    opt_string(args, key)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("missing required argument {key:?}"))
}

fn opt_string<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn opt_f32(args: &Value, key: &str) -> Option<f32> {
    args.get(key).and_then(Value::as_f64).map(|v| v as f32)
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mcp_initialize_list_and_capabilities_round_trip() {
        let opts = RenderOptions::default();

        let init_raw = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
            &opts,
        )
        .await
        .expect("initialize should reply");
        let init: Value = serde_json::from_str(&init_raw).unwrap();
        assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(init["result"]["serverInfo"]["name"], "wkrs");

        // Notifications must not emit a response.
        assert!(
            handle_jsonrpc_message(
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
                &opts,
            )
            .await
            .is_none()
        );

        let list_raw = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
            &opts,
        )
        .await
        .unwrap();
        let list: Value = serde_json::from_str(&list_raw).unwrap();
        let names: Vec<&str> = list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert_eq!(
            names,
            vec!["render_pdf", "render_image", "get_capabilities"]
        );

        let cap_raw = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_capabilities","arguments":{}}}"#,
            &opts,
        )
        .await
        .unwrap();
        let cap: Value = serde_json::from_str(&cap_raw).unwrap();
        assert_eq!(cap["result"]["isError"], false);
        assert!(
            cap["result"]["structuredContent"]["toc_themes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "word")
        );
    }

    #[tokio::test]
    async fn mcp_render_pdf_and_render_image_write_valid_artifacts() {
        let opts = RenderOptions::default();
        let tmp_dir = std::env::temp_dir().join(format!("wkrs-mcp-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp_dir);
        let pdf_path = tmp_dir.join("out.pdf");
        let png_path = tmp_dir.join("out.png");

        let pdf_call = json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "render_pdf",
                "arguments": {
                    "html": "<h1>MCP Test</h1><p>Hello from wkrs MCP server.</p>",
                    "output_path": pdf_path.display().to_string(),
                    "toc": true,
                    "pdf_title": "MCP Doc"
                }
            }
        });
        let pdf_resp: Value = serde_json::from_str(
            &handle_jsonrpc_message(&pdf_call.to_string(), &opts)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(pdf_resp["result"]["isError"], false);
        let pdf_bytes = fs::read(&pdf_path).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert!(
            pdf_resp["result"]["structuredContent"]["pages"]
                .as_u64()
                .unwrap()
                >= 1
        );

        let img_call = json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "render_image",
                "arguments": {
                    "html": "<h1>Receipt</h1><p>Total: ¥42.00</p>",
                    "output_path": png_path.display().to_string(),
                    "format": "png",
                    "page_size": "80mm",
                    "dpi": 144,
                    "long_image": true
                }
            }
        });
        let img_resp: Value = serde_json::from_str(
            &handle_jsonrpc_message(&img_call.to_string(), &opts)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(img_resp["result"]["isError"], false);
        let png_bytes = fs::read(&png_path).unwrap();
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
