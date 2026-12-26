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

use wkrs_core::TocTheme;
use wkrs_core::engine::chrome::ChromeConfig;
use wkrs_core::engine::images::decode_base64;
use wkrs_core::engine::raster::{OutputImageFormat, RasterOptions, rasterize_pdf_pages};
use wkrs_core::engine::{
    Orientation, PageSize, PagingSealConfig, RenderOptions, StampConfig, StampPageSpec,
    WatermarkConfig, mm_to_pt,
};
use wkrs_core::pipeline::{DocumentPipelineRequest, render_document, render_long_image_pdf};

#[derive(Clone)]
struct AppState {
    default_options: Arc<RenderOptions>,
}

#[derive(Debug, Deserialize)]
struct RenderJsonRequest {
    html: String,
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
    html: String,
    #[serde(default)]
    format: OutputImageFormat,
    dpi: Option<f32>,
    quality: Option<u8>,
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

pub async fn run_server(host: &str, port: u16, default_options: RenderOptions) -> Result<()> {
    let state = AppState {
        default_options: Arc::new(default_options),
    };

    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/render", post(render_handler))
        .route("/render-image", post(render_image_handler))
        .with_state(state);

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
        if let Some(v) = req.margin_top {
            opts.margins.top_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = req.margin_right {
            opts.margins.right_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = req.margin_bottom {
            opts.margins.bottom_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = req.margin_left {
            opts.margins.left_pt = mm_to_pt(v).max(0.0);
        }

        let mut chrome = ChromeConfig {
            header_html: req.header_html,
            footer_html: req.footer_html,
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
            body_html: req.html,
            cover_html: req.cover_html,
            back_cover_html: req.back_cover_html,
            toc: req.toc,
            toc_title: req.toc_title.unwrap_or_else(|| "目录".to_string()),
            toc_subtitle: req.toc_subtitle,
            toc_theme: req.toc_theme.unwrap_or_default(),
            toc_depth: req.toc_depth.unwrap_or(3).clamp(1, 3),
            toc_css: req.toc_css,
            toc_html: req.toc_html,
            toc_header_footer: req.toc_header_footer,
            toc_header_html: req.toc_header_html,
            toc_footer_html: req.toc_footer_html,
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
        if let Some(v) = req.margin_top {
            opts.margins.top_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = req.margin_right {
            opts.margins.right_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = req.margin_bottom {
            opts.margins.bottom_pt = mm_to_pt(v).max(0.0);
        }
        if let Some(v) = req.margin_left {
            opts.margins.left_pt = mm_to_pt(v).max(0.0);
        }

        let pipeline_req = DocumentPipelineRequest {
            body_html: req.html,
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
    use super::*;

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
}
