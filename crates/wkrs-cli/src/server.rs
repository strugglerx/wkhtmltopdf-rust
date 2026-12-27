use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use tracing::{error, info};
use url::Url;

use wkrs_core::TocTheme;
use wkrs_core::engine::chrome::ChromeConfig;
use wkrs_core::engine::images::decode_base64;
use wkrs_core::engine::raster::{
    OutputImageFormat, PngCompression, RasterOptions, rasterize_pdf_pages,
};
use wkrs_core::engine::{
    Orientation, PageSize, PagingSealConfig, PdfMetadata, RenderOptions, StampConfig,
    StampPageSpec, WatermarkConfig, mm_to_pt,
};
use wkrs_core::pipeline::{DocumentPipelineRequest, render_document, render_long_image_pdf};

use crate::cdp::{CdpOptions, SharedCdpPool};
use crate::fetch::{HttpClientOptions, HttpFetcher, is_http_url};

#[derive(Clone)]
struct AppState {
    default_options: Arc<RenderOptions>,
    cdp_pool: Arc<SharedCdpPool>,
}

#[derive(Debug, Deserialize)]
struct RenderJsonRequest {
    html: Option<String>,
    url: Option<String>,
    headers: Option<HashMap<String, String>>,
    cookies: Option<Vec<String>>,
    http_timeout: Option<u64>,
    insecure: Option<bool>,
    user_agent: Option<String>,
    pdf_title: Option<String>,
    pdf_author: Option<String>,
    pdf_subject: Option<String>,
    engine: Option<String>,
    cdp_url: Option<String>,
    wait_for_selector: Option<String>,
    wait_ms: Option<u64>,
    cover_html: Option<String>,
    back_cover_html: Option<String>,
    #[serde(default)]
    toc: bool,
    toc_title: Option<String>,
    toc_subtitle: Option<String>,
    toc_theme: Option<TocTheme>,
    toc_depth: Option<u8>,
    toc_css: Option<String>,
    toc_html: Option<String>,
    #[serde(default)]
    toc_header_footer: bool,
    toc_header_html: Option<String>,
    toc_footer_html: Option<String>,
    header_html: Option<String>,
    footer_html: Option<String>,
    header_left: Option<String>,
    header_center: Option<String>,
    header_right: Option<String>,
    #[serde(default)]
    header_line: bool,
    header_spacing: Option<f32>,
    footer_left: Option<String>,
    footer_center: Option<String>,
    footer_right: Option<String>,
    #[serde(default)]
    footer_line: bool,
    footer_spacing: Option<f32>,
    #[serde(default)]
    page_offset: i32,
    #[serde(default)]
    no_header_on_first_page: bool,
    #[serde(default)]
    no_footer_on_first_page: bool,
    watermark: Option<String>,
    watermark_opacity: Option<f32>,
    watermark_angle: Option<f32>,
    watermark_size: Option<f32>,
    stamp_base64: Option<String>,
    stamp_pages: Option<String>,
    stamp_width: Option<f32>,
    stamp_right: Option<f32>,
    stamp_bottom: Option<f32>,
    stamp_opacity: Option<f32>,
    stamp_angle: Option<f32>,
    paging_seal_base64: Option<String>,
    paging_seal_width: Option<f32>,
    paging_seal_y: Option<f32>,
    paging_seal_opacity: Option<f32>,
    page_size: Option<PageSize>,
    page_width_mm: Option<f32>,
    page_height_mm: Option<f32>,
    orientation: Option<Orientation>,
    margin_top: Option<f32>,
    margin_right: Option<f32>,
    margin_bottom: Option<f32>,
    margin_left: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct RenderImageJsonRequest {
    html: Option<String>,
    url: Option<String>,
    headers: Option<HashMap<String, String>>,
    cookies: Option<Vec<String>>,
    http_timeout: Option<u64>,
    insecure: Option<bool>,
    user_agent: Option<String>,
    engine: Option<String>,
    cdp_url: Option<String>,
    wait_for_selector: Option<String>,
    wait_ms: Option<u64>,
    #[serde(default)]
    format: OutputImageFormat,
    dpi: Option<f32>,
    quality: Option<u8>,
    #[serde(default)]
    png_compression: PngCompression,
    #[serde(default)]
    long_image: bool,
    page: Option<usize>,
    page_size: Option<PageSize>,
    page_width_mm: Option<f32>,
    page_height_mm: Option<f32>,
    orientation: Option<Orientation>,
    margin_top: Option<f32>,
    margin_right: Option<f32>,
    margin_bottom: Option<f32>,
    margin_left: Option<f32>,
}

pub fn build_router(default_options: RenderOptions) -> Router {
    let state = AppState {
        default_options: Arc::new(default_options),
        cdp_pool: Arc::new(SharedCdpPool::new()),
    };

    Router::new()
        .route("/health", get(health_handler))
        .route("/render", post(render_handler))
        .route("/render-image", post(render_image_handler))
        .with_state(state)
}

pub async fn run_server(host: &str, port: u16, default_options: RenderOptions) -> Result<()> {
    let app = build_router(default_options);

    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("invalid bind address: {host}:{port}"))?;

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind HTTP server on {addr}"))?;

    info!(%addr, "wkrs HTTP server listening (POST /render, POST /render-image)");

    axum::serve(listener, app)
        .await
        .context("HTTP server terminated with error")
}

async fn health_handler() -> &'static str {
    "ok"
}

async fn render_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_ascii_lowercase();

    let pipeline_req = if content_type.contains("application/json") {
        let req: RenderJsonRequest = match serde_json::from_slice(&body) {
            Ok(parsed) => parsed,
            Err(err) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("invalid JSON payload: {err}"),
                )
                    .into_response();
            }
        };

        let mut opts = (*state.default_options).clone();
        if let Some(err) = validate_custom_page_dims(req.page_width_mm, req.page_height_mm) {
            return (StatusCode::BAD_REQUEST, err).into_response();
        }
        if let Some(ps) = req.page_size {
            opts.page_size = ps;
        }
        opts.page_size = opts
            .page_size
            .resolve_custom(req.page_width_mm, req.page_height_mm);
        if let Some(ori) = req.orientation {
            opts.orientation = ori;
        }
        apply_margins(
            &mut opts,
            req.margin_top,
            req.margin_right,
            req.margin_bottom,
            req.margin_left,
        );

        let http_opts = build_http_options(
            req.headers.as_ref(),
            req.cookies.as_deref(),
            req.http_timeout,
            req.insecure,
            req.user_agent.as_deref(),
        );
        let engine_opts = EngineRequestOpts {
            engine: req.engine.as_deref(),
            cdp_url: req.cdp_url.as_deref(),
            wait_for_selector: req.wait_for_selector.as_deref(),
            wait_ms: req.wait_ms.unwrap_or(500),
        };
        let (fetcher, body_html, base_url, mut preloaded_images) =
            match resolve_body_input(req.html, req.url, &http_opts, &engine_opts, &state.cdp_pool)
                .await
            {
                Ok(res) => res,
                Err(resp) => return resp,
            };
        if req.pdf_title.is_some() || req.pdf_author.is_some() || req.pdf_subject.is_some() {
            opts.metadata = PdfMetadata {
                title: req.pdf_title,
                author: req.pdf_author,
                subject: req.pdf_subject,
            };
        }

        let cover_html = hydrate_optional_fragment(
            &fetcher,
            req.cover_html,
            base_url.as_ref(),
            &mut preloaded_images,
        )
        .await;
        let back_cover_html = hydrate_optional_fragment(
            &fetcher,
            req.back_cover_html,
            base_url.as_ref(),
            &mut preloaded_images,
        )
        .await;
        let header_html = hydrate_optional_fragment(
            &fetcher,
            req.header_html,
            base_url.as_ref(),
            &mut preloaded_images,
        )
        .await;
        let footer_html = hydrate_optional_fragment(
            &fetcher,
            req.footer_html,
            base_url.as_ref(),
            &mut preloaded_images,
        )
        .await;
        let toc_header_html = hydrate_optional_fragment(
            &fetcher,
            req.toc_header_html,
            base_url.as_ref(),
            &mut preloaded_images,
        )
        .await;
        let toc_footer_html = hydrate_optional_fragment(
            &fetcher,
            req.toc_footer_html,
            base_url.as_ref(),
            &mut preloaded_images,
        )
        .await;

        if !preloaded_images.is_empty() {
            opts.preloaded_images = Arc::new(preloaded_images);
        }

        let mut chrome = ChromeConfig {
            header_html,
            footer_html,
            header_left: req.header_left,
            header_center: req.header_center,
            header_right: req.header_right,
            header_line: req.header_line,
            footer_left: req.footer_left,
            footer_center: req.footer_center,
            footer_right: req.footer_right,
            footer_line: req.footer_line,
            page_offset: req.page_offset,
            no_header_on_first_page: req.no_header_on_first_page,
            no_footer_on_first_page: req.no_footer_on_first_page,
            ..Default::default()
        };
        if let Some(sp) = req.header_spacing {
            chrome.header_spacing_pt = mm_to_pt(sp).max(0.0);
        }
        if let Some(sp) = req.footer_spacing {
            chrome.footer_spacing_pt = mm_to_pt(sp).max(0.0);
        }

        let watermark = req.watermark.and_then(|text| {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                let mut wm = WatermarkConfig {
                    text: trimmed.to_string(),
                    ..Default::default()
                };
                if let Some(o) = req.watermark_opacity {
                    wm.opacity = o;
                }
                if let Some(a) = req.watermark_angle {
                    wm.angle_deg = a;
                }
                if let Some(s) = req.watermark_size {
                    wm.font_size_pt = s;
                }
                Some(wm)
            }
        });

        let stamp = match req.stamp_base64 {
            Some(b64) => {
                let raw = match decode_base64(strip_data_uri_prefix(&b64)) {
                    Some(bytes) => bytes,
                    None => {
                        return (StatusCode::BAD_REQUEST, "invalid stamp_base64 PNG payload")
                            .into_response();
                    }
                };
                let page_spec =
                    match StampPageSpec::parse(req.stamp_pages.as_deref().unwrap_or("last")) {
                        Ok(spec) => spec,
                        Err(err) => {
                            return (
                                StatusCode::BAD_REQUEST,
                                format!("invalid stamp_pages: {err}"),
                            )
                                .into_response();
                        }
                    };
                Some(StampConfig {
                    image_png: Arc::new(raw),
                    page_spec,
                    width_mm: req.stamp_width.unwrap_or(42.0),
                    right_mm: req.stamp_right.unwrap_or(24.0),
                    bottom_mm: req.stamp_bottom.unwrap_or(24.0),
                    opacity: req.stamp_opacity.unwrap_or(0.9),
                    angle_deg: req.stamp_angle.unwrap_or(-6.0),
                })
            }
            None => None,
        };

        let paging_seal = match req.paging_seal_base64 {
            Some(b64) => {
                let raw = match decode_base64(strip_data_uri_prefix(&b64)) {
                    Some(bytes) => bytes,
                    None => {
                        return (
                            StatusCode::BAD_REQUEST,
                            "invalid paging_seal_base64 PNG payload",
                        )
                            .into_response();
                    }
                };
                Some(PagingSealConfig {
                    image_png: Arc::new(raw),
                    width_mm: req.paging_seal_width.unwrap_or(42.0),
                    y_ratio: req.paging_seal_y.unwrap_or(0.5),
                    opacity: req.paging_seal_opacity.unwrap_or(0.9),
                })
            }
            None => None,
        };

        DocumentPipelineRequest {
            body_html,
            cover_html,
            back_cover_html,
            toc: req.toc,
            toc_title: req.toc_title.unwrap_or_else(|| "目录".to_string()),
            toc_subtitle: req.toc_subtitle,
            toc_theme: req.toc_theme.unwrap_or_default(),
            toc_depth: req.toc_depth.unwrap_or(3).clamp(1, 3),
            toc_css: req.toc_css,
            toc_html: req.toc_html,
            toc_header_footer: req.toc_header_footer,
            toc_header_html,
            toc_footer_html,
            options: opts,
            chrome,
            watermark,
            stamp,
            paging_seal,
        }
    } else {
        let html = match String::from_utf8(body.to_vec()) {
            Ok(s) => s,
            Err(err) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("request body must be valid UTF-8 HTML: {err}"),
                )
                    .into_response();
            }
        };
        DocumentPipelineRequest {
            body_html: html,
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
            options: (*state.default_options).clone(),
            chrome: ChromeConfig::default(),
            watermark: None,
            stamp: None,
            paging_seal: None,
        }
    };

    if pipeline_req.body_html.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "empty HTML input").into_response();
    }

    // Offload CPU-bound layout + PDF generation to a blocking worker thread.
    let render_result = tokio::task::spawn_blocking(move || render_document(&pipeline_req)).await;

    match render_result {
        Ok(Ok(pdf_bytes)) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/pdf")],
            pdf_bytes,
        )
            .into_response(),
        Ok(Err(err)) => {
            error!(error = %err, "failed to render PDF");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("PDF rendering failed: {err:#}"),
            )
                .into_response()
        }
        Err(join_err) => {
            error!(error = %join_err, "render worker panicked");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("render task failed: {join_err}"),
            )
                .into_response()
        }
    }
}

async fn render_image_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_ascii_lowercase();

    let (pipeline_req, raster_opts, long_image) = if content_type.contains("application/json") {
        let req: RenderImageJsonRequest = match serde_json::from_slice(&body) {
            Ok(parsed) => parsed,
            Err(err) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("invalid JSON payload: {err}"),
                )
                    .into_response();
            }
        };

        let mut opts = (*state.default_options).clone();
        if let Some(err) = validate_custom_page_dims(req.page_width_mm, req.page_height_mm) {
            return (StatusCode::BAD_REQUEST, err).into_response();
        }
        if let Some(ps) = req.page_size {
            opts.page_size = ps;
        }
        opts.page_size = opts
            .page_size
            .resolve_custom(req.page_width_mm, req.page_height_mm);
        if let Some(ori) = req.orientation {
            opts.orientation = ori;
        }
        apply_margins(
            &mut opts,
            req.margin_top,
            req.margin_right,
            req.margin_bottom,
            req.margin_left,
        );

        let http_opts = build_http_options(
            req.headers.as_ref(),
            req.cookies.as_deref(),
            req.http_timeout,
            req.insecure,
            req.user_agent.as_deref(),
        );
        let engine_opts = EngineRequestOpts {
            engine: req.engine.as_deref(),
            cdp_url: req.cdp_url.as_deref(),
            wait_for_selector: req.wait_for_selector.as_deref(),
            wait_ms: req.wait_ms.unwrap_or(500),
        };
        let (_fetcher, body_html, _base_url, preloaded_images) =
            match resolve_body_input(req.html, req.url, &http_opts, &engine_opts, &state.cdp_pool)
                .await
            {
                Ok(res) => res,
                Err(resp) => return resp,
            };
        if !preloaded_images.is_empty() {
            opts.preloaded_images = Arc::new(preloaded_images);
        }

        let pipeline_req = DocumentPipelineRequest {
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
            format: req.format,
            dpi: req.dpi.unwrap_or(144.0),
            quality: req.quality.unwrap_or(88),
            png_compression: req.png_compression,
            page: Some(if req.long_image {
                1
            } else {
                req.page.unwrap_or(1)
            }),
        };
        (pipeline_req, raster_opts, req.long_image)
    } else {
        let html = match String::from_utf8(body.to_vec()) {
            Ok(s) => s,
            Err(err) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("request body must be valid UTF-8 HTML: {err}"),
                )
                    .into_response();
            }
        };
        let pipeline_req = DocumentPipelineRequest {
            body_html: html,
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
            options: (*state.default_options).clone(),
            chrome: ChromeConfig::default(),
            watermark: None,
            stamp: None,
            paging_seal: None,
        };
        let raster_opts = RasterOptions {
            format: OutputImageFormat::Png,
            dpi: 144.0,
            quality: 88,
            png_compression: PngCompression::Fast,
            page: Some(1),
        };
        (pipeline_req, raster_opts, false)
    };

    if pipeline_req.body_html.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "empty HTML input").into_response();
    }

    let img_content_type = raster_opts.format.content_type();
    let render_result = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
        let pdf_bytes = if long_image {
            render_long_image_pdf(&pipeline_req)?
        } else {
            render_document(&pipeline_req)?
        };
        let mut pages = rasterize_pdf_pages(pdf_bytes, &raster_opts)?;
        Ok(pages.swap_remove(0).bytes)
    })
    .await;

    match render_result {
        Ok(Ok(img_bytes)) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, img_content_type)],
            img_bytes,
        )
            .into_response(),
        Ok(Err(err)) => {
            error!(error = %err, "failed to render image");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Image rendering failed: {err:#}"),
            )
                .into_response()
        }
        Err(join_err) => {
            error!(error = %join_err, "image render worker panicked");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("image render task failed: {join_err}"),
            )
                .into_response()
        }
    }
}

fn apply_margins(
    opts: &mut RenderOptions,
    top: Option<f32>,
    right: Option<f32>,
    bottom: Option<f32>,
    left: Option<f32>,
) {
    if let Some(v) = top {
        opts.margins.top_pt = mm_to_pt(v).max(0.0);
    }
    if let Some(v) = right {
        opts.margins.right_pt = mm_to_pt(v).max(0.0);
    }
    if let Some(v) = bottom {
        opts.margins.bottom_pt = mm_to_pt(v).max(0.0);
    }
    if let Some(v) = left {
        opts.margins.left_pt = mm_to_pt(v).max(0.0);
    }
}

fn build_http_options(
    headers: Option<&HashMap<String, String>>,
    cookies: Option<&[String]>,
    http_timeout: Option<u64>,
    insecure: Option<bool>,
    user_agent: Option<&str>,
) -> HttpClientOptions {
    HttpClientOptions {
        headers: headers
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default(),
        cookies: cookies.map(|s| s.to_vec()).unwrap_or_default(),
        timeout_secs: http_timeout.unwrap_or(15),
        insecure: insecure.unwrap_or(false),
        user_agent: user_agent.map(str::to_string),
    }
}

struct EngineRequestOpts<'a> {
    engine: Option<&'a str>,
    cdp_url: Option<&'a str>,
    wait_for_selector: Option<&'a str>,
    wait_ms: u64,
}

async fn resolve_body_input(
    html: Option<String>,
    url: Option<String>,
    http_opts: &HttpClientOptions,
    engine_opts: &EngineRequestOpts<'_>,
    cdp_pool: &SharedCdpPool,
) -> Result<
    (
        HttpFetcher,
        String,
        Option<Url>,
        HashMap<String, Arc<Vec<u8>>>,
    ),
    Response,
> {
    let fetcher = HttpFetcher::new(http_opts).map_err(|err| {
        (
            StatusCode::BAD_REQUEST,
            format!("invalid HTTP client options: {err:#}"),
        )
            .into_response()
    })?;

    let use_cdp = match engine_opts.engine.map(|s| s.trim().to_ascii_lowercase()) {
        None => false,
        Some(ref e) if e.is_empty() || e == "native" => false,
        Some(ref e) if e == "cdp" => true,
        Some(other) => {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("unsupported engine {other:?}: expected 'native' or 'cdp'"),
            )
                .into_response());
        }
    };

    let trimmed_url = url.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let (raw_html, base_url) = if use_cdp {
        if let Some(u) = trimmed_url
            && !is_http_url(u)
        {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("url must start with http:// or https://, got {u:?}"),
            )
                .into_response());
        }
        if trimmed_url.is_none() && html.is_none() {
            return Err((
                StatusCode::BAD_REQUEST,
                "missing required field: provide either 'html' or 'url'",
            )
                .into_response());
        }
        let cdp_opts = CdpOptions {
            cdp_url: engine_opts.cdp_url.map(str::to_string),
            wait_for_selector: engine_opts.wait_for_selector.map(str::to_string),
            wait_ms: engine_opts.wait_ms,
            extra_headers: http_opts.headers.clone(),
            timeout_secs: http_opts.timeout_secs.max(15),
        };
        let hydrated = cdp_pool
            .render(trimmed_url, html.as_deref(), &cdp_opts)
            .await
            .map_err(|err| {
                (
                    StatusCode::BAD_GATEWAY,
                    format!("CDP hydration failed: {err:#}"),
                )
                    .into_response()
            })?;
        let base = trimmed_url.and_then(|u| Url::parse(u).ok());
        (hydrated, base)
    } else if let Some(u) = trimmed_url {
        if !is_http_url(u) {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("url must start with http:// or https://, got {u:?}"),
            )
                .into_response());
        }
        let (fetched, final_url) = fetcher.fetch_text(u).await.map_err(|err| {
            (
                StatusCode::BAD_GATEWAY,
                format!("failed to fetch URL {u}: {err:#}"),
            )
                .into_response()
        })?;
        (fetched, Some(final_url))
    } else if let Some(h) = html {
        (h, None)
    } else {
        return Err((
            StatusCode::BAD_REQUEST,
            "missing required field: provide either 'html' or 'url'",
        )
            .into_response());
    };

    if raw_html.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "empty HTML input").into_response());
    }

    let lower = raw_html.to_ascii_lowercase();
    let should_hydrate =
        base_url.is_some() || lower.contains("http://") || lower.contains("https://");
    let (hydrated_html, images) = if should_hydrate {
        let hydrated = fetcher
            .hydrate_remote_assets(&raw_html, base_url.as_ref(), None)
            .await;
        (hydrated.html, hydrated.images)
    } else {
        (raw_html, HashMap::new())
    };

    Ok((fetcher, hydrated_html, base_url, images))
}

async fn hydrate_optional_fragment(
    fetcher: &HttpFetcher,
    fragment: Option<String>,
    base_url: Option<&Url>,
    preloaded_images: &mut HashMap<String, Arc<Vec<u8>>>,
) -> Option<String> {
    let html = fragment?;
    let lower = html.to_ascii_lowercase();
    if base_url.is_none() && !lower.contains("http://") && !lower.contains("https://") {
        return Some(html);
    }
    let hydrated = fetcher.hydrate_remote_assets(&html, base_url, None).await;
    preloaded_images.extend(hydrated.images);
    Some(hydrated.html)
}

fn validate_custom_page_dims(width_mm: Option<f32>, height_mm: Option<f32>) -> Option<String> {
    if let Some(w) = width_mm
        && (!w.is_finite() || w <= 0.0)
    {
        return Some(format!(
            "page_width_mm must be a positive finite number, got {w}"
        ));
    }
    if let Some(h) = height_mm
        && (!h.is_finite() || h <= 0.0)
    {
        return Some(format!(
            "page_height_mm must be a positive finite number, got {h}"
        ));
    }
    None
}

fn strip_data_uri_prefix(s: &str) -> &str {
    if let Some((_, payload)) = s.split_once(',') {
        payload
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use tokio::net::TcpListener;

    use super::*;

    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x64,
        0xF8, 0xCF, 0x50, 0x0F, 0x00, 0x03, 0x86, 0x01, 0x80, 0x5A, 0x34, 0x7D, 0x6B, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn json_requests_deserialize_thermal_presets_and_custom_dimensions() {
        for (raw, expected) in [
            (r#""58mm""#, PageSize::Receipt58),
            (r#""receipt58""#, PageSize::Receipt58),
            (r#""80mm""#, PageSize::Receipt80),
            (r#""receipt80""#, PageSize::Receipt80),
            (r#""100x180""#, PageSize::Label100x180),
            (r#""label100x180""#, PageSize::Label100x180),
        ] {
            let parsed: PageSize = serde_json::from_str(raw).unwrap();
            assert_eq!(parsed, expected);
        }

        let img_req: RenderImageJsonRequest = serde_json::from_str(
            r#"{"html":"<p>ok</p>","page_size":"80mm","page_width_mm":76.5,"page_height_mm":120,"long_image":true}"#,
        )
        .unwrap();
        assert_eq!(img_req.page_size, Some(PageSize::Receipt80));
        assert_eq!(img_req.page_width_mm, Some(76.5));
        assert_eq!(img_req.page_height_mm, Some(120.0));
        assert!(img_req.long_image);
    }

    #[tokio::test]
    async fn post_render_fetches_authenticated_url_and_returns_pdf() {
        // Spawn a protected remote report server.
        let report_app = Router::new()
            .route(
                "/report",
                get(|headers: HeaderMap| async move {
                    if headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        != Some("Bearer secret")
                    {
                        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
                    }
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                        r#"<!DOCTYPE html><html><head><link rel="stylesheet" href="/style.css" /></head>
                        <body><h1>Authenticated URL</h1><img src="/logo.png" width="24" height="24" /></body></html>"#,
                    )
                        .into_response()
                }),
            )
            .route(
                "/style.css",
                get(|headers: HeaderMap| async move {
                    if headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        != Some("Bearer secret")
                    {
                        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
                    }
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "text/css")],
                        "h1 { color: #0f766e; }",
                    )
                        .into_response()
                }),
            )
            .route(
                "/logo.png",
                get(|headers: HeaderMap| async move {
                    if headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        != Some("Bearer secret")
                    {
                        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
                    }
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "image/png")],
                        TINY_PNG.to_vec(),
                    )
                        .into_response()
                }),
            );
        let report_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let report_addr = report_listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(report_listener, report_app).await.unwrap();
        });

        // Spawn wkrs HTTP server.
        let wkrs_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let wkrs_addr = wkrs_listener.local_addr().unwrap();
        let router = build_router(RenderOptions::default());
        tokio::spawn(async move {
            axum::serve(wkrs_listener, router).await.unwrap();
        });

        let client = reqwest::Client::new();
        let ok_payload = serde_json::json!({
            "url": format!("http://{report_addr}/report"),
            "headers": { "Authorization": "Bearer secret" }
        })
        .to_string();
        let resp = client
            .post(format!("http://{wkrs_addr}/render"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(ok_payload)
            .send()
            .await
            .unwrap();
        let status = resp.status();
        let ct = resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = resp.bytes().await.unwrap();
        assert_eq!(
            status,
            StatusCode::OK,
            "unexpected status {status}: {}",
            String::from_utf8_lossy(&body)
        );
        assert_eq!(ct.as_deref(), Some("application/pdf"));
        assert!(body.starts_with(b"%PDF-"));

        // Verify missing both html and url returns 400 Bad Request.
        let bad_resp = client
            .post(format!("http://{wkrs_addr}/render"))
            .header(header::CONTENT_TYPE, "application/json")
            .body("{}")
            .send()
            .await
            .unwrap();
        assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
    }
}
