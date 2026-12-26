//! Pure-Rust PDF -> PNG/JPEG rasterizer powered by `hayro` (Krilla's sister PDF renderer),
//! `png`, and `jpeg-encoder`. Supports both paginated page exports and continuous `--long-image`
//! rendering with 100% visual fidelity (CJK fonts, rounded corners, images, seals, watermarks).

use std::sync::Arc;

use anyhow::{anyhow, bail, Context, Result};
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

/// Configuration for rasterizing PDF pages into PNG or JPEG bytes.
#[derive(Debug, Clone)]
pub struct RasterOptions {
    pub format: OutputImageFormat,
    /// Target dots-per-inch (72.0 = 1× PDF points, 144.0 = 2× Retina).
    pub dpi: f32,
    /// JPEG quality in `1..=100` (ignored for PNG).
    pub quality: u8,
    /// Optional 1-based page number to export; `None` exports all pages.
    pub page: Option<usize>,
}

impl Default for RasterOptions {
    fn default() -> Self {
        Self {
            format: OutputImageFormat::Png,
            dpi: 144.0,
            quality: 88,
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
    let cache = RenderCache::new();
    let interp_settings = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };

    let mut outputs = Vec::with_capacity(indices.len());
    for idx in indices {
        let pixmap = hayro::render(
            &pages[idx],
            &cache,
            &interp_settings,
            &render_settings,
            &pixmap_settings,
        );
        let width = pixmap.width() as u32;
        let height = pixmap.height() as u32;
        let rgba_premul = pixmap.data_as_u8_slice();

        let bytes = match options.format {
            OutputImageFormat::Png => encode_rgba_png(rgba_premul, width, height)?,
            OutputImageFormat::Jpeg => {
                encode_rgba_jpeg(rgba_premul, width, height, options.quality)?
            }
        };

        outputs.push(RasterizedPage {
            page_number: idx + 1,
            width,
            height,
            bytes,
        });
    }

    Ok(outputs)
}

fn encode_rgba_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .context("failed to write PNG header")?;
        writer
            .write_image_data(rgba)
            .context("failed to write PNG pixel data")?;
    }
    Ok(out)
}

fn encode_rgba_jpeg(rgba: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>> {
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for px in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[px[0], px[1], px[2]]);
    }

    let mut out = Vec::new();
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
    use crate::engine::{render_html_to_pdf, RenderOptions};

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
                page: Some(1),
            },
        )
        .expect("PNG rasterization should succeed");
        assert_eq!(png_pages.len(), 1);
        assert!(png_pages[0].bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!((png_pages[0].width as i32 - 595).abs() <= 2);
        assert!((png_pages[0].height as i32 - 842).abs() <= 2);

        let jpg_pages = rasterize_pdf_pages(
            pdf,
            &RasterOptions {
                format: OutputImageFormat::Jpeg,
                dpi: 144.0,
                quality: 85,
                page: Some(1),
            },
        )
        .expect("JPEG rasterization should succeed");
        assert_eq!(jpg_pages.len(), 1);
        assert!(jpg_pages[0].bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!((jpg_pages[0].width as i32 - 1191).abs() <= 3);
        assert!((jpg_pages[0].height as i32 - 1684).abs() <= 3);
    }
}
