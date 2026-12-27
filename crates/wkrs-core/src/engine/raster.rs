//! Pure-Rust PDF -> PNG/JPEG rasterizer powered by `hayro` (Krilla's sister PDF renderer),
//! `png`, and `jpeg-encoder`. Supports both paginated page exports and continuous `--long-image`
//! rendering with 100% visual fidelity (CJK fonts, rounded corners, images, seals, watermarks).

use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use jpeg_encoder::{ColorType, Encoder};
use serde::{Deserialize, Serialize};

/// Target raster image encoding format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputImageFormat {
    #[default]
    Png,
    #[serde(alias = "jpg")]
    Jpeg,
}

impl OutputImageFormat {
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
}

/// PNG compression & filter mode balancing speed vs. output file size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PngCompression {
    /// 3-channel RGB + fast zlib + Sub row filter (fastest, lossless pixels).
    #[default]
    Fast,
    /// 3-channel RGB + balanced zlib compression.
    #[serde(alias = "default")]
    Balanced,
    /// 3-channel RGB + maximum zlib compression (smallest PNG file size).
    #[serde(alias = "compact")]
    Best,
}

/// Configuration for rasterizing PDF pages into PNG or JPEG bytes.
#[derive(Debug, Clone)]
pub struct RasterOptions {
    pub format: OutputImageFormat,
    /// Target dots-per-inch (72.0 = 1× PDF points, 144.0 = 2× Retina).
    pub dpi: f32,
    /// JPEG quality in `1..=100` (ignored for PNG).
    pub quality: u8,
    /// PNG compression/filter trade-off mode (ignored for JPEG).
    pub png_compression: PngCompression,
    /// Optional 1-based page number to export; `None` exports all pages.
    pub page: Option<usize>,
}

impl Default for RasterOptions {
    fn default() -> Self {
        Self {
            format: OutputImageFormat::Png,
            dpi: 144.0,
            quality: 88,
            png_compression: PngCompression::Fast,
            page: None,
        }
    }
}

/// A single rasterized page image with its pixel dimensions and encoded bytes.
#[derive(Debug, Clone)]
pub struct RasterizedPage {
    pub page_number: usize,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// Returns the page count of a serialized PDF buffer (returns `1` if parsing fails).
pub fn hayro_page_count(pdf_bytes: &[u8]) -> usize {
    Pdf::new(Arc::new(pdf_bytes.to_vec()))
        .map(|p| p.pages().len())
        .unwrap_or(1)
}

/// Rasterizes one or all pages of a PDF byte buffer into encoded PNG or JPEG images.
pub fn rasterize_pdf_pages(
    pdf_bytes: Vec<u8>,
    options: &RasterOptions,
) -> Result<Vec<RasterizedPage>> {
    let pdf = Pdf::new(Arc::new(pdf_bytes))
        .map_err(|err| anyhow!("hayro failed to parse PDF for rasterization: {err:?}"))?;

    let pages = pdf.pages();
    let total_pages = pages.len();
    if total_pages == 0 {
        bail!("cannot rasterize PDF with 0 pages");
    }

    let indices: Vec<usize> = match options.page {
        Some(p) => {
            if p == 0 || p > total_pages {
                bail!("requested page {p} out of range (document has {total_pages} pages)");
            }
            vec![p - 1]
        }
        None => (0..total_pages).collect(),
    };

    let scale = (options.dpi / 72.0).clamp(0.25, 8.0);
    let interp_settings = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };

    #[cfg(not(target_arch = "wasm32"))]
    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(indices.len());
    #[cfg(target_arch = "wasm32")]
    let worker_count = 1usize;

    if worker_count <= 1 {
        let cache = RenderCache::new();
        let mut outputs = Vec::with_capacity(indices.len());
        for idx in indices {
            outputs.push(render_single_page(
                &pages[idx],
                idx + 1,
                &cache,
                &interp_settings,
                &render_settings,
                &pixmap_settings,
                options.format,
                options.quality,
                options.png_compression,
            )?);
        }
        return Ok(outputs);
    }

    let chunk_size = indices.len().div_ceil(worker_count);
    let mut outputs: Vec<RasterizedPage> = Vec::with_capacity(indices.len());
    let errors: Vec<anyhow::Error> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for chunk in indices.chunks(chunk_size) {
            let pages_ref = &pages;
            let interp_ref = &interp_settings;
            let render_ref = &render_settings;
            let pixmap_ref = &pixmap_settings;
            let fmt = options.format;
            let quality = options.quality;
            let png_compression = options.png_compression;
            handles.push(scope.spawn(move || -> Result<Vec<RasterizedPage>> {
                let cache = RenderCache::new();
                let mut local = Vec::with_capacity(chunk.len());
                for &idx in chunk {
                    local.push(render_single_page(
                        &pages_ref[idx],
                        idx + 1,
                        &cache,
                        interp_ref,
                        render_ref,
                        pixmap_ref,
                        fmt,
                        quality,
                        png_compression,
                    )?);
                }
                Ok(local)
            }));
        }

        let mut errs = Vec::new();
        for handle in handles {
            match handle.join() {
                Ok(Ok(mut part)) => outputs.append(&mut part),
                Ok(Err(err)) => errs.push(err),
                Err(_) => errs.push(anyhow!("rasterization worker thread panicked")),
            }
        }
        errs
    });

    if let Some(first_err) = errors.into_iter().next() {
        return Err(first_err);
    }
    outputs.sort_by_key(|p| p.page_number);
    Ok(outputs)
}

#[allow(clippy::too_many_arguments)]
fn render_single_page<'a>(
    page: &'a hayro::hayro_syntax::page::Page<'a>,
    page_number: usize,
    cache: &RenderCache<'a>,
    interp_settings: &InterpreterSettings,
    render_settings: &RenderSettings,
    pixmap_settings: &PixmapSettings,
    format: OutputImageFormat,
    quality: u8,
    png_compression: PngCompression,
) -> Result<RasterizedPage> {
    let pixmap = hayro::render(
        page,
        cache,
        interp_settings,
        render_settings,
        pixmap_settings,
    );
    let width = pixmap.width() as u32;
    let height = pixmap.height() as u32;
    let rgba_premul = pixmap.data_as_u8_slice();

    let bytes = match format {
        OutputImageFormat::Png => encode_rgb_png(rgba_premul, width, height, png_compression)?,
        OutputImageFormat::Jpeg => encode_rgba_jpeg(rgba_premul, width, height, quality)?,
    };

    Ok(RasterizedPage {
        page_number,
        width,
        height,
        bytes,
    })
}

fn rgba_to_rgb(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for px in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[px[0], px[1], px[2]]);
    }
    rgb
}

fn encode_rgb_png(rgba: &[u8], width: u32, height: u32, mode: PngCompression) -> Result<Vec<u8>> {
    let rgb = rgba_to_rgb(rgba, width, height);
    let est_cap = ((width as usize) * (height as usize) / 4).max(4096);
    let mut out = Vec::with_capacity(est_cap);
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        match mode {
            PngCompression::Fast => {
                encoder.set_compression(png::Compression::Fast);
                encoder.set_filter(png::Filter::Sub);
            }
            PngCompression::Balanced => {
                encoder.set_compression(png::Compression::Balanced);
                encoder.set_filter(png::Filter::Adaptive);
            }
            PngCompression::Best => {
                encoder.set_compression(png::Compression::High);
                encoder.set_filter(png::Filter::Adaptive);
            }
        }
        let mut writer = encoder
            .write_header()
            .context("failed to write PNG header")?;
        writer
            .write_image_data(&rgb)
            .context("failed to write PNG pixel data")?;
    }
    Ok(out)
}

fn encode_rgba_jpeg(rgba: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>> {
    let rgb = rgba_to_rgb(rgba, width, height);
    let est_cap = ((width as usize) * (height as usize) / 8).max(4096);
    let mut out = Vec::with_capacity(est_cap);
    let q = quality.clamp(1, 100);
    let encoder = Encoder::new(&mut out, q);
    encoder
        .encode(&rgb, width as u16, height as u16, ColorType::Rgb)
        .map_err(|err| anyhow!("JPEG encoding failed: {err}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{RenderOptions, render_html_to_pdf};

    #[test]
    fn rasterizes_html_to_valid_png_and_jpeg_at_target_dpi() {
        let html = r#"<!DOCTYPE html><html><body style="margin:0;background:#ffffff;">
            <div style="width:200px;height:80px;background:#2563eb;color:#ffffff;padding:12px;">
                Hello wkrs Image Export
            </div>
        </body></html>"#;
        let pdf = render_html_to_pdf(html, &RenderOptions::default()).expect("PDF should render");

        let png_pages = rasterize_pdf_pages(
            pdf.clone(),
            &RasterOptions {
                format: OutputImageFormat::Png,
                dpi: 72.0,
                quality: 88,
                png_compression: PngCompression::Fast,
                page: Some(1),
            },
        )
        .expect("PNG rasterization should succeed");
        assert_eq!(png_pages.len(), 1);
        assert!(png_pages[0].bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!((png_pages[0].width as i32 - 595).abs() <= 2);
        assert!((png_pages[0].height as i32 - 842).abs() <= 2);

        let png_best = rasterize_pdf_pages(
            pdf.clone(),
            &RasterOptions {
                format: OutputImageFormat::Png,
                dpi: 72.0,
                quality: 88,
                png_compression: PngCompression::Best,
                page: Some(1),
            },
        )
        .expect("Best PNG rasterization should succeed");
        assert!(png_best[0].bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png_best[0].bytes.len() <= png_pages[0].bytes.len());

        let jpg_pages = rasterize_pdf_pages(
            pdf,
            &RasterOptions {
                format: OutputImageFormat::Jpeg,
                dpi: 144.0,
                quality: 85,
                png_compression: PngCompression::Fast,
                page: Some(1),
            },
        )
        .expect("JPEG rasterization should succeed");
        assert_eq!(jpg_pages.len(), 1);
        assert!(jpg_pages[0].bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!((jpg_pages[0].width as i32 - 1191).abs() <= 3);
        assert!((jpg_pages[0].height as i32 - 1684).abs() <= 3);
    }

    #[test]
    fn renders_80mm_receipt_long_image_at_203_dpi() {
        use crate::engine::Margins;
        use crate::engine::chrome::ChromeConfig;
        use crate::pipeline::{DocumentPipelineRequest, render_long_image_pdf};
        use crate::types::{PageSize, TocTheme};

        let html = r#"<!DOCTYPE html><html><body style="margin:0;padding:0;background:#fff;font-size:11px;">
            <div style="text-align:center;font-weight:700;padding:4px 0;">TEST RECEIPT</div>
            <div style="border-bottom:1px dashed #333;margin:4px 0;"></div>
            <div style="display:flex;justify-content:space-between;padding:2px 0;">
                <span>Coffee x2</span><span>$9.00</span>
            </div>
            <div style="display:flex;justify-content:space-between;padding:2px 0;">
                <span>Total</span><span>$9.00</span>
            </div>
        </body></html>"#;

        let req = DocumentPipelineRequest {
            body_html: html.to_string(),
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
            options: RenderOptions {
                page_size: PageSize::Receipt80,
                margins: Margins::from_mm(4.0, 4.0, 4.0, 4.0),
                ..Default::default()
            },
            chrome: ChromeConfig::default(),
            watermark: None,
            stamp: None,
            paging_seal: None,
        };

        let pdf = render_long_image_pdf(&req).expect("80mm long-image PDF should render");
        let pages = rasterize_pdf_pages(
            pdf,
            &RasterOptions {
                format: OutputImageFormat::Png,
                dpi: 203.0,
                quality: 88,
                png_compression: PngCompression::Fast,
                page: Some(1),
            },
        )
        .expect("203 DPI receipt rasterization should succeed");

        assert_eq!(pages.len(), 1);
        assert!(pages[0].bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        // 80mm * 203 dpi / 25.4 mm/in ≈ 639.37 px
        assert!(
            (pages[0].width as i32 - 639).abs() <= 2,
            "expected ~639px width at 203 DPI for 80mm receipt, got {}",
            pages[0].width
        );
        // Auto-trimmed height must be compact (far shorter than a full 297mm roll = ~2374px).
        assert!(
            pages[0].height > 80 && pages[0].height < 800,
            "expected auto-trimmed receipt height, got {}px",
            pages[0].height
        );
    }
}
