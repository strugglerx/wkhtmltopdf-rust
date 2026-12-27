//! Enterprise PDF overlay primitives: tiled diagonal watermarks, positioned transparent
//! PNG official stamps (`--stamp`), and cross-page paging seals / 骑缝章 (`--paging-seal`).
//!
//! All painting operates directly on `krilla::surface::Surface` in PDF point coordinates
//! (origin at top-left, matching `pdf.rs`).

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use krilla::Data;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image as KrillaImage;
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, FillRule};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};

use crate::engine::{Rgba, mm_to_pt};

/// Configuration for a tiled diagonal text watermark painted across every page.
#[derive(Debug, Clone)]
pub struct WatermarkConfig {
    /// Watermark text (supports ASCII and CJK when paired with a CJK-capable font).
    pub text: String,
    /// Font size in PDF points.
    pub font_size_pt: f32,
    /// Multiplier opacity in `[0.0, 1.0]` (combined with `color.a`).
    pub opacity: f32,
    /// Rotation angle in degrees (negative = upward-right diagonal, e.g. `-35.0`).
    pub angle_deg: f32,
    /// Base RGB + alpha color of the watermark text.
    pub color: Rgba,
    /// Horizontal spacing between repeated tiles in PDF points.
    pub tile_x_pt: f32,
    /// Vertical spacing between repeated tiles in PDF points.
    pub tile_y_pt: f32,
}

impl Default for WatermarkConfig {
    fn default() -> Self {
        Self {
            text: String::new(),
            font_size_pt: 28.0,
            opacity: 0.14,
            angle_deg: -35.0,
            color: Rgba {
                r: 100,
                g: 116,
                b: 139,
                a: 1.0,
            },
            tile_x_pt: 220.0,
            tile_y_pt: 150.0,
        }
    }
}

/// Selects which 1-based pages receive a positioned official stamp (`--stamp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StampPageSpec {
    /// Only the final page of the document.
    Last,
    /// Only the first page of the document.
    First,
    /// Every page in the document.
    All,
    /// Explicit sorted, deduplicated 1-based page numbers (e.g. `1,3,5` or `2-4,6`).
    Pages(Vec<usize>),
}

impl StampPageSpec {
    /// Parses a CLI/API page selector string: `"last"`, `"first"`, `"all"`, or a
    /// comma-separated list of 1-based page numbers / inclusive ranges (`"1,3,5-7"`).
    pub fn parse(s: &str) -> Result<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            bail!("stamp page spec cannot be empty (expected: last, first, all, or 1,3,5-7)");
        }

        match trimmed.to_ascii_lowercase().as_str() {
            "last" => return Ok(Self::Last),
            "first" => return Ok(Self::First),
            "all" => return Ok(Self::All),
            _ => {}
        }

        let mut pages = Vec::new();
        for token in trimmed.split(',') {
            let part = token.trim();
            if part.is_empty() {
                bail!("invalid stamp page spec '{trimmed}': empty entry around comma");
            }
            if let Some((start_s, end_s)) = part.split_once('-') {
                let start: usize = start_s.trim().parse().with_context(|| {
                    format!("invalid page range start '{start_s}' in stamp page spec '{trimmed}'")
                })?;
                let end: usize = end_s.trim().parse().with_context(|| {
                    format!("invalid page range end '{end_s}' in stamp page spec '{trimmed}'")
                })?;
                if start == 0 || end == 0 {
                    bail!("stamp page numbers are 1-based (got '{part}')");
                }
                if start > end {
                    bail!("invalid stamp page range '{part}': start {start} > end {end}");
                }
                pages.extend(start..=end);
            } else {
                let page: usize = part.parse().with_context(|| {
                    format!(
                        "invalid stamp page spec '{part}' (expected last, first, all, or 1-based page numbers)"
                    )
                })?;
                if page == 0 {
                    bail!("stamp page numbers are 1-based (got 0)");
                }
                pages.push(page);
            }
        }

        pages.sort_unstable();
        pages.dedup();
        Ok(Self::Pages(pages))
    }

    /// Returns `true` if this selector applies to `page_idx_1based` out of `total_pages`.
    pub fn matches(&self, page_idx_1based: usize, total_pages: usize) -> bool {
        if total_pages == 0 || page_idx_1based == 0 || page_idx_1based > total_pages {
            return false;
        }
        match self {
            Self::Last => page_idx_1based == total_pages,
            Self::First => page_idx_1based == 1,
            Self::All => true,
            Self::Pages(list) => list.binary_search(&page_idx_1based).is_ok(),
        }
    }
}

/// Configuration for a transparent PNG official stamp positioned relative to the
/// bottom-right corner of selected pages.
#[derive(Debug, Clone)]
pub struct StampConfig {
    /// Raw PNG image bytes (typically RGBA with transparent background).
    pub image_png: Arc<Vec<u8>>,
    /// Which pages should receive the stamp.
    pub page_spec: StampPageSpec,
    /// Rendered width of the stamp in millimeters (height preserves intrinsic aspect ratio).
    pub width_mm: f32,
    /// Distance from the right edge of the page to the right edge of the stamp in millimeters.
    pub right_mm: f32,
    /// Distance from the bottom edge of the page to the bottom edge of the stamp in millimeters.
    pub bottom_mm: f32,
    /// Opacity in `[0.0, 1.0]`.
    pub opacity: f32,
    /// Rotation angle in degrees around the stamp's center (e.g. `-8.0` for hand-stamped look).
    pub angle_deg: f32,
}

/// Configuration for a cross-page paging seal (骑缝章) sliced vertically across all pages
/// and placed flush against the right edge of each page.
#[derive(Debug, Clone)]
pub struct PagingSealConfig {
    /// Raw PNG image bytes of the full circular/rectangular seal.
    pub image_png: Arc<Vec<u8>>,
    /// Full (un-sliced) seal width in millimeters.
    pub width_mm: f32,
    /// Vertical center position as a fraction of page height in `[0.0, 1.0]` (default `0.5`).
    pub y_ratio: f32,
    /// Opacity in `[0.0, 1.0]`.
    pub opacity: f32,
}

/// Paints a clipped, rotated, staggered grid of diagonal watermark text over the full page.
pub fn paint_watermark(
    surface: &mut Surface,
    page_w: f32,
    page_h: f32,
    font: &Font,
    config: &WatermarkConfig,
) {
    let text = config.text.trim();
    if text.is_empty() || config.font_size_pt <= 0.1 || page_w <= 0.0 || page_h <= 0.0 {
        return;
    }

    let eff_alpha = (config.color.a * config.opacity).clamp(0.0, 1.0);
    if eff_alpha <= 0.001 {
        return;
    }

    let mut clipped = false;
    if let Some(page_rect) = Rect::from_xywh(0.0, 0.0, page_w, page_h) {
        let mut pb = PathBuilder::new();
        pb.push_rect(page_rect);
        if let Some(clip_path) = pb.finish() {
            surface.push_clip_path(&clip_path, &FillRule::NonZero);
            clipped = true;
        }
    }

    let cx = page_w * 0.5;
    let cy = page_h * 0.5;
    let half_span = page_w.hypot(page_h) * 0.75;
    // Estimate rendered string width so long CJK/English watermarks never collide with adjacent tiles.
    let estimated_text_w = text.chars().fold(0.0_f32, |acc, ch| {
        acc + if ch.is_ascii() {
            config.font_size_pt * 0.62
        } else {
            config.font_size_pt * 1.05
        }
    });
    let step_x = config.tile_x_pt.max(estimated_text_w + 88.0).max(36.0);
    let step_y = config.tile_y_pt.max(config.font_size_pt * 4.5).max(24.0);

    surface.push_transform(&Transform::from_rotate_at(config.angle_deg, cx, cy));
    surface.set_stroke(None);
    surface.set_fill(Some(Fill {
        paint: rgb::Color::new(config.color.r, config.color.g, config.color.b).into(),
        opacity: NormalizedF32::new(eff_alpha).unwrap_or(NormalizedF32::ONE),
        rule: FillRule::NonZero,
    }));

    let start_x = cx - half_span;
    let end_x = cx + half_span;
    let start_y = cy - half_span;
    let end_y = cy + half_span;

    let mut row_idx: usize = 0;
    let mut y = start_y;
    while y <= end_y {
        let stagger_x = if row_idx & 1 == 1 { step_x * 0.5 } else { 0.0 };
        let mut x = start_x + stagger_x;
        while x <= end_x {
            surface.draw_text(
                Point::from_xy(x, y),
                font.clone(),
                config.font_size_pt,
                text,
                false,
                TextDirection::Auto,
            );
            x += step_x;
        }
        y += step_y;
        row_idx += 1;
    }

    surface.pop(); // rotation transform
    if clipped {
        surface.pop(); // page clip path
    }
}

/// Paints a positioned transparent PNG stamp onto the page if `config.page_spec` matches
/// `page_idx_1based` out of `total_pages`.
///
/// Returns `Ok(true)` if the stamp was painted, or `Ok(false)` if skipped for this page.
pub fn paint_stamp(
    surface: &mut Surface,
    page_w: f32,
    page_h: f32,
    page_idx_1based: usize,
    total_pages: usize,
    config: &StampConfig,
) -> Result<bool> {
    if !config.page_spec.matches(page_idx_1based, total_pages) {
        return Ok(false);
    }

    let opacity = config.opacity.clamp(0.0, 1.0);
    if opacity <= 0.001 || config.width_mm <= 0.0 {
        return Ok(false);
    }

    let krilla_data = Data::from(Arc::clone(&config.image_png));
    let image = KrillaImage::from_png(krilla_data, true)
        .map_err(|err| anyhow!("failed to decode stamp PNG: {err}"))?;

    let (iw, ih) = image.size();
    if iw == 0 || ih == 0 {
        bail!("stamp PNG has zero dimensions ({iw}x{ih})");
    }

    let stamp_w = mm_to_pt(config.width_mm).max(1.0);
    let stamp_h = stamp_w * (ih as f32 / iw as f32);
    let Some(draw_size) = Size::from_wh(stamp_w, stamp_h) else {
        return Ok(false);
    };

    let x = page_w - mm_to_pt(config.right_mm) - stamp_w;
    let y = page_h - mm_to_pt(config.bottom_mm) - stamp_h;
    let cx = x + stamp_w * 0.5;
    let cy = y + stamp_h * 0.5;

    let pushed_opacity = if opacity < 0.999 {
        surface.push_opacity(NormalizedF32::new(opacity).unwrap_or(NormalizedF32::ONE));
        true
    } else {
        false
    };

    let pushed_rotation = if config.angle_deg.abs() > 0.01 {
        surface.push_transform(&Transform::from_rotate_at(config.angle_deg, cx, cy));
        true
    } else {
        false
    };

    surface.push_transform(&Transform::from_translate(x, y));
    surface.draw_image(image, draw_size);
    surface.pop(); // translate

    if pushed_rotation {
        surface.pop();
    }
    if pushed_opacity {
        surface.pop();
    }

    Ok(true)
}

/// Computes the exact half-open horizontal pixel range `[x0, x1)` for vertical strip
/// `slice_idx` of `total_slices` partitioning an image of width `img_width`.
///
/// Guarantees:
/// - When `total_slices <= img_width`: contiguous, non-overlapping partition covering
///   `[0, img_width)` with zero gaps (`x1(k) == x0(k + 1)` and `sum(x1 - x0) == img_width`).
/// - When `total_slices > img_width`: falls back to a valid 1-pixel strip so PNG encoding
///   never fails on extreme page counts.
pub fn paging_seal_slice_bounds(
    img_width: u32,
    slice_idx: usize,
    total_slices: usize,
) -> Result<(u32, u32)> {
    if img_width == 0 {
        bail!("paging seal image width must be > 0");
    }
    if total_slices == 0 {
        bail!("paging seal total_slices must be > 0");
    }
    if slice_idx >= total_slices {
        bail!("paging seal slice_idx ({slice_idx}) out of range for total_slices ({total_slices})");
    }

    let w = img_width as u64;
    let total = total_slices as u64;
    let idx = slice_idx as u64;

    let x0 = ((idx * w) / total) as u32;
    let mut x1 = (((idx + 1) * w) / total) as u32;

    if x1 <= x0 {
        let clamped_x0 = x0.min(img_width - 1);
        x1 = clamped_x0 + 1;
        return Ok((clamped_x0, x1));
    }

    Ok((x0, x1))
}

/// Decodes a PNG image, crops the exact vertical strip `[x0..x1)` for page `slice_idx`
/// out of `total_slices`, and re-encodes it as a valid 8-bit RGBA PNG.
pub fn slice_paging_seal_png(
    png_bytes: &[u8],
    slice_idx: usize,
    total_slices: usize,
) -> Result<Vec<u8>> {
    let (rgba, img_w, img_h) = decode_png_to_rgba8(png_bytes)?;
    let (x0, x1) = paging_seal_slice_bounds(img_w, slice_idx, total_slices)?;
    let strip_w = x1 - x0;

    let mut strip_rgba = Vec::with_capacity((strip_w as usize) * (img_h as usize) * 4);
    let src_stride = (img_w as usize) * 4;
    let row_start = (x0 as usize) * 4;
    let row_end = (x1 as usize) * 4;

    for row in 0..(img_h as usize) {
        let base = row * src_stride;
        strip_rgba.extend_from_slice(&rgba[base + row_start..base + row_end]);
    }

    encode_rgba8_to_png(&strip_rgba, strip_w, img_h)
}

/// Paints the `slice_idx`-th vertical strip (0-based) of a cross-page paging seal (骑缝章)
/// flush against the right edge of the page, vertically centered at `page_h * config.y_ratio`.
///
/// Single-page documents (`total_slices <= 1`) have no page seam and automatically skip painting.
/// Returns `Ok(true)` if painted, or `Ok(false)` if skipped (e.g. single page, zero opacity, or invalid bounds).
pub fn paint_paging_seal(
    surface: &mut Surface,
    page_w: f32,
    page_h: f32,
    slice_idx: usize,
    total_slices: usize,
    config: &PagingSealConfig,
) -> Result<bool> {
    let opacity = config.opacity.clamp(0.0, 1.0);
    if total_slices <= 1 || slice_idx >= total_slices || opacity <= 0.001 || config.width_mm <= 0.0
    {
        return Ok(false);
    }

    let (full_w_px, full_h_px) = read_png_dimensions(&config.image_png)?;
    let (x0, x1) = paging_seal_slice_bounds(full_w_px, slice_idx, total_slices)?;
    let strip_w_px = x1 - x0;

    let strip_png = slice_paging_seal_png(&config.image_png, slice_idx, total_slices)?;
    let image = KrillaImage::from_png(Data::from(strip_png), true)
        .map_err(|err| anyhow!("failed to decode sliced paging seal PNG: {err}"))?;

    let full_w_pt = mm_to_pt(config.width_mm).max(1.0);
    let full_h_pt = full_w_pt * (full_h_px as f32 / full_w_px as f32);
    let strip_w_pt = (full_w_pt * (strip_w_px as f32 / full_w_px as f32)).max(0.5);

    let Some(draw_size) = Size::from_wh(strip_w_pt, full_h_pt) else {
        return Ok(false);
    };

    let x = page_w - strip_w_pt;
    let y_center = page_h * config.y_ratio.clamp(0.0, 1.0);
    let y = (y_center - full_h_pt * 0.5).clamp(0.0, (page_h - full_h_pt).max(0.0));

    let pushed_opacity = if opacity < 0.999 {
        surface.push_opacity(NormalizedF32::new(opacity).unwrap_or(NormalizedF32::ONE));
        true
    } else {
        false
    };

    surface.push_transform(&Transform::from_translate(x, y));
    surface.draw_image(image, draw_size);
    surface.pop(); // translate

    if pushed_opacity {
        surface.pop();
    }

    Ok(true)
}

/// Resolves a CJK-capable `krilla::text::Font` for watermark rendering.
///
/// Checks `font_dir` (if provided) first, then falls back to common macOS / Linux system
/// CJK font files.
pub fn resolve_watermark_font(font_dir: Option<&Path>) -> Option<Font> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = font_dir;
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = font_dir
            && let Some(font) = find_first_font_in_dir(dir)
        {
            return Some(font);
        }

        const CANDIDATE_FONTS: &[&str] = &[
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/STHeiti Medium.ttc",
            "/System/Library/Fonts/STHeiti Light.ttc",
            "/System/Library/Fonts/Supplemental/Songti.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ];

        for path_str in CANDIDATE_FONTS {
            let path = Path::new(path_str);
            if path.is_file()
                && let Ok(bytes) = std::fs::read(path)
                && let Some(font) = Font::new(Data::from(bytes), 0)
            {
                return Some(font);
            }
        }

        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_first_font_in_dir(dir: &Path) -> Option<Font> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_first_font_in_dir(&path) {
                return Some(found);
            }
            continue;
        }
        let is_font = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "ttf" | "otf" | "ttc" | "otc"
                )
            })
            .unwrap_or(false);
        if is_font
            && let Ok(bytes) = std::fs::read(&path)
            && let Some(font) = Font::new(Data::from(bytes), 0)
        {
            return Some(font);
        }
    }
    None
}

fn read_png_dimensions(png_bytes: &[u8]) -> Result<(u32, u32)> {
    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let reader = decoder
        .read_info()
        .context("failed to read PNG header for paging seal")?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 {
        bail!(
            "paging seal PNG has zero dimensions ({}x{})",
            info.width,
            info.height
        );
    }
    Ok((info.width, info.height))
}

fn decode_png_to_rgba8(png_bytes: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::ALPHA | png::Transformations::STRIP_16,
    );

    let mut reader = decoder.read_info().context("failed to read PNG header")?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| anyhow!("PNG output buffer size overflow"))?;
    let mut buf = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut buf)
        .context("failed to decode PNG frame")?;
    let raw = &buf[..info.buffer_size()];

    if info.width == 0 || info.height == 0 {
        bail!(
            "decoded PNG has zero dimensions ({}x{})",
            info.width,
            info.height
        );
    }

    let pixel_count = (info.width as usize) * (info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(pixel_count * 4);
            for px in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(pixel_count * 4);
            for px in raw.as_chunks::<2>().0 {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(pixel_count * 4);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => bail!("unsupported decoded PNG color type: {other:?}"),
    };

    Ok((rgba, info.width, info.height))
}

fn encode_rgba8_to_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .context("failed to write sliced PNG header")?;
        writer
            .write_image_data(rgba)
            .context("failed to encode sliced PNG image data")?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_rgba_png(width: u32, height: u32) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
        for y in 0..height {
            for x in 0..width {
                // Encode (x, y) deterministically into pixel channels to verify exact crop alignment.
                rgba.push((x % 256) as u8);
                rgba.push((y % 256) as u8);
                rgba.push(((x + y) % 256) as u8);
                rgba.push(if (x + y) & 1 == 0 { 220 } else { 0 });
            }
        }
        encode_rgba8_to_png(&rgba, width, height).expect("encode test PNG")
    }

    #[test]
    fn stamp_page_spec_parse_keywords_and_lists() {
        assert_eq!(StampPageSpec::parse("last").unwrap(), StampPageSpec::Last);
        assert_eq!(StampPageSpec::parse(" LAST ").unwrap(), StampPageSpec::Last);
        assert_eq!(StampPageSpec::parse("first").unwrap(), StampPageSpec::First);
        assert_eq!(StampPageSpec::parse("All").unwrap(), StampPageSpec::All);
        assert_eq!(
            StampPageSpec::parse("5, 1, 3, 1").unwrap(),
            StampPageSpec::Pages(vec![1, 3, 5])
        );
        assert_eq!(
            StampPageSpec::parse("2-4, 6, 3-5").unwrap(),
            StampPageSpec::Pages(vec![2, 3, 4, 5, 6])
        );

        assert!(StampPageSpec::parse("").is_err());
        assert!(StampPageSpec::parse("0").is_err());
        assert!(StampPageSpec::parse("5-2").is_err());
        assert!(StampPageSpec::parse("1,,2").is_err());
        assert!(StampPageSpec::parse("middle").is_err());
    }

    #[test]
    fn stamp_page_spec_matching() {
        assert!(StampPageSpec::First.matches(1, 5));
        assert!(!StampPageSpec::First.matches(2, 5));
        assert!(StampPageSpec::Last.matches(5, 5));
        assert!(!StampPageSpec::Last.matches(4, 5));
        assert!(StampPageSpec::All.matches(3, 5));
        assert!(!StampPageSpec::All.matches(0, 5));
        assert!(!StampPageSpec::All.matches(6, 5));

        let spec = StampPageSpec::parse("1,3-4").unwrap();
        assert!(spec.matches(1, 5));
        assert!(!spec.matches(2, 5));
        assert!(spec.matches(3, 5));
        assert!(spec.matches(4, 5));
        assert!(!spec.matches(5, 5));
    }

    #[test]
    fn paging_seal_partition_covers_100_percent_without_gaps_or_overlap() {
        for &(img_w, total_slices) in &[(320, 1), (320, 4), (320, 7), (321, 13), (100, 100)] {
            let mut prev_x1 = 0u32;
            let mut total_covered = 0u32;
            for slice_idx in 0..total_slices {
                let (x0, x1) = paging_seal_slice_bounds(img_w, slice_idx, total_slices).unwrap();
                assert_eq!(
                    x0, prev_x1,
                    "gap or overlap at slice {slice_idx} for {img_w}/{total_slices}"
                );
                assert!(
                    x1 > x0,
                    "empty slice at {slice_idx} for {img_w}/{total_slices}"
                );
                total_covered += x1 - x0;
                prev_x1 = x1;
            }
            assert_eq!(prev_x1, img_w);
            assert_eq!(total_covered, img_w);
        }

        // Extreme case: more pages than pixels still returns a valid 1px strip.
        let (x0, x1) = paging_seal_slice_bounds(5, 9, 10).unwrap();
        assert_eq!(x1 - x0, 1);
        assert!(x1 <= 5);

        // Out-of-bounds / zero arguments fail cleanly.
        assert!(paging_seal_slice_bounds(0, 0, 1).is_err());
        assert!(paging_seal_slice_bounds(100, 0, 0).is_err());
        assert!(paging_seal_slice_bounds(100, 4, 4).is_err());
    }

    #[test]
    fn slice_paging_seal_png_reconstructs_exact_pixels() {
        let width = 37u32;
        let height = 19u32;
        let total_slices = 5usize;
        let full_png = make_test_rgba_png(width, height);
        let (full_rgba, fw, fh) = decode_png_to_rgba8(&full_png).unwrap();
        assert_eq!((fw, fh), (width, height));

        let mut reconstructed = vec![0u8; (width as usize) * (height as usize) * 4];
        let mut cursor_x = 0usize;

        for slice_idx in 0..total_slices {
            let strip_png = slice_paging_seal_png(&full_png, slice_idx, total_slices).unwrap();
            let (strip_rgba, sw, sh) = decode_png_to_rgba8(&strip_png).unwrap();
            assert_eq!(sh, height);
            assert!(sw > 0);

            for y in 0..(height as usize) {
                let src_off = y * (sw as usize) * 4;
                let dst_off = y * (width as usize) * 4 + cursor_x * 4;
                let row_bytes = (sw as usize) * 4;
                reconstructed[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&strip_rgba[src_off..src_off + row_bytes]);
            }
            cursor_x += sw as usize;
        }

        assert_eq!(cursor_x, width as usize);
        assert_eq!(reconstructed, full_rgba);
    }

    #[test]
    fn paint_paging_seal_skips_single_page_document() {
        let mut pdf = krilla::Document::new();
        let settings = krilla::page::PageSettings::from_wh(595.28, 841.89).unwrap();
        let mut page = pdf.start_page_with(settings);
        let mut surface = page.surface();

        let cfg = PagingSealConfig {
            image_png: Arc::new(make_test_rgba_png(32, 32)),
            width_mm: 36.0,
            y_ratio: 0.5,
            opacity: 0.85,
        };
        let painted = paint_paging_seal(&mut surface, 595.28, 841.89, 0, 1, &cfg).unwrap();
        assert!(
            !painted,
            "1-page document has no seam and must skip paging seal"
        );

        surface.finish();
        page.finish();
    }
}
