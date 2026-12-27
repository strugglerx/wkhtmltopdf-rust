use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail};
use clap::Parser;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use url::Url;

use wkrs_cli::cdp::{CdpOptions, render_via_cdp};
use wkrs_cli::cli::{Cli, CliEngine, CliOutputFormat};
use wkrs_cli::fetch::{HttpClientOptions, HttpFetcher, is_http_url, parse_header_kv};
use wkrs_cli::mcp;
use wkrs_cli::server;
use wkrs_core::engine::chrome::ChromeConfig;
use wkrs_core::engine::raster::{OutputImageFormat, RasterOptions, rasterize_pdf_pages};
use wkrs_core::engine::{
    Margins, PagingSealConfig, PdfMetadata, RenderOptions, StampConfig, StampPageSpec,
    WatermarkConfig, mm_to_pt,
};
use wkrs_core::pipeline::{DocumentPipelineRequest, render_document, render_long_image_pdf};

#[tokio::main]
async fn main() -> Result<()> {
    // Route logs to stderr so `wkrs input.html -` produces pure binary output on stdout.
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    validate_positive_mm("--page-width", cli.page_width)?;
    validate_positive_mm("--page-height", cli.page_height)?;
    let page_size =
        wkrs_core::PageSize::from(cli.page_size).resolve_custom(cli.page_width, cli.page_height);

    let default_options = RenderOptions {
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
        preloaded_images: Arc::new(HashMap::new()),
        custom_page_height_pt: None,
        metadata: PdfMetadata {
            title: cli.pdf_title.clone(),
            author: cli.pdf_author.clone(),
            subject: cli.pdf_subject.clone(),
        },
    };

    if cli.mcp {
        return mcp::run_mcp_server(default_options).await;
    }

    if cli.serve {
        return server::run_server(&cli.host, cli.port, default_options).await;
    }

    let input_src = cli
        .input
        .clone()
        .ok_or_else(|| anyhow::anyhow!("missing INPUT HTML path, URL, or '-' (or pass --serve)"))?;
    let output_path = cli
        .output
        .clone()
        .ok_or_else(|| anyhow::anyhow!("missing OUTPUT path or '-' (or pass --serve)"))?;

    if cli.watch {
        if input_src == "-" || is_http_url(&input_src) {
            bail!("--watch requires a local HTML file path (not stdin '-' or an HTTP URL)");
        }
        if output_path == Path::new("-") {
            bail!("--watch cannot stream to stdout '-'");
        }
        return watch_and_render(&cli, &default_options, &input_src, &output_path).await;
    }

    render_once(&cli, &default_options, &input_src, &output_path).await
}

async fn watch_and_render(
    cli: &Cli,
    default_options: &RenderOptions,
    input_src: &str,
    output_path: &Path,
) -> Result<()> {
    let watch_paths = collect_watch_paths(cli, input_src);
    info!(
        files = watch_paths.len(),
        "watch mode active; press Ctrl+C to stop"
    );

    if let Err(err) = render_once(cli, default_options, input_src, output_path).await {
        error!(error = %err, "initial render failed; continuing to watch for changes");
    }

    let mut last_snapshot = snapshot_mtimes(&watch_paths);
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let current = snapshot_mtimes(&watch_paths);
        if current != last_snapshot {
            last_snapshot = current;
            info!("change detected; re-rendering");
            if let Err(err) = render_once(cli, default_options, input_src, output_path).await {
                error!(error = %err, "re-render failed");
            }
        }
    }
}

fn collect_watch_paths(cli: &Cli, input_src: &str) -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from(input_src)];
    for opt in [
        cli.cover.as_deref(),
        cli.back_cover.as_deref(),
        cli.toc_css.as_deref(),
        cli.toc_html.as_deref(),
        cli.toc_header_html.as_deref(),
        cli.toc_footer_html.as_deref(),
        cli.header_html.as_deref(),
        cli.footer_html.as_deref(),
        cli.stamp.as_deref(),
        cli.paging_seal.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if !is_http_url(opt) {
            paths.push(PathBuf::from(opt));
        }
    }
    paths
}

fn snapshot_mtimes(paths: &[PathBuf]) -> Vec<(PathBuf, Option<SystemTime>)> {
    paths
        .iter()
        .map(|p| {
            let mtime = fs::metadata(p).and_then(|m| m.modified()).ok();
            (p.clone(), mtime)
        })
        .collect()
}

async fn render_once(
    cli: &Cli,
    base_options: &RenderOptions,
    input_src: &str,
    output_path: &Path,
) -> Result<()> {
    let mut options = base_options.clone();
    let parsed_headers = cli
        .custom_headers
        .iter()
        .map(|raw| parse_header_kv(raw))
        .collect::<Result<Vec<_>>>()?;
    let http_opts = HttpClientOptions {
        headers: parsed_headers.clone(),
        cookies: cli.cookies.clone(),
        timeout_secs: cli.http_timeout,
        insecure: cli.insecure,
        user_agent: cli.user_agent.clone(),
    };
    let fetcher = HttpFetcher::new(&http_opts)?;

    let (raw_body_html, page_base_url) = if cli.engine == CliEngine::Cdp {
        let cdp_opts = CdpOptions {
            cdp_url: cli.cdp_url.clone(),
            wait_for_selector: cli.wait_for_selector.clone(),
            wait_ms: cli.wait_ms,
            extra_headers: parsed_headers,
            timeout_secs: cli.http_timeout.max(15),
        };
        if is_http_url(input_src) {
            let hydrated = render_via_cdp(Some(input_src), None, &cdp_opts).await?;
            let parsed = Url::parse(input_src).ok();
            (hydrated, parsed)
        } else {
            let local_html = if input_src == "-" {
                read_stdin_html()?
            } else {
                let input_path = Path::new(input_src);
                options.base_dir = input_path.parent().map(normalize_dir);
                read_text_file(input_path, "input HTML")?
            };
            let hydrated = render_via_cdp(None, Some(&local_html), &cdp_opts).await?;
            (hydrated, None)
        }
    } else if input_src == "-" {
        (read_stdin_html()?, None)
    } else if is_http_url(input_src) {
        let (html, final_url) = fetcher.fetch_text(input_src).await?;
        (html, Some(final_url))
    } else {
        let input_path = Path::new(input_src);
        options.base_dir = input_path.parent().map(normalize_dir);
        (read_text_file(input_path, "input HTML")?, None)
    };

    let mut preloaded_images: HashMap<String, Arc<Vec<u8>>> = HashMap::new();
    let body_html = hydrate_if_needed(
        &fetcher,
        raw_body_html,
        page_base_url.as_ref(),
        options.base_dir.as_deref(),
        &mut preloaded_images,
    )
    .await;

    let cover_html = load_optional_hydrated_html(
        &fetcher,
        cli.cover.as_deref(),
        page_base_url.as_ref(),
        "cover HTML",
        &mut preloaded_images,
    )
    .await?;
    let back_cover_html = load_optional_hydrated_html(
        &fetcher,
        cli.back_cover.as_deref(),
        page_base_url.as_ref(),
        "back cover HTML",
        &mut preloaded_images,
    )
    .await?;
    let toc_css = load_optional_text_source(
        &fetcher,
        cli.toc_css.as_deref(),
        page_base_url.as_ref(),
        "TOC CSS",
    )
    .await?
    .map(|(css, _)| css);
    let toc_html = load_optional_hydrated_html(
        &fetcher,
        cli.toc_html.as_deref(),
        page_base_url.as_ref(),
        "TOC HTML template",
        &mut preloaded_images,
    )
    .await?;
    let toc_header_html = load_optional_hydrated_html(
        &fetcher,
        cli.toc_header_html.as_deref(),
        page_base_url.as_ref(),
        "TOC header HTML",
        &mut preloaded_images,
    )
    .await?;
    let toc_footer_html = load_optional_hydrated_html(
        &fetcher,
        cli.toc_footer_html.as_deref(),
        page_base_url.as_ref(),
        "TOC footer HTML",
        &mut preloaded_images,
    )
    .await?;
    let header_html = load_optional_hydrated_html(
        &fetcher,
        cli.header_html.as_deref(),
        page_base_url.as_ref(),
        "header HTML",
        &mut preloaded_images,
    )
    .await?;
    let footer_html = load_optional_hydrated_html(
        &fetcher,
        cli.footer_html.as_deref(),
        page_base_url.as_ref(),
        "footer HTML",
        &mut preloaded_images,
    )
    .await?;

    if !preloaded_images.is_empty() {
        options.preloaded_images = Arc::new(preloaded_images);
    }

    let watermark = cli.watermark.clone().and_then(|text| {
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
        Some(src) => {
            let png =
                load_binary_source(&fetcher, src, page_base_url.as_ref(), "stamp PNG").await?;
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
        Some(src) => {
            let png = load_binary_source(&fetcher, src, page_base_url.as_ref(), "paging seal PNG")
                .await?;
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
        toc_title: cli.toc_title.clone(),
        toc_subtitle: cli.toc_subtitle.clone(),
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
            header_left: cli.header_left.clone(),
            header_center: cli.header_center.clone(),
            header_right: cli.header_right.clone(),
            header_line: cli.header_line,
            header_spacing_pt: mm_to_pt(cli.header_spacing).max(0.0),
            footer_left: cli.footer_left.clone(),
            footer_center: cli.footer_center.clone(),
            footer_right: cli.footer_right.clone(),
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

    let to_stdout = output_path == Path::new("-");
    let output_format = resolve_output_format(cli.format, output_path);

    if !to_stdout
        && let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create output directory: {}", parent.display()))?;
    }

    match output_format {
        CliOutputFormat::Pdf => {
            let pdf_bytes = render_document(&request)
                .with_context(|| format!("failed to render HTML to PDF: {input_src}"))?;
            if to_stdout {
                let mut stdout = io::stdout().lock();
                if let Err(err) = stdout.write_all(&pdf_bytes).and_then(|()| stdout.flush())
                    && err.kind() != io::ErrorKind::BrokenPipe
                {
                    return Err(err).context("failed to write PDF bytes to stdout");
                }
            } else {
                fs::write(output_path, &pdf_bytes).with_context(|| {
                    format!("failed to write output PDF file: {}", output_path.display())
                })?;
                info!(
                    input = input_src,
                    output = %output_path.display(),
                    bytes = pdf_bytes.len(),
                    "rendered PDF successfully"
                );
            }
        }
        CliOutputFormat::Png | CliOutputFormat::Jpeg => {
            let img_fmt = if output_format == CliOutputFormat::Png {
                OutputImageFormat::Png
            } else {
                OutputImageFormat::Jpeg
            };

            let pdf_bytes = if cli.long_image {
                render_long_image_pdf(&request)
                    .with_context(|| format!("failed to render long-image layout: {input_src}"))?
            } else {
                render_document(&request).with_context(|| {
                    format!("failed to render HTML to PDF for rasterization: {input_src}")
                })?
            };

            let raster_opts = RasterOptions {
                format: img_fmt,
                dpi: cli.dpi,
                quality: cli.quality,
                png_compression: cli.png_compression.into(),
                page: if cli.long_image || (to_stdout && cli.page.is_none()) {
                    Some(1)
                } else {
                    cli.page
                },
            };
            let pages = rasterize_pdf_pages(pdf_bytes, &raster_opts)?;

            if to_stdout {
                let mut stdout = io::stdout().lock();
                if let Err(err) = stdout
                    .write_all(&pages[0].bytes)
                    .and_then(|()| stdout.flush())
                    && err.kind() != io::ErrorKind::BrokenPipe
                {
                    return Err(err).context("failed to write image bytes to stdout");
                }
            } else if pages.len() == 1 {
                fs::write(output_path, &pages[0].bytes).with_context(|| {
                    format!("failed to write output image: {}", output_path.display())
                })?;
                info!(
                    input = input_src,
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
                        input = input_src,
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

fn normalize_dir(p: &Path) -> PathBuf {
    if p.as_os_str().is_empty() {
        Path::new(".").to_path_buf()
    } else {
        p.to_path_buf()
    }
}

fn read_stdin_html() -> Result<String> {
    let mut buf = String::new();
    io::stdin()
        .read_to_string(&mut buf)
        .context("failed to read HTML from stdin")?;
    if buf.trim().is_empty() {
        bail!("stdin HTML input is empty");
    }
    Ok(buf)
}

async fn hydrate_if_needed(
    fetcher: &HttpFetcher,
    html: String,
    base_url: Option<&Url>,
    base_dir: Option<&Path>,
    preloaded_images: &mut HashMap<String, Arc<Vec<u8>>>,
) -> String {
    let lower = html.to_ascii_lowercase();
    let needs_hydration = base_url.is_some()
        || lower.contains("http://")
        || lower.contains("https://")
        || (base_dir.is_some() && lower.contains("<link"));
    if !needs_hydration {
        return html;
    }
    let hydrated = fetcher
        .hydrate_remote_assets(&html, base_url, base_dir)
        .await;
    preloaded_images.extend(hydrated.images);
    hydrated.html
}

async fn load_optional_text_source(
    fetcher: &HttpFetcher,
    source: Option<&str>,
    page_origin: Option<&Url>,
    label: &str,
) -> Result<Option<(String, Option<Url>)>> {
    let Some(src) = source else {
        return Ok(None);
    };
    if is_http_url(src) {
        let parsed =
            Url::parse(src.trim()).with_context(|| format!("invalid {label} URL: {src}"))?;
        let bytes = fetcher
            .fetch_bytes(&parsed, page_origin)
            .await
            .with_context(|| format!("failed to fetch {label} from {parsed}"))?;
        let text = String::from_utf8(bytes)
            .with_context(|| format!("{label} at {parsed} is not valid UTF-8"))?;
        Ok(Some((text, Some(parsed))))
    } else {
        let text = read_text_file(Path::new(src), label)?;
        Ok(Some((text, None)))
    }
}

async fn load_optional_hydrated_html(
    fetcher: &HttpFetcher,
    source: Option<&str>,
    page_origin: Option<&Url>,
    label: &str,
    preloaded_images: &mut HashMap<String, Arc<Vec<u8>>>,
) -> Result<Option<String>> {
    let Some((html, asset_url)) =
        load_optional_text_source(fetcher, source, page_origin, label).await?
    else {
        return Ok(None);
    };
    let base_dir = source
        .filter(|s| !is_http_url(s))
        .and_then(|s| Path::new(s).parent())
        .map(|p| {
            if p.as_os_str().is_empty() {
                Path::new(".")
            } else {
                p
            }
        });
    let hydrated = hydrate_if_needed(
        fetcher,
        html,
        asset_url.as_ref().or(page_origin),
        base_dir,
        preloaded_images,
    )
    .await;
    Ok(Some(hydrated))
}

async fn load_binary_source(
    fetcher: &HttpFetcher,
    source: &str,
    page_origin: Option<&Url>,
    label: &str,
) -> Result<Vec<u8>> {
    if is_http_url(source) {
        let parsed =
            Url::parse(source.trim()).with_context(|| format!("invalid {label} URL: {source}"))?;
        fetcher
            .fetch_bytes(&parsed, page_origin)
            .await
            .with_context(|| format!("failed to fetch {label} from {parsed}"))
    } else {
        read_binary_file(Path::new(source), label)
    }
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
