use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use clap::Parser;
use tracing::info;
use tracing_subscriber::EnvFilter;

use wkrs_cli::cli::{Cli, CliOutputFormat};
use wkrs_cli::server;
use wkrs_core::engine::chrome::ChromeConfig;
use wkrs_core::engine::raster::{OutputImageFormat, RasterOptions, rasterize_pdf_pages};
use wkrs_core::engine::{
    Margins, PagingSealConfig, RenderOptions, StampConfig, StampPageSpec, WatermarkConfig, mm_to_pt,
};
use wkrs_core::pipeline::{DocumentPipelineRequest, render_document, render_long_image_pdf};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    validate_positive_mm("--page-width", cli.page_width)?;
    validate_positive_mm("--page-height", cli.page_height)?;
    let page_size =
        wkrs_core::PageSize::from(cli.page_size).resolve_custom(cli.page_width, cli.page_height);

    let mut options = RenderOptions {
        page_size,
        orientation: cli.orientation.into(),
        margins: Margins::from_mm(
            cli.margin_top,
            cli.margin_right,
            cli.margin_bottom,
            cli.margin_left,
        ),
        font_dir: cli.font_dir.clone(),
        base_dir: None,
        custom_fonts: Vec::new(),
        custom_page_height_pt: None,
    };

    if cli.serve {
        return server::run_server(&cli.host, cli.port, options).await;
    }

    let input_path = match &cli.input {
        Some(p) => p,
        None => bail!("missing INPUT HTML path (or pass --serve to start HTTP mode)"),
    };
    let output_path = match &cli.output {
        Some(p) => p,
        None => bail!("missing OUTPUT PDF path (or pass --serve to start HTTP mode)"),
    };

    options.base_dir = input_path.parent().map(|p| {
        if p.as_os_str().is_empty() {
            Path::new(".").to_path_buf()
        } else {
            p.to_path_buf()
        }
    });

    let body_html = read_text_file(input_path, "input HTML")?;
    let cover_html = cli
        .cover
        .as_deref()
        .map(|p| read_text_file(p, "cover HTML"))
        .transpose()?;
    let back_cover_html = cli
        .back_cover
        .as_deref()
        .map(|p| read_text_file(p, "back cover HTML"))
        .transpose()?;
    let toc_css = cli
        .toc_css
        .as_deref()
        .map(|p| read_text_file(p, "TOC CSS"))
        .transpose()?;
    let toc_html = cli
        .toc_html
        .as_deref()
        .map(|p| read_text_file(p, "TOC HTML template"))
        .transpose()?;
    let toc_header_html = cli
        .toc_header_html
        .as_deref()
        .map(|p| read_text_file(p, "TOC header HTML"))
        .transpose()?;
    let toc_footer_html = cli
        .toc_footer_html
        .as_deref()
        .map(|p| read_text_file(p, "TOC footer HTML"))
        .transpose()?;
    let header_html = cli
        .header_html
        .as_deref()
        .map(|p| read_text_file(p, "header HTML"))
        .transpose()?;
    let footer_html = cli
        .footer_html
        .as_deref()
        .map(|p| read_text_file(p, "footer HTML"))
        .transpose()?;

    let watermark = cli.watermark.and_then(|text| {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(WatermarkConfig {
                text: trimmed.to_string(),
                font_size_pt: cli.watermark_size,
                opacity: cli.watermark_opacity,
                angle_deg: cli.watermark_angle,
                ..Default::default()
            })
        }
    });

    let stamp = match cli.stamp.as_deref() {
        Some(path) => {
            let png = read_binary_file(path, "stamp PNG")?;
            let page_spec = StampPageSpec::parse(&cli.stamp_pages)?;
            Some(StampConfig {
                image_png: Arc::new(png),
                page_spec,
                width_mm: cli.stamp_width,
                right_mm: cli.stamp_right,
                bottom_mm: cli.stamp_bottom,
                opacity: cli.stamp_opacity,
                angle_deg: cli.stamp_angle,
            })
        }
        None => None,
    };

    let paging_seal = match cli.paging_seal.as_deref() {
        Some(path) => {
            let png = read_binary_file(path, "paging seal PNG")?;
            Some(PagingSealConfig {
                image_png: Arc::new(png),
                width_mm: cli.paging_seal_width,
                y_ratio: cli.paging_seal_y,
                opacity: cli.paging_seal_opacity,
            })
        }
        None => None,
    };

    let request = DocumentPipelineRequest {
        body_html,
        cover_html,
        back_cover_html,
        toc: cli.toc,
        toc_title: cli.toc_title,
        toc_subtitle: cli.toc_subtitle,
        toc_theme: cli.toc_theme.into(),
        toc_depth: cli.toc_depth,
        toc_css,
        toc_html,
        toc_header_footer: cli.toc_header_footer,
        toc_header_html,
        toc_footer_html,
        options,
        chrome: ChromeConfig {
            header_html,
            footer_html,
            header_left: cli.header_left,
            header_center: cli.header_center,
            header_right: cli.header_right,
            header_line: cli.header_line,
            header_spacing_pt: mm_to_pt(cli.header_spacing).max(0.0),
            footer_left: cli.footer_left,
            footer_center: cli.footer_center,
            footer_right: cli.footer_right,
            footer_line: cli.footer_line,
            footer_spacing_pt: mm_to_pt(cli.footer_spacing).max(0.0),
            page_offset: cli.page_offset,
            no_header_on_first_page: cli.no_header_on_first_page,
            no_footer_on_first_page: cli.no_footer_on_first_page,
        },
        watermark,
        stamp,
        paging_seal,
    };

    let output_format = resolve_output_format(cli.format, output_path);

    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create output directory: {}", parent.display()))?;
    }

    match output_format {
        CliOutputFormat::Pdf => {
            let pdf_bytes = render_document(&request).with_context(|| {
                format!("failed to render HTML to PDF: {}", input_path.display())
            })?;
            fs::write(output_path, &pdf_bytes).with_context(|| {
                format!("failed to write output PDF file: {}", output_path.display())
            })?;
            info!(
                input = %input_path.display(),
                output = %output_path.display(),
                bytes = pdf_bytes.len(),
                "rendered PDF successfully"
            );
        }
        CliOutputFormat::Png | CliOutputFormat::Jpeg => {
            let img_fmt = if output_format == CliOutputFormat::Png {
                OutputImageFormat::Png
            } else {
                OutputImageFormat::Jpeg
            };

            let pdf_bytes = if cli.long_image {
                render_long_image_pdf(&request).with_context(|| {
                    format!(
                        "failed to render long-image layout: {}",
                        input_path.display()
                    )
                })?
            } else {
                render_document(&request).with_context(|| {
                    format!(
                        "failed to render HTML to PDF for rasterization: {}",
                        input_path.display()
                    )
                })?
            };

            let raster_opts = RasterOptions {
                format: img_fmt,
                dpi: cli.dpi,
                quality: cli.quality,
                page: if cli.long_image { Some(1) } else { cli.page },
            };
            let pages = rasterize_pdf_pages(pdf_bytes, &raster_opts)?;

            if pages.len() == 1 {
                fs::write(output_path, &pages[0].bytes).with_context(|| {
                    format!("failed to write output image: {}", output_path.display())
                })?;
                info!(
                    input = %input_path.display(),
                    output = %output_path.display(),
                    width = pages[0].width,
                    height = pages[0].height,
                    bytes = pages[0].bytes.len(),
                    "rendered image successfully"
                );
            } else {
                for page in &pages {
                    let page_path =
                        numbered_page_path(output_path, page.page_number, img_fmt.extension());
                    fs::write(&page_path, &page.bytes).with_context(|| {
                        format!("failed to write output image page: {}", page_path.display())
                    })?;
                    info!(
                        input = %input_path.display(),
                        output = %page_path.display(),
                        page = page.page_number,
                        width = page.width,
                        height = page.height,
                        bytes = page.bytes.len(),
                        "rendered image page successfully"
                    );
                }
            }
        }
    }

    Ok(())
}

fn resolve_output_format(explicit: Option<CliOutputFormat>, output_path: &Path) -> CliOutputFormat {
    if let Some(fmt) = explicit {
        return fmt;
    }
    match output_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => CliOutputFormat::Png,
        Some("jpg" | "jpeg") => CliOutputFormat::Jpeg,
        _ => CliOutputFormat::Pdf,
    }
}

fn numbered_page_path(base: &Path, page_num: usize, fallback_ext: &str) -> PathBuf {
    let parent = base.parent().unwrap_or_else(|| Path::new(""));
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("page");
    let ext = base
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or(fallback_ext);
    parent.join(format!("{stem}-{page_num}.{ext}"))
}

fn read_text_file(path: &Path, label: &str) -> Result<String> {
    fs::read_to_string(path)
        .with_context(|| format!("failed to read {label} file: {}", path.display()))
}

fn validate_positive_mm(flag: &str, value: Option<f32>) -> Result<()> {
    if let Some(v) = value
        && (!v.is_finite() || v <= 0.0)
    {
        bail!("{flag} must be a positive finite number in millimeters, got {v}");
    }
    Ok(())
}

fn read_binary_file(path: &Path, label: &str) -> Result<Vec<u8>> {
    fs::read(path).with_context(|| format!("failed to read {label} file: {}", path.display()))
}
