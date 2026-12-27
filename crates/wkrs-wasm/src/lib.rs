use serde::Deserialize;
use wasm_bindgen::prelude::*;

use wkrs_core::TocTheme;
use wkrs_core::engine::chrome::ChromeConfig;
use wkrs_core::engine::{Margins, Orientation, PageSize, PdfMetadata, RenderOptions};
use wkrs_core::pipeline::{DocumentPipelineRequest, render_document};

#[derive(Debug, Default, Deserialize)]
struct WasmRenderOptions {
    #[serde(default)]
    page_size: PageSize,
    page_width_mm: Option<f32>,
    page_height_mm: Option<f32>,
    #[serde(default)]
    orientation: Orientation,
    margin_top: Option<f32>,
    margin_right: Option<f32>,
    margin_bottom: Option<f32>,
    margin_left: Option<f32>,
    #[serde(default)]
    toc: bool,
    toc_title: Option<String>,
    toc_subtitle: Option<String>,
    toc_theme: Option<TocTheme>,
    toc_depth: Option<u8>,
    watermark: Option<String>,
    pdf_title: Option<String>,
    pdf_author: Option<String>,
    pdf_subject: Option<String>,
}

/// Renders an HTML document into vector PDF bytes entirely inside WebAssembly.
///
/// Matches `examples/wasm-demo/worker.js`:
/// `render_pdf(html, fontBytesArray, optionsJson)` -> `Uint8Array`.
#[wasm_bindgen]
pub fn render_pdf(
    html: &str,
    fonts: Vec<js_sys::Uint8Array>,
    options_json: &str,
) -> Result<Vec<u8>, JsValue> {
    let parsed: WasmRenderOptions = if options_json.trim().is_empty() {
        WasmRenderOptions::default()
    } else {
        serde_json::from_str(options_json)
            .map_err(|err| JsValue::from_str(&format!("invalid options_json: {err}")))?
    };

    let font_blobs: Vec<Vec<u8>> = fonts.into_iter().map(|arr| arr.to_vec()).collect();

    let margins = Margins::from_mm(
        parsed.margin_top.unwrap_or(15.0),
        parsed.margin_right.unwrap_or(15.0),
        parsed.margin_bottom.unwrap_or(15.0),
        parsed.margin_left.unwrap_or(15.0),
    );

    if let Some(w) = parsed.page_width_mm
        && (!w.is_finite() || w <= 0.0)
    {
        return Err(JsValue::from_str(&format!(
            "page_width_mm must be a positive finite number, got {w}"
        )));
    }
    if let Some(h) = parsed.page_height_mm
        && (!h.is_finite() || h <= 0.0)
    {
        return Err(JsValue::from_str(&format!(
            "page_height_mm must be a positive finite number, got {h}"
        )));
    }
    let page_size = parsed
        .page_size
        .resolve_custom(parsed.page_width_mm, parsed.page_height_mm);

    let options = RenderOptions {
        page_size,
        orientation: parsed.orientation,
        margins,
        font_dir: None,
        base_dir: None,
        custom_fonts: font_blobs,
        preloaded_images: Default::default(),
        custom_page_height_pt: None,
        metadata: PdfMetadata {
            title: parsed.pdf_title,
            author: parsed.pdf_author,
            subject: parsed.pdf_subject,
        },
    };

    let watermark = parsed.watermark.and_then(|text| {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(wkrs_core::engine::overlay::WatermarkConfig {
                text: trimmed.to_string(),
                ..Default::default()
            })
        }
    });

    let req = DocumentPipelineRequest {
        body_html: html.to_string(),
        cover_html: None,
        back_cover_html: None,
        toc: parsed.toc,
        toc_title: parsed.toc_title.unwrap_or_else(|| "目录".to_string()),
        toc_subtitle: parsed.toc_subtitle,
        toc_theme: parsed.toc_theme.unwrap_or_default(),
        toc_depth: parsed.toc_depth.unwrap_or(3).clamp(1, 3),
        toc_css: None,
        toc_html: None,
        toc_header_footer: false,
        toc_header_html: None,
        toc_footer_html: None,
        options,
        chrome: ChromeConfig::default(),
        watermark,
        stamp: None,
        paging_seal: None,
    };

    render_document(&req).map_err(|err| JsValue::from_str(&format!("PDF render failed: {err:#}")))
}
